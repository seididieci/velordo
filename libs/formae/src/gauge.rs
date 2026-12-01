//! `Gauge` — l'indicatore ad **anello** (memoria, carico, capacita'): un arco
//! del valore sopra l'anello del track, con il valore al centro (10×4 celle).
//!
//! La forma e' quella della reference (anello pieno, valore in senso orario da
//! ore 12) e la primitiva e' [`Target::arc`]: un arco disegnato a segmenti
//! sarebbe una scalinata, e a 10 celle di larghezza si vedrebbe.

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
    /// Il valore, in permille (0..=1000) del giro.
    pub permille: u32,
    /// Il colore dell'arco (di norma `Theme::level`).
    pub color: Color,
    /// Il colore dell'anello vuoto.
    pub track: Color,
    /// Il testo al centro (di solito il valore gia' formattato, `35%`).
    pub label: &'a str,
    pub label_style: Style,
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
        }
    }

    /// Il testo al centro (una tinta del tema: il valore si legge, il colore
    /// accompagna).
    pub fn with_label(mut self, label: &'a str, style: Style) -> Self {
        self.label = label;
        self.label_style = style;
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
            if self.permille > 0 {
                t.arc((cx, cy), radius, thickness, 0, self.permille, self.color);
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
            textual::meter(
                c,
                rect.col as usize,
                rect.row as usize + rows - 1,
                rect.cols as usize,
                self.permille,
                self.track,
                self.color,
            );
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
