//! `formae` — componenti di **disegno** condivisi fra la TUI e la futura GUI
//! (ADR-0097, ADR-0099, ADR-0106). Il primo consumatore e' il monitor di
//! sistema.
//!
//! Non e' un toolkit: niente albero di widget, niente event loop, niente
//! invalidazione. Un componente e' una funzione `draw(&mut Target, &stato)`; lo
//! stato (storia, selezione, ordinamento) lo possiede l'app, e il frame lo
//! compone l'app.
//!
//! ## Il confine
//!
//! - **Layout in celle, disegno in pixel.** Un'app di terminale ragiona in
//!   celle e converte (`CellRect::px`); un componente riceve un [`PxRect`].
//! - **Il testo lo misura il target.** Un widget chiede [`Target::measure`] e
//!   scrive a una x in pixel: nella TUI `measure` e' `caratteri × cella` e
//!   `snap_x` arrotonda alla cella; in una GUI con font proporzionale e'
//!   la misura vera, e il widget non cambia.
//! - **Il frame e' dell'app.** [`Frame`] produce le toppe (pixel) e il
//!   differenziale delle celle; l'IPC resta dell'app.
//! - **Ogni componente ha un contratto** ([`Widget`]): misura in celle, disegno
//!   a pixel, **fallback a testo** (blocchi/braille) e alt-text. I colori
//!   arrivano solo dal [`Theme`].
//!
//! Niente `civis`: si prova sull'host (unit test), come `pictura`/`tabula`.

#![no_std]

extern crate alloc;

pub mod bar;
pub mod chart;
pub mod fmt;
pub mod frame;
pub mod gauge;
pub mod geom;
pub mod heatstrip;
pub mod history;
pub mod meter;
pub mod sparkline;
pub mod target;
pub mod textual;
pub mod theme;
pub mod widget;

pub use bar::Bar;
pub use chart::{Chart, Mode};
pub use frame::{Frame, Patch, PatchTarget};
pub use gauge::Gauge;
pub use geom::{CellRect, Metrics, PxRect};
pub use heatstrip::Heatstrip;
pub use history::History;
pub use meter::{Meter, Segment};
pub use sparkline::Sparkline;
pub use target::Target;
pub use theme::{cell_color, Ramp, Theme};
pub use widget::{card, card_frame, Size, TitleAlign, Widget};

/// Lo stile del testo di una cella (rimando: `tabula`), cosi' un componente
/// non inventa un secondo tipo di colore.
pub use tabula::Style;
/// La tela a **celle** (il fallback a testo): rimando a `tabula`.
pub use tabula::Canvas as Cells;
/// I colori delle primitive sono quelli di `pictura` (`0xAARRGGBB`).
pub use pictura::Color;

/// Tutto cio' che serve a un'app per disegnare una dashboard.
pub mod prelude {
    pub use crate::bar::Bar;
    pub use crate::chart::{Chart, Mode};
    pub use crate::fmt;
    pub use crate::frame::{Frame, Patch, PatchTarget};
    pub use crate::gauge::Gauge;
    pub use crate::geom::{CellRect, Metrics, PxRect};
    pub use crate::heatstrip::Heatstrip;
    pub use crate::history::History;
    pub use crate::meter::{Meter, Segment};
    pub use crate::sparkline::Sparkline;
    pub use crate::target::Target;
    pub use crate::textual;
    pub use crate::theme::{cell_color, Ramp, Theme};
    pub use crate::widget::{card, card_frame, Size, TitleAlign, Widget};
    pub use crate::{Cells, Color, Style};
}
