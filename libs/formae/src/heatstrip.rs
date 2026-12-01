//! `Heatstrip` — la striscia di calore: **una cella per valore**, colorata da
//! una rampa (`Theme::heat`). E' il modo piu' denso di mostrare una storia:
//! ideale per i core, il disco, la memoria nel tempo.
//!
//! La misura fa parte del contratto: la cella e' la cella del font
//! ([`Target::grid`]), quindi la striscia resta allineata alle colonne del
//! testo (una cella = un campione), non a pixel arbitrari.

use core::fmt;

use pictura::Color;
use tabula::Canvas as Cells;

use crate::geom::{CellRect, PxRect};
use crate::target::Target;
use crate::textual;
use crate::theme::{Ramp, Theme};
use crate::widget::{Size, Widget};

/// Una storia a celle colorate.
pub struct Heatstrip<'a> {
    /// Campioni dal **piu' vecchio** al **piu' recente**.
    pub values: &'a [u64],
    /// Fondo scala; `0` = automatico (massimo dei valori, almeno 1).
    pub max: u64,
    /// La rampa dei colori (di norma [`Ramp::HEAT`]).
    pub ramp: Ramp,
}

impl<'a> Heatstrip<'a> {
    /// Una riga, trentasette celle (come il meter).
    pub const CELLS: Size = Size::new(37, 1);

    pub fn new(values: &'a [u64], ramp: Ramp) -> Heatstrip<'a> {
        Heatstrip {
            values,
            max: 0,
            ramp,
        }
    }

    pub fn with_max(mut self, max: u64) -> Self {
        self.max = max;
        self
    }

    fn resolved_max(&self) -> u64 {
        if self.max > 0 {
            self.max
        } else {
            self.values.iter().copied().max().unwrap_or(0).max(1)
        }
    }

    fn color_at(&self, v: u64, max: u64) -> Color {
        self.ramp.at(((v.min(max) * 1000) / max) as u32)
    }

    /// Disegna nel rettangolo `r`: una cella per valore (se i valori sono piu'
    /// delle celle si tiene il **massimo** per cella).
    pub fn draw<T: Target + ?Sized>(&self, t: &mut T, r: PxRect) {
        if r.is_empty() || self.values.is_empty() {
            return;
        }
        let cw = t.grid().0.max(1);
        let cells = (r.w / cw) as usize;
        let n = self.values.len();
        if cells == 0 || n == 0 {
            return;
        }
        let drawn = cells.min(n);
        let max = self.resolved_max();
        for i in 0..drawn {
            let v = if drawn == n {
                self.values[i]
            } else {
                let lo = i * n / drawn;
                let hi = (((i + 1) * n + drawn - 1) / drawn).max(lo + 1).min(n);
                self.values[lo..hi].iter().copied().max().unwrap_or(0)
            };
            t.fill(
                PxRect::new(r.x + i as u32 * cw, r.y, cw, r.h),
                self.color_at(v, max),
            );
        }
    }

    /// Il fallback a **testo**: `█` con il colore della rampa, una cella per
    /// valore.
    pub fn draw_cells(&self, c: &mut Cells, rect: CellRect, _th: &Theme) {
        if rect.is_empty() {
            return;
        }
        textual::strip(
            c,
            rect.col as usize,
            rect.row as usize,
            rect.cols as usize,
            self.values,
            self.resolved_max(),
            &self.ramp,
        );
    }
}

impl Widget for Heatstrip<'_> {
    fn cells(&self) -> Size {
        Heatstrip::CELLS
    }

    fn draw(&self, t: &mut dyn Target, r: PxRect) {
        Heatstrip::draw(self, t, r);
    }

    fn draw_cells(&self, c: &mut Cells, rect: CellRect, th: &Theme) {
        Heatstrip::draw_cells(self, c, rect, th);
    }

    fn label(&self, out: &mut dyn fmt::Write) -> fmt::Result {
        let max = self.resolved_max();
        write!(
            out,
            "striscia di calore, {} valori, massimo {}",
            self.values.len(),
            max
        )
    }
}
