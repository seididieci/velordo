//! Le surface del terminale (D3): dove il modello mette i caratteri.
//!
//! Due implementazioni, **un** modello:
//! - `Pixel`: framebuffer BGRA (virtio-gpu) — il glifo arriva dal font
//!   rasterizzato, con antialiasing.
//! - `VgaText`: il buffer testo 0xB8000 — il carattere ci mette il BIOS
//!   (font hardware 8x16, niente TTF): il fallback quando il device pixel
//!   non c'e'.
//!
//! I colori sono truecolor **RGBA packed** (`0xRRGGBBAA`) provenienti dalla
//! cella; la surface li converte in pixel BGRA per il framebuffer.

extern crate alloc;

use crate::font::Font;

/// Palette ANSI a 16 colori (RGB), sincronizzata con `grid::color`.
///
/// Slot 0–7: colori base. Slot 8–15: colori bright.
pub const PALETTE: [(u8, u8, u8); 16] = [
    (0x0B, 0x0D, 0x14), // 0 BLACK  (blu-notte, non nero puro)
    (0xFF, 0x5C, 0x70), // 1 RED
    (0x55, 0xD6, 0xA7), // 2 GREEN
    (0xF5, 0xC7, 0x6A), // 3 YELLOW
    (0x5B, 0x7C, 0xFF), // 4 BLUE
    (0xC4, 0x5C, 0xFF), // 5 MAGENTA
    (0x42, 0xD9, 0xF5), // 6 CYAN
    (0xE8, 0xEB, 0xF2), // 7 WHITE
    (0x85, 0x8D, 0xA3), // 8 GRAY (bright black)
    (0xFF, 0x84, 0x93), // 9 BRIGHT_RED
    (0x7B, 0xE8, 0xBC), // 10 BRIGHT_GREEN
    (0xFF, 0xDA, 0x85), // 11 BRIGHT_YELLOW
    (0x8B, 0xA3, 0xFF), // 12 BRIGHT_BLUE
    (0xD9, 0x91, 0xFF), // 13 BRIGHT_MAGENTA
    (0x7A, 0xE7, 0xF7), // 14 BRIGHT_CYAN
    (0xFF, 0xFF, 0xFF), // 15 BRIGHT_WHITE
];

/// Il colore (indice VGA) come pixel BGRA (byte in memoria: B, G, R, A).
pub fn bgra(idx: u8) -> u32 {
    let (r, g, b) = PALETTE[(idx & 0x0F) as usize];
    u32::from_le_bytes([b, g, r, 0xFF])
}

/// Converte un colore RGBA packed (`0xRRGGBBAA`) nel formato pixel BGRA
/// del framebuffer (byte in memoria: B, G, R, A).
pub fn rgba_to_bgra(c: u32) -> u32 {
    let r = (c >> 24) as u8;
    let g = ((c >> 16) & 0xFF) as u8;
    let b = ((c >> 8) & 0xFF) as u8;
    let a = (c & 0xFF) as u8;
    u32::from_le_bytes([b, g, r, a])
}

/// Estrae il canale alpha (0..255) da un colore RGBA packed.
pub fn alpha(c: u32) -> u32 {
    c & 0xFF
}

/// Trova l'indice VGA (0-15) piu' vicino a un colore truecolor RGB.
/// Ignora l'alpha: per il fallback VGA testuale non esiste trasparenza.
pub fn nearest_vga(c: u32) -> u8 {
    let r = (c >> 24) as i32;
    let g = ((c >> 16) & 0xFF) as i32;
    let b = ((c >> 8) & 0xFF) as i32;
    let mut best: u8 = 0;
    let mut best_dist: i32 = i32::MAX;
    for (i, (pr, pg, pb)) in PALETTE.iter().enumerate() {
        let dr = r - (*pr as i32);
        let dg = g - (*pg as i32);
        let db = b - (*pb as i32);
        let dist = dr * dr + dg * dg + db * db;
        if dist < best_dist {
            best_dist = dist;
            best = i as u8;
        }
    }
    best
}

/// Impacchetta RGBA in `0xRRGGBBAA`.
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32)
}

/// Copia un rettangolo di pixel BGRA da `src` a `dst`.
///
/// `src` e `dst` sono buffer lineari BGRA con i rispettivi stride (byte per
/// riga). Il rettangolo è `(x, y, w, h)` in pixel.
pub fn blit_bgra(
    dst: *mut u8,
    dst_stride: usize,
    src: *const u8,
    src_stride: usize,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) {
    unsafe {
        for yy in 0..h {
            let src_row = src.add(((y + yy) as usize) * src_stride + (x as usize) * 4);
            let dst_row = dst.add(((y + yy) as usize) * dst_stride + (x as usize) * 4);
            core::ptr::copy_nonoverlapping(src_row, dst_row, w as usize * 4);
        }
    }
}

/// Palette xterm 256 colori: un indice (0..255) -> truecolor RGBA.
///
/// - 0..=15: i 16 colori VGA standard.
/// - 16..=231: cubo 6x6x6 (livelli 0, 95, 135, 175, 215, 255).
/// - 232..=255: scale di grigi da 8 a 238.
pub fn color256(n: u8) -> u32 {
    match n {
        0..=15 => {
            let (r, g, b) = PALETTE[n as usize];
            rgba(r, g, b, 0xFF)
        }
        16..=231 => {
            let n = n as u32 - 16;
            const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
            let r = LEVELS[((n / 36) % 6) as usize];
            let g = LEVELS[((n / 6) % 6) as usize];
            let b = LEVELS[(n % 6) as usize];
            rgba(r, g, b, 0xFF)
        }
        232..=255 => {
            let g = 8u8.saturating_add((n as u32 - 232) as u8 * 10);
            rgba(g, g, g, 0xFF)
        }
    }
}

/// Geometria della griglia (colonne/righe, cella e origine).
#[derive(Clone, Copy, Debug)]
pub struct Geom {
    /// Colonne.
    pub cols: usize,
    /// Righe.
    pub rows: usize,
    /// Larghezza della cella (px).
    pub cell_w: u32,
    /// Altezza della cella (px).
    pub cell_h: u32,
    /// Ascender del font in px (la base della linea dentro la cella).
    pub ascent_px: i32,
    /// Origine X della griglia nel framebuffer (px): il resto orizzontale
    /// diviso a meta' (D4: il terminale resta centrato nella finestra).
    pub origin_x: u32,
    /// Origine Y della griglia nel framebuffer (px): il resto verticale
    /// diviso a meta' (sopra e sotto).
    pub origin_y: u32,
}

impl Default for Geom {
    fn default() -> Self {
        Geom {
            cols: 1,
            rows: 1,
            cell_w: 8,
            cell_h: 16,
            ascent_px: 13,
            origin_x: 0,
            origin_y: 0,
        }
    }
}

impl Geom {
    /// La geometria di una superficie pixel: celle intere, resto centrato.
    ///
    /// `cols = floor(W/cell_w)`, `rows = floor(H/cell_h)` e l'origine mette
    /// la griglia al centro dello spazio rimasto (D4).
    pub fn for_surface(width: u32, height: u32, cell_w: u32, cell_h: u32, ascent_px: i32) -> Geom {
        let cell_w = cell_w.max(1);
        let cell_h = cell_h.max(1);
        let cols = (width / cell_w) as usize;
        let rows = (height / cell_h) as usize;
        let used_w = cols as u32 * cell_w;
        let used_h = rows as u32 * cell_h;
        Geom {
            cols: cols.max(1),
            rows: rows.max(1),
            cell_w,
            cell_h,
            ascent_px,
            origin_x: (width.saturating_sub(used_w)) / 2,
            origin_y: (height.saturating_sub(used_h)) / 2,
        }
    }

    /// La geometria di una **tile**: un rettangolo dentro la superficie.
    ///
    /// Stesse celle intere e stesso centraggio della [`Geom::for_surface`], ma
    /// contate dentro il rettangolo e con l'origine in coordinate **schermo**
    /// (D8e): cosi' il danno e `cells_rect` restano assoluti, e chi disegna usa
    /// [`Geom::local`] per lavorare nella vista della tile.
    pub fn for_rect(
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        cell_w: u32,
        cell_h: u32,
        ascent_px: i32,
    ) -> Geom {
        let mut g = Geom::for_surface(width, height, cell_w, cell_h, ascent_px);
        g.origin_x += x;
        g.origin_y += y;
        g
    }

    /// La stessa griglia in coordinate **relative** alla sua tile.
    pub fn local(&self, x: u32, y: u32) -> Geom {
        Geom {
            origin_x: self.origin_x.saturating_sub(x),
            origin_y: self.origin_y.saturating_sub(y),
            ..*self
        }
    }
}

/// Surface pixel: un framebuffer lineare BGRA.
///
/// `Copy`: e' una **vista** (base + geometria), non un possesso — serve a
/// [`Pixel::view`] per disegnare una tile con il clipping che c'e' gia'.
#[derive(Clone, Copy)]
pub struct Pixel {
    /// Base del framebuffer (VA del processo).
    pub ptr: *mut u8,
    /// Larghezza in pixel.
    pub width: u32,
    /// Altezza in pixel.
    pub height: u32,
    /// Byte per riga.
    pub stride: u32,
    /// Geometria della griglia (dal font).
    pub geom: Geom,
}

impl Pixel {
    /// Scrive un pixel BGRA.
    ///
    /// Il framebuffer e' RAM normale: la coerenza con il device e' il
    /// `FLUSH` (confine IPC/syscall, barriera del compilatore), non la
    /// singola parola. Per questo si usa `ptr::write` (non `volatile`).
    pub unsafe fn put(&mut self, x: u32, y: u32, color: u32) {
        if x >= self.width || y >= self.height {
            return;
        }
        let off = (y as usize * self.stride as usize) + (x as usize * 4);
        unsafe {
            core::ptr::write(self.ptr.add(off) as *mut u32, color);
        }
    }

    /// La vista di **una tile** dentro questa superficie (D8e).
    ///
    /// Stessa superficie (ptr spostato, stride invariato), ma larghezza,
    /// altezza e geometria del rettangolo: ogni scrittura a coordinate-cella
    /// (`draw_ink`, `put_char`, i fill) usa il clipping che c'e' gia' su
    /// `width`/`height`, quindi **nessun pixel esce dalla tile**. `geom` va
    /// passata **locale** (vedi [`Geom::local`]).
    pub fn view(&self, x: u32, y: u32, w: u32, h: u32, geom: Geom) -> Pixel {
        let off = (y as usize) * (self.stride as usize) + (x as usize) * 4;
        Pixel {
            ptr: unsafe { self.ptr.add(off) },
            width: w.min(self.width.saturating_sub(x)),
            height: h.min(self.height.saturating_sub(y)),
            stride: self.stride,
            geom,
        }
    }

    /// Legge un pixel BGRA dal framebuffer.
    unsafe fn get(&self, x: u32, y: u32) -> u32 {
        if x >= self.width || y >= self.height {
            return 0;
        }
        let off = (y as usize * self.stride as usize) + (x as usize * 4);
        unsafe { core::ptr::read(self.ptr.add(off) as *const u32) }
    }

    /// Riempie un rettangolo con un colore opaco.
    ///
    /// Un ciclo per riga che scrive `u32` a parole (bounds-check fatto una
    /// sola volta su `w`/`h`, niente check per pixel). Quando `w` e' largo
    /// si scrivono `u64` a coppie.
    pub fn fill_rect(&mut self, x: u32, y: u32, w: u32, h: u32, color: u32) {
        if x >= self.width || y >= self.height {
            return;
        }
        let w = w.min(self.width - x);
        let h = h.min(self.height - y);
        if w == 0 || h == 0 {
            return;
        }
        let row_stride = self.stride as usize;
        let row_base = (y as usize) * row_stride;
        let x_off = (x as usize) * 4;
        let ptr = self.ptr; // *mut u8: offset in byte
        let color64 = (color as u64) | ((color as u64) << 32);
        for yy in 0..h {
            let row_ptr = unsafe { ptr.add(row_base + (yy as usize) * row_stride + x_off) };
            let mut xx = 0;
            while xx + 1 < w {
                unsafe {
                    core::ptr::write(row_ptr.add(xx as usize * 4) as *mut u64, color64);
                }
                xx += 2;
            }
            if xx < w {
                unsafe { core::ptr::write(row_ptr.add(xx as usize * 4) as *mut u32, color) };
            }
        }
    }

    /// Riempie un rettangolo blendando `color` con alpha `a` sopra i pixel
    /// gia' presenti (usato per il background trasparente).
    fn fill_rect_blend(&mut self, x: u32, y: u32, w: u32, h: u32, color: u32, a: u32) {
        if x >= self.width || y >= self.height {
            return;
        }
        let w = w.min(self.width - x);
        let h = h.min(self.height - y);
        if w == 0 || h == 0 {
            return;
        }
        let row_stride = self.stride as usize;
        let row_base = (y as usize) * row_stride;
        let x_off = (x as usize) * 4;
        let ptr = self.ptr; // *mut u8: offset in byte
        for yy in 0..h {
            let row_ptr = unsafe { ptr.add(row_base + (yy as usize) * row_stride + x_off) };
            for xx in 0..w {
                let dest = unsafe { core::ptr::read(row_ptr.add(xx as usize * 4) as *const u32) };
                unsafe {
                    core::ptr::write(
                        row_ptr.add(xx as usize * 4) as *mut u32,
                        blend(dest, color, a),
                    );
                }
            }
        }
    }

    /// Riempie **tutta** la superficie con un colore opaco (BGRA): il fondo
    /// di pagina, compresi i margini fuori dalla griglia.
    pub fn fill(&mut self, color: u32) {
        let row_words = (self.stride as usize) / 4;
        let total_words = row_words * (self.height as usize);
        if total_words == 0 {
            return;
        }
        let color64 = (color as u64) | ((color as u64) << 32);
        let ptr = self.ptr as *mut u64;
        let total_u64 = total_words / 2;
        let mut i = 0;
        while i < total_u64 {
            unsafe {
                core::ptr::write(ptr.add(i), color64);
            }
            i += 1;
        }
        if total_words % 2 == 1 {
            unsafe {
                core::ptr::write(ptr.add(total_u64) as *mut u32, color);
            }
        }
    }

    /// Compone `n` pixel BGRA con alpha **non premoltiplicato** sopra la
    /// superficie a partire da (x, y). L'alpha 0 lascia il pixel com'e': lo
    /// sfondo trasparente dell'immagine non deve dipingere (il fondo di
    /// pagina resta visibile).
    pub fn blend_bgra_span(&mut self, x: u32, y: u32, n: u32, src: &[u8]) {
        let surface =
            unsafe { core::slice::from_raw_parts_mut(self.ptr, (self.stride as usize) * (self.height as usize)) };
        Self::blend_row_bgra(surface, self.stride, x, y, n, src);
    }

    /// Compone `n` pixel BGRA con alpha non premoltiplicato sopra una riga
    /// della surface. `dst` e' il buffer lineare della surface (o di una
    /// layer) con stride `dst_stride` byte; `(x, y)` e' l'origine e `n` il
    /// numero di pixel da comporre. `src` e' il dato sorgente BGRA.
    ///
    /// Il clipping sulla larghezza e' a carico del caller: `blend_row_bgra`
    /// non conosce la `width` della surface, solo lo stride.
    pub fn blend_row_bgra(dst: &mut [u8], dst_stride: u32, x: u32, y: u32, n: u32, src: &[u8]) {
        let row_start = (y as usize) * (dst_stride as usize);
        for i in 0..n {
            let px = x + i;
            let byte_off = row_start + (px as usize) * 4;
            if byte_off + 4 > dst.len() {
                break;
            }
            let s = (i as usize) * 4;
            if s + 4 > src.len() {
                break;
            }
            let a = src[s + 3] as u32;
            if a == 0 {
                continue;
            }
            let rgb = u32::from_le_bytes([src[s], src[s + 1], src[s + 2], 0xFF]);
            let bg = u32::from_le_bytes([
                dst[byte_off],
                dst[byte_off + 1],
                dst[byte_off + 2],
                dst[byte_off + 3],
            ]);
            let v = if a == 0xFF { rgb } else { blend(bg, rgb, a) };
            let bytes = v.to_le_bytes();
            dst[byte_off] = bytes[0];
            dst[byte_off + 1] = bytes[1];
            dst[byte_off + 2] = bytes[2];
            dst[byte_off + 3] = bytes[3];
        }
    }

    /// Copia un rettangolo BGRA da `src` (stride in byte) alla surface, con
    /// clipping su entrambi i buffer. `src` e' la bg layer precomposta
    /// (fondo di pagina + immagine) ed ha le stesse coordinate della
    /// surface: si copia la stessa `(x, y)`.
    pub fn copy_from(&mut self, src: &[u8], src_stride: u32, x: u32, y: u32, w: u32, h: u32) {
        if x >= self.width || y >= self.height || w == 0 || h == 0 {
            return;
        }
        let w = w.min(self.width - x);
        let h = h.min(self.height - y);
        let dst_stride = self.stride as usize;
        let src_stride = src_stride as usize;
        let bytes = w as usize * 4;
        let ptr = self.ptr;
        for rr in 0..h {
            let dst_off = (y as usize + rr as usize) * dst_stride + x as usize * 4;
            let src_off = (y as usize + rr as usize) * src_stride + x as usize * 4;
            if src_off + bytes > src.len() {
                break;
            }
            unsafe {
                core::ptr::copy_nonoverlapping(
                    src.as_ptr().add(src_off),
                    ptr.add(dst_off),
                    bytes,
                );
            }
        }
    }

    /// Copia una bitmap BGRA (`src`, `src_stride` byte per riga) in `(x, y)`
    /// della surface, `w×h` pixel, **leggendo `src` da (0,0)**.
    ///
    /// E' il blit delle **toppe** (ADR-0099): la sorgente e' un'immagine a se',
    /// non una banda della stessa superficie (per quello c'e' `copy_from`, che
    /// legge alle stesse coordinate). Clippa alla vista (il rect della tile),
    /// quindi una toppa non puo' scrivere fuori dalla sua tile.
    ///
    /// Una riga **tutta opaca** si copia come sempre (percorso veloce: i byte
    /// arrivano identici); una riga con alpha < 255 si **compone** sopra il
    /// gia' disegnato (`blend_bgra_span`), cosi' un angolo arrotondato o
    /// un'ombra lasciano vedere il wallpaper sotto (addendum ADR-0099).
    pub fn blit(&mut self, src: &[u8], src_stride: u32, x: u32, y: u32, w: u32, h: u32) {
        if x >= self.width || y >= self.height || w == 0 || h == 0 {
            return;
        }
        let w = w.min(self.width - x);
        let h = h.min(self.height - y);
        let dst_stride = self.stride as usize;
        let src_stride = src_stride as usize;
        let bytes = w as usize * 4;
        let ptr = self.ptr;
        for rr in 0..h as usize {
            let src_off = rr * src_stride;
            if src_off + bytes > src.len() {
                break;
            }
            let row = &src[src_off..src_off + bytes];
            let opaque = row.chunks_exact(4).all(|p| p[3] == 0xFF);
            if !opaque {
                self.blend_bgra_span(x, y + rr as u32, w, row);
                continue;
            }
            let dst_off = (y as usize + rr) * dst_stride + x as usize * 4;
            unsafe {
                core::ptr::copy_nonoverlapping(row.as_ptr(), ptr.add(dst_off), bytes);
            }
        }
    }

    /// Sposta verso l'alto di `dy` pixel il rettangolo `(x, y, w, h)` della
    /// surface: la riga `y+dy+rr` va in `y+rr`. Le ultime `dy` righe restano
    /// invariate (le ripulisce il renderer, T4). Sorgente e destinazione
    /// stanno su righe distinte: mai sovrapposte.
    pub fn shift_rows_up(&mut self, x: u32, y: u32, w: u32, h: u32, dy: u32) {
        if x >= self.width || y >= self.height || w == 0 || h == 0 || dy == 0 || dy >= h {
            return;
        }
        let w = w.min(self.width - x);
        let h = h.min(self.height - y);
        if dy >= h {
            return;
        }
        let stride = self.stride as usize;
        let bytes = w as usize * 4;
        let ptr = self.ptr;
        for rr in 0..(h - dy) {
            let dst_off = (y as usize + rr as usize) * stride + x as usize * 4;
            let src_off = (y as usize + rr as usize + dy as usize) * stride + x as usize * 4;
            unsafe {
                core::ptr::copy_nonoverlapping(ptr.add(src_off), ptr.add(dst_off), bytes);
            }
        }
    }

    /// Disegna **solo l'inchiostro** del glifo e il cursore nella cella: il
    /// background e' gia' corretto (copiato dalla bg layer, T3). Nessun fill,
    /// nessun layer 0.
    pub fn draw_ink(
        &mut self,
        col: usize,
        row: usize,
        span: usize,
        cp: u32,
        fg: u32,
        cursor: bool,
        font: Option<&mut Font>,
    ) {
        let cw = self.geom.cell_w;
        let ch = self.geom.cell_h;
        let span = span.max(1) as u32;
        let w = cw * span;
        let x = self.geom.origin_x + (col as u32) * cw;
        let y = self.geom.origin_y + (row as u32) * ch;
        let fg_color = rgba_to_bgra(fg);
        if cp != 0 {
            glyph_pixels(self, x, y, w, cp, fg_color, font);
        }
        if cursor {
            cursor_block(self, x, y, w, ch, fg_color);
        }
    }
}

/// Disegna i pixel del glifo `cp` centrato nello span `w` a partire da
/// `(x, y)`. `fg` e' gia' BGRA. L'inchiostro e' clippato al bordo destro
/// dello span (il bordo sinistro resta libero per gli sbordi Powerline).
fn glyph_pixels(
    p: &mut Pixel,
    x: u32,
    y: u32,
    w: u32,
    cp: u32,
    fg: u32,
    font: Option<&mut Font>,
) {
    let Some(bmp) = font.and_then(|f| f.glyph(cp)) else {
        return;
    };
    let baseline = y as i32 + p.geom.ascent_px;
    let ch = p.geom.cell_h as i32;
    // Centra il bitmap dentro lo span. `start_x` e' clampato a >= 0 per
    // evitare underflow quando lo span e' piu' stretto del glifo.
    let start_x = (x as i32 + (w as i32 - bmp.w as i32) / 2).max(0);
    // ADR-0103: il clip si calcola **una volta** (span orizzontale + bordo
    // della surface), poi il ciclo interno non fa nessun controllo di bounds:
    // prima ogni pixel pagava due `get`/`put` bounds-checked e tre divisioni.
    let c0 = (x as i32 - start_x).max(0) as usize;
    let c1 = ((x + w) as i32 - start_x)
        .min(bmp.w as i32)
        .min(p.width as i32 - start_x)
        .max(0) as usize;
    if c0 >= c1 {
        return;
    }
    let stride = p.stride as usize;
    let ptr = p.ptr;
    for r in 0..bmp.h {
        // Clip verticale alla cella: un glifo che sborda nella riga
        // sopra/sotto verrebbe cancellato dalla banda della riga vicina e,
        // ai margini della griglia, resterebbe come pixel orfano (shift e
        // repaint darebbero frame diversi, T4).
        let py = baseline + bmp.yoff + r as i32;
        if py < y as i32 || py >= y as i32 + ch || py >= p.height as i32 {
            continue;
        }
        let row = &bmp.bits[r * bmp.w + c0..r * bmp.w + c1];
        let row_off = py as usize * stride + (start_x as usize + c0) * 4;
        for (i, &bits) in row.iter().enumerate() {
            let cov = bits as u32;
            if cov == 0 {
                continue;
            }
            let off = row_off + i * 4;
            let px = unsafe { ptr.add(off) as *const u32 };
            let dst = unsafe { ptr.add(off) as *mut u32 };
            // Copertura piena: il blend darebbe `fg`, quindi si scrive e
            // basta (niente lettura del fondo).
            let v = if cov == 255 {
                fg
            } else {
                blend(unsafe { core::ptr::read(px) }, fg, cov)
            };
            unsafe { core::ptr::write(dst, v) };
        }
    }
}

/// Cursore a blocco pieno: riempie lo span con il colore foreground.
fn cursor_block(p: &mut Pixel, x: u32, y: u32, w: u32, ch: u32, fg: u32) {
    p.fill_rect(x, y, w, ch, fg);
}

/// Blend lineare fra background e foreground (copertura 0..255).
///
/// ADR-0103: **senza divisioni**. `x / 255` si fa esatto con
/// `(x * 257 + 257) >> 16` per ogni `x <= 65025` (= 255*255, il massimo qui):
/// è verificato in un unit test esaustivo sulla copertura. Sotto TCG una
/// divisione intera è emulata (decine di cicli) e qui se ne facevano **tre per
/// pixel d'inchiostro** (~350 000 per frame in un `hexdump`).
#[inline]
fn blend(bg: u32, fg: u32, cov: u32) -> u32 {
    let inv = 255 - cov;
    let mut out = 0u32;
    let mut shift = 0;
    for _ in 0..3 {
        let b = (bg >> shift) & 0xFF;
        let f = (fg >> shift) & 0xFF;
        let x = b * inv + f * cov; // <= 65025
        out |= (((x * 257 + 257) >> 16) & 0xFF) << shift;
        shift += 8;
    }
    out | 0xFF00_0000
}

/// Surface testuale: il buffer testo della VGA (0xB8000), celle 8x16.
pub struct VgaText {
    /// Base del buffer testo (VA del processo).
    pub ptr: *mut u8,
    /// Colonne.
    pub cols: usize,
    /// Righe.
    pub rows: usize,
}

/// La surface attiva del terminale.
pub enum Surface {
    /// Framebuffer pixel (virtio-gpu).
    Pixel(Pixel),
    /// Buffer testo VGA (fallback).
    VgaText(VgaText),
}

impl Surface {
    /// Geometria della griglia attiva.
    pub fn geom(&self) -> Geom {
        match self {
            Surface::Pixel(p) => p.geom,
            Surface::VgaText(v) => Geom {
                cols: v.cols,
                rows: v.rows,
                cell_w: 8,
                cell_h: 16,
                ascent_px: 13,
                origin_x: 0,
                origin_y: 0,
            },
        }
    }

    /// Dimensioni in pixel della superficie attiva: `(width, height)` per il
    /// path pixel, `(0, 0)` per la VGA testuale (nessun trasferimento).
    pub fn pixel_size(&self) -> (u32, u32) {
        match self {
            Surface::Pixel(p) => (p.width, p.height),
            Surface::VgaText(_) => (0, 0),
        }
    }

    /// Mette un codepoint in una cella (col,row) con colori truecolor.
    ///
    /// `span` e' quante celle occupa il glifo (1 per un carattere normale,
    /// 2+ per un'icona Nerd che sborda): background, layer 0, glifo e
    /// cursore coprono tutte `span` celle. Il renderer chiama `put_char`
    /// **solo sulla testa** dello span (le continuazioni le disegna questa
    /// chiamata), cosi' nessuno ridipinge il background sopra il glifo.
    ///
    /// `cursor` disegna il cursore software (blocco). Nel path VGA testuale
    /// il cursore e' quello hardware (CRTC): il flag e' ignorato.
    /// `l0` se presente è (dati, larghezza, altezza, offset_x, offset_y) del
    /// layer 0 BMP: i pixel sovrapposti vengono composti sopra lo sfondo
    /// (rispettandone l'alpha) prima di disegnare il glifo, cosi' il testo
    /// resta sopra l'immagine.
    ///
    /// `bg_ready` = il fondo (la **banda** dal wallpaper) e' gia' nella
    /// superficie per questa cella. In quel caso si applica **solo** il bg
    /// della cella (un pannello opaco copre il fondo, uno traslucido lo
    /// tinge) e **non** si ricompone pagina+immagine: ricomporla dava il
    /// doppio wallpaper, sfasato sulle tile non in origine.
    pub fn put_char(
        &mut self,
        col: usize,
        row: usize,
        span: usize,
        cp: u32,
        fg: u32,
        bg: u32,
        cursor: bool,
        font: Option<&mut Font>,
        l0: Option<(&[u8], u32, u32, u32, u32)>,
        bg_ready: bool,
    ) {
        match self {
            Surface::Pixel(p) => {
                let cw = p.geom.cell_w;
                let ch = p.geom.cell_h;
                let span = span.max(1) as u32;
                let w = cw * span;
                // L'origine centra la griglia nel framebuffer (D4).
                let x = p.geom.origin_x + (col as u32) * cw;
                let y = p.geom.origin_y + (row as u32) * ch;
                let bg_color = rgba_to_bgra(bg);
                let fg_color = rgba_to_bgra(fg);
                let bg_a = alpha(bg);
                let is_page = bg == crate::grid::color::BLACK;
                if bg_ready {
                    // Il fondo (la **banda** dal wallpaper) e' gia' nella
                    // superficie: si applica solo il bg della cella. Un bg
                    // opaco colorato lo **copre**, uno traslucido lo **tinge**,
                    // il fondo di pagina lo lascia com'e'. MAI ricomporre
                    // pagina+immagine qui: era il doppio wallpaper sfasato
                    // (l'immagine ripartiva dall'angolo della tile).
                    if bg_a == 0xFF {
                        if !is_page {
                            p.fill_rect(x, y, w, ch, bg_color);
                        }
                    } else if bg_a > 0 {
                        p.fill_rect_blend(x, y, w, ch, bg_color, bg_a);
                    }
                } else {
                    // Compone dal nulla (nessun fondo gia' nella superficie):
                    // pagina, immagine (solo se la cella mostra il wallpaper),
                    // poi il bg sopra.
                    p.fill_rect(x, y, w, ch, rgba_to_bgra(crate::grid::color::BLACK));
                    if is_page || bg_a < 0xFF {
                        // Copia i pixel del layer 0 sopra la pagina dove lo
                        // span sovrappone il BMP, rispettandone l'alpha.
                        if let Some((l0_data, l0_w, l0_h, l0_ox, l0_oy)) = l0 {
                            let img_left = l0_ox;
                            let img_right = l0_ox + l0_w;
                            let img_top = l0_oy;
                            let img_bottom = l0_oy + l0_h;
                            let overlap_x_start = x.max(img_left);
                            let overlap_x_end = (x + w).min(img_right);
                            let overlap_y_start = y.max(img_top);
                            let overlap_y_end = (y + ch).min(img_bottom);
                            if overlap_x_start < overlap_x_end
                                && overlap_y_start < overlap_y_end
                            {
                                let n = overlap_x_end - overlap_x_start;
                                for sy in overlap_y_start..overlap_y_end {
                                    if sy >= p.height {
                                        break;
                                    }
                                    let sy0 = (sy - l0_oy) as usize;
                                    if sy0 >= l0_h as usize {
                                        break;
                                    }
                                    let src_off = sy0 * l0_w as usize * 4
                                        + ((overlap_x_start - l0_ox) as usize) * 4;
                                    let bytes = n as usize * 4;
                                    if src_off + bytes > l0_data.len() {
                                        break;
                                    }
                                    p.blend_bgra_span(
                                        overlap_x_start,
                                        sy,
                                        n,
                                        &l0_data[src_off..src_off + bytes],
                                    );
                                }
                            }
                        }
                    }
                    if bg_a == 0xFF {
                        if !is_page {
                            p.fill_rect(x, y, w, ch, bg_color);
                        }
                    } else if bg_a > 0 {
                        p.fill_rect_blend(x, y, w, ch, bg_color, bg_a);
                    }
                }
                glyph_pixels(p, x, y, w, cp, fg_color, font);
                if cursor {
                    // Cursore a blocco pieno: riempie lo span con il colore
                    // foreground (come i terminali moderni).
                    cursor_block(p, x, y, w, ch, fg_color);
                }
            }
            Surface::VgaText(v) => {
                if col >= v.cols || row >= v.rows {
                    return;
                }
                // Fallback VGA: mappa truecolor all'indice VGA piu' vicino.
                // L'alpha viene ignorato (nessuna trasparenza su VGA).
                let fg_vga = nearest_vga(fg);
                let bg_vga = nearest_vga(bg);
                let ch = if cp <= 0xFF { cp as u8 } else { b'?' };
                let attr = (fg_vga & 0x0F) | ((bg_vga & 0x0F) << 4);
                // Il carattere nella testa, spazi nelle continuazioni: la
                // VGA testuale non ha glifi larghi (un codepoint > 0xFF e'
                // gia' un `?`).
                for k in 0..span.max(1) {
                    let c = col + k;
                    if c >= v.cols {
                        break;
                    }
                    let off = (row * v.cols + c) * 2;
                    let glyph = if k == 0 { ch } else { b' ' };
                    unsafe {
                        core::ptr::write_volatile(v.ptr.add(off), glyph);
                        core::ptr::write_volatile(v.ptr.add(off + 1), attr);
                    }
                }
            }
        }
    }

    /// Pulisce tutta la surface (colore di background truecolor).
    pub fn clear(&mut self, bg: u32) {
        match self {
            Surface::Pixel(p) => {
                let w = p.width;
                let h = p.height;
                let bg_a = alpha(bg);
                if bg_a == 0xFF {
                    p.fill_rect(0, 0, w, h, rgba_to_bgra(bg));
                } else {
                    p.fill_rect_blend(0, 0, w, h, rgba_to_bgra(bg), bg_a);
                }
            }
            Surface::VgaText(v) => {
                let bg_vga = nearest_vga(bg);
                for i in 0..(v.cols * v.rows) {
                    unsafe {
                        core::ptr::write_volatile(v.ptr.add(i * 2), b' ');
                        core::ptr::write_volatile(v.ptr.add(i * 2 + 1), bg_vga << 4);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Regressioni invisibili a occhio, trovate sul framebuffer vero:
    //! - la convenzione dei colori (`0xRRGGBBAA`) letta al contrario dava
    //!   sfondi semi-trasparenti che si accumulavano (un rosso scuro);
    //! - l'offset di riga del layer 0 senza `* 4` copiava bene la prima riga
    //!   del BMP e sbavava tutte le successive (striscia verticale).

    use super::*;
    use crate::grid::color;

    /// Framebuffer BGRA di prova 32x16 (griglia 4x2 di celle 8x8 a 0,0).
    fn surface(buf: &mut [u32]) -> Surface {
        Surface::Pixel(Pixel {
            ptr: buf.as_mut_ptr() as *mut u8,
            width: 32,
            height: 16,
            stride: 32 * 4,
            geom: Geom {
                cols: 4,
                rows: 2,
                cell_w: 8,
                cell_h: 8,
                ascent_px: 6,
                origin_x: 0,
                origin_y: 0,
            },
        })
    }

    /// Immagine 8x8 dove ogni pixel e' unico (riga nel B, colonna nel G):
    /// qualunque offset sbagliato di riga o di colonna si vede subito.
    /// Byte in memoria: B, G, R, A.
    fn immagine() -> alloc::vec::Vec<u8> {
        let mut img = alloc::vec::Vec::new();
        for y in 0..8u32 {
            for x in 0..8u32 {
                img.extend_from_slice(&[y as u8, x as u8, 0x40 + y as u8, 0xFF]);
            }
        }
        img
    }

    /// Un `put_char` di una cella sopra il layer 0 copia il BMP riga per riga
    /// e lo lascia intatto (il testo non cancella l'immagine). Vale sia con
    /// background opaco sia trasparente.
    #[test]
    fn layer0_copiato_riga_per_riga() {
        let img = immagine();
        for bg in [color::BLACK, rgba(0, 0, 0, 0)] {
            let mut fb = alloc::vec![0u32; 32 * 16];
            let mut s = surface(&mut fb);
            // Cella (1,1) = pixel (8,8): l'immagine (8x8) la ricopre esatta.
            s.put_char(1, 1, 1, 0, color::WHITE, bg, false, None, Some((&img, 8, 8, 8, 8)), false);
            for y in 0..8usize {
                for x in 0..8usize {
                    let got = fb[(8 + y) * 32 + (8 + x)];
                    let want = u32::from_le_bytes([y as u8, x as u8, 0x40 + y as u8, 0xFF]);
                    assert_eq!(
                        got, want,
                        "bg={:#010x} pixel ({},{}) del layer 0",
                        bg, x, y
                    );
                }
            }
        }
    }

    /// L'alpha dell'immagine viene rispettato: lo sfondo trasparente del BMP
    /// (`a = 0`) lascia il colore di pagina, i pixel opachi sono l'immagine, i
    /// traslucidi sono il blend dei due.
    #[test]
    fn layer0_alpha_rispettato() {
        // 8x8 bianchi con alpha 0, 0x40, 0x80, 0xFF (poi si ripete).
        let alpha = [0u8, 0x40, 0x80, 0xFF];
        let mut img = alloc::vec::Vec::new();
        for _ in 0..8 {
            for x in 0..8 {
                img.extend_from_slice(&[0xFF, 0xFF, 0xFF, alpha[x % 4]]);
            }
        }
        let mut fb = alloc::vec![0u32; 32 * 16];
        let mut s = surface(&mut fb);
        s.put_char(1, 1, 1, 0, color::WHITE, color::BLACK, false, None, Some((&img, 8, 8, 8, 8)), false);

        let bg = rgba_to_bgra(color::BLACK);
        let white = 0xFFFF_FFFF;
        for x in 0..8usize {
            let got = fb[8 * 32 + 8 + x];
            match alpha[x % 4] {
                0 => assert_eq!(got, bg, "alpha 0: resta il fondo di pagina"),
                0xFF => assert_eq!(got, white, "alpha 255: pixel dell'immagine"),
                a => assert_eq!(got, blend(bg, white, a as u32), "alpha {}", a),
            }
        }
    }

    /// Un bg **opaco colorato** e' un pannello: copre il fondo e **non**
    /// ricompone l'immagine sopra (era il doppio wallpaper sfasato sulle tile
    /// spostate). Un bg **traslucido** invece tinge il fondo gia' presente.
    #[test]
    fn pannello_opaco_copre_traslucido_tinge() {
        let img = immagine();
        let wall = rgba(0x40, 0x80, 0xC0, 0xFF); // "wallpaper" gia' nella superficie
        let panel = rgba(0x20, 0x10, 0x30, 0xFF); // pannello opaco
        let panel_t = rgba(0x20, 0x10, 0x30, 0x80); // pannello traslucido
        let cell = ' ' as u32;

        // (a) compone dal nulla, bg opaco custom + immagine: il pannello copre.
        let mut fb = alloc::vec![0u32; 32 * 16];
        let mut s = surface(&mut fb);
        s.put_char(0, 0, 1, cell, color::WHITE, panel, false, None, Some((&img, 8, 8, 0, 0)), false);
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(fb[y * 32 + x], rgba_to_bgra(panel), "opaco copre ({},{})", x, y);
            }
        }

        // (b) banda gia' presente (bg_ready), bg opaco: copre il fondo.
        let mut fb2 = alloc::vec![rgba_to_bgra(wall); 32 * 16];
        let mut s2 = surface(&mut fb2);
        s2.put_char(0, 0, 1, cell, color::WHITE, panel, false, None, None, true);
        assert_eq!(fb2[0], rgba_to_bgra(panel), "opaco copre la banda");

        // (c) banda gia' presente, bg traslucido: tinge il fondo (non lo lascia,
        // non lo copre). Fondamentale per i pannelli trasparenti del monitor.
        let mut fb3 = alloc::vec![rgba_to_bgra(wall); 32 * 16];
        let mut s3 = surface(&mut fb3);
        s3.put_char(0, 0, 1, cell, color::WHITE, panel_t, false, None, None, true);
        let got = fb3[0];
        assert_ne!(got, rgba_to_bgra(wall), "traslucido: non lascia il fondo");
        assert_ne!(got, rgba_to_bgra(panel), "traslucido: non e' il pieno");
        assert_eq!(got, blend(rgba_to_bgra(wall), rgba_to_bgra(panel), 0x80), "blend col fondo");
    }

    /// I colori sono `0xRRGGBBAA`: l'alpha e' il byte **basso**, il rosso
    /// quello alto. Letto al contrario, `BLACK` risultava trasparente.
    #[test]
    fn colore_rrggbbaa() {
        let c = rgba(0x0B, 0x0D, 0x14, 0xFF);
        assert_eq!(c, 0x0B0D_14FF);
        assert_eq!(alpha(c), 0xFF, "alpha nel byte basso");
        assert_eq!(alpha(rgba(1, 2, 3, 0x80)), 0x80);
        // BGRA in memoria: B, G, R, A.
        assert_eq!(rgba_to_bgra(c), u32::from_le_bytes([0x14, 0x0D, 0x0B, 0xFF]));
        // Il fallback VGA legge gli stessi canali (niente alpha).
        assert_eq!(nearest_vga(rgba(0xFF, 0x5C, 0x70, 0xFF)), 1);
        assert_eq!(nearest_vga(color::WHITE), 7);
    }

    // ── Glifi larghi: lo span di celle ──────────────────────────────
    //
    // La regressione vera (trovata sul framebuffer QEMU): il glifo largo
    // veniva disegnato, poi la cella successiva ci ridipingeva sopra il
    // background e ne restava una cella sola. Ora `put_char` disegna tutto
    // lo span e il renderer non tocca le continuazioni.

    /// `Source` sui byte del font (i test caricano il font vero).
    struct FileSource {
        data: alloc::vec::Vec<u8>,
    }

    impl crate::font::Source for FileSource {
        fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Option<usize> {
            let start = off as usize;
            if start >= self.data.len() {
                return Some(0);
            }
            let n = buf.len().min(self.data.len() - start);
            buf[..n].copy_from_slice(&self.data[start..start + n]);
            Some(n)
        }
    }

    /// Il font del terminale a 16 px (cella 10x22), se il file c'e'.
    fn maple() -> Option<crate::font::Font> {
        let data = std::fs::read("../../third_party/MapleMono-NF-Regular.ttf").ok()?;
        crate::font::Font::load(Box::new(FileSource { data }), 16).ok()
    }

    /// Una surface 40x44 (4x2 celle da 10x22) con il font vero.
    fn surface_16px(fb: &mut [u32]) -> Surface {
        Surface::Pixel(Pixel {
            ptr: fb.as_mut_ptr() as *mut u8,
            width: 40,
            height: 44,
            stride: 40 * 4,
            geom: Geom {
                cols: 4,
                rows: 2,
                cell_w: 10,
                cell_h: 22,
                ascent_px: 16,
                origin_x: 0,
                origin_y: 0,
            },
        })
    }

    /// Il framebuffer di prova parte gia' col fondo di pagina: un pixel a
    /// `0` non e' "background" (il nero vero e' `0x0B0D14FF`), e un test che
    /// confronta col nero senza averlo mai dipinto vede inchiostro ovunque.
    fn fb_di_pagina(w: usize, h: usize) -> alloc::vec::Vec<u32> {
        alloc::vec![rgba_to_bgra(color::BLACK); w * h]
    }

    /// L'orologio Nerd (14 px) con `span = 2` disegna inchiostro **anche
    /// nella seconda cella**: e' quello che la cella successiva cancellava.
    #[test]
    fn glifo_largo_su_due_celle() {
        let Some(mut font) = maple() else { return };
        let mut fb = fb_di_pagina(40, 44);
        let mut s = surface_16px(&mut fb);
        let bg = rgba_to_bgra(color::BLACK);
        s.put_char(0, 0, 2, 0xF520, color::WHITE, color::BLACK, false, Some(&mut font), None, false);
        let mut ink = 0;
        for y in 0..22 {
            for x in 10..20 {
                if fb[y * 40 + x] != bg {
                    ink += 1;
                }
            }
        }
        assert!(ink > 0, "la seconda cella dello span deve avere inchiostro");
        // Il controllo di sanita': la prima cella ha inchiostro davvero (se
        // no il test sopra misurerebbe il nulla).
        let mut ink0 = 0;
        for y in 0..22 {
            for x in 0..10 {
                if fb[y * 40 + x] != bg {
                    ink0 += 1;
                }
            }
        }
        assert!(ink0 > 0, "la testa dello span deve avere inchiostro");
    }

    /// Con `span = 1` lo stesso glifo non sborda: il disegno e' clippato
    /// alla cella (una cella non deve dipingere sopra la vicina).
    #[test]
    fn glifo_largo_clippato_a_una_cella() {
        let Some(mut font) = maple() else { return };
        let mut fb = fb_di_pagina(40, 44);
        let mut s = surface_16px(&mut fb);
        let bg = rgba_to_bgra(color::BLACK);
        s.put_char(0, 0, 1, 0xF520, color::WHITE, color::BLACK, false, Some(&mut font), None, false);
        // La prima cella e' dipinta (il glifo c'e'), la seconda e' intatta.
        let mut ink0 = 0;
        for y in 0..22 {
            for x in 0..10 {
                if fb[y * 40 + x] != bg {
                    ink0 += 1;
                }
            }
        }
        assert!(ink0 > 0, "la testa deve avere inchiostro");
        for y in 0..22 {
            for x in 10..20 {
                assert_eq!(fb[y * 40 + x], bg, "pixel ({},{}) oltre la cella", x, y);
            }
        }
    }

    /// Il background dello span copre tutte le celle: una cella vuota con
    /// `span = 2` (nessun glifo) riempie 20 px.
    #[test]
    fn background_dello_span() {
        let mut fb = alloc::vec![0u32; 40 * 44];
        let mut s = surface_16px(&mut fb);
        let red = rgba_to_bgra(color::RED);
        s.put_char(1, 0, 2, 0, color::WHITE, color::RED, false, None, None, false);
        for y in 0..22 {
            for x in 10..30 {
                assert_eq!(fb[y * 40 + x], red, "pixel ({},{}) del background", x, y);
            }
        }
    }

    // ── T2: memoria (via `volatile`, fill a parole, copie bulk) ──────────

    /// Surface di prova 40x44 (stride = 40*4 byte), grid 4x2 celle 10x22.
    fn surface_40x44(fb: &mut [u32]) -> Surface {
        Surface::Pixel(Pixel {
            ptr: fb.as_mut_ptr() as *mut u8,
            width: 40,
            height: 44,
            stride: 40 * 4,
            geom: Geom {
                cols: 4,
                rows: 2,
                cell_w: 10,
                cell_h: 22,
                ascent_px: 16,
                origin_x: 0,
                origin_y: 0,
            },
        })
    }

    /// Estrae il `Pixel` da una `Surface` di test (panica se VGA).
    fn pixel_mut(s: &mut Surface) -> &mut Pixel {
        match s {
            Surface::Pixel(p) => p,
            Surface::VgaText(_) => panic!("attesa Surface::Pixel"),
        }
    }

    /// `Geom::for_rect`: celle intere dentro il rettangolo, origine in
    /// coordinate schermo, e `local` che la riporta nella tile (D8e).
    #[test]
    fn geom_for_rect_e_local() {
        // Schermo 100x50, celle 10x20: rect (20,10)-(80x40) -> 6 colonne e 2
        // righe, resto orizzontale 20-12*... = 80-60 = 20 px diviso a meta'.
        let g = Geom::for_rect(20, 10, 80, 40, 10, 20, 15);
        assert_eq!((g.cols, g.rows), (8, 2));
        assert_eq!((g.origin_x, g.origin_y), (20, 10));
        // Il resto verticale (40 - 40) e' zero; quello orizzontale (80-80) zero.
        // Con una tile non multipla il resto si centra dentro la tile.
        let h = Geom::for_rect(25, 7, 85, 45, 10, 20, 15);
        assert_eq!((h.cols, h.rows), (8, 2));
        assert_eq!(h.origin_x, 25 + (85 - 80) / 2);
        assert_eq!(h.origin_y, 7 + (45 - 40) / 2);
        let l = h.local(25, 7);
        assert_eq!((l.origin_x, l.origin_y), ((85 - 80) / 2, (45 - 40) / 2));
        // `local` non porta l'origine sotto zero.
        let z = h.local(100, 100);
        assert_eq!((z.origin_x, z.origin_y), (0, 0));
    }

    /// `Pixel::view`: la stessa superficie, ma il clipping e' il rettangolo
    /// della tile — un glifo al bordo non colora il vicino (D8e).
    #[test]
    fn view_clippa_alla_tile() {
        let mut fb = alloc::vec![0u32; 40 * 44];
        let mut s = surface_40x44(&mut fb);
        let base = *pixel_mut(&mut s);
        // Tile in (10,5) 20x22, griglia di 2x1 celle 10x22, origine locale 0.
        let geom = Geom {
            cols: 2,
            rows: 1,
            cell_w: 10,
            cell_h: 22,
            ascent_px: 16,
            origin_x: 0,
            origin_y: 0,
        };
        let mut v = base.view(10, 5, 20, 22, geom);
        v.fill_rect(0, 0, 20, 22, 0x11223344);
        // Dentro la tile: scritto. Fuori: intatto (colonna 9 e 30).
        for y in 0..44u32 {
            for x in 0..40u32 {
                let inside = (10..30).contains(&x) && (5..27).contains(&y);
                let want = if inside { 0x11223344 } else { 0 };
                assert_eq!(fb[(y * 40 + x) as usize], want, "pixel ({},{})", x, y);
            }
        }
    }

    /// `fill_rect` riempie esattamente il rect e nulla fuori (bordi inclusi).
    #[test]
    fn fill_rect_bordi() {
        let mut fb = alloc::vec![0u32; 40 * 44];
        let mut s = surface_40x44(&mut fb);
        let p = pixel_mut(&mut s);
        let red = rgba_to_bgra(color::RED);
        p.fill_rect(10, 5, 10, 7, red);
        // Dentro il rect: tutto rosso.
        for y in 5..12 {
            for x in 10..20 {
                assert_eq!(fb[y * 40 + x], red, "pixel ({},{}) dentro il rect", x, y);
            }
        }
        // Fuori il rect: invariato (zero).
        for y in 0..44 {
            for x in 0..40 {
                if (5..12).contains(&(y as usize)) && (10..20).contains(&(x as usize)) {
                    continue;
                }
                assert_eq!(fb[y * 40 + x], 0, "pixel ({},{}) fuori dal rect", x, y);
            }
        }
    }

    /// `fill` copre interamente stride*height byte.
    #[test]
    fn fill_totale() {
        let mut fb = alloc::vec![0u32; 40 * 44];
        let mut s = surface_40x44(&mut fb);
        let p = pixel_mut(&mut s);
        let blue = rgba_to_bgra(color::BLUE);
        p.fill(blue);
        for v in &fb {
            assert_eq!(*v, blue, "ogni pixel deve essere blue dopo fill");
        }
    }

    /// `blend_row_bgra` non scrive fuori dal rect (x+n > width tronca).
    #[test]
    fn blend_row_confini() {
        // dst e' una riga di 40 pixel (160 byte), stride = 160.
        let mut dst = alloc::vec![0u8; 160];
        // src: 20 pixel bianchi opachi (80 byte).
        let mut src = alloc::vec![0u8; 80];
        for i in (0..80).step_by(4) {
            src[i] = 0xFF;     // B
            src[i + 1] = 0xFF; // G
            src[i + 2] = 0xFF; // R
            src[i + 3] = 0xFF; // A
        }
        // Componiamo 10 pixel a partire da x=35: i primi 5 (35..39) entrano,
        // i restanti 5 escono dal dst (x=40 -> byte_off=160 == len).
        Pixel::blend_row_bgra(&mut dst, 160, 35, 0, 10, &src);
        for i in 0..160 {
            let in_rect = i >= 35 * 4 && i < 40 * 4;
            let expected = if in_rect { 0xFF } else { 0x00 };
            assert_eq!(dst[i], expected, "byte {} deve essere {}", i, expected);
        }
    }

    /// `blit` di una toppa: la riga opaca si copia identica, quella con
    /// alpha < 255 si compone sopra lo sfondo, alpha 0 non tocca niente.
    #[test]
    fn blit_con_alpha_si_compone() {
        let mut fb = alloc::vec![0u32; 40 * 44];
        let blue = rgba_to_bgra(color::BLUE);
        fb.fill(blue);
        let mut s = surface_40x44(&mut fb);
        let p = pixel_mut(&mut s);
        let red = rgba_to_bgra(color::RED);
        let half = blend(blue, red, 128);
        // Toppa 2x3: riga 0 opaca, riga 1 al 50%, riga 2 trasparente.
        let mut src = alloc::vec![0u8; 2 * 3 * 4];
        for row in 0..3 {
            for col in 0..2 {
                let off = (row * 2 + col) * 4;
                let b = red.to_le_bytes();
                src[off] = b[0];
                src[off + 1] = b[1];
                src[off + 2] = b[2];
                src[off + 3] = if row == 0 {
                    0xFF
                } else if row == 1 {
                    128
                } else {
                    0
                };
            }
        }
        p.blit(&src, 8, 0, 0, 2, 3);
        assert_eq!(fb[0], red, "riga opaca: byte copiati");
        assert_eq!(fb[40], half, "riga al 50%: composta col fondo");
        assert_eq!(fb[80], blue, "riga trasparente: il fondo resta");
        // Il blit continua a clippare alla vista.
        p.blit(&src, 8, 39, 0, 2, 3);
        assert_eq!(fb[39], red);
    }


    /// Source 40x44 con un valore unico per pixel (`riga<<8 | colonna`).
    fn sorgente_40x44() -> alloc::vec::Vec<u8> {
        let mut src = alloc::vec![0u8; 40 * 44 * 4];
        for y in 0..44u32 {
            for x in 0..40u32 {
                let v: u32 = (y << 8) | x;
                let off = ((y as usize) * 40 + x as usize) * 4;
                src[off..off + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        src
    }

    /// `copy_from` copia il rect richiesto e clippa a destra/basso.
    #[test]
    fn copy_from_rect() {
        let mut fb = alloc::vec![0u32; 40 * 44];
        let mut s = surface_40x44(&mut fb);
        let p = pixel_mut(&mut s);
        let src = sorgente_40x44();
        p.copy_from(&src, 40 * 4, 10, 5, 10, 7);
        for y in 0..44u32 {
            for x in 0..40u32 {
                let inside = (5..12).contains(&y) && (10..20).contains(&x);
                let want = if inside { (y << 8) | x } else { 0 };
                assert_eq!(fb[(y as usize) * 40 + x as usize], want, "pixel ({},{})", x, y);
            }
        }
        // Clipping: 10 colonne a partire da x=35 -> 5 copiate; 10 righe da
        // y=40 -> 4 copiate. Niente overflow ne' panic.
        p.copy_from(&src, 40 * 4, 35, 40, 10, 10);
        for y in 40..44u32 {
            for x in 35..40u32 {
                assert_eq!(
                    fb[(y as usize) * 40 + x as usize],
                    (y << 8) | x,
                    "clip pixel ({},{})",
                    x,
                    y
                );
            }
        }
        // Fuori dal rect clippato resta il valore precedente (0).
        assert_eq!(fb[(40) * 40 + 34], 0, "x=34 non deve essere coperto");
        assert_eq!(fb[(39) * 40 + 35], 0, "y=39 non deve essere coperto");
    }

    /// `shift_rows_up` porta la riga `y+dy+rr` in `y+rr`; le ultime `dy`
    /// restano invariate.
    #[test]
    fn shift_rows_up_righe() {
        let mut fb = alloc::vec![0u32; 40 * 44];
        for y in 0..44usize {
            for x in 0..40usize {
                fb[y * 40 + x] = y as u32;
            }
        }
        let mut s = surface_40x44(&mut fb);
        let p = pixel_mut(&mut s);
        p.shift_rows_up(0, 0, 40, 44, 1);
        for y in 0..43usize {
            for x in 0..40usize {
                assert_eq!(fb[y * 40 + x], (y + 1) as u32, "riga {} dopo shift", y);
            }
        }
        for x in 0..40usize {
            assert_eq!(fb[43 * 40 + x], 43, "l'ultima riga resta invariata");
        }
    }

    /// `draw_ink` non tocca il background (nessun fill): con `cp = 0` non
    /// cambia nulla, con un glifo cambia solo l'inchiostro.
    #[test]
    fn draw_ink_solo_inchiostro() {
        let Some(mut font) = maple() else { return };
        let page = rgba_to_bgra(color::BLACK);
        let mut fb = alloc::vec![page; 40 * 44];
        let mut s = surface_16px(&mut fb);
        let p = pixel_mut(&mut s);

        // Nessun glifo, nessun cursore: il fondo resta intatto.
        let before = fb.clone();
        p.draw_ink(0, 0, 1, 0, color::WHITE, false, Some(&mut font));
        assert_eq!(fb, before, "cp=0 non deve dipingere nulla");

        // Glifo: c'e' inchiostro, ma non e' un fill (area cambiata < cella).
        p.draw_ink(0, 0, 1, b'A' as u32, color::WHITE, false, Some(&mut font));
        let mut changed = 0;
        for y in 0..22usize {
            for x in 0..10usize {
                if fb[y * 40 + x] != page {
                    changed += 1;
                }
            }
        }
        assert!(changed > 0, "il glifo deve avere inchiostro");
        assert!(changed < 10 * 22, "il background non deve essere riempito");

        // Cursore: blocco pieno su tutto lo span.
        p.draw_ink(1, 0, 1, b' ' as u32, color::WHITE, true, Some(&mut font));
        let white = rgba_to_bgra(color::WHITE);
        for y in 0..22usize {
            for x in 10..20usize {
                assert_eq!(fb[y * 40 + x], white, "cursore pixel ({},{})", x, y);
            }
        }
    }

    /// ADR-0103: `x / 255` senza divisioni e' **esatto** per ogni copertura.
    /// Il test confronta il blend nuovo con la formula originale (divisione)
    /// su colori che coprono tutti i canali: se un solo valore cambia, i
    /// pixel del terminale cambierebbero (e i marker CRC dei test con loro).
    #[test]
    fn blend_senza_divisioni_e_esatto() {
        fn vecchio(bg: u32, fg: u32, cov: u32) -> u32 {
            let mut out = [0u8; 4];
            for i in 0..3 {
                let b = (bg >> (8 * i)) & 0xFF;
                let f = (fg >> (8 * i)) & 0xFF;
                out[i] = ((b * (255 - cov) + f * cov) / 255) as u8;
            }
            out[3] = 0xFF;
            u32::from_le_bytes(out)
        }
        let colori = [
            0x0000_0000u32,
            0x00FF_FFFF,
            0x0011_2233,
            0x00A0_B0C0,
            0x007F_7F7F,
            0x00FF_00_00,
            0x0000_FF00,
        ];
        for &bg in colori.iter() {
            for &fg in colori.iter() {
                for cov in 0..=255u32 {
                    assert_eq!(
                        blend(bg, fg, cov),
                        vecchio(bg, fg, cov),
                        "bg={:#010x} fg={:#010x} cov={}",
                        bg,
                        fg,
                        cov
                    );
                }
            }
        }
    }
}
