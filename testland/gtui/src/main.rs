//! gtui — la prima **Graphic TUI**: un'applicazione testuale che disegna
//! **pixel dentro le celle** (ADR-0097, ADR-0099, ADR-0106).
//!
//! Non e' un editor e non e' una GUI: e' un programma a schermo normale che
//! scrive testo come sempre e, nelle colonne dove il testo non c'e', mette
//! **toppe** di pixel — il grafo dei rami di un log, uno sparkline, un gauge,
//! una striscia di calore. Una cella vuota mostra la toppa; un glifo la copre.
//!
//! Le toppe **vivono quanto il loro testo**: scorrendo finiscono nello
//! scrollback con la riga, e quando la cronologia scarta la riga i pixel se ne
//! vanno con lei (nessuna eviction separata). Il programma lo verifica da solo
//! e lo scrive sul seriale: `script/run-tui-tests.sh` lo controlla.
//!
//! I controlli sono quelli di `formae` con la palette GTUI (ADR-0106): il
//! testo e' Maple Mono come tutto il sistema, i colori vengono tutti dal tema.
//!
//! Comandi: `q` esce (l'app resta a video finche' non la si chiude).

#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use alloc::vec::Vec;

use civis;
use formae::geom::faded;
use formae::prelude::*;
use pictura::Canvas;

civis::entry!(real_main);

/// Il tema: l'unica fonte dei colori (ADR-0106). `TH.page` e' anche il fondo
/// di default del terminale (`0x0B0D14`): una toppa opaca di quel colore non
/// si stacca dalla sessione.
const TH: Theme = Theme::GTUI;

/// Lo stesso colore del fondo, per le tele di `pictura`.
const BG: u32 = TH.page;

/// La misura del disegno: griglia della sessione e pixel di una cella.
#[derive(Clone, Copy)]
struct Dim {
    cols: u16,
    rows: u16,
    cw: u32,
    ch: u32,
}

impl Dim {
    fn metrics(&self) -> Metrics {
        Metrics::new(self.cols, self.rows, self.cw, self.ch)
    }
}

/// Marker sul **seriale** (il log che legge lo script).
fn mark(text: &str) {
    let line = format!("[gtui] {}\n", text);
    let _ = civis::print_string(line.as_bytes());
}

fn write(bytes: &[u8]) {
    let _ = civis::sess::out(bytes);
}

fn write_str(s: &str) {
    write(s.as_bytes());
}

/// Metriche della cella: il programma non le indovina, le chiede (ADR-0099).
fn metrics() -> (usize, usize) {
    match civis::sess::metrics() {
        Ok((w, h)) if w > 0 && h > 0 => (w as usize, h as usize),
        _ => (10, 22),
    }
}

/// Consegna una toppa di `cells × rows` celle in `(col, row)`.
fn patch(col: u16, row: u16, cells: u16, rows: u16, canvas: &Canvas, alt: &[u8]) -> bool {
    let Some(s) = civis::sess::current() else {
        return false;
    };
    s.patch(col, row, cells, rows, canvas.bytes(), alt).is_ok()
}

/// CRC della riga `row` (tag di test della console): prova che i pixel sono
/// arrivati al framebuffer, non solo nella griglia.
fn row_crc(row: u16) -> u32 {
    let Ok(console) = civis::service_lookup(civis::Service::Console) else {
        return 0;
    };
    match civis::send(
        console as u64,
        civis::syscall_numbers::CONSOLE_ROW_CRC,
        row as u64,
        0,
    ) {
        Ok(r) if r.w1 != 0 => r.w0 as u32,
        _ => 0,
    }
}

/// Disegna un **componente** `formae` in `rect` e consegna la toppa.
fn widget<F: FnOnce(&mut PatchTarget, PxRect)>(frame: &mut Frame, rect: CellRect, alt: &[u8], f: F) {
    if rect.is_empty() {
        return;
    }
    frame.begin();
    let px = rect.px(&frame.metrics());
    frame.patch(rect, |t| f(t, px));
    if let Some(p) = frame.patches().first() {
        patch(rect.col, rect.row, rect.cols, rect.rows, &p.canvas, alt);
    }
}

/// Il grafo dei rami di una riga di log: `lanes` corsie, il nodo del commit
/// nella sua corsia, le linee delle corsie attive, e la **diagonale** che
/// collega il nodo della riga precedente a questo (`prev`) quando la corsia
/// cambia. Disegnato in pixel (non con i caratteri `|`/`├`): e' il punto della
/// toppa.
fn graph_row(cw: usize, ch: usize, lanes: &[bool], prev: usize, node: usize, color: u32) -> Canvas {
    let mut c = Canvas::new(cw, ch, BG);
    // Corsie a **passo costante**: la stessa corsia sta alla stessa x in ogni
    // riga, o il grafo sembra disallineato.
    let n = lanes.len().max(1);
    let step = cw / n;
    let lane_x = |i: usize| -> usize { step / 2 + i * step };
    let mid = ch / 2;
    // Le diagonali del merge, sotto le linee: dal nodo precedente a questo.
    if prev != node {
        c.line(lane_x(prev), 0, lane_x(node), mid, 2, color);
    }
    // Le corsie attive: linea verticale.
    for (i, &on) in lanes.iter().enumerate() {
        if on {
            let x = lane_x(i);
            c.vline(x, 0, ch, TH.border);
        }
    }
    // Il nodo: un quadratino pieno (~1/3 dell'altezza della cella, ben visibile
    // a 10×22 px).
    let nx = lane_x(node);
    let r = (ch / 3).max(3);
    c.fill(
        nx.saturating_sub(r / 2),
        mid.saturating_sub(r / 2),
        r,
        r,
        color,
    );
    c
}

/// Il cursore e' a inizio riga: la riga `row` e' quella in cui scriveremo.
/// La toppa va messa **prima** del testo (sta sotto i glifi) e le celle che
/// copre restano spazi, cosi' si vede.
fn draw_log_line(d: Dim, row: u16, lanes: &[bool], prev: usize, node: usize, color: u32, text: &str) -> bool {
    let lanes_w = 5u16.min(d.cols);
    let canvas = graph_row(lanes_w as usize * d.cw as usize, d.ch as usize, lanes, prev, node, color);
    let ok = patch(0, row, lanes_w, 1, &canvas, b"graph");
    // Il testo comincia dopo la toppa: celle vuote (il glifo ' ' non copre).
    let mut line = Vec::with_capacity(lanes_w as usize + text.len());
    for _ in 0..lanes_w {
        line.push(b' ');
    }
    line.extend_from_slice(text.as_bytes());
    line.push(b'\n');
    write(&line);
    ok
}

/// La schermata "bella": intestazione con `Meter`, log con i rami, poi la
/// vetrina dei componenti (sparkline, meter, heatstrip, gauge).
/// Ritorna `(righe di log disegnate, crc dell'ultima riga, byte di toppe)`.
fn draw_pretty(d: Dim, frame: &mut Frame) -> (usize, u32, usize) {
    // ── Intestazione: un meter a tutta larghezza, il titolo sopra ──
    let head_cells = 64u16.min(d.cols);
    widget(frame, CellRect::new(0, 0, head_cells, 1), b"gtui header", |t, px| {
        let segs = [
            Segment::new(780, TH.accent),
            Segment::new(120, TH.accent2),
        ];
        Meter::new(&segs, TH.track).with_max(1000).draw(t, px);
    });
    write_str("  GTUI - Graphic TUI: componenti e toppe di pixel\n");
    let mut row = 1u16;

    // ── Il log con i rami disegnati ──
    // (messaggi finti: nessun git, solo la forma)
    let commits: [(&str, &str, &[bool], usize, u32); 8] = [
        ("a1f4c2e", "unisce il ramo della rete nella main", &[true, true, false], 0, TH.accent),
        ("9b02d71", "net: TCP a eventi (N8)", &[true, true, false], 1, TH.accent2),
        ("4c81e35", "dns: DoT una connessione per query", &[true, false, false], 0, TH.accent),
        ("77aa013", "de: tile e impluvium", &[true, false, true], 2, TH.accent3),
        ("20be9f6", "sess: SESS_PATCH, toppe di pixel", &[true, false, true], 0, TH.text_accent2),
        ("e5510b8", "term: shift di pixel (T4)", &[true, false, false], 0, TH.dim),
        ("d0993ac", "fs: sys:identis riservato", &[true, false, false], 0, TH.accent),
        ("3f2e17d", "login: capo-sessione (D8f)", &[true, false, false], 0, TH.text_accent),
    ];
    let mut drawn = 0usize;
    let mut prev = 0usize;
    for (sha, msg, lanes, node, color) in commits.iter() {
        let text = format!("{}  {}", sha, msg);
        if draw_log_line(d, row, lanes, prev, *node, *color, &text) {
            drawn += 1;
        }
        prev = *node;
        row += 1;
        if row >= d.rows.saturating_sub(9) {
            break;
        }
    }

    // ── Vetrina dei componenti (righe basse del terminale) ──
    // Ogni riga: l'etichetta a sinistra (testo), il componente a destra
    // (toppa). Il testo si scrive **prima**: i glifi stanno sopra la toppa.
    let label_w = 12u16;
    let sx = label_w.min(d.cols);
    let samples = [
        3u64, 7, 5, 9, 12, 8, 15, 11, 18, 14, 9, 6, 11, 16, 21, 17, 13, 19, 22, 18, 12, 8, 14, 20,
        24, 19, 15, 11, 7, 13, 17, 12, 9, 5, 10, 14, 18, 13, 8, 4,
    ];
    let hist = [
        280u64, 300, 320, 305, 340, 360, 380, 400, 420, 410, 440, 470, 500, 520, 540, 560, 580,
        600, 620, 610, 640, 660, 680, 700, 690, 720, 740, 760, 780, 800, 780, 760,
    ];

    // Sparkline (riga 1): la serie inline, con l'area sotto la curva.
    if row + 6 < d.rows {
        write_str("  sparkline ");
        widget(
            frame,
            CellRect::new(sx, row, 40.min(d.cols - sx), 1),
            b"sparkline cpu",
            |t, px| {
                Sparkline::new(&samples, TH.accent)
                    .with_area(faded(TH.accent, 0x30))
                    .draw(t, px);
            },
        );
        write_str("\n");
        row += 1;

        // Meter a due segmenti (usata / libera).
        write_str("  meter     ");
        widget(
            frame,
            CellRect::new(sx, row, 30.min(d.cols - sx), 1),
            b"meter memoria",
            |t, px| {
                let segs = [
                    Segment::new(64, TH.accent),
                    Segment::new(36, TH.track),
                ];
                Meter::new(&segs, TH.track).with_max(100).draw(t, px);
            },
        );
        write_str("\n");
        row += 1;

        // Striscia di calore: una cella per campione.
        write_str("  heatstrip ");
        widget(
            frame,
            CellRect::new(sx, row, 30.min(d.cols - sx), 1),
            b"heatstrip",
            |t, px| {
                Heatstrip::new(&hist, Ramp::HEAT).with_max(1000).draw(t, px);
            },
        );
        write_str("\n");
        row += 1;

        // Gauge 10×4 con le etichette accanto: la toppa occupa le colonne
        // `label_w..label_w+10`, quindi il testo delle righe sotto comincia
        // **dopo** il gauge — un glifo sopra una toppa la copre (ADR-0099).
        write_str("  gauge     ");
        let gx = label_w.min(d.cols);
        widget(
            frame,
            CellRect::new(gx, row, 10.min(d.cols.saturating_sub(gx)), 4),
            b"gauge cpu 64 percento",
            |t, px| {
                // L'etichetta al centro e' **testo di cella**: la scriviamo noi
                // (qui il frame e' solo il canvas dei pixel).
                Gauge::new(640, TH.accent3, TH.track).draw(t, px);
            },
        );
        write_str("\n");
        // Riga 1: il valore al centro dell'anello (celle 16..19), poi il testo
        // a destra. Righe 2-3: solo il testo, a destra del gauge.
        let mut s = alloc::string::String::new();
        let inset = gx as usize + 4;
        for _ in 0..inset {
            s.push(' ');
        }
        s.push_str("64%   cpu 64%   il gauge del monitor\n");
        write_str(&s);
        for line in ["mem 42%   stesse soglie (ADR-0106)", "net 12%   tasti: q esce"] {
            let mut s = alloc::string::String::with_capacity(inset + 12 + line.len());
            for _ in 0..(inset + 12) {
                s.push(' ');
            }
            s.push_str(line);
            s.push('\n');
            write_str(&s);
        }
        row += 4;
    }

    (drawn, row_crc(row.saturating_sub(1)), civis::sess::patch_bytes().unwrap_or(0))
}

fn real_main(_sp: u64) -> ! {
    if civis::input::attach().is_err() {
        mark("ERRORE: sessione non raggiungibile");
        civis::exit(1);
    }
    let (cw, ch) = metrics();
    let (cols, rows) = civis::sess::current()
        .and_then(|s| s.info().ok())
        .map(|i| (i.cols as usize, i.rows as usize))
        .unwrap_or((80, 24));
    mark(&format!("metriche cella {}x{}, schermo {}x{}", cw, ch, cols, rows));

    let dim = Dim {
        cols: cols as u16,
        rows: rows as u16,
        cw: cw as u32,
        ch: ch as u32,
    };
    let mut frame = Frame::new(dim.metrics());

    // ── La schermata (ridisegnata anche alla fine: i test di scroll la
    //    spazzano via e chi guarda vuole vederla). Si parte da schermo pulito:
    //    il cursore e' dove lo ha lasciato la shell.
    write(b"\x1b[2J\x1b[H");
    let (drawn, crc, p0) = draw_pretty(dim, &mut frame);
    mark(&format!("log {} commit, patches={} crc={:x}", drawn, p0, crc));

    // ── Prova autonoma: le toppe vivono nel testo ──
    // Scroll *dentro* la cronologia (40 righe): le toppe restano.
    let mut pad = Vec::new();
    for _ in 0..40 {
        pad.extend_from_slice(b"riga di riempimento\n");
    }
    write(&pad);
    let p1 = civis::sess::patch_bytes().unwrap_or(0);
    mark(&format!("dopo 40 righe patches={}", p1));

    // Scroll *oltre* la cronologia (1100 righe su 1000): le righe con le
    // toppe escono e i pixel se ne vanno con loro.
    let mut pad = Vec::new();
    for _ in 0..1100 {
        pad.extend_from_slice(b".\n");
    }
    write(&pad);
    let p2 = civis::sess::patch_bytes().unwrap_or(0);
    mark(&format!("oltre la cronologia patches={}", p2));
    // Ridisegna la schermata: chi guarda deve vedere la GTUI, non i puntini
    // dei test di scroll.
    write(b"\x1b[2J\x1b[H");
    let _ = draw_pretty(dim, &mut frame);
    write_str("\n");
    write_str("[gtui] le toppe sono vive finche' il loro testo e' in cronologia\n");
    write_str("[gtui] premi q per uscire\n");

    // Resta a video: `q` esce. Ogni risveglio senza tasti e' un **cambio di
    // geometria** (un resize non lo chiede l'app: lo decide il display o il
    // DE, ADR-0098): si legge la misura nuova e si **ridisegna**.
    // NB: niente `Screen::open()` qui — entrerebbe nella tela alternativa,
    // mentre gtui disegna sullo schermo normale (il log deve scorrere).
    let mut cur = (cols, rows);
    loop {
        let mut buf = [0u8; 16];
        let n = civis::input::read(&mut buf);
        if n == 0 {
            if !civis::input::wait() {
                break;
            }
            let grown = civis::sess::current()
                .and_then(|s| s.info().ok())
                .filter(|i| i.resized || (i.cols as usize, i.rows as usize) != cur)
                .map(|i| (i.cols as usize, i.rows as usize));
            if let Some((c, r)) = grown {
                cur = (c, r);
                let dim = Dim {
                    cols: c as u16,
                    rows: r as u16,
                    cw: cw as u32,
                    ch: ch as u32,
                };
                frame.resize(dim.cols, dim.rows);
                write(b"\x1b[2J\x1b[H");
                let (_, crc, p) = draw_pretty(dim, &mut frame);
                // Il modello, se la **larghezza** e' cambiata, ha scartato le
                // toppe (il re-wrap puo' spezzare una riga, ADR-0099): il
                // ridisegno le rimette. Se restassero `patches=0` sarebbe un
                // guasto (o il ridisegno non e' avvenuto).
                mark(&format!("resize {}x{} patches={} crc={:x}", c, r, p, crc));
                write_str("\n[gtui] ridisegnato dopo il resize (premi q)\n");
            }
            continue;
        }
        if buf[..n].iter().any(|&b| b == b'q' || b == b'Q') {
            break;
        }
    }
    mark("exit");
    civis::exit(0);
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    let _ = civis::print_string(b"[gtui] panic\n");
    civis::exit(1)
}
