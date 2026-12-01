//! `Bar` — la barra proporzionale (memoria, carico, capacita').
//!
//! Il widget decide **solo** la proporzione e i colori; la forma (capsula
//! arrotondata nella TUI, barra piena in una GUI) e' una scelta del
//! [`Target`](crate::Target). Cosi' la stessa barra non va riscritta.
//!
//! Per una barra a **piu' segmenti** (usata/libera, ripartizione del carico)
//! c'e' [`Meter`](crate::Meter): contigua, senza capsula, con i confini esatti.

use core::fmt;

use pictura::Color;
use tabula::Canvas as Cells;

use crate::geom::{CellRect, PxRect};
use crate::target::Target;
use crate::textual;
use crate::theme::Theme;
use crate::widget::{Size, Widget};

/// Una barra da 0 a 1000 permille.
#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub permille: u32,
    pub track: Color,
    pub fill: Color,
}

impl Bar {
    /// La misura consigliata: una riga, venti celle.
    pub const CELLS: Size = Size::new(20, 1);

    pub const fn new(track: Color, fill: Color) -> Bar {
        Bar {
            permille: 0,
            track,
            fill,
        }
    }

    pub fn set(&mut self, value: u64, max: u64) {
        self.permille = if max == 0 {
            0
        } else {
            ((value.min(max) as u128 * 1000) / max as u128) as u32
        };
    }

    pub fn draw<T: Target + ?Sized>(&self, t: &mut T, r: PxRect) {
        if r.is_empty() {
            return;
        }
        t.bar(r, self.permille, self.track, self.fill);
    }

    /// Il fallback a **testo**: blocchi in ottavi sopra il track.
    pub fn draw_cells(&self, c: &mut Cells, rect: CellRect, _th: &Theme) {
        if rect.is_empty() {
            return;
        }
        textual::meter(
            c,
            rect.col as usize,
            rect.row as usize,
            rect.cols as usize,
            self.permille,
            self.track,
            self.fill,
        );
    }
}

impl Widget for Bar {
    fn cells(&self) -> Size {
        Bar::CELLS
    }

    fn draw(&self, t: &mut dyn Target, r: PxRect) {
        Bar::draw(self, t, r);
    }

    fn draw_cells(&self, c: &mut Cells, rect: CellRect, th: &Theme) {
        Bar::draw_cells(self, c, rect, th);
    }

    fn label(&self, out: &mut dyn fmt::Write) -> fmt::Result {
        write!(out, "barra {}%", self.permille / 10)
    }
}
