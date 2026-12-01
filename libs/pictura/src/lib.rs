//! `pictura` — disegno in **bitmap** per le toppe del terminale (ADR-0097,
//! ADR-0099).
//!
//! Una toppa e' un buffer RGBA (BGRA in memoria, l'ordine del framebuffer) che
//! si disegna **sotto** le celle: le primitive qui sotto riempiono quel buffer,
//! non conoscono il terminale, il font ne' il server. Chi le usa decide dove
//! finisce il risultato (una toppa in modalita' testo, la superficie di una
//! finestra in modalita' grafica).
//!
//! Le primitive sono scelte per **degradare bene** in celle: barre, linee,
//! rettangoli e grafici a barre sono leggibili anche a 10×22 pixel, mentre una
//! curva fine no. Il testo non e' qui: in modalita' testo lo scrive l'app con
//! `sess::out`, in grafica arrivera' col rasterizzatore proporzionale.
//!
//! Nessuna dipendenza dal sistema: si prova sull'host, pixel per pixel.

#![no_std]

extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;

/// Colore in formato framebuffer: `0xAARRGGBB`? No — BGRA in memoria.
///
/// Convenzione identica a `term::grid::color` / `term::surface`: un `u32`
/// impacchettato come **B** nei bit 0..8, **G** 8..16, **R** 16..24, **A**
/// 24..32.
pub type Color = u32;

/// Costruisce un colore opaco da R, G, B.
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    (b as u32) | ((g as u32) << 8) | ((r as u32) << 16) | 0xFF00_0000
}

/// L'alpha di un colore (0 = trasparente, 255 = opaco).
pub const fn alpha(c: Color) -> u8 {
    (c >> 24) as u8
}

/// Lo stesso colore con un altro alpha.
pub const fn with_alpha(c: Color, a: u8) -> Color {
    (c & 0x00FF_FFFF) | ((a as u32) << 24)
}

/// Composizione **source-over** non premoltiplicata: `src` sopra `dst`.
///
/// Gestisce anche un `dst` trasparente (una toppa che si costruisce dal
/// nulla): il risultato conserva l'alpha di `src` e il suo colore. Con
/// `src` opaco ritorna `src` (il percorso veloce che tiene identici i
/// disegni gia' esistenti).
fn blend_over(dst: Color, src: Color) -> Color {
    let sa = alpha(src) as u32;
    if sa == 0xFF {
        return src;
    }
    if sa == 0 {
        return dst;
    }
    let da = alpha(dst) as u32;
    // `out_a * 255`, cosi' i denominatori restano interi.
    let out_a_num = sa * 255 + da * (255 - sa);
    if out_a_num == 0 {
        return 0;
    }
    let mut out = 0u32;
    for i in 0..3 {
        let s = ((src >> (8 * i)) & 0xFF) as u32;
        let d = ((dst >> (8 * i)) & 0xFF) as u32;
        let v = (s * sa * 255 + d * da * (255 - sa)) / out_a_num;
        out |= v.min(255) << (8 * i);
    }
    out | ((out_a_num / 255) << 24)
}

/// Una superficie BGRA su cui disegnare, con clip ai bordi.
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// `w * h * 4` byte, BGRA.
    pub data: Vec<u8>,
}

impl Canvas {
    /// Tela `w×h` riempita di `bg`.
    pub fn new(w: usize, h: usize, bg: Color) -> Canvas {
        let mut data = vec![0u8; w * h * 4];
        let b = bg.to_le_bytes();
        for px in data.chunks_exact_mut(4) {
            px.copy_from_slice(&b);
        }
        Canvas { w, h, data }
    }

    /// Il colore del pixel `(x, y)` (`None` fuori).
    pub fn pixel(&self, x: usize, y: usize) -> Option<Color> {
        if x >= self.w || y >= self.h {
            return None;
        }
        let o = (y * self.w + x) * 4;
        Some(u32::from_le_bytes([
            self.data[o],
            self.data[o + 1],
            self.data[o + 2],
            self.data[o + 3],
        ]))
    }

    /// Il framebuffer da consegnare a `sess::patch`.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// Un pixel, se dentro. Con `alpha < 255` il colore si **compone** sopra
    /// quello gia' presente (source-over non premoltiplicato): e' cosi' che
    /// una toppa puo' lasciar vedere il wallpaper (ADR-0099, addendum).
    /// `alpha == 0` non tocca niente.
    pub fn put(&mut self, x: usize, y: usize, c: Color) {
        if x >= self.w || y >= self.h {
            return;
        }
        let o = (y * self.w + x) * 4;
        let a = alpha(c);
        if a == 0 {
            return;
        }
        if a == 0xFF {
            self.data[o..o + 4].copy_from_slice(&c.to_le_bytes());
            return;
        }
        let dst = u32::from_le_bytes([
            self.data[o],
            self.data[o + 1],
            self.data[o + 2],
            self.data[o + 3],
        ]);
        self.data[o..o + 4].copy_from_slice(&blend_over(dst, c).to_le_bytes());
    }

    /// Riempie un rettangolo (il percorso opaco resta quello di sempre: un
    /// `copy_from_slice` per pixel, nessun blend).
    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, c: Color) {
        if w == 0 || h == 0 || alpha(c) == 0 {
            return;
        }
        let x1 = (x + w).min(self.w);
        let y1 = (y + h).min(self.h);
        if x >= x1 || y >= y1 {
            return;
        }
        if alpha(c) != 0xFF {
            for yy in y..y1 {
                for xx in x..x1 {
                    self.put(xx, yy, c);
                }
            }
            return;
        }
        let b = c.to_le_bytes();
        for yy in y..y1 {
            let base = (yy * self.w + x) * 4;
            for xx in x..x1 {
                let o = base + (xx - x) * 4;
                self.data[o..o + 4].copy_from_slice(&b);
            }
        }
    }

    /// Bordo di un rettangolo, `t` pixel di spessore (verso l'interno).
    pub fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, t: usize, c: Color) {
        if w == 0 || h == 0 {
            return;
        }
        let t = t.max(1).min(w).min(h);
        self.fill(x, y, w, t, c);
        self.fill(x, y + h - t, w, t, c);
        self.fill(x, y, t, h, c);
        self.fill(x + w - t, y, t, h, c);
    }

    /// Bordo di un rettangolo **centrato sul suo perimetro**: disegna sulle
    /// linee di confine di `(x, y, w, h)` (sopra, sotto, sinistra, destra,
    /// angoli), creando padding dentro (tra bordo e contenuto) e fuori
    /// (tra bordo e le celle circostanti). Con `t = 1` il bordo cade sulla
    /// riga/colonna di confine del rect.
    pub fn stroke_centered(&mut self, x: usize, y: usize, w: usize, h: usize, t: usize, c: Color) {
        if w == 0 || h == 0 {
            return;
        }
        let t = t.max(1).min(w).min(h);
        // Riga sopra e sotto (sulle linee di confine).
        self.fill(x, y, w, t, c);
        self.fill(x, y + h - t, w, t, c);
        // Colonne sinistra e destra (tra sopra e sotto, per non ridisegnare
        // gli angoli due volte).
        let mid_h = h.saturating_sub(2 * t);
        if mid_h > 0 {
            self.fill(x, y + t, t, mid_h, c);
            self.fill(x + w - t, y + t, t, mid_h, c);
        }
    }

    /// Riga orizzontale.
    pub fn hline(&mut self, x: usize, y: usize, w: usize, c: Color) {
        self.fill(x, y, w, 1, c);
    }

    /// Riga verticale.
    pub fn vline(&mut self, x: usize, y: usize, h: usize, c: Color) {
        self.fill(x, y, 1, h, c);
    }

    /// Segmento (Bresenham), spesso `t` pixel: serve ai rami di un grafo.
    pub fn line(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, t: usize, c: Color) {
        let (mut x0, mut y0) = (x0 as i32, y0 as i32);
        let (x1, y1) = (x1 as i32, y1 as i32);
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            if t <= 1 {
                self.put(x0 as usize, y0 as usize, c);
            } else {
                self.fill(x0 as usize, y0 as usize, t, t, c);
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Barra di riempimento orizzontale: `permille` (0..=1000) del rettangolo.
    /// A celle si legge benissimo (e' la forma che degrada meglio).
    pub fn bar(&mut self, x: usize, y: usize, w: usize, h: usize, permille: u32, bg: Color, fg: Color) {
        self.fill(x, y, w, h, bg);
        let full = ((w as u32 * permille.min(1000)) / 1000) as usize;
        if full > 0 {
            self.fill(x, y, full, h, fg);
        }
    }

    /// Grafico a barre verticali (sparkline) di `values` nel rettangolo:
    /// ogni valore e' scalato sul massimo. Colonne da 1 px, una per valore.
    pub fn sparkline(&mut self, x: usize, y: usize, w: usize, h: usize, values: &[u64], c: Color) {
        if values.is_empty() || w == 0 || h == 0 {
            return;
        }
        let max = values.iter().copied().max().unwrap_or(0).max(1);
        let n = values.len().min(w);
        for (i, &v) in values[..n].iter().enumerate() {
            let bh = ((v as u128 * h as u128) / max as u128) as usize;
            let bh = bh.min(h).max(if v > 0 { 1 } else { 0 });
            if bh > 0 {
                self.fill(x + i, y + h - bh, 1, bh, c);
            }
        }
    }

    /// Gradiente **verticale** (uno per riga): `top` in cima, `bottom` in
    /// fondo. I canali si interpolano in linea retta, **alpha compreso**:
    /// e' l'area sfumata dei grafici (il fondo del chart).
    pub fn vgradient(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        top: Color,
        bottom: Color,
    ) {
        if w == 0 || h == 0 {
            return;
        }
        for yy in 0..h {
            let t = if h > 1 {
                (yy as u32 * 255) / (h as u32 - 1)
            } else {
                0
            };
            self.fill(x, y + yy, w, 1, lerp_color(top, bottom, t));
        }
    }

    /// Rettangolo con **angoli arrotondati** di raggio `r`, clippato alla
    /// tela. Il bordo del cerchio e' antialiasato con 4×4 sub-campioni: con
    /// un canvas **trasparente** i pixel fuori dal raggio restano trasparenti
    /// (e la toppa lascia vedere il wallpaper); con un fondo opaco si fondono
    /// con esso.
    pub fn round_rect(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        r: usize,
        c: Color,
    ) {
        if w == 0 || h == 0 || alpha(c) == 0 {
            return;
        }
        let r = r.min(w / 2).min(h / 2);
        if r == 0 {
            self.fill(x, y, w, h, c);
            return;
        }
        // Bande piene: centro, poi sopra/sotto fra i due angoli.
        self.fill(x, y + r, w, h - 2 * r, c);
        self.fill(x + r, y, w - 2 * r, r, c);
        self.fill(x + r, y + h - r, w - 2 * r, r, c);
        // I quattro angoli, con la copertura dei sub-campioni.
        for j in 0..r {
            for i in 0..r {
                let cov = corner_coverage(i, j, r);
                self.put_cov(x + i, y + j, c, cov);
                self.put_cov(x + w - 1 - i, y + j, c, cov);
                self.put_cov(x + i, y + h - 1 - j, c, cov);
                self.put_cov(x + w - 1 - i, y + h - 1 - j, c, cov);
            }
        }
    }

    /// Barra **a capsula**: fondo arrotondato + riempimento proporzionale
    /// (`permille` 0..=1000) anch'esso arrotondato. E' la barra dei pannelli
    /// (memoria, carico): a celle resta leggibile perche' il riempimento e'
    /// comunque una frazione orizzontale.
    pub fn round_bar(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        permille: u32,
        bg: Color,
        fg: Color,
    ) {
        self.round_rect(x, y, w, h, h / 2, bg);
        let full = ((w as u32 * permille.min(1000)) / 1000) as usize;
        if full > 0 {
            let r = (h / 2).min(full / 2);
            self.round_rect(x, y, full, h, r, fg);
        }
    }

    /// Polilinea spessa `t` pixel (i segmenti sono delimitati dai punti):
    /// e' la **linea** del grafico. Il glow sono piu' passate con alpha
    /// decrescente, fatte dal chiamante.
    pub fn polyline(&mut self, points: &[(usize, usize)], t: usize, c: Color) {
        for pair in points.windows(2) {
            self.line(pair[0].0, pair[0].1, pair[1].0, pair[1].1, t.max(1), c);
        }
    }

    /// Arco di **corona circolare**, antialiasato con 4×4 sub-campioni.
    ///
    /// `from`/`to` sono permille di giro con **0 = ore 12** e senso orario
    /// (`from <= to`, `to - from <= 1000`); `radius` e' la linea di mezzeria e
    /// `thickness` lo spessore. A `from = 0, to = 1000` e' un anello chiuso:
    /// e' cosi' che il `Gauge` disegna traccia e valore. Un angolo a caso
    /// sarebbe una polilinea a scalini; qui la copertura e' per sub-campione e
    /// l'angolo si calcola **una volta per pixel** (al centro), non 16 volte.
    pub fn arc(
        &mut self,
        cx: usize,
        cy: usize,
        radius: usize,
        thickness: usize,
        from: u32,
        to: u32,
        c: Color,
    ) {
        if alpha(c) == 0 || radius == 0 || thickness == 0 {
            return;
        }
        let from = from.min(1000);
        let to = to.min(1000);
        let span = to.saturating_sub(from);
        if span == 0 {
            return;
        }
        // Mezzo spessore in ottavi di pixel: il test e' su distanze al quadrato
        // (niente radici).
        let half8 = thickness as i64 * 4;
        let r8 = radius as i64 * 8;
        let inner2 = (r8 - half8).max(0).pow(2);
        let outer2 = (r8 + half8).pow(2);
        let ext = radius + thickness / 2 + 1;
        let x0 = cx.saturating_sub(ext);
        let y0 = cy.saturating_sub(ext);
        let x1 = cx.saturating_add(ext).saturating_add(1).min(self.w);
        let y1 = cy.saturating_add(ext).saturating_add(1).min(self.h);
        let full = span >= 1000;
        for y in y0..y1 {
            for x in x0..x1 {
                let mut cov = 0u32;
                for sy in 0..4i64 {
                    for sx in 0..4i64 {
                        let dx = 8 * x as i64 + 2 * sx + 1 - 8 * cx as i64;
                        let dy = 8 * y as i64 + 2 * sy + 1 - 8 * cy as i64;
                        let d2 = dx * dx + dy * dy;
                        if d2 >= inner2 && d2 <= outer2 {
                            cov += 1;
                        }
                    }
                }
                if cov == 0 {
                    continue;
                }
                if !full {
                    let a = angle_permille(x as i64 - cx as i64, y as i64 - cy as i64);
                    let rel = (a + 1000 - from) % 1000;
                    if rel > span {
                        continue;
                    }
                }
                self.put_cov(x, y, c, cov);
            }
        }
    }

    /// Un pixel con copertura `cov` (0..=16): moltiplica l'alpha del colore.
    fn put_cov(&mut self, x: usize, y: usize, c: Color, cov: u32) {
        if cov == 0 {
            return;
        }
        let a = (alpha(c) as u32 * cov.min(16)) / 16;
        self.put(x, y, with_alpha(c, a as u8));
    }
}

/// Interpolazione lineare fra due colori (`t` 0..=255), alpha compreso.
///
/// E' il ponte fra due stop di una **rampa** (la striscia di calore, la scala
/// di carico) e fra due colori del tema: chi disegna non inventa miscele.
pub fn lerp(a: Color, b: Color, t: u32) -> Color {
    lerp_color(a, b, t)
}

/// Interpolazione lineare interna (la stessa di [`lerp`], usata dal gradiente
/// verticale piu' in alto in questo file).
fn lerp_color(a: Color, b: Color, t: u32) -> Color {
    let t = t.min(255);
    let mut out = 0u32;
    for i in 0..4 {
        let ca = (a >> (8 * i)) & 0xFF;
        let cb = (b >> (8 * i)) & 0xFF;
        let v = (ca * (255 - t) + cb * t + 127) / 255;
        out |= v.min(255) << (8 * i);
    }
    out
}

/// Copertura (0..=16) del pixel `(i, j)` di un angolo arrotondato di raggio
/// `r`, misurato **verso l'interno** dallo spigolo: il centro del cerchio
/// sta a `(r, r)`. Le distanze sono in ottavi di pixel, quindi il confronto
/// e' intero (niente `sqrt`).
fn corner_coverage(i: usize, j: usize, r: usize) -> u32 {
    let r8 = 8 * r as i32;
    let r2 = r8 * r8;
    let mut inside = 0;
    for sy in 0..4 {
        let dy = 8 * j as i32 + (2 * sy + 1) - r8;
        for sx in 0..4 {
            let dx = 8 * i as i32 + (2 * sx + 1) - r8;
            if dx * dx + dy * dy <= r2 {
                inside += 1;
            }
        }
    }
    inside
}

/// Angolo in **permille di giro** (0 = ore 12, senso orario) di una direzione
/// in coordinate schermo (`y` cresce verso il basso).
///
/// Aritmetica intera, niente `atan2` (che in `core` non c'e'): la tangente si
/// cerca in una tabella di 8 segmenti da 5.625°, quindi l'errore e' sotto un
/// permille di giro — su un raggio di 30 px meno di 0.2 px, invisibile.
fn angle_permille(dx: i64, dy: i64) -> u32 {
    if dx == 0 && dy == 0 {
        return 0;
    }
    let u = dx; // verso destra
    let v = -dy; // verso l'alto
    // Base del quadrante e correzione (in permille) verso l'interno.
    let (base, off) = if v >= 0 {
        if u >= 0 {
            if v >= u {
                (0i64, atan45(u, v))
            } else {
                (250, -atan45(v, u))
            }
        } else {
            let a = -u;
            if v >= a {
                (1000, -atan45(a, v))
            } else {
                (750, atan45(v, a))
            }
        }
    } else {
        let b = -v;
        if u >= 0 {
            if u >= b {
                (250, atan45(b, u))
            } else {
                (500, -atan45(u, b))
            }
        } else {
            let a = -u;
            if b >= a {
                (500, atan45(a, b))
            } else {
                (750, -atan45(b, a))
            }
        }
    };
    (base + off).rem_euclid(1000) as u32
}

/// Tangenti dei 9 bordi dei segmenti (passo 5.625°), in millesimi.
const TAN8: [i64; 9] = [0, 99, 199, 303, 414, 535, 668, 821, 1000];

/// `atan(num / den)` in permille di giro, per `0 <= num <= den` (cioe' 0..45°).
fn atan45(num: i64, den: i64) -> i64 {
    if den <= 0 {
        return 125;
    }
    let r = (num.clamp(0, den) * 1000) / den; // 0..=1000 (la tangente)
    let mut k = 0usize;
    while k < 8 && r > TAN8[k + 1] {
        k += 1;
    }
    let (lo, hi) = (TAN8[k], TAN8[k + 1]);
    let inner = if hi > lo { (r - lo) * 1000 / (hi - lo) } else { 0 };
    // 8 segmenti da 125‰ di giro: `inner` e' la frazione del segmento.
    let units = k as i64 * 125 + inner * 125 / 1000;
    units / 8
}

#[cfg(test)]
mod tests {
    use super::*;

    const BG: Color = rgb(0, 0, 0);
    const FG: Color = rgb(255, 0, 0);

    #[test]
    fn nuovo_e_pixel() {
        let c = Canvas::new(4, 3, BG);
        assert_eq!((c.w, c.h), (4, 3));
        assert_eq!(c.bytes().len(), 4 * 3 * 4);
        assert_eq!(c.pixel(0, 0), Some(BG));
        assert_eq!(c.pixel(4, 0), None);
        // BGRA in memoria: nero opaco, poi rosso puro = B=0, G=0, R=255, A=255.
        assert_eq!(&c.bytes()[0..4], &[0, 0, 0, 255]);
        let mut d = Canvas::new(1, 1, FG);
        d.put(0, 0, FG);
        assert_eq!(&d.bytes()[0..4], &[0, 0, 255, 255]);
    }

    #[test]
    fn fill_e_clip() {
        let mut c = Canvas::new(4, 2, BG);
        c.fill(2, 0, 10, 10, FG); // sborda: clippa
        assert_eq!(c.pixel(2, 0), Some(FG));
        assert_eq!(c.pixel(3, 1), Some(FG));
        assert_eq!(c.pixel(1, 0), Some(BG));
        // Fuori non esplode.
        c.put(99, 99, FG);
    }

    #[test]
    fn bordo() {
        let mut c = Canvas::new(6, 4, BG);
        c.rect(0, 0, 6, 4, 1, FG);
        assert_eq!(c.pixel(0, 0), Some(FG));
        assert_eq!(c.pixel(5, 3), Some(FG));
        assert_eq!(c.pixel(5, 0), Some(FG));
        assert_eq!(c.pixel(0, 3), Some(FG));
        // Dentro resta il fondo.
        assert_eq!(c.pixel(1, 1), Some(BG));
        assert_eq!(c.pixel(4, 2), Some(BG));
    }

    #[test]
    fn barra_proporzionale() {
        let mut c = Canvas::new(10, 2, BG);
        c.bar(0, 0, 10, 2, 500, BG, FG);
        for x in 0..10 {
            let want = if x < 5 { FG } else { BG };
            assert_eq!(c.pixel(x, 0), Some(want), "colonna {}", x);
        }
        // Permille fuori scala: clampa.
        c.bar(0, 0, 10, 1, 5000, BG, FG);
        assert_eq!(c.pixel(9, 0), Some(FG));
    }

    #[test]
    fn sparkline_scala_sul_massimo() {
        let mut c = Canvas::new(3, 4, BG);
        c.sparkline(0, 0, 3, 4, &[0, 2, 4], FG);
        // 0 = niente, 2 = meta' (2 righe dal basso), 4 = tutta l'altezza.
        assert_eq!(c.pixel(0, 3), Some(BG));
        assert_eq!(c.pixel(1, 3), Some(FG));
        assert_eq!(c.pixel(1, 1), Some(BG));
        assert_eq!(c.pixel(2, 0), Some(FG));
        assert_eq!(c.pixel(2, 3), Some(FG));
    }

    #[test]
    fn linea_e_spessore() {
        let mut c = Canvas::new(5, 5, BG);
        c.line(0, 4, 4, 0, 1, FG);
        assert_eq!(c.pixel(0, 4), Some(FG));
        assert_eq!(c.pixel(4, 0), Some(FG));
        assert_eq!(c.pixel(2, 2), Some(FG));
        assert_eq!(c.pixel(0, 0), Some(BG));
        // Spessa: 2×2.
        let mut d = Canvas::new(5, 5, BG);
        d.line(0, 0, 0, 0, 2, FG);
        assert_eq!(d.pixel(1, 1), Some(FG));
    }

    fn parts(c: Color) -> (u8, u8, u8) {
        (((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8)
    }

    #[test]
    fn alpha_si_compone_col_fondo() {
        assert_eq!(alpha(with_alpha(FG, 7)), 7);
        let mut c = Canvas::new(2, 1, BG);
        c.put(0, 0, with_alpha(FG, 128));
        let p = c.pixel(0, 0).unwrap();
        assert_eq!(alpha(p), 255, "il fondo e' opaco");
        assert_eq!(parts(p), (128, 0, 0), "rosso al 50% su nero");
        // Alpha zero: il pixel non si tocca.
        c.put(1, 0, with_alpha(FG, 0));
        assert_eq!(c.pixel(1, 0), Some(BG));
        // Il riempimento segue la stessa regola.
        c.fill(0, 0, 2, 1, with_alpha(FG, 0));
        assert_eq!(c.pixel(0, 0), Some(p));
    }

    #[test]
    fn gradiente_verticale_alpha_compreso() {
        let mut c = Canvas::new(1, 3, 0);
        c.vgradient(0, 0, 1, 3, rgb(255, 0, 0), rgb(0, 0, 255));
        assert_eq!(c.pixel(0, 0), Some(rgb(255, 0, 0)));
        assert_eq!(c.pixel(0, 2), Some(rgb(0, 0, 255)));
        let (r, _, b) = parts(c.pixel(0, 1).unwrap());
        assert!(r > 100 && b > 100, "meta' strada: r={} b={}", r, b);
        // Un gradiente verso il trasparente conserva l'alpha (area del chart).
        let mut d = Canvas::new(1, 3, 0);
        d.vgradient(0, 0, 1, 3, with_alpha(FG, 200), with_alpha(FG, 0));
        assert_eq!(alpha(d.pixel(0, 0).unwrap()), 200);
        assert_eq!(alpha(d.pixel(0, 2).unwrap()), 0);
    }

    #[test]
    fn angoli_arrotondati_e_trasparenza() {
        let mut c = Canvas::new(10, 6, 0);
        c.round_rect(0, 0, 10, 6, 3, FG);
        // Fuori dal raggio il pixel resta **trasparente** (il wallpaper si vede).
        assert_eq!(c.pixel(0, 0), Some(0));
        // Centro e fascia piena.
        assert_eq!(c.pixel(5, 3), Some(FG));
        assert_eq!(c.pixel(5, 0), Some(FG));
        // Bordo del cerchio: copertura parziale (antialias), non 0 ne' 255.
        let a = alpha(c.pixel(0, 1).unwrap());
        assert!(a > 0 && a < 255, "alpha di bordo = {}", a);
        // Su un fondo opaco l'angolo si fonde invece di restare scoperto.
        let mut d = Canvas::new(10, 6, BG);
        d.round_rect(0, 0, 10, 6, 3, FG);
        assert_eq!(d.pixel(0, 0), Some(BG));
    }

    #[test]
    fn barra_a_capsula_proporzionale() {
        let base = rgb(1, 2, 3);
        let mut c = Canvas::new(20, 8, base);
        c.round_bar(0, 0, 20, 8, 500, BG, FG);
        assert_eq!(c.pixel(5, 4), Some(FG));
        assert_eq!(c.pixel(15, 4), Some(BG));
        // L'angolo del track non e' dipinto: resta il fondo della tela.
        assert_eq!(c.pixel(0, 0), Some(base));
        // 0 per mille: solo il track.
        let mut d = Canvas::new(20, 8, base);
        d.round_bar(0, 0, 20, 8, 0, BG, FG);
        assert_eq!(d.pixel(0, 4), Some(BG));
        assert_eq!(d.pixel(19, 4), Some(BG));
    }

    #[test]
    fn polilinea_attraversa_i_punti() {
        let mut c = Canvas::new(5, 5, BG);
        c.polyline(&[(0, 4), (2, 2), (4, 0)], 1, FG);
        assert_eq!(c.pixel(0, 4), Some(FG));
        assert_eq!(c.pixel(2, 2), Some(FG));
        assert_eq!(c.pixel(4, 0), Some(FG));
        assert_eq!(c.pixel(0, 0), Some(BG));
    }

    #[test]
    fn angoli_di_riferimento() {
        // 0 = ore 12, 250 = ore 3, 500 = ore 6, 750 = ore 9.
        assert_eq!(angle_permille(0, -5), 0);
        assert_eq!(angle_permille(5, 0), 250);
        assert_eq!(angle_permille(0, 5), 500);
        assert_eq!(angle_permille(-5, 0), 750);
        // Diagonali: 45° = 125, 135° = 375, 225° = 625, 315° = 875.
        for (dx, dy, want) in [
            (5i64, -5i64, 125u32),
            (5, 5, 375),
            (-5, 5, 625),
            (-5, -5, 875),
        ] {
            let got = angle_permille(dx, dy);
            assert!(
                got.abs_diff(want) <= 2,
                "direzione ({}, {}): {} invece di {}",
                dx,
                dy,
                got,
                want
            );
        }
    }

    #[test]
    fn anello_intero() {
        let mut c = Canvas::new(20, 20, 0);
        c.arc(10, 10, 6, 2, 0, 1000, FG);
        // Vertice alto, destro, basso e sinistro: tutti dipinti.
        for (x, y) in [(10, 4), (16, 10), (10, 16), (4, 10)] {
            let a = alpha(c.pixel(x, y).unwrap());
            assert!(a > 200, "punto ({}, {}) alpha {}", x, y, a);
        }
        // Centro e angoli della tela: intatti (e' un anello, non un cerchio).
        assert_eq!(c.pixel(10, 10), Some(0));
        assert_eq!(c.pixel(0, 0), Some(0));
    }

    #[test]
    fn arco_parziale_e_antialias() {
        let mut c = Canvas::new(20, 20, 0);
        // Mezzo giro: da ore 12 a ore 6 passando per destra (0..500).
        c.arc(10, 10, 6, 2, 0, 500, FG);
        assert!(alpha(c.pixel(10, 4).unwrap()) > 200, "vertice alto");
        assert!(alpha(c.pixel(16, 10).unwrap()) > 200, "destra");
        assert!(alpha(c.pixel(10, 16).unwrap()) > 200, "fondo (fine arco)");
        assert_eq!(c.pixel(4, 10), Some(0), "sinistra: fuori dall'arco");
        // Il bordo dell'anello e' antialiasato: c'e' un pixel con alpha
        // parziale (ne' 0 ne' 255).
        let mut parziale = false;
        for y in 0..20 {
            for x in 0..20 {
                let a = alpha(c.pixel(x, y).unwrap());
                if a > 0 && a < 255 {
                    parziale = true;
                }
            }
        }
        assert!(parziale, "nessun pixel di bordo antialiasato");
        // Arco vuoto o fuori scala: non disegna.
        let mut d = Canvas::new(8, 8, 0);
        d.arc(4, 4, 3, 2, 500, 500, FG);
        d.arc(4, 4, 0, 2, 0, 1000, FG);
        d.arc(4, 4, 3, 0, 0, 1000, FG);
        assert_eq!(d.bytes().iter().filter(|&&b| b != 0).count(), 0);
    }

    #[test]
    fn lerp_fra_due_colori() {
        assert_eq!(lerp(BG, FG, 0), BG);
        assert_eq!(lerp(BG, FG, 255), FG);
        let (r, g, b) = parts(lerp(BG, FG, 128));
        assert!(r > 100 && r < 160 && g == 0 && b == 0, "meta': {}", r);
        // Anche l'alpha si interpola (le aree dei grafici).
        let a = lerp(with_alpha(FG, 0), with_alpha(FG, 200), 128);
        assert!(alpha(a) > 80 && alpha(a) < 120, "alpha {}", alpha(a));
    }

    #[test]
    fn bordo_centrato_sul_perimetro() {
        let mut c = Canvas::new(10, 8, BG);
        c.stroke_centered(2, 2, 6, 4, 1, FG);
        // Riga sopra e sotto sul confine.
        for x in 2..8 {
            assert_eq!(c.pixel(x, 2).unwrap(), FG, "sopra x={}", x);
            assert_eq!(c.pixel(x, 5).unwrap(), FG, "sotto x={}", x);
        }
        // Colonne sinistra e destra sul confine.
        for y in 2..=5 {
            assert_eq!(c.pixel(2, y).unwrap(), FG, "sinistra y={}", y);
            assert_eq!(c.pixel(7, y).unwrap(), FG, "destra y={}", y);
        }
        // Dentro e fuori sono background (nessun riempimento extra).
        assert_eq!(c.pixel(3, 3).unwrap(), BG, "dentro");
        assert_eq!(c.pixel(1, 2).unwrap(), BG, "fuori a sinistra");
        assert_eq!(c.pixel(8, 2).unwrap(), BG, "fuori a destra");
    }

    #[test]
    fn bordo_centrato_spessore_piu_di_uno() {
        let mut c = Canvas::new(12, 10, BG);
        c.stroke_centered(3, 3, 6, 4, 2, FG);
        // Con t=2 il bordo occupa 2 px sopra e sotto, 2 px a sinistra/destra.
        for x in 3..9 {
            assert_eq!(c.pixel(x, 3).unwrap(), FG, "sopra x={}", x);
            assert_eq!(c.pixel(x, 5).unwrap(), FG, "sotto x={}", x);
        }
        // Le colonne laterali coprono le righe interne (tra sopra e sotto).
        assert_eq!(c.pixel(3, 4).unwrap(), FG, "sinistra interna");
        assert_eq!(c.pixel(8, 4).unwrap(), FG, "destra interna");
    }
}
