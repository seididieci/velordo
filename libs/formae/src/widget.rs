//! Il **contratto comune** dei componenti (ADR-0106): la misura in celle, il
//! disegno a pixel *e* il fallback a testo, l'etichetta per lo screen reader e
//! il bordo di focus.
//!
//! Ogni widget della libreria sa fare le stesse quattro cose, cosi' un'app li
//! compone senza sapere quale ha davanti:
//!
//! - [`Widget::cells`] — quanto spazio vuole, **in celle** (il layout delle app
//!   di terminale e' in celle);
//! - [`Widget::draw`] — i **pixel** (la toppa), nella GUI la stessa funzione
//!   disegna la superficie della finestra;
//! - [`Widget::draw_cells`] — il **fallback a testo** (blocchi, braille, colore
//!   di cella): una tabella, un terminale senza toppe, una cella sola;
//! - [`Widget::label`] — la descrizione che accompagna la toppa (alt-text) e
//!   che uno screen reader puo' leggere: **il colore non e' mai l'unica
//!   informazione**.

use core::fmt;

use tabula::Canvas as Cells;

use crate::geom::{CellRect, PxRect};
use crate::target::Target;
use crate::theme::Theme;

/// La misura di un componente, in **celle**.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

impl Size {
    pub const fn new(cols: u16, rows: u16) -> Size {
        Size { cols, rows }
    }

    pub const fn is_empty(&self) -> bool {
        self.cols == 0 || self.rows == 0
    }

    /// Il rettangolo in celle di questo componente messo in `(col, row)`.
    pub const fn at(&self, col: u16, row: u16) -> CellRect {
        CellRect::new(col, row, self.cols, self.rows)
    }
}

/// Un componente disegnabile.
///
/// `draw` prende `&mut dyn Target` (non un generico): cosi' il trait resta
/// **dyn compatible** e un'app puo' tenere un elenco di widget (`Vec<Box<dyn
/// Widget>>`) senza sapere quali sono. I metodi `draw` inerenti dei singoli
/// componenti restano generici, per chi non ha bisogno dell'oggetto.
pub trait Widget {
    /// La misura consigliata, in celle (minima: sotto, il componente degrada o
    /// non disegna).
    fn cells(&self) -> Size;

    /// Disegna a **pixel** nel rettangolo `r` (coordinate del target).
    fn draw(&self, t: &mut dyn Target, r: PxRect);

    /// Il **fallback a testo** dentro `rect`, con i colori del tema.
    fn draw_cells(&self, c: &mut Cells, rect: CellRect, th: &Theme);

    /// La descrizione del contenuto (alt-text, screen reader).
    fn label(&self, out: &mut dyn fmt::Write) -> fmt::Result;
}

/// Una card: superficie arrotondata del tema + bordo (accento in **focus**).
///
/// Il focus e' un **segnale condiviso** (bordo), non un colore inventato dal
/// widget; chi disegna aggiunge il cursore o l'etichetta che vuole.
pub fn card<T: Target + ?Sized>(t: &mut T, r: PxRect, radius: u32, th: &Theme, focused: bool) {
    if r.is_empty() {
        return;
    }
    t.round(r, radius, th.card);
    t.border(r, 1, th.border_for(focused));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn misura_in_celle() {
        let s = Size::new(37, 5);
        assert!(!s.is_empty());
        let r = s.at(4, 2);
        assert_eq!((r.col, r.row, r.cols, r.rows), (4, 2, 37, 5));
        assert_eq!(r.right(), 41);
        assert!(Size::default().is_empty());
    }
}
