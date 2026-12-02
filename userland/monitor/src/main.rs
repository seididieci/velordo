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
//! griglia e base, `Gauge` ad anello per la memoria, `Meter` a segmenti per
//! il carico e `Sparkline` per la storia `MEM/60s` per processo; la tabella
//! usa il **fallback a testo** (meter a blocchi per riga, nessuna toppa per
//! riga). Le card usano `card_frame` (`formae::widget`): bordo **grafico** a
//! pixel (`stroke_centered`) + **titolo sulla stessa riga del bordo**.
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
use pictura::with_alpha;

use formae::prelude::*;

civis::entry!(real_main);

const TICKS_HZ: u64 = 100;
const SAMPLE_TICKS: u64 = 100; // 1 Hz
const HISTORY: usize = 60; // 60 secondi di storia

/// Larghezza della colonna RES in celle: `312K`, `1.2M`, `128M` (formae::fmt).
const RES_W: usize = 5;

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

/// `312K` / `23M` / `1.2G` da frame di 4 KiB: la legenda e la colonna RES.
/// Sotto il MiB si scende ai KiB (un servizio da 300 KiB non deve leggere "0").
fn mem_row_str(frames: u64) -> String {
    let mut b = [0u8; 8];
    let n = fmt::mem_row(frames, &mut b);
    core::str::from_utf8(&b[..n]).unwrap_or("0K").to_string()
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
    /// La direzione della chiave: CPU e tempo scendono (valori alti in cima),
    /// PID e nome salgono. E' la semantica di `sample()`, qui in un posto solo
    /// per la freccia e per il marker.
    fn descending(self) -> bool {
        matches!(self, Sort::Cpu | Sort::Time)
    }
    /// La freccia Nerd Font `nf-fa-sort_up/down` (U+F0DE/F0DD): una cella
    /// sola (guardia `frecce_di_sort_una_cella` in `term::font`), o
    /// l'intestazione della tabella andrebbe fuori colonna.
    fn arrow(self) -> char {
        if self.descending() {
            '\u{F0DD}'
        } else {
            '\u{F0DE}'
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
    /// Pagine private del processo (RES, 4 KiB l'una): codice, stack, heap,
    /// COW. Fuori: page table, stack kernel, ring/DMA, regioni `shm`.
    res_pages: u32,
}

/// Il modello del monitor: tutto lo stato che i widget disegnano.
struct Model {
    cpu_hist: History<HISTORY>,
    mem_hist: History<HISTORY>,
    /// Storia della memoria per pid: `MEM/60s` per processo nella tabella.
    proc_mem_hist: Vec<(u32, History<HISTORY>)>,
    procs: Vec<Proc>,
    sort: Sort,
    focus: Panel,
    sel: usize,
    /// Prima riga visibile della tabella (finestra scorrevole): `j`/`k` muovono
    /// `sel` e `draw` aggiusta `offset` per tenerla visibile.
    offset: usize,
    paused: bool,
    /// Massimo RES tra i processi (pagine): fondo scala **comune** delle
    /// sparkline MEM/60s, cosi' le righe sono confrontabili (con la scala
    /// automatica per riga una memoria costante disegna una linea in cima,
    /// che sembra un separatore).
    res_scale: u64,
    /// Ultima fotografia di `meminfo` (un walk per tick: la card e il marker
    /// la leggono senza richiamare il kernel).
    mem_free: u64,
    mem_total: u64,
    mem_used: u64,
    mem_shared: u64,
    mem_private: u64,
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
            proc_mem_hist: Vec::new(),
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
            mem_free: 0,
            mem_total: 0,
            mem_used: 0,
            mem_shared: 0,
            mem_private: 0,
            res_scale: 256,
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
                    res_pages: e.res_pages,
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

        // RAM globale: used / total + la suddivisione (G1.5).
        let (free, total, used, shared, private) = sys::meminfo_breakdown();
        self.mem_free = free;
        self.mem_total = total;
        self.mem_used = used;
        self.mem_shared = shared;
        self.mem_private = private;
        let mem_permille = if total > 0 {
            ((used.saturating_mul(1000) / total).min(1000)) as u32
        } else {
            0
        };

        self.cpu_hist.push(cpu_permille as u64);
        self.mem_hist.push(mem_permille as u64);

        // Fondo scala comune delle sparkline: il processo piu' grosso, con un
        // minimo di 1 MiB (sotto, le righe piccole sarebbero tutte a zero).
        self.res_scale = rows
            .iter()
            .map(|p| p.res_pages as u64)
            .max()
            .unwrap_or(0)
            .max(256);

        // Aggiorna (o crea) la storia memoria per pid per le sparkline MEM/60s.
        // I pid che spariscono escono dalla storia. Il campione e' la RES del
        // processo in pagine: il numero vero che c'e' nella colonna.
        let mut next_mem_hist: Vec<(u32, History<HISTORY>)> = Vec::new();
        for p in rows.iter() {
            let mut hist = History::<HISTORY>::new();
            // Copia la storia esistente per questo pid, se c'era.
            if let Some((_, old)) = self.proc_mem_hist.iter().find(|(q, _)| *q == p.pid) {
                let mut buf = [0u64; HISTORY];
                let n = old.read(&mut buf);
                for i in 0..n {
                    hist.push(buf[i]);
                }
            }
            hist.push(p.res_pages as u64);
            next_mem_hist.push((p.pid, hist));
        }
        self.proc_mem_hist = next_mem_hist;
        self.seen[1..].copy_from_slice(&present[1..]);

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
/// Layout (riga = cella della griglia, ultima riga mai scritta):
///   riga 0     header opaco: titolo, tabs, orario/uptime
///   riga 1     spazio (pagina/wallpaper visibile)
///   riga 2..10 due card affiancate: CPU (sx) e MEM (dx)
///   riga 11..rows-2 tabella PROC a tutta larghezza
///   riga rows-1 footer opaco: shortcut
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

    // ── Riga 0: header opaco (tutto il monitor) ──
    draw_header(model, frame, cols);

    // ── Righe 1..9: due card affiancate ──
    // Niente riga vuota sotto l'header: il margine lo dà il bordo grafico di
    // `card_frame` (mezza cella esterna + mezza interna). Due colonne sempre
    // (>= 80 colonne), una colonna se troppo stretto.
    let card_h: u16 = 9;
    let y0: u16 = 1;
    let last_text_row = usable.saturating_sub(2); // sopra il footer

    let two_col = cols >= 80;
    if two_col {
        let w = (cols * 3) / 5; // CPU ~60%, MEM ~40%
        draw_cpu_card(model, frame, CellRect::new(0, y0, w, card_h), bg);
        draw_mem_card(
            model,
            frame,
            CellRect::new(w, y0, cols - w, card_h),
            bg,
        );
        let py = y0 + card_h;
        if last_text_row > py + 3 {
            draw_proc_card(
                model,
                frame,
                CellRect::new(0, py, cols, last_text_row - py),
                bg,
            );
        }
    } else {
        draw_cpu_card(model, frame, CellRect::new(0, y0, cols, card_h), bg);
        let my = y0 + card_h;
        draw_mem_card(model, frame, CellRect::new(0, my, cols, card_h), bg);
        let py = my + card_h;
        if last_text_row > py + 3 {
            draw_proc_card(
                model,
                frame,
                CellRect::new(0, py, cols, last_text_row - py),
                bg,
            );
        }
    }

    // ── Riga rows-1: footer opaco ──
    draw_key_bar(model, frame, usable);
}

/// La barra superiore opaca: titolo, tabs e orario/uptime a destra.
/// Riga 0, celle riempite con `TH.card` (nessun buco wallpaper).
fn draw_header(model: &Model, frame: &mut Frame, cols: u16) {
    frame.cells().fill_styled(0, 0, cols as usize, 1, ' ', TH.pen_on(TH.text, TH.card));
    let mut c = put_at(frame, 2, 0, "■", TH.pen_on(TH.accent, TH.card));
    c = put_at(frame, c + 1, 0, "System Monitor", TH.pen_on(TH.text, TH.card));
    c += 2;
    for (i, p) in Panel::ALL.iter().enumerate() {
        if i >= 3 {
            break; // niente pannello NET
        }
        let focused = model.focus == *p;
        let st = if focused {
            TH.pen_on(TH.text_accent, TH.select)
        } else {
            TH.pen_on(TH.dim, TH.card)
        };
        c = put_at(frame, c, 0, &format!(" {} {} ", i + 1, p.label()), st);
        c += 1;
    }
    // A destra: orario e uptime.
    let right = format!("{:>8}  up {}", model.uptime_str(), model.uptime_str());
    let x = (cols as usize).saturating_sub(right.chars().count() + 2);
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

/// Una toppa **dentro** una card: disegna bordo grafico + titolo sulla stessa
/// riga del bordo (stesso livello), poi lascia che `f` disegni il contenuto
/// dentro il rect interno (con padding di 2px dal bordo).
///
/// Le celle coperte da una toppa non ricevono il fondo della cella (ADR-0099):
/// la toppa e' sotto i glifi ma sopra il fondo, e una cella vuota sopra una
/// toppa non si ridipinge. Quindi il fondo della card (`TH.card`, opaco) e'
/// disegnato da `card_frame` dentro il bordo, e le sotto-toppe (grafico,
/// meter, sparkline) si portano il loro contenuto dentro la cornice.
///
/// `bg` riceve l'**indice della toppa di fondo**: se cambia (focus, layout),
/// si rispedisce tutto per non lasciare toppe piccole sopra una cornice
/// diversa.
fn card_patch<F: FnOnce(&mut PatchTarget, PxRect)>(
    frame: &mut Frame,
    bg: &mut Vec<usize>,
    card: CellRect,
    cells: CellRect,
    title: &str,
    value: Option<&str>,
    align: TitleAlign,
    focused: bool,
    f: F,
) {
    if cells.is_empty() {
        return;
    }
    let m = frame.metrics();
    let px = cells.px(&m);
    let card_px = card.px(&m);
    let fill_px = px.intersect(card_px.inset(2));
    bg.push(frame.patches().len());
    frame.patch(cells, |t| {
        let inner = card_frame(t, fill_px, title, value, align, &TH, focused);
        f(t, inner);
    });
}

/// Una card CPU: bordo grafico + titolo sulla riga del bordo, sottotitolo,
/// grafico e meter. Il contenuto cambia a ogni campione.
fn draw_cpu_card(model: &Model, frame: &mut Frame, rect: CellRect, bg: &mut Vec<usize>) {
    if rect.rows < 5 || rect.cols < 20 {
        return;
    }
    let m = frame.metrics();
    let last = model.cpu_hist.last().unwrap_or(0) as u32;
    let mut samples = [0u64; HISTORY];
    let n = model.cpu_hist.read(&mut samples);
    let val = pct1(last);
    let focused = model.focus == Panel::Cpu;

    card_patch(
        frame,
        bg,
        rect,
        rect,
        "CPU",
        Some(&val),
        TitleAlign::Left,
        focused,
        |t, inner| {
            // Sottotitolo: modello + freq + temp (nella prima riga interna).
            t.text(
                inner.x,
                inner.y,
                "Ryzen 7 7840U · 3.2 GHz · 64°C",
                TH.pen(TH.dim),
            );

            // Grafico a tutta altezza (sotto il sottotitolo, sopra il bordo),
            // con griglia orizzontale e verticale e bordo tratteggiato; l'area
            // e' violetta (accento secondario), la linea blu (accento).
            let top = inner.y + m.cell_h;
            let bottom = inner.y + inner.h.saturating_sub(2);
            if inner.h >= 4 * m.cell_h && bottom > top + 4 {
                Chart::new(&samples[..n], TH.accent)
                    .with_area(TH.accent2, with_alpha(TH.accent2, 0x10))
                    .with_max(1000)
                    .with_grid(TH.grid)
                    .with_grid_vertical(TH.grid)
                    .with_grid_vertical_count(8)
                    .with_border_dashed(TH.border_for(focused))
                    .draw(
                        t,
                        PxRect::new(inner.x + 2, top, inner.w.saturating_sub(4), bottom - top),
                    );
            }
        },
    );
}

// ──────────────────────────────── card MEM ────────────────────────────────

fn draw_mem_card(model: &Model, frame: &mut Frame, rect: CellRect, bg: &mut Vec<usize>) {
    if rect.rows < 5 || rect.cols < 20 {
        return;
    }
    let m = frame.metrics();
    // G1.5: la memoria si divide in **privata** (pagine owned dei processi,
    // COW contato una volta), **condivisa** (regioni shm) e **kernel** (il
    // resto di `usata`: page table, kernel heap/stack, immagine, DMA/ring,
    // riserve). "libera" chiude il giro: i quattro spicchi sommano al totale.
    let (free, total, used) = (model.mem_free, model.mem_total, model.mem_used);
    let (shared, private) = (model.mem_shared, model.mem_private);
    let kernel = used.saturating_sub(private).saturating_sub(shared);
    let permille = if total > 0 {
        ((used * 1000 / total).min(1000)) as u32
    } else {
        0
    };
    let total_s = mem_str(total);
    let val = pct(permille);
    let focused = model.focus == Panel::Mem;
    let head = format!("{} / {}", mem_str(used), total_s);

    // Gli spicchi nell'ordine del giro: privata, condivisa, kernel, libera.
    let segs = [
        (private, TH.accent),
        (shared, TH.accent2),
        (kernel, TH.accent3),
        (free, TH.track),
    ];
    let legend = [
        ("privata", private, TH.accent),
        ("condivisa", shared, TH.accent2),
        ("kernel", kernel, TH.accent3),
        ("libera", free, TH.track),
    ];

    card_patch(
        frame,
        bg,
        rect,
        rect,
        "MEM",
        Some(&head),
        TitleAlign::Left,
        focused,
        |t, inner| {
            // Anello a spicchi (10×4 celle) a sinistra, dentro il bordo.
            let grow = Gauge::CELLS.rows.min(((inner.h / m.cell_h) as u16).saturating_sub(2)).max(2);
            let grect = CellRect::new(
                (inner.x / m.cell_w.max(1)) as u16,
                (inner.y / m.cell_h.max(1)) as u16,
                Gauge::CELLS.cols.min((inner.w / m.cell_w.max(1)) as u16),
                grow,
            );
            Gauge::new(permille, TH.level(permille), TH.track)
                .with_segments(&segs, total)
                .with_label(&val, TH.pen(TH.text))
                .draw(t, grect.px(&m));

            // Legenda a destra dell'anello: pallino, categoria, valore.
            let lx = inner.x + (Gauge::CELLS.cols as u32 + 2) * m.cell_w;
            let max_cells = ((inner.right().saturating_sub(lx)) / m.cell_w.max(1)) as usize;
            // Label a +2 (max 9 celle: "condivisa"), valore a +12: niente
            // sovrapposizione con la parola piu' lunga.
            if max_cells >= 18 {
                let mut ly = inner.y;
                for (label, frames, col) in legend {
                    t.text(lx, ly, "■", TH.pen(col));
                    t.text(lx + 2 * m.cell_w, ly, label, TH.pen(TH.text));
                    t.text(lx + 12 * m.cell_w, ly, &mem_row_str(frames), TH.pen(TH.dim));
                    ly += m.cell_h;
                }
            }

            // Unica barra segmentata, ultima riga interna: gli stessi spicchi.
            let meter_y =
                inner.y + inner.h.saturating_sub(m.cell_h) + (m.cell_h.saturating_sub(8)) / 2;
            let bars = [
                Segment::new(private, TH.accent),
                Segment::new(shared, TH.accent2),
                Segment::new(kernel, TH.accent3),
                Segment::new(free, TH.track),
            ];
            Meter::new(&bars, TH.track).with_max(total.max(1)).draw(
                t,
                PxRect::new(inner.x + 4, meter_y, inner.w.saturating_sub(8), 8),
            );
        },
    );
}

// ─────────────────────────────── card processi ───────────────────────────────

fn draw_proc_card(model: &mut Model, frame: &mut Frame, rect: CellRect, bg: &mut Vec<usize>) {
    // Tabella **stile btop** dentro una card con bordo grafico + titolo sulla
    // stessa riga: selezione a **tutta riga** (fondo `select`, marcatore `▶`),
    // meter CPU per riga, sparkline MEM/60s per riga, valore RES a destra.
    if rect.cols < 10 || rect.rows < 4 {
        return;
    }
    let m = frame.metrics();
    let focused = model.focus == Panel::Proc;
    let title = format!("PROC · {}", model.procs.len());

    card_patch(
        frame,
        bg,
        rect,
        rect,
        &title,
        None,
        TitleAlign::Left,
        focused,
        |t, inner| {
            let cw = (inner.w / m.cell_w.max(1)) as usize;
            let chh = (inner.h / m.cell_h.max(1)) as usize;
            if cw < 8 || chh < 2 {
                return;
            }
            let cc0 = (inner.x / m.cell_w.max(1)) as usize;
            let cr0 = (inner.y / m.cell_h.max(1)) as usize;
            let sb_col = cc0 + cw - 1; // scrollbar: ultima colonna
            let data_w = cw - 1; // larghezza del testo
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

            // Colonne: marcatore, PID, NAME **elastica**, CPU% + meter,
            // MEM/60s (sparkline per processo), RES. Gli avanzamenti sono gli
            // stessi per intestazione e righe: una sola definizione, o le
            // etichette scivolano rispetto ai dati (il meter non ha etichetta
            // propria ed era finito sotto `MEM/60s`).
            let meter_w = if data_w >= 70 { 12 } else { 0 };
            let spark_w = if data_w >= 80 { Sparkline::CELLS.cols as usize } else { 0 };
            let sep = |w: usize| if w > 0 { w + 1 } else { 0 };
            // 2 = rientro dal bordo, 6 = PID+sep, 7 = CPU%+sep, 1 = sep di
            // NAME; il resto sono le colonne con larghezza fissa/variabile.
            let fixed = 2 + 6 + 1 + 7 + sep(meter_w) + sep(spark_w) + RES_W;
            let name_w = data_w.saturating_sub(fixed).max(4);
            let cardp = TH.pen_on(TH.text, TH.card);
            let dim = TH.pen_on(TH.dim, TH.card);
            let hdr: [(&str, usize, Option<Sort>); 6] = [
                ("PID", 5, Some(Sort::Pid)),
                ("NAME", name_w, Some(Sort::Name)),
                ("CPU%", 6, Some(Sort::Cpu)),
                ("", meter_w, None), // il meter e' la barra della CPU: nessuna etichetta
                ("MEM/60s", spark_w, None),
                ("RES", RES_W, None),
            ];
            let mut c = cc0 + 2;
            for (name, wd, key) in hdr {
                if wd == 0 {
                    continue; // colonna assente (larghezza stretta): niente posto
                }
                if !name.is_empty() {
                    put_field_cells(t.cells_mut(), c, cr0, name, wd, dim);
                    // Freccia della direzione **accanto all'etichetta** della
                    // colonna in sort (una cella: guardia in `term::font`).
                    // `Sort::Time` non ha colonna (ordina per tick, non
                    // mostrati): li' la direzione la dice solo il marker.
                    if key == Some(model.sort) {
                        let ax = c + name.len();
                        if ax < c + wd {
                            t.cells_mut()
                                .set_styled(ax, cr0, key.unwrap().arrow(), TH.pen(TH.accent));
                        }
                    }
                }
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
                t.cells_mut().fill_styled(cc0, row, data_w, 1, ' ', st);
                if selected {
                    t.cells_mut().set_styled(cc0, row, '▶', TH.pen_on(TH.accent, TH.select));
                }
                let mut c = cc0 + 2;
                put_field_cells(t.cells_mut(), c, row, &format!("{}", p.pid), 5, st);
                c += 6;
                put_field_cells(t.cells_mut(), c, row, &p.name, name_w, st);
                c += name_w + 1;
                put_field_cells(
                    t.cells_mut(),
                    c,
                    row,
                    &pct1(p.cpu_permille),
                    6,
                    if selected {
                        st
                    } else {
                        TH.pen_on(TH.value(p.cpu_permille), TH.card)
                    },
                );
                c += 7;
                if meter_w > 0 {
                    textual::progress(
                        t.cells_mut(),
                        c,
                        row,
                        meter_w,
                        p.cpu_permille,
                        TH.level(p.cpu_permille),
                    );
                    c += meter_w + 1;
                }
                // ── MEM/60s: sparkline per processo (toppa di 1 riga) ──
                if spark_w > 0 {
                    let mut samples = [0u64; HISTORY];
                    let nh = model
                        .proc_mem_hist
                        .iter()
                        .find(|(pid, _)| *pid == p.pid)
                        .map(|(_, h)| {
                            let mut buf = [0u64; HISTORY];
                            let n = h.read(&mut buf);
                            for i in 0..n {
                                samples[i] = buf[i];
                            }
                            n
                        })
                        .unwrap_or(0);
                    // `c` e' gia' una colonna **assoluta** (parte da `cc0 + 2`):
                    // niente secondo `cc0 + 2`, o la linea finisce sotto RES.
                    let sx = c;
                    let ex = sx + spark_w;
                    if ex <= cc0 + cw - 1 {
                        Sparkline::new(&samples[..nh], TH.accent)
                            .with_max(model.res_scale) // scala comune ai processi
                            .draw(
                                t,
                                PxRect::new(
                                    (sx as u32) * m.cell_w,
                                    (row as u32) * m.cell_h,
                                    (spark_w as u32) * m.cell_w,
                                    m.cell_h,
                                ),
                            );
                    }
                    c += spark_w + 1;
                }
                // ── RES: memoria privata del processo (pagine → `312K`/`1.2M`) ──
                let tok = mem_row_str(p.res_pages as u64);
                let pad = RES_W.saturating_sub(tok.len());
                put_field_cells(t.cells_mut(), c + pad, row, &tok, tok.len(), st);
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
                    t.cells_mut().set_styled(sb_col, track_top + i, ' ', st);
                }
            }
        },
    );
}

/// Scrive `s` a partire da `col` su una tela a celle, troncandolo a `width`
/// caratteri (monospace: 1 carattere = 1 cella).
fn put_field_cells(cells: &mut Cells, col: usize, row: usize, s: &str, width: usize, st: Style) {
    let mut c = col;
    for ch in s.chars().take(width) {
        cells.set_styled(c, row, ch, st);
        c += 1;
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
                        let r = s.patch(
                            rect.col,
                            rect.row,
                            rect.cols,
                            rect.rows,
                            bytes,
                            b"monitor",
                        );
                        if r.is_ok() {
                            sent[i].clear();
                            sent[i].extend_from_slice(bytes);
                            sent_bytes += bytes.len();
                        }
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
            // RES: somma per-processo (KiB) e spicchi della card MEM (frame).
            let res_kib: u64 = model.procs.iter().map(|p| p.res_pages as u64 * 4).sum();
            let _ = civis::print_string(
                format!(
                    "[monitor] tick cpu={} sumproc={} maxproc={} mem={} procs={} sel={} sort={} dir={} patches={} bytes={} focus={} res={} priv={} shr={}\n",
                    model.cpu_hist.last().unwrap_or(0),
                    sumproc,
                    maxproc,
                    model.mem_hist.last().unwrap_or(0),
                    model.procs.len(),
                    model.sel,
                    model.sort.label(),
                    if model.sort.descending() { "desc" } else { "asc" },
                    patches,
                    sent_bytes,
                    model.focus.label(),
                    res_kib,
                    model.mem_private,
                    model.mem_shared,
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
