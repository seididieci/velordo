//! Il **fallback a testo** del contratto comune (ADR-0106): quando una cella
//! non puo' mostrare pixel — una riga di tabella, un terminale senza toppe,
//! una cella sola — un componente si disegna con i caratteri.
//!
//! Due alfabeti, scelti perche' il font li ha davvero (Maple Mono NF):
//!
//! - **blocchi** `▏▎▍▌▋▊▉█` per meter e barre: un carattere per cella, la
//!   frazione parziale in ottavi;
//! - **braille** `U+2800..28FF` per sparkline e grafici: una cella porta
//!   **due** colonne di campioni su **quattro** righe di punti.
//!
//! Tutto qui e' puro (niente `Target`, solo celle) e testato sull'host.

use pictura::Color;
use tabula::{Canvas as Cells, Style};

use crate::theme::{cell_color, Ramp};

/// I blocchi parziali (1/8 .. 8/8 di cella) piu' lo spazio.
pub const BLOCKS: [char; 9] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];

/// I punti braille: 4 righe per colonna, dal **basso** verso l'alto.
/// Sinistra = punti 7,3,2,1; destra = 8,6,5,4.
const DOTS_LEFT: [u8; 4] = [0x40, 0x04, 0x02, 0x01];
const DOTS_RIGHT: [u8; 4] = [0x80, 0x20, 0x10, 0x08];

/// Il carattere di un riempimento parziale in **ottavi** (0..=8).
pub fn block(eighths: u32) -> char {
    BLOCKS[eighths.min(8) as usize]
}

/// I bit braille per `filled` punti (0..=4) contati dal basso, nella colonna
/// sinistra o destra della cella.
pub fn braille_bits(filled: usize, right: bool) -> u8 {
    let dots = if right { &DOTS_RIGHT } else { &DOTS_LEFT };
    let mut b = 0u8;
    for k in 0..filled.min(4) {
        b |= dots[k];
    }
    b
}

/// Scrive `s` da `(col, row)` **entro `width` celle** (troncato, mai oltre il
/// bordo del componente) e ritorna le celle occupate.
pub fn text(c: &mut Cells, col: usize, row: usize, width: usize, s: &str, st: Style) -> usize {
    let mut c_col = col;
    for ch in s.chars() {
        if c_col >= col + width {
            break;
        }
        c.set_styled(c_col, row, ch, st);
        c_col += 1;
    }
    c_col.saturating_sub(col)
}

/// Scrive `s` **centrato** in una riga di `width` celle.
pub fn centered(c: &mut Cells, col: usize, row: usize, width: usize, s: &str, st: Style) -> usize {
    let len = s.chars().count();
    let off = width.saturating_sub(len) / 2;
    text(c, col + off, row, width.saturating_sub(off), s, st)
}

/// Il campione `i` di `cells` celle: il **massimo** dell'intervallo mappato,
/// cosi' un grafico con piu' campioni che colonne non fa aliasing.
fn sample_for(values: &[u64], n: usize, i: usize, cells: usize) -> u64 {
    let lo = (i * n) / cells;
    let hi = (((i + 1) * n + cells - 1) / cells).max(lo + 1).min(n);
    values[lo..hi].iter().copied().max().unwrap_or(0)
}

/// Un meter a celle: `permille` di `width` celle, `fg` sul fondo `track`.
pub fn meter(
    c: &mut Cells,
    col: usize,
    row: usize,
    width: usize,
    permille: u32,
    track: Color,
    fill: Color,
) {
    meter_segments(c, col, row, width, &[(permille.min(1000) as u64, fill)], 1000, track);
}

/// Come [`meter`], ma **senza** traccia: solo l'inchiostro.
///
/// E' la barra a blocchi dentro una riga di testo (la tabella del monitor):
/// li' il fondo deve restare quello della riga (selezione compresa), e una
/// traccia colorata per ogni riga sarebbe una fascia piena.
pub fn progress(
    c: &mut Cells,
    col: usize,
    row: usize,
    width: usize,
    permille: u32,
    fill: Color,
) {
    if width == 0 {
        return;
    }
    let w = width as u64;
    let p = permille.min(1000) as u64;
    let st = Style::new(cell_color(fill), Style::DEFAULT.bg);
    for i in 0..width {
        let lo = (i as u64) * 1000 / w;
        let hi = (((i as u64 + 1) * 1000).max(lo + 1)) / w;
        let span = (hi - lo).max(1);
        let filled = p.clamp(lo, hi) - lo;
        let eighths = ((filled * 8) / span) as u32;
        if eighths > 0 {
            c.set_styled(col + i, row, block(eighths), st);
        }
    }
}

/// Un meter a **segmenti** (il `Meter` a celle): ogni cella prende il colore
/// del segmento che la occupa di piu' e il blocco parziale della frazione
/// piena.
pub fn meter_segments(
    c: &mut Cells,
    col: usize,
    row: usize,
    width: usize,
    segments: &[(u64, Color)],
    max: u64,
    track: Color,
) {
    if width == 0 || segments.is_empty() {
        return;
    }
    let w = width as u64;
    let max = if max > 0 {
        max
    } else {
        segments.iter().map(|s| s.0).sum::<u64>().max(1)
    };
    let track_cell = cell_color(track);
    // Il totale riempito, in permille (l'ultimo segmento puo' sbordare).
    let total: u64 = segments.iter().map(|s| s.0.min(max)).sum();
    let total_p = (total.min(max) * 1000) / max.max(1);
    for i in 0..width {
        let lo = (i as u64) * 1000 / w;
        let hi = ((i as u64 + 1) * 1000).max(lo + 1) / w;
        let span = (hi - lo).max(1);
        // Colore: il segmento con la maggiore sovrapposizione con la cella.
        let mut acc: u64 = 0;
        let mut best: u64 = 0;
        let mut fg = track;
        for &(v, cc) in segments {
            let end = acc + v.min(max) * 1000 / max;
            let overlap = hi.min(end).saturating_sub(lo.max(acc));
            if overlap > best {
                best = overlap;
                fg = cc;
            }
            acc = end;
        }
        let filled = total_p.clamp(lo, hi) - lo;
        let eighths = ((filled * 8) / span) as u32;
        c.set_styled(
            col + i,
            row,
            block(eighths),
            Style::new(cell_color(fg), track_cell),
        );
    }
}

/// Una sparkline a celle: `width × height` celle, **due** colonne di campioni
/// per cella e quattro righe di punti (braille).
pub fn spark(
    c: &mut Cells,
    col: usize,
    row: usize,
    width: usize,
    height: usize,
    values: &[u64],
    max: u64,
    color: Color,
) {
    if width == 0 || height == 0 || values.is_empty() {
        return;
    }
    let n = values.len();
    let max = if max > 0 {
        max
    } else {
        values.iter().copied().max().unwrap_or(0).max(1)
    };
    let cols = width * 2;
    let rows = height * 4;
    let st = Style::new(cell_color(color), Style::DEFAULT.bg);
    for cx in 0..width {
        for cy in 0..height {
            let mut bits = 0u8;
            for s in 0..2 {
                let v = sample_for(values, n, cx * 2 + s, cols);
                let level = ((v.min(max) * rows as u64) / max) as usize;
                // Punti che cadono **dentro questa cella** (contati dal basso):
                // le righe di punti sotto la cella sono `(height - cy - 1) * 4`.
                let below = (height - cy - 1) * 4;
                let filled = level.saturating_sub(below).min(4);
                bits |= braille_bits(filled, s == 1);
            }
            if bits != 0 {
                if let Some(ch) = char::from_u32(0x2800 + bits as u32) {
                    c.set_styled(col + cx, row + cy, ch, st);
                }
            }
        }
    }
}

/// Una striscia di calore a celle: `█` colorato dalla rampa, una cella per
/// valore (col massimo per cella se i valori sono di piu').
pub fn strip(
    c: &mut Cells,
    col: usize,
    row: usize,
    width: usize,
    values: &[u64],
    max: u64,
    ramp: &Ramp,
) {
    if width == 0 || values.is_empty() {
        return;
    }
    let n = values.len();
    let cells = n.min(width);
    let max = if max > 0 {
        max
    } else {
        values.iter().copied().max().unwrap_or(0).max(1)
    };
    for i in 0..cells {
        let v = sample_for(values, n, i, cells);
        let p = ((v.min(max) * 1000) / max) as u32;
        c.set_styled(
            col + i,
            row,
            '█',
            Style::new(cell_color(ramp.at(p)), Style::DEFAULT.bg),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pictura::rgb;

    const FG: u32 = 0x1122_33FF; // colore di cella (0xRRGGBBAA)

    fn canvas(cols: usize, rows: usize) -> Cells {
        Cells::new(cols, rows)
    }

    #[test]
    fn blocchi_in_ottavi() {
        assert_eq!(block(0), ' ');
        assert_eq!(block(4), '▌');
        assert_eq!(block(8), '█');
        assert_eq!(block(99), '█', "fuori scala: pieno, mai panico");
    }

    #[test]
    fn meter_pieno_vuoto_e_meta() {
        let mut c = canvas(10, 1);
        meter(&mut c, 0, 0, 10, 1000, rgb(1, 1, 1), rgb(2, 2, 2));
        for i in 0..10 {
            assert_eq!(c.cell(i, 0), '█', "cella {}", i);
        }
        let mut d = canvas(10, 1);
        meter(&mut d, 0, 0, 10, 0, rgb(1, 1, 1), rgb(2, 2, 2));
        for i in 0..10 {
            assert_eq!(d.cell(i, 0), ' ', "cella {}", i);
        }
        let mut e = canvas(10, 1);
        meter(&mut e, 0, 0, 10, 500, rgb(1, 1, 1), rgb(2, 2, 2));
        for i in 0..5 {
            assert_eq!(e.cell(i, 0), '█');
        }
        for i in 5..10 {
            assert_eq!(e.cell(i, 0), ' ');
        }
    }

    #[test]
    fn meter_a_segmenti_colora_per_cella() {
        let a = rgb(0x5B, 0x7C, 0xFF);
        let b = rgb(0x8B, 0x5C, 0xF6);
        let mut c = canvas(10, 1);
        meter_segments(
            &mut c,
            0,
            0,
            10,
            &[(500, a), (500, b)],
            1000,
            rgb(1, 1, 1),
        );
        // Prima meta' del colore del primo segmento, seconda del secondo.
        assert_eq!(c.style_at(0, 0).unwrap().fg, cell_color(a));
        assert_eq!(c.style_at(4, 0).unwrap().fg, cell_color(a));
        assert_eq!(c.style_at(5, 0).unwrap().fg, cell_color(b));
        assert_eq!(c.style_at(9, 0).unwrap().fg, cell_color(b));
        // La traccia resta il fondo delle celle vuote.
        let mut d = canvas(4, 1);
        meter_segments(&mut d, 0, 0, 4, &[(1000, a)], 4000, rgb(1, 1, 1));
        let track = cell_color(rgb(1, 1, 1));
        for i in 0..4 {
            assert_eq!(d.style_at(i, 0).unwrap().bg, track, "fondo cella {}", i);
        }
    }

    #[test]
    fn braille_due_colonne_per_cella() {
        // Un valore massimo gia' al primo campione: la **prima** colonna e'
        // piena, la seconda no.
        let mut c = canvas(1, 1);
        spark(&mut c, 0, 0, 1, 1, &[10, 0], 10, color());
        // Colonna sinistra piena (7,3,2,1 = 0x47), destra vuota.
        assert_eq!(c.cell(0, 0), char::from_u32(0x2800 + 0x47).unwrap());
        // Entrambe piene: 0x47 | 0xB8 = 0xFF, il carattere braille pieno.
        let mut d = canvas(1, 1);
        spark(&mut d, 0, 0, 1, 1, &[10, 10], 10, color());
        assert_eq!(d.cell(0, 0), '⣿');
        // Zero: nessun punto, la cella resta vuota (non si scrive niente).
        let mut e = canvas(1, 1);
        spark(&mut e, 0, 0, 1, 1, &[0, 0], 10, color());
        assert_eq!(e.cell(0, 0), ' ');
    }

    fn color() -> Color {
        rgb(0x5B, 0x7C, 0xFF)
    }

    #[test]
    fn striscia_una_cella_per_valore() {
        let ramp = Ramp::HEAT;
        let mut c = canvas(3, 1);
        strip(&mut c, 0, 0, 3, &[0, 500, 1000], 1000, &ramp);
        assert_eq!(c.cell(0, 0), '█');
        assert_eq!(c.cell(1, 0), '█');
        assert_eq!(c.cell(2, 0), '█');
        // Il colore segue la rampa: il primo stop e' scuro, l'ultimo magenta.
        let first = cell_color(ramp.at(0));
        let last = cell_color(ramp.at(1000));
        assert_eq!(c.style_at(0, 0).unwrap().fg, first);
        assert_eq!(c.style_at(2, 0).unwrap().fg, last);
        assert_ne!(first, last);
    }

    #[test]
    fn progress_senza_traccia() {
        let mut c = canvas(10, 1);
        progress(&mut c, 0, 0, 10, 250, color());
        // 250‰ di 10 celle = 2 celle piene e mezza: la terza porta un blocco
        // parziale, il resto **non si tocca** (il fondo della riga resta).
        assert_eq!(c.cell(0, 0), '█');
        assert_eq!(c.cell(1, 0), '█');
        assert_eq!(c.cell(2, 0), '▌');
        assert_eq!(c.cell(3, 0), ' ');
        assert_eq!(c.style_at(3, 0).unwrap().bg, Style::DEFAULT.bg);
        // 0: nessuna cella scritta (niente traccia).
        let mut d = canvas(4, 1);
        progress(&mut d, 0, 0, 4, 0, color());
        for i in 0..4 {
            assert_eq!(d.cell(i, 0), ' ', "cella {}", i);
        }
    }

    #[test]
    fn testo_troncato_e_centrato() {
        let mut c = canvas(6, 1);
        let n = text(&mut c, 0, 0, 3, "abcdef", Style::new(FG, Style::DEFAULT.bg));
        assert_eq!(n, 3);
        assert_eq!(c.cell(2, 0), 'c');
        assert_eq!(c.cell(3, 0), ' ');
        let mut d = canvas(6, 1);
        centered(&mut d, 0, 0, 6, "ab", Style::new(FG, Style::DEFAULT.bg));
        assert_eq!(d.cell(2, 0), 'a');
        assert_eq!(d.cell(3, 0), 'b');
    }

    #[test]
    fn i_punti_braille_sono_quelli_giusti() {
        assert_eq!(braille_bits(0, false), 0);
        assert_eq!(braille_bits(1, false), 0x40, "punto 7 (in basso a sinistra)");
        assert_eq!(braille_bits(4, false), 0x47, "colonna sinistra piena");
        assert_eq!(braille_bits(1, true), 0x80, "punto 8 (in basso a destra)");
        assert_eq!(braille_bits(4, true), 0xB8, "colonna destra piena");
    }
}
