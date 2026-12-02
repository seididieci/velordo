//! `Gauge` — l'indicatore ad **anello** (memoria, carico, capacita'): un arco
//! del valore sopra l'anello del track, con il valore al centro (10×4 celle).
//!
//! La forma e' quella della reference (anello pieno, valore in senso orario da
//! ore 12) e la primitiva e' [`Target::arc`]: un arco disegnato a segmenti
//! sarebbe una scalinata, e a 10 celle di larghezza si vedrebbe.
//!
//! Con [`Gauge::with_segments`] l'anello diventa una **torta**: uno spicchio
//! per segmento (memoria privata / condivisa / kernel / libera). I confini
//! sono **cumulativi** (`cum*1000/total`), quindi gli spicchi coprono
//! esattamente il giro senza accumulare arrotondamenti; un segmento singolo
//! (`permille`/`color`) resta il caso di sempre.

use core::fmt;

use pictura::Color;
use tabula::Canvas as Cells;

use crate::geom::{CellRect, PxRect};
use crate::target::Target;
use crate::textual;
use crate::theme::Theme;
use crate::widget::{Size, Widget};

use crate::Style;

/// Un indicatore circolare.
pub struct Gauge<'a> {
    /// Il valore, in permille (0..=1000) del giro. Con gli spicchi resta il
    /// valore **centrale** e dell'alt-text (la percentuale usata la sa chi
    /// chiama, il componente no).
    pub permille: u32,
    /// Il colore dell'arco (di norma `Theme::level`).
    pub color: Color,
    /// Il colore dell'anello vuoto.
    pub track: Color,
    /// Il testo al centro (di solito il valore gia' formattato, `35%`).
    pub label: &'a str,
    pub label_style: Style,
    /// Gli spicchi `(valore, colore)` sopra il track: se **non vuoto** ha
    /// precedenza su `permille`/`color`.
    pub segments: &'a [(u64, Color)],
    /// Fondo scala degli spicchi; `0` = la loro somma.
    pub total: u64,
}

/// Confine in permille **dopo** i primi `upto` segmenti (cumulativo, clampato
/// a 1000): e' il confine condiviso fra uno spicchio e il successivo. Con
/// `total` = somma dei segmenti l'ultimo confine e' esattamente 1000.
pub fn segment_end(segments: &[(u64, Color)], total: u64, upto: usize) -> u32 {
    let sum: u64 = segments.iter().map(|s| s.0).sum();
    let total = if total > 0 { total } else { sum.max(1) };
    let mut cum = 0u64;
    for s in segments.iter().take(upto) {
        cum = cum.saturating_add(s.0);
    }
    ((cum as u128 * 1000) / total as u128).min(1000) as u32
}

impl<'a> Gauge<'a> {
    /// Dieci colonne per quattro righe: sotto le 6 celle di diametro l'anello
    /// non si legge e il componente mostra solo il testo.
    pub const CELLS: Size = Size::new(10, 4);

    pub fn new(permille: u32, color: Color, track: Color) -> Gauge<'a> {
        Gauge {
            permille: permille.min(1000),
            color,
            track,
            label: "",
            label_style: Style::DEFAULT,
            segments: &[],
            total: 0,
        }
    }

    /// Il testo al centro (una tinta del tema: il valore si legge, il colore
    /// accompagna).
    pub fn with_label(mut self, label: &'a str, style: Style) -> Self {
        self.label = label;
        self.label_style = style;
        self
    }

    /// Gli spicchi `(valore, colore)` e il fondo scala (`0` = somma).
    pub fn with_segments(mut self, segments: &'a [(u64, Color)], total: u64) -> Self {
        self.segments = segments;
        self.total = total;
        self
    }

    /// Disegna nel rettangolo `r`.
    pub fn draw<T: Target + ?Sized>(&self, t: &mut T, r: PxRect) {
        if r.is_empty() {
            return;
        }
        let grid = t.grid();
        let gh = grid.1.max(1);
        let d = r.w.min(r.h);
        let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
        if d >= 8 {
            let thickness = (d / 8).max(2);
            let radius = (d / 2).saturating_sub(thickness / 2 + 1).max(1);
            t.arc((cx, cy), radius, thickness, 0, 1000, self.track);
            if self.segments.is_empty() {
                if self.permille > 0 {
                    t.arc((cx, cy), radius, thickness, 0, self.permille, self.color);
                }
            } else {
                for (i, (_, c)) in self.segments.iter().enumerate() {
                    let from = segment_end(self.segments, self.total, i);
                    let to = segment_end(self.segments, self.total, i + 1);
                    if to > from {
                        t.arc((cx, cy), radius, thickness, from, to, *c);
                    }
                }
            }
        }
        if !self.label.is_empty() {
            let (tw, _) = t.measure(self.label, self.label_style);
            let x = t.snap_x(r.x + r.w.saturating_sub(tw) / 2).max(r.x);
            // Centrata **a celle intere**: una riga di testo a meta' cella
            // finirebbe sulla riga sopra (il target scrive a celle).
            let y = r.y + ((r.h.saturating_sub(gh) / 2) / gh) * gh;
            t.text(x, y, self.label, self.label_style);
        }
    }

    /// Il fallback a **testo**: il valore centrato e, sotto, il meter a
    /// blocchi (l'anello non esiste a caratteri: la proporzione resta).
    /// Con gli spicchi il meter e' **impilato** con gli stessi colori.
    pub fn draw_cells(&self, c: &mut Cells, rect: CellRect, _th: &Theme) {
        if rect.is_empty() {
            return;
        }
        let rows = rect.rows as usize;
        if !self.label.is_empty() {
            textual::centered(
                c,
                rect.col as usize,
                rect.row as usize,
                rect.cols as usize,
                self.label,
                self.label_style,
            );
        }
        if rows >= 2 {
            let (col, row, width) = (
                rect.col as usize,
                rect.row as usize + rows - 1,
                rect.cols as usize,
            );
            if self.segments.is_empty() {
                textual::meter(c, col, row, width, self.permille, self.track, self.color);
            } else {
                textual::meter_segments(
                    c,
                    col,
                    row,
                    width,
                    self.segments,
                    self.total,
                    self.track,
                );
            }
        }
    }
}

impl Widget for Gauge<'_> {
    fn cells(&self) -> Size {
        Gauge::CELLS
    }

    fn draw(&self, t: &mut dyn Target, r: PxRect) {
        Gauge::draw(self, t, r);
    }

    fn draw_cells(&self, c: &mut Cells, rect: CellRect, th: &Theme) {
        Gauge::draw_cells(self, c, rect, th);
    }

    fn label(&self, out: &mut dyn fmt::Write) -> fmt::Result {
        write!(out, "indicatore {}%", self.permille / 10)
    }
}

#[cfg(test)]
mod tests {
    use super::segment_end;
    use pictura::Color;

    const A: Color = 0xFF00_0000;
    const B: Color = 0xFF00_00FF;
    const C: Color = 0xFF00_FF00;

    #[test]
    fn confini_cumulativi_coprono_il_giro() {
        // Somma esatta: l'ultimo confine e' 1000 anche con arrotondamenti
        // (1/3 del giro non e' intero in permille).
        let segs = [(1u64, A), (1, B), (1, C)];
        assert_eq!(segment_end(&segs, 0, 0), 0);
        assert_eq!(segment_end(&segs, 0, 1), 333);
        assert_eq!(segment_end(&segs, 0, 2), 666);
        assert_eq!(segment_end(&segs, 0, 3), 1000);
    }

    #[test]
    fn spicchio_vuoto_e_fondo_scala_esplicito() {
        let segs = [(10u64, A), (0, B), (30, C)];
        assert_eq!(segment_end(&segs, 40, 1), 250);
        // Uno spicchio a 0 non muove il confine.
        assert_eq!(segment_end(&segs, 40, 2), 250);
        assert_eq!(segment_end(&segs, 40, 3), 1000);
        // Una somma oltre il fondo scala si clampa a 1000 (niente giro doppio).
        assert_eq!(segment_end(&segs, 20, 3), 1000);
    }

    #[test]
    fn totale_zero_e_lista_vuota_non_esplodono() {
        let segs = [(5u64, A), (5, B)];
        assert_eq!(segment_end(&segs, 0, 2), 1000, "total 0 = somma dei valori");
        let empty: [(u64, Color); 0] = [];
        assert_eq!(segment_end(&empty, 0, 0), 0);
        assert_eq!(segment_end(&empty, 0, 3), 0);
    }
}
