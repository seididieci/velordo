//! monitor — system monitor (btop-like TUI, ADR-0097/0099/0106).
//!
//! Prima app grafica che reagisce al **tempo** (1 Hz) e non solo ai tasti.
//! Mostra valori veri senza toccare il kernel:
//!   - CPU: delta `ticks_used` / delta parete (un core; idle escluso)
//!   - RAM: `meminfo()` (frame da 4 KiB)
//!   - Processi: `ps_info(0..PS_SCAN_MAX)` con sort e selezione
//!   - Uptime: `get_ticks()`
//!
//! Costruito sopra `formae` (componenti condivisi con la futura GUI) +
//! `tabula` (celle) + `pictura` (pixel nelle toppe). Zero `civis` dentro
//! `formae`; il monitor e' l'unico consumatore.
//!
//! I componenti sono quelli del contratto GTUI (ADR-0106): `Chart` a area con
//! griglia e base, `Sparkline` inline nel titolo, `Gauge` ad anello per la
//! memoria, `Meter` a segmenti per il carico, `Heatstrip` per la storia della
//! RAM; la tabella usa il **fallback a testo** (un meter a blocchi per riga,
//! nessuna toppa per riga).
//!
//! Loop: un solo `input::wait_until(deadline)` per tasto-o-tick (E0/E1),
//! niente spin, niente polling.
//!
//! Tasti: `q` esci, `p` pausa, `Tab`/`1`-`3` card in focus, `j/k` selezione,
//! `s` sort (cpu/time/pid/name), `r` hook repaint (incrementale == repaint).
//!
//! Marker seriale: `start`, `tick=… cpu=… mem=… procs=… sel=… sort=… patches=…
//! bytes=… focus=…`.
//! Seedato in `usr/bin/monitor.bin` (uso manuale dalla shell nativa).

#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use civis;
use civis::input::{self, Wait};
use civis::sess::Screen;
use civis::sys;

use formae::geom::faded;
use formae::prelude::*;

civis::entry!(real_main);

const TICKS_HZ: u64 = 100;
const SAMPLE_TICKS: u64 = 100; // 1 Hz
const HISTORY: usize = 60; // 60 secondi di storia

const PS_MAX: u32 = civis::syscall_numbers::PS_SCAN_MAX;
/// Slot della tabella `ps` (indice = pid).
const PS_SLOTS: usize = PS_MAX as usize;

/// Il tema della dashboard (una decisione sola).
const TH: Theme = Theme::GTUI;

/// `12%` da permille (0 decimale, troncato).
fn pct(permille: u32) -> String {
    let mut b = [0u8; 8];
    let n = fmt::percent(permille, 0, &mut b);
    core::str::from_utf8(&b[..n]).unwrap_or("0%").to_string()
}

/// `12.3%` da permille (1 decimale): la CPU per processo ha bisogno del
/// decimale, o i valori sotto il 1% spariscono e la somma della lista non
/// torna col totale.
fn pct1(permille: u32) -> String {
    let mut b = [0u8; 8];
    let n = fmt::percent(permille, 1, &mut b);
    core::str::from_utf8(&b[..n]).unwrap_or("0.0%").to_string()
}

/// `800 MiB` / `1.4 GiB` da frame di 4 KiB.
fn mem_str(frames: u64) -> String {
    let (whole, tenths, unit) = fmt::mem(frames);
    if whole >= 1024 {
        format!("{}.{} {}", whole / 1024, tenths, unit)
    } else {
        format!("{} {}", whole, unit)
    }
}

/// Ordinamento della tabella processi.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Cpu,
    Time,
    Pid,
    Name,
}

impl Sort {
    fn next(self) -> Sort {
        match self {
            Sort::Cpu => Sort::Time,
            Sort::Time => Sort::Pid,
            Sort::Pid => Sort::Name,
            Sort::Name => Sort::Cpu,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Sort::Cpu => "cpu",
            Sort::Time => "time",
            Sort::Pid => "pid",
            Sort::Name => "name",
        }
    }
}

/// Quale card ha il **focus** (contratto: tutto raggiungibile con `Tab`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Cpu,
    Mem,
    Proc,
}

impl Panel {
    const ALL: [Panel; 3] = [Panel::Cpu, Panel::Mem, Panel::Proc];

    fn next(self) -> Panel {
        match self {
            Panel::Cpu => Panel::Mem,
            Panel::Mem => Panel::Proc,
            Panel::Proc => Panel::Cpu,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Panel::Cpu => "cpu",
            Panel::Mem => "mem",
            Panel::Proc => "proc",
        }
    }

    fn from_key(b: u8) -> Option<Panel> {
        match b {
            b'1' => Some(Panel::Cpu),
            b'2' => Some(Panel::Mem),
            b'3' => Some(Panel::Proc),
            _ => None,
        }
    }
}

/// Una riga della tabella processi.
struct Proc {
    pid: u32,
    name: String,
    cpu_permille: u32,
    ticks: u64,
    state: char,
}

/// Il modello del monitor: tutto lo stato che i widget disegnano.
struct Model {
    cpu_hist: History<HISTORY>,
    mem_hist: History<HISTORY>,
    procs: Vec<Proc>,
    sort: Sort,
    focus: Panel,
    sel: usize,
    /// Prima riga visibile della tabella (finestra scorrevole): `j`/`k` muovono
    /// `sel` e `draw` aggiusta `offset` per tenerla visibile.
    offset: usize,
    paused: bool,
    /// Tick precedenti **per pid**: il delta di CPU di un processo è
    /// `e.ticks - prev_ticks[pid]`. (Prima si usava il totale globale, quindi
    /// ogni processo risultava sempre 0%.)
    prev_ticks: [u64; PS_SLOTS],
    /// Il pid era presente al campione precedente: un pid riusato non eredita
    /// i tick del processo morto.
    seen: [bool; PS_SLOTS],
    /// Almeno un campione fatto (il primo è la baseline: niente delta).
    primed: bool,
    last_wall: u64,
}

impl Model {
    fn new() -> Model {
        let now = sys::get_ticks() as u64;
        let mut cpu_hist = History::<HISTORY>::new();
        let mut mem_hist = History::<HISTORY>::new();
        cpu_hist.fill(0);
        mem_hist.fill(0);
        Model {
            cpu_hist,
            mem_hist,
            procs: Vec::new(),
            sort: Sort::Cpu,
            focus: Panel::Cpu,
            sel: 0,
            offset: 0,
            paused: false,
            prev_ticks: [0; PS_SLOTS],
            seen: [false; PS_SLOTS],
            primed: false,
            last_wall: now,
        }
    }

    /// Campiona CPU/RAM/processi.
    fn sample(&mut self) -> (u32, u32, usize) {
        let wall = sys::get_ticks() as u64;
        let dt = wall.saturating_sub(self.last_wall).max(1);
        let mut nprocs: usize = 0;
        // Somma dei permille **per processo**: la CPU globale e' esattamente la
        // somma di cio' che la lista mostra (un fit per costruzione, invece di
        // `delta_totali * 1000 / dt` che troncava il decimale di ognuno).
        let mut sum_permille: u32 = 0;
        let mut present = [false; PS_SLOTS];
        let mut rows: Vec<Proc> = Vec::new();

        for pid in 1..PS_MAX {
            // pid 0 = idle: escluso (la CPU dell'idle non conta).
            if let Some(e) = sys::ps_info(pid) {
                let idx = pid as usize;
                present[idx] = true;
                let delta = if self.primed && self.seen[idx] {
                    e.ticks.saturating_sub(self.prev_ticks[idx])
                } else {
                    0 // baseline o pid nuovo: nessun delta
                };
                self.prev_ticks[idx] = e.ticks;
                let cpu_permille = ((delta.saturating_mul(1000)) / dt).min(1000) as u32;
                sum_permille = sum_permille.saturating_add(cpu_permille);
                let state = match e.state {
                    0 => 'R',
                    1 => 'S',
                    2 => 'T',
                    3 => 'Z',
                    _ => '?',
                };
                rows.push(Proc {
                    pid: e.pid,
                    name: e.name_str().to_string(),
                    cpu_permille,
                    ticks: e.ticks,
                    state,
                });
                nprocs += 1;
            }
        }
        // I pid spariti non devono lasciare `seen` acceso: se il pid viene
        // riusato da un processo nuovo, riparte da zero.
        self.seen[1..].copy_from_slice(&present[1..]);
        self.primed = true;

        // CPU% globale = **somma dei permille per-processo** (1 core): il
        // totale e la somma della lista coincidono per costruzione.
        let cpu_permille = sum_permille.min(1000);

        // RAM: used / total.
        let (_free, total, used) = sys::meminfo();
        let mem_permille = if total > 0 {
            ((used.saturating_mul(1000) / total).min(1000)) as u32
        } else {
            0
        };

        self.cpu_hist.push(cpu_permille as u64);
        self.mem_hist.push(mem_permille as u64);

        // Ordina.
        match self.sort {
            Sort::Cpu => rows.sort_by(|a, b| b.cpu_permille.cmp(&a.cpu_permille)),
            Sort::Time => rows.sort_by(|a, b| b.ticks.cmp(&a.ticks)),
            Sort::Pid => rows.sort_by(|a, b| a.pid.cmp(&b.pid)),
            Sort::Name => rows.sort_by(|a, b| a.name.cmp(&b.name)),
        }
        // Tieni la selezione coerente (clamp).
        if self.sel >= rows.len() {
            self.sel = rows.len().saturating_sub(1);
        }
        self.procs = rows;
        self.last_wall = wall;
        (cpu_permille, mem_permille, nprocs)
    }

    fn uptime_str(&self) -> String {
        // Uptime di **boot** (get_ticks conta dal PIT): non il tempo dell'app.
        let secs = (sys::get_ticks().max(0) as u64) / TICKS_HZ;
        let mut b = [0u8; 16];
        let n = fmt::clock(secs, 1, &mut b);
        core::str::from_utf8(&b[..n]).unwrap_or("0:00:00").to_string()
    }
}

// ─────────────────────────── testo di servizio ───────────────────────────

/// Scrive `s` a partire da `col`, troncandolo a `width` caratteri (monospace:
/// 1 carattere = 1 cella). Non tocca cio' che sta oltre il campo.
fn put_field(frame: &mut Frame, col: usize, row: usize, s: &str, width: usize, st: Style) {
    let mut c = col;
    for ch in s.chars().take(width) {
        frame.cells().set_styled(c, row, ch, st);
        c += 1;
    }
}

/// Scrive `s` a partire da `col` e ritorna la colonna successiva (il testo non
/// sborda oltre `cols`, il canvas clippa).
fn put_at(frame: &mut Frame, col: usize, row: usize, s: &str, st: Style) -> usize {
    let mut c = col;
    for ch in s.chars() {
        frame.cells().set_styled(c, row, ch, st);
        c += 1;
    }
    c
}

/// I tasti, con la scorciatoia in tinta e la descrizione in `dim`.
fn put_keys(frame: &mut Frame, col: usize, row: usize, keys: &str, what: &str) -> usize {
    let mut c = put_at(frame, col, row, keys, TH.pen_on(TH.text_accent, TH.card));
    c = put_at(frame, c + 1, row, what, TH.pen_on(TH.dim, TH.card));
    c
}

// ──────────────────────────────── frame ────────────────────────────────

/// Disegna il frame nel `formae::Frame`.
///
/// `bg` riceve gli **indici delle toppe di fondo** delle card: la nuova toppa
/// di fondo coprirebbe le toppe piccole sopra, che risultando identiche non
/// verrebbero rimandate: quando una di quelle cambia si rispedisce tutto.
fn draw(model: &mut Model, frame: &mut Frame, bg: &mut Vec<usize>) {
    let m = frame.metrics();
    let (cols, rows) = (m.cols, m.rows);
    if cols < 24 || rows < 10 {
        return; // troppo piccolo: niente
    }
    // L'**ultima riga** della griglia non si scrive mai: scriverne l'ultima
    // cella fa scorrere la sessione (le toppe salirebbero a ogni frame).
    let usable = rows - 1;

    frame.begin();

    // Sfondo **unico traslucido** di tutto il monitor (overlay sul wallpaper).
    frame.cells().fill_styled(
        0,
        0,
        cols as usize,
        usable as usize,
        ' ',
        TH.pen_on(TH.text, TH.card),
    );

    draw_top_bar(model, frame, cols, usable);
    draw_key_bar(model, frame, usable);

    // ── Layout delle card ──
    // Due colonne a >= 100 colonne (CPU a sinistra, MEM a destra), una
    // colonna altrimenti (CPU sopra, MEM sotto).
    let card_h: u16 = if usable >= 26 { 9 } else { 8 };
    let two_col = cols >= 100;
    let y0: u16 = 2;
    let last_text_row = usable.saturating_sub(1); // sopra la barra dei tasti

    if two_col {
        let w = cols / 2;
        draw_cpu_card(model, frame, CellRect::new(0, y0, w, card_h), bg);
        draw_mem_card(model, frame, CellRect::new(w, y0, cols - w, card_h), bg);
        let py = y0 + card_h + 1;
        if last_text_row > py + 3 {
            draw_proc_card(
                model,
                frame,
                CellRect::new(0, py, cols, last_text_row - py),
            );
        }
    } else {
        draw_cpu_card(model, frame, CellRect::new(0, y0, cols, card_h), bg);
        let my = y0 + card_h + 1;
        draw_mem_card(model, frame, CellRect::new(0, my, cols, card_h), bg);
        let py = my + card_h + 1;
        if last_text_row > py + 3 {
            draw_proc_card(
                model,
                frame,
                CellRect::new(0, py, cols, last_text_row - py),
            );
        }
    }
}

/// La barra superiore: logo, card (quella in focus **piena**), sort e uptime.
fn draw_top_bar(model: &Model, frame: &mut Frame, cols: u16, usable: u16) {
    if usable < 3 {
        return;
    }
    let mut c = put_at(frame, 0, 0, "■", TH.pen_on(TH.accent, TH.card));
    c = put_at(frame, c + 1, 0, "monitor", TH.pen_on(TH.text, TH.card));
    c += 2;
    for (i, p) in Panel::ALL.iter().enumerate() {
        let focused = model.focus == *p;
        let st = if focused {
            TH.pen_on(TH.text_accent, TH.select)
        } else {
            TH.pen_on(TH.dim, TH.card)
        };
        c = put_at(frame, c, 0, &format!(" {} {} ", i + 1, p.label()), st);
        c += 1;
    }
    // A destra: ordinamento e uptime (i valori restano scritti, non solo
    // colorati).
    let right = format!("sort:{}  up {}", model.sort.label(), model.uptime_str());
    let x = (cols as usize).saturating_sub(right.chars().count() + 1);
    if x > c {
        put_at(frame, x, 0, &right, TH.pen_on(TH.dim, TH.card));
    }
}

/// La barra dei tasti, sopra l'ultima riga della griglia.
fn draw_key_bar(model: &Model, frame: &mut Frame, usable: u16) {
    if usable < 4 {
        return;
    }
    let row = (usable - 1) as usize;
    let mut c = put_keys(frame, 1, row, "Tab", "card");
    c = put_keys(frame, c + 1, row, "1-3", "focus");
    c = put_keys(frame, c + 1, row, "jk", "riga");
    c = put_keys(frame, c + 1, row, "s", "sort");
    c = put_keys(
        frame,
        c + 1,
        row,
        "p",
        if model.paused { "riprendi" } else { "pausa" },
    );
    put_keys(frame, c + 1, row, "q", "esci");
}

// ──────────────────────────────── card CPU ────────────────────────────────

/// Una toppa **dentro** una card: il fondo della card si ridipinge **qui**.
///
/// Le celle coperte da una toppa non ricevono il fondo della cella (ADR-0099:
/// la toppa e' sotto i glifi ma sopra il fondo, e una cella vuota sopra una
/// toppa non si ridipinge): una toppa trasparente mostrerebbe la **pagina**,
/// non la card. Quindi ogni sotto-toppa si porta il suo fondo.
fn card_patch<F: FnOnce(&mut PatchTarget)>(frame: &mut Frame, cells: CellRect, f: F) {
    if cells.is_empty() {
        return;
    }
    let m = frame.metrics();
    let px = cells.px(&m);
    frame.patch(cells, |t| {
        t.fill(px, TH.card);
        f(t);
    });
}

/// Una card CPU: toppe separate per fondo/bordo, sparkline, grafico e meter.
/// Il fondo si rispedisce solo quando cambia (focus, layout); grafico e
/// sparkline cambiano a ogni campione e sono piccoli.
fn draw_cpu_card(model: &Model, frame: &mut Frame, rect: CellRect, bg: &mut Vec<usize>) {
    if rect.rows < 5 || rect.cols < 20 {
        return;
    }
    let m = frame.metrics();
    let px = rect.px(&m);
    let last = model.cpu_hist.last().unwrap_or(0) as u32;
    let mut samples = [0u64; HISTORY];
    let n = model.cpu_hist.read(&mut samples);
    let val = pct1(last);
    let focused = model.focus == Panel::Cpu;
    let radius = (m.cell_h / 4).max(3);

    // ── Fondo + bordo + titolo (una toppa che non cambia) ──
    bg.push(frame.patches().len());
    frame.patch(rect, |t| {
        card(t, px, radius, &TH, focused);
        t.text(px.x + 6, px.y + 2, "CPU", TH.pen(TH.text));
    });

    // ── Valore (cella, tinta della soglia) ──
    let vw = (val.chars().count() as u32) * m.cell_w;
    let vx = px.right().saturating_sub(6 + vw).max(px.x + 6);
    frame.cells().text_styled(
        (vx / m.cell_w.max(1)) as usize,
        rect.row as usize,
        &val,
        TH.pen_on(TH.value(last), TH.card),
    );

    // ── Sparkline inline accanto al valore (12 celle) ──
    let cw = m.cell_w.max(1);
    let spark_w = Sparkline::CELLS.cols as u32 * cw;
    let sx = vx.saturating_sub(spark_w + 3 * cw);
    let title_end = px.x + 6 + 4 * cw;
    if rect.rows >= 6 && sx > title_end {
        // La toppa copre le celle intere della sparkline **piu' un margine**:
        // il fondo della card lo ridipinge lei (`card_patch`), e una cella di
        // margine tiene il grafico staccato dal valore.
        let scol = (sx / cw) as u16;
        let ecol = (((sx + spark_w) / cw) + 1).min(rect.right() as u32) as u16;
        card_patch(
            frame,
            CellRect::new(scol, rect.row, ecol.saturating_sub(scol), 1),
            |t| {
                Sparkline::new(&samples[..n], TH.accent)
                    .with_area(faded(TH.accent, 0x30))
                    .draw(t, PxRect::new(sx, px.y + 4, spark_w, m.cell_h - 8));
            },
        );
    }

    // ── Grafico (la toppa grande: cambia a ogni campione) ──
    let top = px.y + m.cell_h;
    let bottom = px.y + (rect.rows.saturating_sub(2)) as u32 * m.cell_h;
    if rect.rows >= 4 && bottom > top + 4 {
        card_patch(
            frame,
            CellRect::new(rect.col, rect.row + 1, rect.cols, rect.rows.saturating_sub(2)),
            |t| {
                Chart::card(&samples[..n], &TH).draw(
                    t,
                    PxRect::new(px.x + 2, top, px.w.saturating_sub(4), bottom - top),
                );
            },
        );
    }

    // ── Meter del carico sull'ultima riga utile ──
    if rect.rows >= 3 {
        let my = px.y + (rect.rows - 1) as u32 * m.cell_h + (m.cell_h.saturating_sub(8)) / 2;
        card_patch(
            frame,
            CellRect::new(rect.col, rect.row + rect.rows - 1, rect.cols, 1),
            |t| {
                let segs = [Segment::new(last as u64, TH.level(last))];
                Meter::new(&segs, TH.track)
                    .with_max(1000)
                    .draw(t, PxRect::new(px.x + 6, my, px.w.saturating_sub(12), 8));
            },
        );
    }
}

// ──────────────────────────────── card MEM ────────────────────────────────

fn draw_mem_card(model: &Model, frame: &mut Frame, rect: CellRect, bg: &mut Vec<usize>) {
    if rect.rows < 5 || rect.cols < 20 {
        return;
    }
    let m = frame.metrics();
    let px = rect.px(&m);
    let (_free, total, used) = sys::meminfo();
    let permille = if total > 0 {
        ((used * 1000 / total).min(1000)) as u32
    } else {
        0
    };
    let used_s = mem_str(used);
    let free_s = mem_str(total.saturating_sub(used));
    let total_s = mem_str(total);
    let val = pct(permille);
    let focused = model.focus == Panel::Mem;
    let mut hist = [0u64; HISTORY];
    let nh = model.mem_hist.read(&mut hist);
    let radius = (m.cell_h / 4).max(3);

    // ── Fondo + bordo + titolo + legenda (cambia quando cambia la memoria) ──
    let lx = px.x + (Gauge::CELLS.cols as u32 + 2) * m.cell_w;
    bg.push(frame.patches().len());
    frame.patch(rect, |t| {
        card(t, px, radius, &TH, focused);
        t.text(px.x + 6, px.y + 2, "MEM", TH.pen(TH.text));
        // Legenda: colore + simbolo + valore (mai solo colore).
        if px.right() > lx + 10 * m.cell_w {
            let mut ly = px.y + m.cell_h + 2;
            t.text(lx, ly, "■", TH.pen(TH.text_accent));
            t.text(lx + 2 * m.cell_w, ly, "usata", TH.pen(TH.text));
            t.text(lx + 8 * m.cell_w, ly, &used_s, TH.pen(TH.dim));
            ly += m.cell_h;
            t.text(lx, ly, "■", TH.pen(TH.dim));
            t.text(lx + 2 * m.cell_w, ly, "libera", TH.pen(TH.text));
            t.text(lx + 9 * m.cell_w, ly, &free_s, TH.pen(TH.dim));
            ly += m.cell_h;
            t.text(lx + 2 * m.cell_w, ly, "su", TH.pen(TH.dim));
            t.text(lx + 5 * m.cell_w, ly, &total_s, TH.pen(TH.text_accent2));
        }
    });

    // ── Totale nell'angolo (cella) ──
    let head = format!("{} / {}", used_s, total_s);
    let hw = (head.chars().count() as u32) * m.cell_w;
    let hx = px.right().saturating_sub(6 + hw).max(px.x + 6);
    frame.cells().text_styled(
        (hx / m.cell_w.max(1)) as usize,
        rect.row as usize,
        &head,
        TH.pen_on(TH.dim, TH.card),
    );

    // ── Gauge ad anello (10×4 celle) ──
    let grow = Gauge::CELLS.rows.min(rect.rows.saturating_sub(3)).max(2);
    let grect = CellRect::new(
        rect.col + 1,
        rect.row + 1,
        Gauge::CELLS.cols.min(rect.cols),
        grow,
    );
    card_patch(frame, grect, |t| {
        Gauge::new(permille, TH.level(permille), TH.track)
            .with_label(&val, TH.pen(TH.text))
            .draw(t, grect.px(&m));
    });

    // ── Meter segmentato: usata (colore di soglia) e libera (traccia) ──
    if rect.rows >= 4 {
        let meter_y =
            px.y + (rect.rows - 3) as u32 * m.cell_h + (m.cell_h.saturating_sub(8)) / 2;
        card_patch(
            frame,
            CellRect::new(rect.col, rect.row + rect.rows - 3, rect.cols, 1),
            |t| {
                let segs = [
                    Segment::new(used, TH.level(permille)),
                    Segment::new(total.saturating_sub(used), TH.track),
                ];
                Meter::new(&segs, TH.track).with_max(total.max(1)).draw(
                    t,
                    PxRect::new(px.x + 6, meter_y, px.w.saturating_sub(12), 8),
                );
            },
        );
    }

    // ── Heatstrip della storia RAM (una cella per campione) ──
    if rect.rows >= 6 {
        // Sottile come il meter (una striscia termica, non una seconda barra):
        // la storia della RAM si legge come una fascia, non come un istogramma.
        let hy = px.y + (rect.rows - 2) as u32 * m.cell_h + (m.cell_h.saturating_sub(8)) / 2;
        let hh = 8;
        let hx0 = px.x + 6;
        let hw0 = ((rect.cols.saturating_sub(1)) as u32) * m.cell_w;
        card_patch(
            frame,
            CellRect::new(rect.col, rect.row + rect.rows - 2, rect.cols, 1),
            |t| {
                Heatstrip::new(&hist[..nh], Ramp::HEAT)
                    .with_max(1000)
                    .draw(t, PxRect::new(hx0, hy, hw0.saturating_sub(6), hh));
            },
        );
    }
}

// ─────────────────────────────── card processi ───────────────────────────────

fn draw_proc_card(model: &mut Model, frame: &mut Frame, rect: CellRect) {
    // Tabella **stile btop**: bordo box-drawing, selezione a **tutta riga**
    // (fondo `select`, marcatore `▶`), meter a blocchi per riga (fallback a
    // testo: nessuna toppa per riga), scrollbar a celle sul bordo destro.
    if rect.cols < 10 || rect.rows < 4 {
        return;
    }
    let focused = model.focus == Panel::Proc;
    let col0 = rect.col as usize;
    let row0 = rect.row as usize;
    let w = rect.cols as usize;
    let h = rect.rows as usize;
    let cardp = TH.pen_on(TH.text, TH.card);
    let dim = TH.pen_on(TH.dim, TH.card);
    let edge = TH.pen_on(TH.border_for(focused), TH.card);
    let accent = TH.pen_on(TH.text_accent, TH.card);

    // ── Bordo (box-drawing) ──
    let right = col0 + w - 1;
    let bottom = row0 + h - 1;
    frame.cells().set_styled(col0, row0, '┌', edge);
    frame.cells().set_styled(right, row0, '┐', edge);
    frame.cells().set_styled(col0, bottom, '└', edge);
    frame.cells().set_styled(right, bottom, '┘', edge);
    let mut c = col0 + 1;
    while c < right {
        frame.cells().set_styled(c, row0, '─', edge);
        frame.cells().set_styled(c, bottom, '─', edge);
        c += 1;
    }
    let mut r = row0 + 1;
    while r < bottom {
        frame.cells().set_styled(col0, r, '│', edge);
        frame.cells().set_styled(right, r, '│', edge);
        r += 1;
    }
    // Titolo sul bordo, come una card.
    put_field(
        frame,
        col0 + 2,
        row0,
        &format!(" PROC · {} ", model.procs.len()),
        w.saturating_sub(4),
        accent,
    );

    // ── Area contenuto (dentro il bordo) ──
    let cc0 = col0 + 1;
    let cr0 = row0 + 1;
    let cw = w - 2;
    let chh = h - 2;
    if cw < 8 || chh < 2 {
        return;
    }
    let sb_col = cc0 + cw - 1; // scrollbar: ultima colonna del contenuto
    let data_w = cw - 1; // larghezza del testo (la scrollbar ha la sua)
    let visible = chh - 1; // righe dati (l'header ne occupa una)

    // Finestra scorrevole: `sel` sempre visibile, `offset` entro i limiti.
    let n = model.procs.len();
    if n == 0 {
        model.sel = 0;
        model.offset = 0;
    } else {
        model.sel = model.sel.min(n - 1);
        if model.sel < model.offset {
            model.offset = model.sel;
        }
        if model.sel >= model.offset + visible {
            model.offset = model.sel + 1 - visible;
        }
        model.offset = model.offset.min(n.saturating_sub(visible));
    }

    // Colonne: marcatore, PID, NAME **elastica**, CPU%, METER, TIME, STATE.
    // Sotto le 60 colonne il meter a blocchi sparisce (il numero resta): una
    // barra di 3 celle non dice niente.
    let meter_w = if data_w >= 60 { 12 } else { 0 };
    let fixed = 2 + 5 + 6 + meter_w + 7 + 5 + 6; // campi + separatori
    let name_w = data_w.saturating_sub(fixed).max(4);
    let hdr: [(&str, usize); 6] = [
        ("PID", 5),
        ("NAME", name_w),
        ("CPU%", 6),
        ("CARICO", meter_w),
        ("TIME", 7),
        ("STATE", 5),
    ];
    let mut c = cc0 + 2;
    for (name, wd) in hdr {
        if wd == 0 {
            continue;
        }
        put_field(frame, c, cr0, name, wd, dim);
        c += wd + 1;
    }

    // ── Righe dati ──
    for i in 0..visible {
        let idx = model.offset + i;
        if idx >= n {
            break;
        }
        let row = cr0 + 1 + i;
        let p = &model.procs[idx];
        let selected = idx == model.sel;
        let st = if selected {
            TH.pen_on(TH.text, TH.select)
        } else {
            cardp
        };
        // Fascia piena su tutta la riga: la selezione evidenzia **tutta** la
        // riga, non solo le celle con testo.
        frame
            .cells()
            .fill_styled(cc0, row, data_w, 1, ' ', st);
        if selected {
            frame.cells().set_styled(cc0, row, '▶', TH.pen_on(TH.accent, TH.select));
        }
        let mut c = cc0 + 2;
        put_field(frame, c, row, &format!("{}", p.pid), 5, st);
        c += 6;
        put_field(frame, c, row, &p.name, name_w, st);
        c += name_w + 1;
        put_field(
            frame,
            c,
            row,
            &pct1(p.cpu_permille),
            6,
            if selected { st } else { TH.pen_on(TH.value(p.cpu_permille), TH.card) },
        );
        c += 7;
        if meter_w > 0 {
            // Fallback a testo del meter: blocchi in ottavi, un carattere per
            // cella, colore dalla scala di carico. **Senza traccia**: dentro
            // una riga di tabella il fondo deve restare quello della riga
            // (selezione compresa).
            textual::progress(
                frame.cells(),
                c,
                row,
                meter_w,
                p.cpu_permille,
                TH.level(p.cpu_permille),
            );
            c += meter_w + 1;
        }
        let secs = p.ticks / TICKS_HZ;
        put_field(frame, c, row, &format!("{}:{:02}", secs / 60, secs % 60), 7, st);
        c += 8;
        put_field(frame, c, row, &p.state.to_string(), 5, st);
    }

    // ── Scrollbar (celle, 1 colonna): track + thumb proporzionale ──
    let track_top = cr0 + 1;
    let track_h = visible;
    if n > visible && track_h > 0 {
        let thumb_h = (track_h * visible / n).max(1).min(track_h);
        let max_off = n - visible;
        let thumb_top = model.offset * (track_h - thumb_h) / max_off.max(1);
        for i in 0..track_h {
            let on = i >= thumb_top && i < thumb_top + thumb_h;
            let st = if on {
                TH.pen_on(TH.accent, TH.accent)
            } else {
                TH.pen_on(TH.track, TH.track)
            };
            frame.cells().set_styled(sb_col, track_top + i, ' ', st);
        }
    }
}

fn input_ticks_now() -> u64 {
    sys::get_ticks() as u64
}

/// Gestisce un tasto; ritorna `true` se l'app deve uscire.
fn on_key(b: u8, model: &mut Model) -> bool {
    match b {
        b'q' => return true,
        b'p' => model.paused = !model.paused,
        b's' => model.sort = model.sort.next(),
        b'\t' => model.focus = model.focus.next(),
        b'j' => {
            if model.sel + 1 < model.procs.len() {
                model.sel += 1;
                model.focus = Panel::Proc;
            }
        }
        b'k' => {
            if model.sel > 0 {
                model.sel -= 1;
                model.focus = Panel::Proc;
            }
        }
        b'r' => {} // hook repaint: il ridisegno pieno avviene gia' a ogni giro
        other => {
            if let Some(p) = Panel::from_key(other) {
                model.focus = p;
            }
        }
    }
    false
}

fn main_loop() -> ! {
    // Il lettore della tastiera **si dichiara**: senza, gli hint di `porta`
    // vanno al focus owner (il DE/shell) e i tasti non arrivano qui (D8d).
    if input::attach().is_err() {
        civis::exit(1);
    }
    let mut screen = match Screen::open() {
        Ok(s) => s,
        Err(_) => civis::exit(1),
    };

    // Le metriche vere della cella (dal font della console): niente 10x22
    // cablato, o il server rifiuterebbe le toppe (px_w derivato dalle metriche).
    let (cw, ch) = civis::sess::metrics().unwrap_or((10, 22));

    let mut model = Model::new();
    model.sample(); // baseline (prima riga: cpu 0)

    let (mut cols, mut rows) = screen.size();
    let mut frame = Frame::new(Metrics::new(cols, rows, cw, ch));

    let mut next_sample = input_ticks_now() + SAMPLE_TICKS;
    // Ultimo invio di ogni toppa (stesso indice del frame): una toppa identica
    // non si rispedisce (il fondo delle card non cambia, il grafico si').
    let mut sent: Vec<Vec<u8>> = Vec::new();
    // Indici delle toppe di **fondo** delle card (riempiti da `draw`).
    let mut bg: Vec<usize> = Vec::new();
    let mut dirty = true; // primo frame da disegnare

    let _ = civis::print_string(format!("[monitor] start {}x{}\n", cols, rows).as_bytes());

    loop {
        // Riadattamento: il frame **riusa** la tela (differenziale), un resize
        // la scarta e si ridisegna da zero.
        if screen.poll_resize() {
            let (c, r) = screen.size();
            cols = c;
            rows = r;
            frame.resize(cols, rows);
            sent.clear();
            dirty = true;
            let _ = civis::print_string(
                format!("[monitor] resize {}x{}\n", cols, rows).as_bytes(),
            );
        }

        if dirty {
            // Repaint **pieno** ogni frame (tranne l'ultima riga, che farebbe
            // scorrere la griglia): il monitor e' a 1 Hz, il costo e'
            // trascurabile, e cosi' non dipendiamo dal differenziale (che con
            // la tabella che si riordina a ogni tick lasciava celle "fantasma").
            frame
                .cells()
                .invalidate_rows((rows as usize).saturating_sub(1));
            bg.clear();
            draw(&mut model, &mut frame, &mut bg);

            // Manda prima le toppe (pixel) **solo se cambiate**, poi il
            // differenziale delle celle.
            let patches = frame.patches().len();
            if sent.len() != patches {
                sent = (0..patches).map(|_| Vec::new()).collect();
            }
            // Se una toppa di **fondo** card cambia (focus, layout, memoria),
            // si rispedisce tutto: la nuova coprirebbe le toppe piccole sopra,
            // che confrontate con `sent` risulterebbero identiche.
            for &i in bg.iter() {
                if i < patches && sent[i].as_slice() != frame.patches()[i].canvas.bytes() {
                    for s in sent.iter_mut() {
                        s.clear();
                    }
                    break;
                }
            }
            let mut sent_bytes: usize = 0;
            let sess = civis::sess::current();
            for (i, p) in frame.patches().iter().enumerate() {
                let rect = p.rect;
                let bytes = p.canvas.bytes();
                if let Some(s) = sess {
                    if sent[i].as_slice() != bytes {
                        let _ = s.patch(
                            rect.col,
                            rect.row,
                            rect.cols,
                            rect.rows,
                            bytes,
                            b"monitor",
                        );
                        sent[i].clear();
                        sent[i].extend_from_slice(bytes);
                        sent_bytes += bytes.len();
                    }
                }
            }
            let diff = frame.diff();
            if !diff.is_empty() {
                let _ = screen.write(diff);
            }
            let _ = screen.present();

            // Marker seriale per i test.
            let maxproc = model.procs.iter().map(|p| p.cpu_permille).max().unwrap_or(0);
            // Somma dei permille per-processo: deve coincidere col globale
            // (la lista e il totale sono la stessa cosa per costruzione).
            let sumproc: u64 = model.procs.iter().map(|p| p.cpu_permille as u64).sum();
            let _ = civis::print_string(
                format!(
                    "[monitor] tick cpu={} sumproc={} maxproc={} mem={} procs={} sel={} sort={} patches={} bytes={} focus={}\n",
                    model.cpu_hist.last().unwrap_or(0),
                    sumproc,
                    maxproc,
                    model.mem_hist.last().unwrap_or(0),
                    model.procs.len(),
                    model.sel,
                    model.sort.label(),
                    patches,
                    sent_bytes,
                    model.focus.label(),
                )
                .as_bytes(),
            );
            dirty = false;
        }

        // Attesa: tasto o **prossima scadenza fissa** (0 = mai, in pausa). Non
        // si sposta la scadenza su un `Event`: un messaggio spurio non rimanda
        // il campione (prima la storia si riempiva a singhiozzo e il grafico
        // sembrava fermo).
        match input::wait_until(if model.paused { 0 } else { next_sample }) {
            Wait::Event | Wait::Timeout => {}
            Wait::Dead => break,
        }

        // **Drena** i tasti: e' `input::read` che dichiara il lettore
        // (`SESS_READ`) e consuma quelli gia' arrivati.
        let mut quit = false;
        let mut keyed = false;
        loop {
            let mut buf = [0u8; 16];
            let n = input::read(&mut buf);
            if n == 0 {
                break;
            }
            for &b in &buf[..n] {
                if on_key(b, &mut model) {
                    quit = true;
                }
                keyed = true;
            }
        }
        if quit {
            break;
        }

        // Campiona **sull'orologio**, a prescindere dall'esito dell'attesa: una
        // volta per secondo, con la scadenza riallineata a `now` (niente burst,
        // niente deriva).
        let now = input_ticks_now();
        let mut sampled = false;
        if !model.paused && now >= next_sample {
            model.sample();
            next_sample = now + SAMPLE_TICKS;
            sampled = true;
        }

        if keyed || sampled {
            dirty = true;
        }
    }

    let _ = screen.close();
    let _ = civis::print_string(b"[monitor] exit\n");
    civis::exit(0);
}

fn real_main(_sp: u64) -> ! {
    main_loop()
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    civis::print_string(b"[monitor] panic\n");
    civis::exit(1)
}
