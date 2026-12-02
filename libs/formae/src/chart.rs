//! `Chart` — il grafico a **area** (o a linea, o a barre) con griglia e linea
//! di base.
//!
//! La parte che nessuno vuole riscrivere: una serie di campioni diventa
//! un'area sfumata (dall'accento secondario al trasparente) piu' una linea
//! spessa 2 px che resta leggibile anche a celle, su una griglia discreta e
//! una base tratteggiata. Le primitive sono del [`Target`], il componente non
//! sa se sta disegnando in una toppa della TUI o in una finestra grafica.

use core::fmt;

use pictura::{with_alpha, Color};
use tabula::Canvas as Cells;

use crate::geom::{CellRect, PxRect};
use crate::target::Target;
use crate::textual;
use crate::theme::Theme;
use crate::widget::{Size, Widget};

/// Come si disegna la serie.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Area sfumata sotto la linea (il default, come la reference).
    Area,
    /// Solo la linea.
    Line,
    /// Una colonna per campione.
    Bar,
}

/// Un grafico a serie temporale.
pub struct Chart<'a> {
    /// Campioni dal **piu' vecchio** al **piu' recente**.
    pub samples: &'a [u64],
    /// Il fondo scala; `0` = automatico (massimo dei campioni, almeno 1).
    pub max: u64,
    /// Colore della linea.
    pub accent: Color,
    /// Il colore dell'area in cima (di norma l'accento secondario al 25%).
    pub area_top: Color,
    /// Il colore dell'area in fondo (di norma trasparente).
    pub area_bottom: Color,
    pub mode: Mode,
    pub thickness: u32,
    /// Griglia orizzontale sui quarti, in questo colore (`None` = nessuna).
    pub grid: Option<Color>,
    /// Linea di base tratteggiata a meta' altezza (`None` = nessuna).
    pub baseline: Option<Color>,
    /// Bordo tratteggiato attorno al rettangolo (`None` = nessuno).
    pub border_dashed: Option<Color>,
    /// Griglia verticale sui quarti (`None` = nessuna).
    pub grid_vertical: Option<Color>,
    /// Numero di divisioni della griglia verticale (default 4 = quarti).
    pub grid_vertical_count: u32,
    /// Alone sotto la linea (3 px con alpha). Spento di default: la reference
    /// non ce l'ha e a celle si perde.
    pub glow: bool,
}

impl<'a> Chart<'a> {
    /// La misura consigliata: 37×5 celle (la card della reference). Sotto 2 px
    /// per lato non c'e' niente da disegnare e il componente non scrive.
    pub const CELLS: Size = Size::new(37, 5);

    /// Un grafico ad **area** con l'area derivata dall'accento.
    pub fn new(samples: &'a [u64], accent: Color) -> Chart<'a> {
        Chart {
            samples,
            max: 0,
            accent,
            area_top: with_alpha(accent, 0x40),
            area_bottom: 0,
            mode: Mode::Area,
            thickness: 2,
            grid: None,
            baseline: None,
            border_dashed: None,
            grid_vertical: None,
            grid_vertical_count: 4,
            glow: false,
        }
    }

    /// Un grafico pronto per una card: area dell'accento **secondario** al 25%,
    /// linea dell'accento, griglia sui quarti, base tratteggiata a meta'.
    pub fn card(samples: &'a [u64], th: &Theme) -> Chart<'a> {
        Chart::new(samples, th.accent)
            .with_area(th.area_top(), th.area_bottom())
            .with_grid(th.grid)
            .with_baseline(th.border)
    }

    /// Fondo scala esplicito (per una percentuale: `1000`).
    pub fn with_max(mut self, max: u64) -> Self {
        self.max = max;
        self
    }

    pub fn with_mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// I due colori dell'area (tinta in cima, trasparente in fondo).
    pub fn with_area(mut self, top: Color, bottom: Color) -> Self {
        self.area_top = top;
        self.area_bottom = bottom;
        self
    }

    pub fn with_thickness(mut self, t: u32) -> Self {
        self.thickness = t.max(1);
        self
    }

    /// Griglia orizzontale sui quarti.
    pub fn with_grid(mut self, color: Color) -> Self {
        self.grid = Some(color);
        self
    }

    /// Linea di base tratteggiata a meta' altezza.
    pub fn with_baseline(mut self, color: Color) -> Self {
        self.baseline = Some(color);
        self
    }

    /// Bordo tratteggiato attorno al rettangolo.
    pub fn with_border_dashed(mut self, color: Color) -> Self {
        self.border_dashed = Some(color);
        self
    }

    /// Griglia verticale sui quarti.
    pub fn with_grid_vertical(mut self, color: Color) -> Self {
        self.grid_vertical = Some(color);
        self
    }

    /// Numero di divisioni della griglia verticale (default 4 = quarti).
    pub fn with_grid_vertical_count(mut self, n: u32) -> Self {
        self.grid_vertical_count = n.max(2);
        self
    }

    pub fn with_glow(mut self, on: bool) -> Self {
        self.glow = on;
        self
    }

    fn resolved_max(&self) -> u64 {
        if self.max > 0 {
            self.max
        } else {
            self.samples.iter().copied().max().unwrap_or(0).max(1)
        }
    }

    /// Disegna nel rettangolo `r` (coordinate del target).
    pub fn draw<T: Target + ?Sized>(&self, t: &mut T, r: PxRect) {
        if r.is_empty() || r.w < 2 || r.h < 2 || self.samples.is_empty() {
            return;
        }
        let n = self.samples.len();
        let max = self.resolved_max();
        // Sotto la serie: griglia sui quarti, poi la base tratteggiata.
        if let Some(c) = self.grid {
            for k in 1..4u32 {
                dashed(t, r.x, r.y + r.h * k / 4, r.w, c);
            }
        }
        if let Some(c) = self.baseline {
            dashed(t, r.x, r.y + r.h / 2, r.w, c);
        }

        // Bordo tratteggiato attorno al rettangolo.
        if let Some(c) = self.border_dashed {
            dashed(t, r.x, r.y, r.w, c);
            dashed(t, r.x, r.bottom().saturating_sub(1), r.w, c);
            dashed_v(t, r.x, r.y, r.h, c);
            dashed_v(t, r.right().saturating_sub(1), r.y, r.h, c);
        }

        // Griglia verticale sui quarti (o su N divisioni).
        if let Some(c) = self.grid_vertical {
            for k in 1..self.grid_vertical_count {
                dashed_v(t, r.x + r.w * k / self.grid_vertical_count, r.y, r.h, c);
            }
        }

        let h = r.h - 1;
        let x_at = |i: usize| -> u32 {
            if n <= 1 {
                r.right() - 1
            } else {
                r.x + (i as u64 * (r.w as u64 - 1) / (n as u64 - 1)) as u32
            }
        };
        let y_at = |v: u64| -> u32 {
            r.y + h - ((v.min(max) as u128 * h as u128) / max as u128) as u32
        };

        match self.mode {
            Mode::Bar => {
                let bw = (r.w / n as u32).saturating_sub(1).max(1);
                for i in 0..n {
                    let x = r.x + (i as u32 * r.w / n as u32);
                    let y = y_at(self.samples[i]);
                    let w = bw.min(r.right().saturating_sub(x));
                    if w > 0 && y < r.bottom() {
                        t.fill(PxRect::new(x, y, w, r.bottom() - y), self.accent);
                    }
                }
            }
            Mode::Line | Mode::Area => {
                if self.mode == Mode::Area {
                    // Una colonna per volta, dal punto della curva al fondo: il
                    // gradiente riparte dalla curva, cosi' il colore e' denso
                    // sotto la linea e sparisce in basso.
                    for i in 0..n {
                        let x0 = x_at(i);
                        let x1 = if i + 1 < n { x_at(i + 1) } else { r.right() };
                        let y0 = y_at(self.samples[i]);
                        let y1 = if i + 1 < n {
                            y_at(self.samples[i + 1])
                        } else {
                            y0
                        };
                        let span = x1.saturating_sub(x0).max(1);
                        for k in 0..span {
                            let x = x0 + k;
                            if x >= r.right() {
                                break;
                            }
                            let dy = (y1 as i64 - y0 as i64) * k as i64 / span as i64;
                            let top = (y0 as i64 + dy).max(r.y as i64) as u32;
                            if top < r.bottom() {
                                t.vgradient(
                                    PxRect::new(x, top, 1, r.bottom() - top),
                                    self.area_top,
                                    self.area_bottom,
                                );
                            }
                        }
                    }
                }
                if self.glow && pictura::alpha(self.accent) == 0xFF {
                    let glow = with_alpha(self.accent, 0x40);
                    for i in 0..n.saturating_sub(1) {
                        t.line(
                            (x_at(i), y_at(self.samples[i])),
                            (x_at(i + 1), y_at(self.samples[i + 1])),
                            3,
                            glow,
                        );
                    }
                }
                for i in 0..n.saturating_sub(1) {
                    t.line(
                        (x_at(i), y_at(self.samples[i])),
                        (x_at(i + 1), y_at(self.samples[i + 1])),
                        self.thickness,
                        self.accent,
                    );
                }
            }
        }
    }

    /// Il fallback a **testo**: sparkline in braille sulle righe del rect.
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
            self.accent,
        );
    }
}

/// Linea orizzontale **tratteggiata** (2 px pieni, 4 vuoti): la griglia e la
/// base non devono competere con la serie.
fn dashed<T: Target + ?Sized>(t: &mut T, x: u32, y: u32, w: u32, c: Color) {
    let mut i = 0;
    while i < w {
        let seg = (w - i).min(2);
        t.fill(PxRect::new(x + i, y, seg, 1), c);
        i += 6;
    }
}

/// Linea verticale **tratteggiata** (2 px pieni, 4 vuoti).
fn dashed_v<T: Target + ?Sized>(t: &mut T, x: u32, y: u32, h: u32, c: Color) {
    let mut i = 0;
    while i < h {
        let seg = (h - i).min(2);
        t.fill(PxRect::new(x, y + i, 1, seg), c);
        i += 6;
    }
}

impl Widget for Chart<'_> {
    fn cells(&self) -> Size {
        Chart::CELLS
    }

    fn draw(&self, t: &mut dyn Target, r: PxRect) {
        Chart::draw(self, t, r);
    }

    fn draw_cells(&self, c: &mut Cells, rect: CellRect, th: &Theme) {
        Chart::draw_cells(self, c, rect, th);
    }

    fn label(&self, out: &mut dyn fmt::Write) -> fmt::Result {
        write!(
            out,
            "grafico, {} campioni, ultimo {}, massimo {}",
            self.samples.len(),
            self.samples.last().copied().unwrap_or(0),
            self.resolved_max()
        )
    }
}
