//! `Sparkline` — la serie compatta **inline nel testo** (12×1 celle).
//!
//! La differenza con [`Chart`](crate::Chart) e' il mestiere: il chart e' il
//! pannello (area, griglia, base), la sparkline e' una parola in mezzo a una
//! riga — `cpu ⣀⣤⣴⣶ 41%`. Per stare in una cella la linea e' spessa 2 px e i
//! campioni si compattano: se sono piu' delle colonne disponibili si tiene il
//! **massimo** di ogni colonna (mai aliasing: un picco non sparisce).

use core::fmt;

use pictura::Color;
use tabula::Canvas as Cells;

use crate::geom::{CellRect, PxRect};
use crate::target::Target;
use crate::textual;
use crate::theme::Theme;
use crate::widget::{Size, Widget};

/// Il tetto di colonne compatte (buffer di stack, nessuna allocazione).
const MAX_COLS: usize = 256;

/// Una serie storica in una riga.
pub struct Sparkline<'a> {
    /// Campioni dal **piu' vecchio** al **piu' recente**.
    pub samples: &'a [u64],
    /// Fondo scala; `0` = automatico (massimo dei campioni, almeno 1).
    pub max: u64,
    pub color: Color,
    /// Area sotto la curva (di norma il colore spento, `with_alpha`).
    pub area: Option<Color>,
    pub thickness: u32,
}

impl<'a> Sparkline<'a> {
    /// La misura consigliata: una riga, dodici celle (una sparkline piu'
    /// stretta di cosi' non dice niente).
    pub const CELLS: Size = Size::new(12, 1);

    pub fn new(samples: &'a [u64], color: Color) -> Sparkline<'a> {
        Sparkline {
            samples,
            max: 0,
            color,
            area: None,
            thickness: 2,
        }
    }

    /// Fondo scala esplicito (per una percentuale: `1000`).
    pub fn with_max(mut self, max: u64) -> Self {
        self.max = max;
        self
    }

    /// Area sotto la curva (una tinta con alpha).
    pub fn with_area(mut self, area: Color) -> Self {
        self.area = Some(area);
        self
    }

    pub fn with_thickness(mut self, t: u32) -> Self {
        self.thickness = t.max(1);
        self
    }

    fn resolved_max(&self) -> u64 {
        if self.max > 0 {
            self.max
        } else {
            self.samples.iter().copied().max().unwrap_or(0).max(1)
        }
    }

    /// I campioni compattati su `w` colonne: il massimo di ogni colonna.
    /// Ritorna quante colonne ha scritto (0 se non c'e' niente da disegnare).
    fn columns(&self, w: u32, out: &mut [u64]) -> usize {
        let n = self.samples.len();
        if n == 0 || w == 0 {
            return 0;
        }
        let cols = (w as usize).min(out.len()).min(n);
        if cols == n {
            out[..n].copy_from_slice(self.samples);
            return n;
        }
        for (i, slot) in out[..cols].iter_mut().enumerate() {
            let lo = i * n / cols;
            let hi = (((i + 1) * n + cols - 1) / cols).max(lo + 1).min(n);
            *slot = self.samples[lo..hi].iter().copied().max().unwrap_or(0);
        }
        cols
    }

    /// Disegna nel rettangolo `r` (coordinate del target).
    pub fn draw<T: Target + ?Sized>(&self, t: &mut T, r: PxRect) {
        if r.is_empty() || r.w < 2 || r.h < 2 || self.samples.is_empty() {
            return;
        }
        let max = self.resolved_max();
        let mut buf = [0u64; MAX_COLS];
        let n = self.columns(r.w, &mut buf);
        if n == 0 {
            return;
        }
        let h = r.h - 1;
        let x_at = |i: usize| -> u32 {
            if n <= 1 {
                r.x
            } else {
                r.x + (i as u64 * (r.w as u64 - 1) / (n as u64 - 1)) as u32
            }
        };
        let y_at = |v: u64| -> u32 {
            r.y + h - ((v.min(max) as u128 * h as u128) / max as u128) as u32
        };

        if let Some(area) = self.area {
            for i in 0..n {
                let x0 = x_at(i);
                let x1 = if i + 1 < n { x_at(i + 1) } else { r.right() };
                let y = y_at(buf[i]);
                if x1 > x0 && y < r.bottom() {
                    t.fill(PxRect::new(x0, y, x1 - x0, r.bottom() - y), area);
                }
            }
        }
        if n == 1 {
            let p = (x_at(0), y_at(buf[0]));
            t.line(p, p, self.thickness, self.color);
            return;
        }
        for i in 0..n - 1 {
            t.line(
                (x_at(i), y_at(buf[i])),
                (x_at(i + 1), y_at(buf[i + 1])),
                self.thickness,
                self.color,
            );
        }
    }

    /// Il fallback a **testo** (braille): due campioni per cella, quattro righe
    /// di punti.
    pub fn draw_cells(&self, c: &mut Cells, rect: CellRect, _th: &Theme) {
        if rect.is_empty() {
            return;
        }
        textual::spark(
            c,
            rect.col as usize,
            rect.row as usize,
            rect.cols as usize,
            rect.rows as usize,
            self.samples,
            self.resolved_max(),
            self.color,
        );
    }
}

impl Widget for Sparkline<'_> {
    fn cells(&self) -> Size {
        Sparkline::CELLS
    }

    fn draw(&self, t: &mut dyn Target, r: PxRect) {
        Sparkline::draw(self, t, r);
    }

    fn draw_cells(&self, c: &mut Cells, rect: CellRect, th: &Theme) {
        Sparkline::draw_cells(self, c, rect, th);
    }

    fn label(&self, out: &mut dyn fmt::Write) -> fmt::Result {
        write!(
            out,
            "sparkline, {} campioni, ultimo {} su {}",
            self.samples.len(),
            self.samples.last().copied().unwrap_or(0),
            self.resolved_max()
        )
    }
}
