//! `Frame` — il frame di una TUI: una tela a **celle** (`tabula`) piu' le
//! **toppe** di pixel (`pictura`) che stanno sotto ai glifi.
//!
//! Non fa IPC: l'app manda le toppe al server (`sess::patch`) e poi il
//! differenziale delle celle (`Screen::present`). L'ordine conta: prima i
//! pixel (il fondo delle card), poi il testo.

use alloc::vec::Vec;

use pictura::{Canvas as Pixels, Color};
use tabula::{Canvas as Cells, Style};

use crate::geom::{CellRect, Metrics, PxRect};
use crate::target::Target;

/// Una toppa pronta da mandare: il rettangolo in celle e i pixel.
pub struct Patch {
    pub rect: CellRect,
    pub canvas: Pixels,
}

/// Il frame in composizione.
pub struct Frame {
    cells: Cells,
    metrics: Metrics,
    patches: Vec<Patch>,
}

impl Frame {
    /// Una tela `cols × rows` con le metriche date.
    pub fn new(metrics: Metrics) -> Frame {
        Frame {
            cells: Cells::new(metrics.cols as usize, metrics.rows as usize),
            metrics,
            patches: Vec::new(),
        }
    }

    pub fn metrics(&self) -> Metrics {
        self.metrics
    }

    /// La tela a celle (testo, cursore, pulizia).
    pub fn cells(&mut self) -> &mut Cells {
        &mut self.cells
    }

    /// La tela a celle in sola lettura.
    pub fn cells_ref(&self) -> &Cells {
        &self.cells
    }

    /// Nuova misura (un resize **scarta** il differenziale: si ridisegna).
    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.metrics.cols = cols;
        self.metrics.rows = rows;
        self.cells.resize(cols as usize, rows as usize);
        self.patches.clear();
    }

    /// Inizio frame: la tela a celle e le toppe del frame precedente sono
    /// gia' state mandate. Si riparte **vuoti** — la tela va azzerata, o un
    /// testo che si **accorcia** ("name" → "cpu") lascia la coda vecchia
    /// (il differenziale non sa che quelle celle sono diventate vuote). Il
    /// `diff` poi manda solo la differenza (comprese le celle svuotate).
    pub fn begin(&mut self) {
        self.patches.clear();
        self.cells.clear();
    }

    /// Disegna una card/toppa nel rettangolo di celle `rect`. La superficie
    /// parte **trasparente**: un pixel non dipinto lascia vedere il wallpaper
    /// (angoli arrotondati, ombre) e i glifi scritti sopra restano leggibili.
    ///
    /// Un rect fuori dalla griglia viene **saltato** (e' un errore di layout
    /// dell'app, non un caso da aggiustare qui: il server rifiuterebbe la
    /// toppa intera).
    pub fn patch(&mut self, rect: CellRect, f: impl FnOnce(&mut PatchTarget<'_>)) {
        if rect.is_empty()
            || rect.right() > self.metrics.cols
            || rect.bottom() > self.metrics.rows
        {
            return;
        }
        let px = rect.px(&self.metrics);
        if px.is_empty() {
            return;
        }
        let mut canvas = Pixels::new(px.w as usize, px.h as usize, 0);
        {
            let cells = &mut self.cells;
            let mut t = PatchTarget {
                canvas: &mut canvas,
                cells,
                metrics: self.metrics,
                origin: rect,
                origin_px: px,
            };
            f(&mut t);
        }
        self.patches.push(Patch { rect, canvas });
    }

    /// Le toppe di questo frame, da mandare **prima** del testo.
    pub fn patches(&self) -> &[Patch] {
        &self.patches
    }

    /// I byte del differenziale delle celle (vuoto se niente e' cambiato).
    pub fn diff(&mut self) -> &[u8] {
        self.cells.diff()
    }
}

/// Il `Target` di **una toppa**: i pixel vanno nella sua superficie locale, il
/// testo nella tela a celle della sessione (alla cella che contiene il punto).
pub struct PatchTarget<'a> {
    canvas: &'a mut Pixels,
    cells: &'a mut Cells,
    metrics: Metrics,
    /// Cella di origine della toppa (per scrivere il testo nella tela giusta).
    origin: CellRect,
    /// Origine della toppa in pixel: i componenti disegnano in coordinate
    /// assolute (quelle della sessione), questa le riporta alla superficie
    /// locale della toppa (0..canvas.w, 0..canvas.h).
    origin_px: PxRect,
}

impl PatchTarget<'_> {
    /// I pixel disegnati finora (per i test e per chi vuole ispezionare).
    pub fn canvas(&self) -> &Pixels {
        self.canvas
    }

    /// Il rettangolo (in celle) che questa toppa occupa.
    pub fn origin(&self) -> CellRect {
        self.origin
    }

    /// La tela a celle dove finisce il testo.
    pub fn cells(&self) -> &Cells {
        self.cells
    }

    /// La tela a celle, **mutabile**: per chi deve scrivere celle con stili
    /// diversi (una tabella dentro una card) mentre disegna la toppa.
    pub fn cells_mut(&mut self) -> &mut Cells {
        self.cells
    }

    /// Rette un rect assoluto alla superficie locale della toppa. Un rect
    /// gia' locale (x=0) e' invariante; un rect fuori dalla toppa viene
    /// clippato a zero dal chiamante (`Canvas` clippa gia' ai bordi).
    fn local(&self, r: PxRect) -> PxRect {
        PxRect {
            x: r.x.saturating_sub(self.origin_px.x),
            y: r.y.saturating_sub(self.origin_px.y),
            ..r
        }
    }
}

impl Target for PatchTarget<'_> {
    fn grid(&self) -> (u32, u32) {
        (self.metrics.cell_w, self.metrics.cell_h)
    }

    fn size_px(&self) -> (u32, u32) {
        (self.canvas.w as u32, self.canvas.h as u32)
    }

    fn measure(&self, s: &str, _st: Style) -> (u32, u32) {
        (
            s.chars().count() as u32 * self.metrics.cell_w,
            self.metrics.cell_h,
        )
    }

    fn text(&mut self, x: u32, y: u32, s: &str, st: Style) -> u32 {
        let cw = self.metrics.cell_w.max(1);
        let ch = self.metrics.cell_h.max(1);
        // `x`/`y` sono **assoluti** (come per le primitive pixel): si toglie
        // l'origine della toppa, o per una card non in (0,0) il testo finirebbe
        // spostato del doppio (bug visto sul monitor: "MEM" fuori dalla card).
        let cx = x.saturating_sub(self.origin_px.x) / cw;
        let cy = y.saturating_sub(self.origin_px.y) / ch;
        if cx >= self.origin.cols as u32 || cy >= self.origin.rows as u32 {
            return 0;
        }
        // Il testo non esce dalla toppa: tronca per **caratteri** (il
        // monospazio della TUI rende 1 carattere = 1 cella; una GUI misurera'
        // in pixel con `measure`).
        let room = (self.origin.cols as u32 - cx) as usize;
        let text: alloc::string::String = s.chars().take(room).collect();
        let n = self.cells.text_styled(
            self.origin.col as usize + cx as usize,
            self.origin.row as usize + cy as usize,
            &text,
            st,
        );
        n as u32 * cw
    }

    fn fill(&mut self, r: PxRect, c: Color) {
        let r = self.local(r);
        self.canvas.fill(r.x as usize, r.y as usize, r.w as usize, r.h as usize, c);
    }

    fn border(&mut self, r: PxRect, t: u32, c: Color) {
        let r = self.local(r);
        self.canvas.rect(
            r.x as usize,
            r.y as usize,
            r.w as usize,
            r.h as usize,
            t.max(1) as usize,
            c,
        );
    }

    fn vgradient(&mut self, r: PxRect, top: Color, bottom: Color) {
        let r = self.local(r);
        self.canvas.vgradient(
            r.x as usize,
            r.y as usize,
            r.w as usize,
            r.h as usize,
            top,
            bottom,
        );
    }

    fn round(&mut self, r: PxRect, radius: u32, c: Color) {
        let r = self.local(r);
        self.canvas.round_rect(
            r.x as usize,
            r.y as usize,
            r.w as usize,
            r.h as usize,
            radius as usize,
            c,
        );
    }

    fn bar(&mut self, r: PxRect, permille: u32, bg: Color, fg: Color) {
        let r = self.local(r);
        self.canvas.round_bar(
            r.x as usize,
            r.y as usize,
            r.w as usize,
            r.h as usize,
            permille,
            bg,
            fg,
        );
    }

    fn line(&mut self, a: (u32, u32), b: (u32, u32), t: u32, c: Color) {
        let a = (a.0.saturating_sub(self.origin_px.x), a.1.saturating_sub(self.origin_px.y));
        let b = (b.0.saturating_sub(self.origin_px.x), b.1.saturating_sub(self.origin_px.y));
        self.canvas
            .line(a.0 as usize, a.1 as usize, b.0 as usize, b.1 as usize, t.max(1) as usize, c);
    }

    fn arc(
        &mut self,
        center: (u32, u32),
        radius: u32,
        thickness: u32,
        from: u32,
        to: u32,
        c: Color,
    ) {
        let cx = center.0.saturating_sub(self.origin_px.x);
        let cy = center.1.saturating_sub(self.origin_px.y);
        self.canvas.arc(
            cx as usize,
            cy as usize,
            radius as usize,
            thickness as usize,
            from,
            to,
            c,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::Bar;
    use crate::chart::Chart;
    use crate::fmt::percent;
    use crate::gauge::Gauge;
    use crate::heatstrip::Heatstrip;
    use crate::meter::{Meter, Segment};
    use crate::sparkline::Sparkline;
    use crate::theme::Ramp;

    fn toppa(metrics: Metrics, rect: CellRect, f: impl FnOnce(&mut PatchTarget)) -> Pixels {
        let mut frame = Frame::new(metrics);
        frame.patch(rect, f);
        frame.patches.into_iter().next().unwrap().canvas
    }

    #[test]
    fn bar_riempie_proporzionalmente_senza_buchi() {
        let metrics = Metrics::new(127, 36, 10, 22);
        let rect = CellRect::new(2, 4, 40, 3);
        let p = toppa(metrics, rect, |t| {
            let mut bar = Bar::new(0xFF17_1C2A, 0xFF6D_4AFF);
            bar.set(640, 1000);
            bar.draw(t, rect.px(&metrics));
        });
        // Il centro della toppa e' dipinto (track o fill).
        assert_ne!(p.pixel(p.w / 2, p.h / 2), Some(0));
        // Il 64% e' fill: a meta' altezza c'è un confine fill->track.
        let px = rect.px(&metrics);
        let confine = (px.w * 640 / 1000) as usize;
        let mid = (px.h / 2) as usize;
        let prima = p.pixel(confine.saturating_sub(1), mid).unwrap();
        let dopo = p.pixel(confine.min(px.w.saturating_sub(1) as usize), mid).unwrap();
        assert_ne!(prima, dopo, "confine al 64% della larghezza");
    }

    #[test]
    fn chart_area_sotto_la_curva() {
        let metrics = Metrics::new(127, 36, 10, 22);
        let rect = CellRect::new(2, 8, 40, 5);
        let p = toppa(metrics, rect, |t| {
            let chart = Chart::new(&[0, 100, 200, 300, 400], 0xFFA7_8BFA);
            chart.draw(t, rect.px(&metrics));
        });
        let px = rect.px(&metrics);
        let last = (px.w - 1) as usize;
        let mid = (px.h / 2) as usize;
        // L'ultima colonna e' il massimo: l'area copre fino in fondo.
        assert_ne!(p.pixel(last, mid), Some(0), "ultima colonna colorata");
        // La prima colonna vale zero: trasparente in alto e a meta' altezza.
        assert_eq!(p.pixel(0, 0), Some(0));
        assert_eq!(p.pixel(0, mid), Some(0));
    }

    #[test]
    fn stesso_widget_due_metriche_proporzionale() {
        for m in [
            Metrics::new(47, 20, 10, 22),
            Metrics::new(128, 36, 10, 22),
        ] {
            let rect = CellRect::new(0, 0, m.cols / 2, 3);
            let p = toppa(m, rect, |t| {
                let mut bar = Bar::new(0xFF17_1C2A, 0xFFA7_8BFA);
                bar.set(500, 1000);
                bar.draw(t, rect.px(&m));
            });
            let px = rect.px(&m);
            let meta = (px.w / 2) as usize;
            let mid = (px.h / 2) as usize;
            // A meta' altezza: prima meta' fill, seconda meta' track.
            assert_ne!(
                p.pixel(meta.saturating_sub(1), mid),
                p.pixel(meta.min(px.w.saturating_sub(1) as usize), mid),
                "50% a metà rect"
            );
        }
    }

    #[test]
    fn percent_troncata() {
        let mut b = [0u8; 8];
        assert_eq!(percent(996, 0, &mut b), 3);   // "99%"
        assert_eq!(percent(14, 1, &mut b), 4);    // "1.4%"
    }

    #[test]
    fn testo_in_una_toppa_non_in_origine() {
        // La toppa e' alla colonna 63 (card MEM): il testo a x assoluta 4 px
        // dentro la toppa deve finire nella cella 63, non 63+0 (offset doppio).
        let m = Metrics::new(128, 36, 10, 22);
        let mut frame = Frame::new(m);
        let rect = CellRect::new(63, 2, 40, 4);
        let px = rect.px(&m);
        frame.patch(rect, |t| {
            t.text(px.x + 4, px.y + 2, "MEM", Style::fg(0xFFFF_FFFF));
            t.text(px.x + 4, px.y + 2 * m.cell_h, "4%", Style::fg(0xFFFF_FFFF));
        });
        let cells = frame.cells_ref();
        assert_eq!(cells.cell(63, 2), 'M');
        assert_eq!(cells.cell(64, 2), 'E');
        assert_eq!(cells.cell(65, 2), 'M');
        assert_eq!(cells.cell(63, 4), '4');
        // Niente finisce nella colonna 126 (il doppio offset di prima).
        assert_eq!(cells.cell(126, 2), ' ');
    }

    #[test]
    fn testo_che_si_accorcia_pulisce_la_coda() {
        // "name" -> "cpu": la cella della 'e' deve diventare spazio, o resta
        // la coda vecchia ("cpue"). E' il motivo per cui `begin()` azzera la
        // tela: il differenziale non sa che una cella e' diventata vuota.
        let m = Metrics::new(20, 2, 10, 22);
        let mut frame = Frame::new(m);
        frame.begin();
        frame.cells().text_styled(0, 0, "name", Style::DEFAULT);
        let d1 = frame.diff().to_vec();
        assert!(d1.windows(4).any(|w| w == b"name"), "d1 = {:?}", d1);
        frame.begin();
        frame.cells().text_styled(0, 0, "cpu", Style::DEFAULT);
        let d2 = frame.diff().to_vec();
        assert!(
            d2.windows(4).any(|w| w == b"cpu "),
            "il diff deve cancellare la 'e': {:?}",
            d2
        );
        assert_eq!(frame.cells_ref().cell(3, 0), ' ');
    }

    // ── Componenti della palette GTUI (ADR-0106) ──

    fn th() -> crate::theme::Theme {
        crate::theme::Theme::GTUI
    }

    /// I pixel non trasparenti della toppa (il "disegnato").
    fn ink(p: &Pixels) -> usize {
        let mut n = 0;
        for y in 0..p.h {
            for x in 0..p.w {
                if p.pixel(x, y).unwrap_or(0) != 0 {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn sparkline_dentro_il_rect_e_area() {
        let m = Metrics::new(128, 36, 10, 22);
        let rect = CellRect::new(4, 2, Sparkline::CELLS.cols, 1);
        let px = rect.px(&m);
        let samples = [10u64, 40, 20, 80, 60, 100, 30, 70, 50, 90, 20, 40];
        let p = toppa(m, rect, |t| {
            let spark = Sparkline::new(&samples, th().accent)
                .with_max(100)
                .with_area(th().area_top());
            spark.draw(t, px);
        });
        assert_eq!((p.w, p.h), (px.w as usize, px.h as usize));
        // La serie massima tocca il bordo alto, quella minima il fondo.
        assert!(ink(&p) > 0, "la sparkline non ha disegnato niente");
        // Sotto i 2 px di larghezza il componente non scrive niente.
        let vuoto = toppa(m, CellRect::new(0, 0, 2, 1), |t| {
            Sparkline::new(&samples, th().accent).draw(t, PxRect::new(0, 0, 1, m.cell_h));
        });
        assert_eq!(ink(&vuoto), 0, "con 1 px non si disegna");
    }

    #[test]
    fn sparkline_compatta_i_campioni() {
        // 100 campioni in 60 px: si tiene il massimo per colonna, il picco non
        // sparisce.
        let m = Metrics::new(128, 36, 10, 22);
        let mut samples = [0u64; 100];
        samples[57] = 1000;
        let rect = CellRect::new(0, 0, 6, 1);
        let px = rect.px(&m);
        let p = toppa(m, rect, |t| {
            Sparkline::new(&samples, th().accent)
                .with_max(1000)
                .with_thickness(1)
                .draw(t, px);
        });
        // Il picco e' a meta' larghezza: c'e' inchiostro nella riga in alto
        // della toppa (la linea 1 px arriva al massimo).
        let mut top_ink = 0;
        for x in 0..p.w {
            if p.pixel(x, 0).unwrap_or(0) != 0 {
                top_ink += 1;
            }
        }
        assert!(top_ink > 0, "il picco e' sparito nella compattazione");
    }

    #[test]
    fn meter_partizione_esatta_dei_segmenti() {
        let m = Metrics::new(128, 36, 10, 22);
        let rect = CellRect::new(0, 0, Meter::CELLS.cols, 1);
        let px = rect.px(&m);
        let a = th().accent;
        let b = th().accent2;
        // 300 + 200 su 1000: il primo confine al 30% della larghezza.
        let segs = [Segment::new(300, a), Segment::new(200, b)];
        let p = toppa(m, rect, |t| {
            Meter::new(&segs, th().track).with_max(1000).draw(t, px);
        });
        let xa = (px.w * 300 / 1000) as usize;
        let xb = (px.w * 500 / 1000) as usize;
        assert_eq!(p.pixel(xa.saturating_sub(1), 0), Some(a), "dentro il primo");
        assert_eq!(p.pixel(xa, 0), Some(b), "il secondo parte esatto al 30%");
        assert_eq!(p.pixel(xb.saturating_sub(1), 0), Some(b));
        assert_eq!(p.pixel(xb, 0), Some(th().track), "oltre: la traccia");
        assert_eq!(p.pixel(px.w as usize - 1, 0), Some(th().track));
    }

    #[test]
    fn gauge_anello_con_valore_ed_etichetta() {
        let m = Metrics::new(128, 36, 10, 22);
        let rect = CellRect::new(4, 2, Gauge::CELLS.cols, Gauge::CELLS.rows);
        let px = rect.px(&m);
        let p = toppa(m, rect, |t| {
            Gauge::new(500, th().accent, th().track)
                .with_label("50%", th().pen(th().text))
                .draw(t, px);
        });
        let cx = (px.w / 2) as usize;
        let cy = (px.h / 2) as usize;
        // Il centro e' trasparente (anello, non cerchio pieno).
        assert_eq!(p.pixel(cx, cy - m.cell_h as usize / 2), Some(0));
        // Il vertice alto ha il **valore** (inizio dell'arco)...
        assert_eq!(p.pixel(cx, 2), Some(th().accent), "vertice alto");
        // ...il fondo (180°, **fine** dell'arco) e' ancora valore (estremo
        // incluso)...
        assert_eq!(p.pixel(cx, px.h as usize - 2), Some(th().accent), "fondo");
        // ...e oltre (225°, in basso a sinistra) resta la traccia.
        let q = (cx - 27, cy + 27);
        assert_eq!(p.pixel(q.0, q.1), Some(th().track), "225 gradi");
        // L'etichetta e' nelle celle della toppa (il testo e' cella, non pixel).
        let mut frame = Frame::new(m);
        frame.patch(rect, |t| {
            Gauge::new(500, th().accent, th().track)
                .with_label("50%", th().pen(th().text))
                .draw(t, px);
        });
        let cells = frame.cells_ref();
        let mut txt = alloc::string::String::new();
        for i in 0..Gauge::CELLS.cols as usize {
            txt.push(cells.cell(rect.col as usize + i, rect.row as usize + 1));
        }
        assert!(txt.contains("50%"), "etichetta = {:?}", txt);
    }

    #[test]
    fn heatstrip_una_cella_per_valore() {
        let m = Metrics::new(128, 36, 10, 22);
        let rect = CellRect::new(0, 0, 8, 1);
        let px = rect.px(&m);
        let values = [0u64, 100, 200, 300, 400, 500, 600, 1000];
        let p = toppa(m, rect, |t| {
            Heatstrip::new(&values, Ramp::HEAT)
                .with_max(1000)
                .draw(t, px);
        });
        // Otto celle piene: il colore cambia da cella a cella (rampa) e la
        // prima cella e' lo stop piu' scuro.
        let cw = m.cell_w as usize;
        assert_eq!(p.pixel(0, 0), Some(Ramp::HEAT.stops[0]));
        assert_ne!(p.pixel(0, 0), p.pixel(7 * cw, 0), "la rampa non cambia");
        // Nessun buco fra le celle (la striscia e' continua).
        for i in 0..8 {
            assert_ne!(p.pixel(i * cw, 11), Some(0), "buco nella cella {}", i);
        }
    }

    #[test]
    fn chart_griglia_e_base_sotto_la_serie() {
        let m = Metrics::new(128, 36, 10, 22);
        let rect = CellRect::new(0, 0, Chart::CELLS.cols, Chart::CELLS.rows);
        let px = rect.px(&m);
        let samples = [0u64; 16];
        let p = toppa(m, rect, |t| {
            // Serie tutta a zero: l'area non copre niente, la griglia si'.
            Chart::card(&samples, &th()).with_max(1000).draw(t, px);
        });
        // Un quarto e tre quarti: i pixel della griglia ci sono (tratteggio).
        for y in [px.h / 4, px.h * 3 / 4] {
            let mut n = 0;
            for x in 0..p.w {
                if p.pixel(x, y as usize).unwrap_or(0) != 0 {
                    n += 1;
                }
            }
            assert!(n > 0, "griglia assente alla riga {}", y);
        }
        // La base tratteggiata sta a meta' altezza, nel colore del bordo.
        let mid = (px.h / 2) as usize;
        let mut base = 0;
        for x in 0..p.w {
            if p.pixel(x, mid) == Some(th().border) {
                base += 1;
            }
        }
        assert!(base > 0, "base tratteggiata assente");
        // Le righe non si toccano: fra due tratteggi c'e' un vuoto.
        let mut vuoti = 0;
        for x in 0..p.w {
            if p.pixel(x, mid) == Some(0) {
                vuoti += 1;
            }
        }
        assert!(vuoti > 0, "la base non e' tratteggiata");
    }

    #[test]
    fn contratto_misure_e_etichette() {
        use crate::widget::Widget;
        // Le misure della reference, in **celle** (il font resta Maple Mono:
        // i pixel li da' il target, non una tabella).
        assert_eq!(Chart::CELLS, crate::widget::Size::new(37, 5));
        assert_eq!(Sparkline::CELLS, crate::widget::Size::new(12, 1));
        assert_eq!(Meter::CELLS, crate::widget::Size::new(37, 1));
        assert_eq!(Gauge::CELLS, crate::widget::Size::new(10, 4));
        assert_eq!(Heatstrip::CELLS, crate::widget::Size::new(37, 1));
        // Ogni componente sa descriversi: il colore non e' l'unica
        // informazione (alt-text e screen reader).
        let samples = [1u64, 2, 3];
        let mut s = alloc::string::String::new();
        Widget::label(
            &Sparkline::new(&samples, th().accent).with_max(10),
            &mut s,
        )
        .unwrap();
        assert!(s.contains("sparkline") && s.contains('3'), "label = {}", s);
        let mut s = alloc::string::String::new();
        let segs = [Segment::new(5, th().accent)];
        Widget::label(&Meter::new(&segs, th().track).with_max(10), &mut s).unwrap();
        assert!(s.contains("5 su 10"), "label = {}", s);
        let mut s = alloc::string::String::new();
        Widget::label(&Gauge::new(640, th().accent, th().track), &mut s).unwrap();
        assert!(s.contains("64%"), "label = {}", s);
        let mut s = alloc::string::String::new();
        Widget::label(&Heatstrip::new(&samples, Ramp::HEAT), &mut s).unwrap();
        assert!(s.contains("3 valori"), "label = {}", s);
        let mut s = alloc::string::String::new();
        exec_label(&Chart::card(&samples, &th()), &mut s);
        assert!(s.contains("grafico"), "label = {}", s);
    }

    fn exec_label(w: &dyn crate::widget::Widget, s: &mut dyn core::fmt::Write) {
        w.label(s).unwrap();
    }

    #[test]
    fn fallback_a_testo_dentro_la_toppa() {
        // Il contratto: lo stesso componente sa disegnarsi **a celle** (una
        // tabella, un terminale senza toppe). Qui il meter e la sparkline.
        let m = Metrics::new(40, 6, 10, 22);
        let mut frame = Frame::new(m);
        frame.begin();
        let rect = CellRect::new(0, 0, 10, 1);
        let segs = [Segment::new(500, th().accent)];
        Meter::new(&segs, th().track)
            .with_max(1000)
            .draw_cells(frame.cells(), rect, &th());
        assert_eq!(frame.cells_ref().cell(0, 0), '█');
        assert_eq!(frame.cells_ref().cell(9, 0), ' ');
        let samples = [0u64, 10, 0, 10];
        Sparkline::new(&samples, th().accent)
            .with_max(10)
            .draw_cells(frame.cells(), CellRect::new(0, 1, 2, 1), &th());
        // Braille: il carattere e' nel blocco U+2800..28FF (non un tofu).
        let ch = frame.cells_ref().cell(0, 1) as u32;
        assert!(
            (0x2800..=0x28FF).contains(&ch),
            "fallback sparkline = U+{:04X}",
            ch
        );
        // Il fallback non disegna toppe: nessuna patch nel frame.
        assert_eq!(frame.patches().len(), 0);
    }
}
