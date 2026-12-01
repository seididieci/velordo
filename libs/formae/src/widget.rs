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
///
/// Nella TUI la card e' una **superficie opaca** (`th.card`): il riempimento
/// copre la pagina (wallpaper). I sotto-elementi (grafico, meter, sparkline)
/// devono disegnarsi **dentro** la cornice (almeno 2 px dai lati), altrimenti
/// il loro `card_patch` cancella il bordo.
pub fn card<T: Target + ?Sized>(t: &mut T, r: PxRect, radius: u32, th: &Theme, focused: bool) {
    if r.is_empty() {
        return;
    }
    t.round(r, radius, th.card);
    t.border(r, 1, th.border_for(focused));
}

/// Posizione del titolo sulla riga del bordo superiore di una card.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TitleAlign {
    /// Titolo a sinistra, subito dopo il bordo sinistro.
    #[default]
    Left,
    /// Titolo centrato tra i bordi laterali.
    Center,
    /// Titolo a destra, prima del bordo destro.
    Right,
}

/// Card con **bordo grafico e titolo sulla stessa riga del bordo superiore**.
///
/// Il bordo e' disegnato a pixel **a metà della cella di confine** (non al
/// limite esterno): c'e' padding esterno (mezza cella) e interno (mezza
/// cella). Il titolo sta nella **cella 2** e il valore a destra; la linea
/// superiore e' disegnata **in segmenti**, con un buco che va da mezza cella
/// prima del testo a mezza cella dopo: la linea non tocca mai i glifi.
///
/// Geometria: bordo sinistro a `c + cell_w/2`, bordo superiore a
/// `r.y + 1.5*cell_h - 2` (centro della cella 1, 2 px in alto per centrare
/// il glifo), titolo a `(c + 2*cell_w, r.y + cell_h)`, contenuto dal rect
/// interno (cella 2 in giu').
pub fn card_frame<T: Target + ?Sized>(
    t: &mut T,
    r: PxRect,
    title: &str,
    value: Option<&str>,
    align: TitleAlign,
    th: &Theme,
    focused: bool,
) -> PxRect {
    if r.is_empty() {
        return r;
    }
    let border = th.border_for(focused);
    let (cell_w, cell_h) = t.grid();
    let hw = cell_w.max(1) / 2; // mezza cella (5 px con cella 10)
    let hh = cell_h.max(1) / 2; // mezza cella (11 px con cella 22)

    let c = r.x;
    let rr = r.y;
    let ww = r.w;
    let hh_all = r.h;

    // Geometria della cornice: a metà della cella di confine.
    let bx0 = c.saturating_add(hw); // bordo sinistro
    let bx1 = c.saturating_add(ww).saturating_sub(hw); // bordo destro (escluso)
    let by0 = rr.saturating_add(cell_h).saturating_add(hh); // centro della cella 1
    let by0_top = by0.saturating_sub(2); // 2 px in alto: centro visivo del glifo
    let by1 = rr.saturating_add(hh_all).saturating_sub(hh); // bordo inferiore
    if bx1 <= bx0 + 2 || by1 <= by0_top + 2 {
        return r;
    }

    // Riempimento opaco **solo dentro** il bordo (fuori resta pagina).
    t.fill(PxRect::new(bx0, by0_top, bx1 - bx0, by1 - by0_top), th.card);

    // Titolo nella cella 2 (c'e' una cella di linea prima), valore a destra.
    let title_row_y = rr.saturating_add(cell_h); // riga 1
    let (tw, _) = t.measure(title, th.pen(th.text));
    let title_x = match align {
        TitleAlign::Left => c.saturating_add(cell_w.saturating_mul(2)),
        TitleAlign::Center => c.saturating_add(ww.saturating_sub(tw) / 2),
        TitleAlign::Right => c.saturating_add(ww.saturating_sub(tw.saturating_add(cell_w.saturating_mul(2)))),
    };

    // Buco del titolo: **una cella** di margine prima e dopo il testo.
    let margin = cell_w.max(1);
    let mut holes: [(u32, u32); 2] = [(0, 0), (0, 0)];
    let mut n_holes = 0usize;
    let t0 = title_x.saturating_sub(margin).max(bx0);
    let t1 = title_x.saturating_add(tw).saturating_add(margin).min(bx1);
    if t1 > t0 {
        holes[n_holes] = (t0, t1);
        n_holes += 1;
    }

    // Valore a destra, con il suo buco (stesso margine di una cella).
    if let Some(v) = value {
        let (vw, _) = t.measure(v, th.pen(th.text));
        // Due celle dal bordo destro: il buco (una cella) e il tratto di linea
        // che chiude l'angolo (mezza cella) ci stanno entrambi.
        let vx = c.saturating_add(
            ww.saturating_sub(cell_w.saturating_mul(2).saturating_add(vw)),
        );
        if vx > title_x + tw {
            let v0 = vx.saturating_sub(margin).max(bx0);
            // Il buco non arriva al bordo: resta mezza cella di linea che
            // chiude l'angolo in alto a destra (simmetrica a sinistra).
            let v1 = vx
                .saturating_add(vw)
                .saturating_add(margin)
                .min(bx1.saturating_sub(hw));
            if v1 > v0 {
                holes[n_holes] = (v0, v1);
                n_holes += 1;
            }
            t.text(vx, title_row_y, v, th.pen(th.text));
        }
    }

    // Bordo superiore: linea in segmenti, con i buchi di titolo e valore.
    hline_holes(t, bx0, bx1, by0_top, &mut holes[..n_holes], border);
    // Bordo inferiore e laterali: i laterali partono dall'angolo superiore e
    // arrivano all'angolo inferiore (by1-1), cosi' la cornice e' **chiusa**.
    t.fill(PxRect::new(bx0, by1.saturating_sub(1), bx1 - bx0, 1), border); // sotto
    let side_h = by1.saturating_sub(by0_top);
    t.fill(PxRect::new(bx0, by0_top, 1, side_h), border); // sinistra
    t.fill(PxRect::new(bx1.saturating_sub(1), by0_top, 1, side_h), border); // destra

    t.text(title_x, title_row_y, title, th.pen(th.text));

    // Rect interno per il contenuto: parte dalla cella 2 (sotto la riga del
    // titolo), dentro i bordi laterali, e finisce mezza cella sopra il bordo
    // inferiore.
    PxRect::new(
        bx0.saturating_add(hw),
        rr.saturating_add(cell_h.saturating_mul(2)),
        (bx1 - bx0).saturating_sub(2 * hw),
        (by1 - by0_top).saturating_sub(cell_h).saturating_sub(hh),
    )
}

/// Linea orizzontale di 1 px da `x0` a `x1`, saltando gli intervalli `holes`.
/// I buchi vengono ordinati e la linea e' disegnata nei tratti rimanenti.
fn hline_holes<T: Target + ?Sized>(
    t: &mut T,
    x0: u32,
    x1: u32,
    y: u32,
    holes: &mut [(u32, u32)],
    c: pictura::Color,
) {
    if x1 <= x0 {
        return;
    }
    holes.sort_unstable_by_key(|h| h.0);
    let mut x = x0;
    for &(h0, h1) in holes.iter() {
        if h1 <= x {
            continue;
        }
        if h0 > x {
            let seg = h0.min(x1).saturating_sub(x);
            if seg > 0 {
                t.fill(PxRect::new(x, y, seg, 1), c);
            }
        }
        x = x.max(h1);
        if x >= x1 {
            break;
        }
    }
    if x < x1 {
        t.fill(PxRect::new(x, y, x1 - x, 1), c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;
    use pictura::Color;
    use tabula::Style;

    #[test]
    fn misura_in_celle() {
        let s = Size::new(37, 5);
        assert!(!s.is_empty());
        let r = s.at(4, 2);
        assert_eq!((r.col, r.row, r.cols, r.rows), (4, 2, 37, 5));
        assert_eq!(r.right(), 41);
        assert!(Size::default().is_empty());
    }

    #[test]
    fn card_frame_ritorna_rect_interno() {
        use crate::target::Target;
        use crate::geom::PxRect;

        struct MockTarget {
            pub filled: Vec<PxRect>,
        }

        impl Target for MockTarget {
            fn grid(&self) -> (u32, u32) {
                (10, 22)
            }
            fn size_px(&self) -> (u32, u32) {
                (100, 100)
            }
            fn measure(&self, _s: &str, _st: tabula::Style) -> (u32, u32) {
                (0, 0)
            }
            fn text(&mut self, _x: u32, _y: u32, _s: &str, _st: tabula::Style) -> u32 {
                0
            }
            fn fill(&mut self, r: PxRect, _c: Color) {
                self.filled.push(r);
            }
            fn border(&mut self, _r: PxRect, _t: u32, _c: Color) {}
            fn vgradient(&mut self, _r: PxRect, _top: Color, _bottom: Color) {}
            fn round(&mut self, _r: PxRect, _radius: u32, _c: Color) {}
            fn bar(&mut self, _r: PxRect, _p: u32, _bg: Color, _fg: Color) {}
            fn line(&mut self, _a: (u32, u32), _b: (u32, u32), _t: u32, _c: Color) {}
            fn arc(
                &mut self,
                _center: (u32, u32),
                _radius: u32,
                _thickness: u32,
                _from: u32,
                _to: u32,
                _c: Color,
            ) {
            }
        }

        let th = Theme::GTUI;
        let mut t = MockTarget { filled: Vec::new() };
        let r = PxRect::new(10, 10, 100, 200);
        let inner = card_frame(&mut t, r, "CPU", Some("0.0%"), TitleAlign::Left, &th, false);

        // Con cella 10x22: bordo sinistro a r.x+5, bordo superiore a
        // r.y+33-2 (centro cella 1, 2 px in alto). Il contenuto parte dalla
        // cella 2 (r.y+44) e sta dentro i bordi laterali.
        assert_eq!(inner.x, r.x + 10);
        assert_eq!(inner.y, r.y + 44);
        assert_eq!(inner.w, r.w.saturating_sub(20));
        assert_eq!(inner.h, 125);
        // Il riempimento opaco e' il rettangolo **dentro** il bordo (non r):
        // metà cella per lato, bordo superiore 2 px sopra il centro cella 1.
        let fill = PxRect::new(15, 41, 90, 158);
        assert!(
            t.filled.iter().any(|rr| *rr == fill),
            "riempimento interno al bordo mancante: {:?}",
            t.filled
        );
    }

    #[test]
    fn card_frame_titolo_centrato_si_centra() {
        use crate::target::Target;
        use crate::geom::PxRect;

        struct MockTarget {
            pub title_x: Option<u32>,
        }

        impl Target for MockTarget {
            fn grid(&self) -> (u32, u32) {
                (10, 22)
            }
            fn size_px(&self) -> (u32, u32) {
                (100, 100)
            }
            fn measure(&self, _s: &str, _st: tabula::Style) -> (u32, u32) {
                (20, 0) // titolo largo 20px
            }
            fn text(&mut self, x: u32, _y: u32, _s: &str, _st: tabula::Style) -> u32 {
                self.title_x = Some(x);
                0
            }
            fn fill(&mut self, _r: PxRect, _c: Color) {}
            fn border(&mut self, _r: PxRect, _t: u32, _c: Color) {}
            fn vgradient(&mut self, _r: PxRect, _top: Color, _bottom: Color) {}
            fn round(&mut self, _r: PxRect, _radius: u32, _c: Color) {}
            fn bar(&mut self, _r: PxRect, _p: u32, _bg: Color, _fg: Color) {}
            fn line(&mut self, _a: (u32, u32), _b: (u32, u32), _t: u32, _c: Color) {}
            fn arc(
                &mut self,
                _center: (u32, u32),
                _radius: u32,
                _thickness: u32,
                _from: u32,
                _to: u32,
                _c: Color,
            ) {
            }
        }

        let th = Theme::GTUI;
        let r = PxRect::new(0, 0, 100, 100);

        // Left: titolo nella cella 2 (20px, una cella di linea prima).
        let mut t = MockTarget { title_x: None };
        card_frame(&mut t, r, "CPU", None, TitleAlign::Left, &th, false);
        assert_eq!(t.title_x, Some(20));

        // Center: titolo centrato (100 - 20) / 2 = 40.
        let mut t = MockTarget { title_x: None };
        card_frame(&mut t, r, "CPU", None, TitleAlign::Center, &th, false);
        assert_eq!(t.title_x, Some(40));

        // Right: titolo a due celle dal bordo destro (100 - 20 - 20 = 60).
        let mut t = MockTarget { title_x: None };
        card_frame(&mut t, r, "CPU", None, TitleAlign::Right, &th, false);
        assert_eq!(t.title_x, Some(60));
    }
}
