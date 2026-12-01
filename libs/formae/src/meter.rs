//! `Meter` — la barra a **segmenti** (memoria usata/libera, ripartizione del
//! carico, capacita'): la parte piena e' la somma dei segmenti, contigui, sopra
//! il track.
//!
//! Differenza con [`Bar`](crate::Bar): la barra ha **una** proporzione (con la
//! capsula), il meter ne ha **N** e non arrotonda: i confini si calcolano sui
//! cumulativi, cosi' la somma delle parti e' esattamente la larghezza (niente
//! pixel perso o in piu' fra un segmento e l'altro).

use core::fmt;

use pictura::Color;
use tabula::Canvas as Cells;

use crate::geom::{CellRect, PxRect};
use crate::target::Target;
use crate::textual;
use crate::theme::Theme;
use crate::widget::{Size, Widget};

/// Un pezzo di barra: il valore e il suo colore.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub value: u64,
    pub color: Color,
}

impl Segment {
    pub const fn new(value: u64, color: Color) -> Segment {
        Segment { value, color }
    }
}

/// Una barra a segmenti.
pub struct Meter<'a> {
    pub segments: &'a [Segment],
    /// Fondo scala; `0` = automatico (somma dei segmenti, almeno 1).
    pub max: u64,
    pub track: Color,
}

impl<'a> Meter<'a> {
    /// Trentasette celle: la larghezza della card della reference. Sotto le
    /// otto celle un meter a segmenti si legge male (meglio il numero).
    pub const CELLS: Size = Size::new(37, 1);

    pub fn new(segments: &'a [Segment], track: Color) -> Meter<'a> {
        Meter {
            segments,
            max: 0,
            track,
        }
    }

    /// Fondo scala esplicito (`1000` per una percentuale).
    pub fn with_max(mut self, max: u64) -> Self {
        self.max = max;
        self
    }

    fn resolved_max(&self) -> u64 {
        if self.max > 0 {
            self.max
        } else {
            self.segments.iter().map(|s| s.value).sum::<u64>().max(1)
        }
    }

    /// Disegna nel rettangolo `r`: track pieno, poi i segmenti in fila, con i
    /// confini sui cumulativi (partizione esatta di `r.w`).
    pub fn draw<T: Target + ?Sized>(&self, t: &mut T, r: PxRect) {
        if r.is_empty() {
            return;
        }
        t.fill(r, self.track);
        let max = self.resolved_max();
        let mut cum: u64 = 0;
        let mut x = r.x;
        for s in self.segments {
            cum = cum.saturating_add(s.value);
            let x1 = r.x + ((cum.min(max) as u128 * r.w as u128) / max as u128) as u32;
            if x1 > x {
                t.fill(PxRect::new(x, r.y, x1 - x, r.h), s.color);
                x = x1;
            }
            if x >= r.right() {
                break;
            }
        }
    }

    /// Il fallback a **testo**: un carattere per cella (blocchi in ottavi), il
    /// colore del segmento che occupa di piu' la cella.
    pub fn draw_cells(&self, c: &mut Cells, rect: CellRect, _th: &Theme) {
        if rect.is_empty() {
            return;
        }
        let mut segs = [(0u64, 0u32); 8];
        let n = self.segments.len().min(segs.len());
        for (i, s) in self.segments[..n].iter().enumerate() {
            segs[i] = (s.value, s.color);
        }
        textual::meter_segments(
            c,
            rect.col as usize,
            rect.row as usize,
            rect.cols as usize,
            &segs[..n],
            self.resolved_max(),
            self.track,
        );
    }
}

impl Widget for Meter<'_> {
    fn cells(&self) -> Size {
        Meter::CELLS
    }

    fn draw(&self, t: &mut dyn Target, r: PxRect) {
        Meter::draw(self, t, r);
    }

    fn draw_cells(&self, c: &mut Cells, rect: CellRect, th: &Theme) {
        Meter::draw_cells(self, c, rect, th);
    }

    fn label(&self, out: &mut dyn fmt::Write) -> fmt::Result {
        let max = self.resolved_max();
        let filled: u64 = self.segments.iter().map(|s| s.value).sum();
        write!(
            out,
            "meter, {} su {} ({} segmenti)",
            filled.min(max),
            max,
            self.segments.len()
        )
    }
}
