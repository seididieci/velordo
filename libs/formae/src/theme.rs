//! Il **look** in un posto solo: la palette della reference GTUI (ADR-0106) —
//! pagina, pannelli, testo, bordi, traccia, accenti, tinte per testo, scala di
//! carico. Una decisione, non un colore sparso nei widget.
//!
//! Le regole della palette, oltre ai valori:
//!
//! - **accenti puri per le forme, tinte chiare per il testo** (un titolo e'
//!   `text_accent`, non `accent` puro: a celle il secondo e' faticoso);
//! - **il colore non e' mai l'unica informazione**: la scala di carico colora,
//!   ma il valore resta scritto accanto (`fmt::percent`);
//! - **massimo tre serie** per grafico (`accent`, `accent2`, `accent3`);
//! - il tema e' l'**unico** posto in cui un colore viene scelto: i componenti
//!   ricevono i token, non li inventano.

use pictura::{lerp, rgb, with_alpha, Color};

use crate::Style;

/// Converte un colore `pictura` (`0xAARRGGBB`) nel colore di **cella** del
/// terminale (`0xRRGGBBAA`, la convenzione di `term::grid::color`).
pub const fn cell_color(c: Color) -> u32 {
    let r = (c >> 16) & 0xFF;
    let g = (c >> 8) & 0xFF;
    let b = c & 0xFF;
    let a = (c >> 24) & 0xFF;
    (r << 24) | (g << 16) | (b << 8) | a
}

/// Una **rampa** a stop fissi: il colore di un valore in permille.
///
/// Serve alla striscia di calore (`Heatstrip`) e alla scala di carico: cinque
/// stop dalla palette, interpolati con `pictura::lerp`. E' il modo per non
/// avere una tabella di colori copiata in ogni widget.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub stops: [Color; 5],
}

impl Ramp {
    /// Dal blu notte al magenta: la striscia termica della reference.
    pub const HEAT: Ramp = Ramp {
        stops: [
            rgb(0x2B, 0x35, 0x66),
            rgb(0x44, 0x58, 0xB8),
            rgb(0x5B, 0x7C, 0xFF),
            rgb(0x8B, 0x5C, 0xF6),
            rgb(0xC4, 0x5C, 0xFF),
        ],
    };

    /// La rampa della **scala di carico** (blu → viola → magenta).
    pub const LOAD: Ramp = Ramp {
        stops: [
            rgb(0x5B, 0x7C, 0xFF),
            rgb(0x6C, 0x70, 0xFB),
            rgb(0x8B, 0x5C, 0xF6),
            rgb(0xA8, 0x5C, 0xFA),
            rgb(0xC4, 0x5C, 0xFF),
        ],
    };

    /// Il colore del valore `permille` (0..=1000).
    pub fn at(&self, permille: u32) -> Color {
        let p = permille.min(1000) as u64;
        let seg = ((p * 4) / 1000) as usize;
        if seg >= 4 {
            return self.stops[4];
        }
        let within = ((p * 4) % 1000) as u32; // 0..1000 dentro il segmento
        lerp(self.stops[seg], self.stops[seg + 1], within * 255 / 1000)
    }
}

/// I colori dell'interfaccia.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Fondo della superficie (wallpaper/pagina).
    pub page: Color,
    /// Superficie di un pannello opaco (dialoghi, finestre flottanti).
    pub surface: Color,
    /// Superficie di una card: `surface` **opaco**. Nella TUI una card e' una
    /// superficie che copre la pagina (wallpaper): il bg di cella traslucido
    /// non viaggia nell'SGR a 24 bit (`tabula::push_sgr` manda solo 24 bit di
    /// bg), quindi una "card trasparente" via celle non esiste — o si lascia
    /// la pagina (wallpaper visibile) o si mette una toppa opaca.
    pub card: Color,
    /// Testo principale.
    pub text: Color,
    /// Testo secondario (etichette, header, hint).
    pub dim: Color,
    /// Bordo inattivo, contorni, linea di base dei grafici.
    pub border: Color,
    /// Griglia dei grafici (piu' scura del bordo: non deve competere).
    pub grid: Color,
    /// Track delle barre, dei meter e dei gauge.
    pub track: Color,
    /// Accento principale: **focus**, serie principale, selezione.
    pub accent: Color,
    /// Secondo accento: serie secondaria, **area** dei grafici.
    pub accent2: Color,
    /// Terzo accento: terza serie, carico alto.
    pub accent3: Color,
    /// Fondo della riga selezionata.
    pub select: Color,
    /// Tinte per **testo**: titoli, scorciatoie, valori principali.
    pub text_accent: Color,
    /// Tinta per testo dei valori secondari.
    pub text_accent2: Color,
    /// Tinta per testo di valori critici e avvisi.
    pub text_accent3: Color,
    /// Scala di carico: `ok` (blu) sotto `LEVEL_WARN`, `warn` (viola) sotto
    /// `LEVEL_CRIT`, poi `crit` (magenta). I campi hanno il nome storico: chi
    /// legge `ok`/`warn`/`crit` non deve cambiare.
    pub ok: Color,
    pub warn: Color,
    pub crit: Color,
}

impl Theme {
    /// Sotto 600‰ il carico e' normale (blu), sotto 850‰ alto (viola), poi
    /// critico (magenta). Le soglie sono della reference: il valore e' scritto
    /// sempre accanto al colore.
    pub const LEVEL_WARN: u32 = 600;
    pub const LEVEL_CRIT: u32 = 850;

    /// L'opacita' di una card: ~94%. Usata solo in una futura GUI pixel;
    /// nella TUI `card` e' opaco perche' il bg di cella traslucido non
    /// viaggia nell'SGR a 24 bit.
    pub const PANEL_ALPHA: u8 = 0xF0;

    /// Il tema della reference GTUI.
    pub const GTUI: Theme = Theme {
        page: rgb(0x0B, 0x0D, 0x14),    // Midnight: fondo (= default del terminale)
        surface: rgb(0x12, 0x16, 0x22), // Deep Slate: pannelli
        card: rgb(0x12, 0x16, 0x22), // Deep Slate: superficie opaca
        text: rgb(0xE8, 0xEB, 0xF2), // Ice
        dim: rgb(0x8D, 0x96, 0xA8),  // Slate
        border: rgb(0x4A, 0x54, 0x70),
        grid: rgb(0x1E, 0x24, 0x38),
        track: rgb(0x2A, 0x33, 0x50),
        accent: rgb(0x5B, 0x7C, 0xFF),  // Electric Blue
        accent2: rgb(0x8B, 0x5C, 0xF6), // Violet
        accent3: rgb(0xC4, 0x5C, 0xFF), // Magenta
        select: rgb(0x1E, 0x27, 0x50),
        text_accent: rgb(0x8F, 0xA6, 0xFF),
        text_accent2: rgb(0xB1, 0x97, 0xFC),
        text_accent3: rgb(0xDA, 0x9A, 0xFF),
        ok: rgb(0x5B, 0x7C, 0xFF),
        warn: rgb(0x8B, 0x5C, 0xF6),
        crit: rgb(0xC4, 0x5C, 0xFF),
    };

    /// Il nome storico dello stesso tema (`Theme::NIGHT` prima della palette
    /// GTUI): un consumatore solo, ma il nome non si rompe.
    pub const NIGHT: Theme = Theme::GTUI;

    /// Il colore di una soglia di carico (`permille` 0..=1000).
    pub fn level(&self, permille: u32) -> Color {
        if permille >= Theme::LEVEL_CRIT {
            self.crit
        } else if permille >= Theme::LEVEL_WARN {
            self.warn
        } else {
            self.ok
        }
    }

    /// Il colore di un valore sulla **rampa termica** (striscia di calore).
    pub fn heat(&self, permille: u32) -> Color {
        Ramp::HEAT.at(permille)
    }

    /// Il colore del bordo di una card o di un widget: `accent` in **focus**,
    /// `border` altrimenti (il focus non e' solo colore: c'e' anche il cursore
    /// dell'app, ma il bordo e' il segnale condiviso).
    pub fn border_for(&self, focused: bool) -> Color {
        if focused {
            self.accent
        } else {
            self.border
        }
    }

    /// L'area del grafico: l'accento secondario **al 25%** (la reference usa
    /// `fill-opacity: .25`), che sfuma nel trasparente verso il fondo.
    pub fn area_top(&self) -> Color {
        with_alpha(self.accent2, 0x40)
    }

    pub const fn area_bottom(&self) -> Color {
        0x0000_0000
    }

    /// Il colore con cui il testo di un valore si legge sopra una card: il
    /// valore principale e' una **tinta**, non l'accento puro.
    pub fn value(&self, permille: u32) -> Color {
        if permille >= Theme::LEVEL_CRIT {
            self.text_accent3
        } else if permille >= Theme::LEVEL_WARN {
            self.text_accent2
        } else {
            self.text_accent
        }
    }

    /// La penna del testo (`tabula::Style`) da un colore del tema.
    pub fn pen(&self, fg: Color) -> Style {
        Style::new(cell_color(fg), Style::DEFAULT.bg)
    }

    /// La penna con un fondo esplicito: sopra una toppa il fondo colorato
    /// **copre** il pixel (serve solo per un'evidenziazione voluta).
    pub fn pen_on(&self, fg: Color, bg: Color) -> Style {
        Style::new(cell_color(fg), cell_color(bg))
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme::GTUI
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(c: Color) -> (u8, u8, u8) {
        (((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8)
    }

    #[test]
    fn la_palette_e_quella_della_reference() {
        let th = Theme::GTUI;
        assert_eq!(parts(th.page), (0x0B, 0x0D, 0x14));
        assert_eq!(parts(th.surface), (0x12, 0x16, 0x22));
        assert_eq!(parts(th.text), (0xE8, 0xEB, 0xF2));
        assert_eq!(parts(th.dim), (0x8D, 0x96, 0xA8));
        assert_eq!(parts(th.border), (0x4A, 0x54, 0x70));
        assert_eq!(parts(th.track), (0x2A, 0x33, 0x50));
        assert_eq!(parts(th.accent), (0x5B, 0x7C, 0xFF));
        assert_eq!(parts(th.accent2), (0x8B, 0x5C, 0xF6));
        assert_eq!(parts(th.accent3), (0xC4, 0x5C, 0xFF));
        assert_eq!(parts(th.text_accent), (0x8F, 0xA6, 0xFF));
        assert_eq!(parts(th.text_accent2), (0xB1, 0x97, 0xFC));
        assert_eq!(parts(th.text_accent3), (0xDA, 0x9A, 0xFF));
        // La card e' la superficie opaca (#121622).
        assert_eq!(pictura::alpha(th.card), 0xFF);
        assert_eq!(th.card & 0x00FF_FFFF, th.surface & 0x00FF_FFFF);
        // Il nome storico e' lo stesso tema.
        assert_eq!(Theme::NIGHT.accent, th.accent);
    }

    #[test]
    fn scala_di_carico_blu_viola_magenta() {
        let th = Theme::GTUI;
        assert_eq!(th.level(0), th.ok);
        assert_eq!(th.level(599), th.ok);
        assert_eq!(th.level(600), th.warn);
        assert_eq!(th.level(849), th.warn);
        assert_eq!(th.level(850), th.crit);
        assert_eq!(th.level(1000), th.crit);
        // Il testo di un valore segue la soglia con la **tinta**, non
        // l'accento puro.
        assert_eq!(th.value(10), th.text_accent);
        assert_eq!(th.value(700), th.text_accent2);
        assert_eq!(th.value(900), th.text_accent3);
    }

    #[test]
    fn rampa_termica_continua_e_fra_gli_stop() {
        let r = Ramp::HEAT;
        assert_eq!(r.at(0), r.stops[0]);
        assert_eq!(r.at(1000), r.stops[4]);
        assert_eq!(r.at(250), r.stops[1], "un quarto = secondo stop");
        // La rampa e' **continua**: nessun salto fra un passo e il successivo
        // (un gradiente che sfonda i canali si vede come una banda).
        let mut prev = parts(r.at(0));
        for p in (0..=1000).step_by(10) {
            let cur = parts(r.at(p));
            for (c, pv) in [(0, prev.0), (1, prev.1), (2, prev.2)] {
                let cv = [cur.0, cur.1, cur.2][c];
                let d = (cv as i32 - pv as i32).unsigned_abs();
                assert!(d <= 24, "salto di {} sul canale {} a {}", d, c, p);
            }
            prev = cur;
        }
    }

    #[test]
    fn focus_e_area() {
        let th = Theme::GTUI;
        assert_eq!(th.border_for(true), th.accent);
        assert_eq!(th.border_for(false), th.border);
        // L'area e' il secondo accento al 25%, che finisce nel trasparente.
        assert_eq!(th.area_top(), with_alpha(th.accent2, 0x40));
        assert_eq!(th.area_bottom(), 0);
    }

    #[test]
    fn cell_color_inverte_r_e_a() {
        // `pictura` = 0xAARRGGBB, cella = 0xRRGGBBAA: la conversione e' in un
        // punto solo (i due convenzioni convivono, ADR-0100).
        let c = cell_color(rgb(0x11, 0x22, 0x33));
        assert_eq!(c, 0x1122_33FF);
        let t = cell_color(with_alpha(rgb(0x11, 0x22, 0x33), 0x80));
        assert_eq!(t, 0x1122_3380);
    }
}
