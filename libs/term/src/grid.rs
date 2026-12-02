//! Modello a celle del terminale (D3/D4).
//!
//! La griglia e' **il modello**: indipendente dalla surface (pixel o VGA
//! testuale). Ogni mutazione segna la zona sporca: le surface ridisegnano
//! solo quella (una cella per un tasto, tutto per uno scroll).
//!
//! La cella tiene un **codepoint** (u32), non un byte: le icone Nerd (PUA)
//! sono codepoint multi-byte in UTF-8 (D3).
//!
//! I colori sono truecolor **RGBA packed** (`0xRRGGBBAA`, alpha opaco per
//! default). Il background puo' avere alpha < 0xFF per trasparire verso il
//! layer 0 (sfondo immagine); il foreground resta opaco per ora (alpha sui
//! caratteri rinviata a quando ci saranno le immagini).
//!
//! D4: la griglia ha uno **scrollback** (le righe che escono dal basso) e
//! sa **ridimensionarsi** (`resize`): il testo viene rilegto come un flusso e
//! rimesso nella nuova griglia (le righe troppo lunghe si spezzano: reflow
//! da terminale, non da paragrafo). Serve al re-adattamento al resize del
//! display: il terminale si riallinea **senza perdere il testo**.

extern crate alloc;

use alloc::collections::VecDeque;
use alloc::vec::Vec;

/// Righe di scrollback tenute (oltre quelle della griglia). Default della
/// griglia; una sessione puo' chiederne meno (`Grid::new_with_scrollback`):
/// N sessioni del DE (D8c1) non devono costare 1000 righe l'una.
pub const SCROLLBACK_MAX: usize = 1000;

/// Righe tenute nel **pool** di buffer (`Grid::recycle`): una riga che esce
/// dallo scrollback torna riusabile. Due bastano — si consuma una riga per
/// scroll e se ne libera una per eviction.
const RECYCLE_MAX: usize = 2;

/// Colori truecolor predefiniti (RGBA packed, `0xRRGGBBAA`, alpha opaco).
///
/// Gli slot 0–15 sono la palette ANSI convenzionale: molti programmi li
/// usano per nome. Gli slot 8–15 sono i "bright" corrispondenti.
/// `BLACK` non e' nero puro: il blu-notte #0B0D14 rende l'interfaccia
/// piu' morbida.
pub mod color {
    // Base (slot ANSI 0–7).
    pub const BLACK: u32        = 0x0B0D_14FF;
    pub const RED: u32          = 0xFF5C_70FF;
    pub const GREEN: u32        = 0x55D6_A7FF;
    pub const YELLOW: u32       = 0xF5C7_6AFF;
    pub const BLUE: u32         = 0x5B7C_FFFF;
    pub const MAGENTA: u32      = 0xC45C_FFFF;
    pub const CYAN: u32         = 0x42D9_F5FF;
    pub const WHITE: u32        = 0xE8EB_F2FF;

    // Bright (slot ANSI 8–15).
    pub const GRAY: u32         = 0x858D_A3FF;
    pub const BRIGHT_RED: u32   = 0xFF84_93FF;
    pub const BRIGHT_GREEN: u32 = 0x7BE8_BCFF;
    pub const BRIGHT_YELLOW: u32 = 0xFFDA_85FF;
    pub const BRIGHT_BLUE: u32  = 0x8BA3_FFFF;
    pub const BRIGHT_MAGENTA: u32 = 0xD991_FFFF;
    pub const BRIGHT_CYAN: u32  = 0x7AE7_F7FF;
    pub const BRIGHT_WHITE: u32 = 0xFFFF_FFFF;

    pub const DEFAULT_FG: u32   = WHITE;
    pub const DEFAULT_BG: u32   = BLACK;
}

/// Una cella della griglia: il carattere e i colori truecolor.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Codepoint Unicode (0 = spazio).
    pub cp: u32,
    /// Colore foreground truecolor (RGBA packed, `0xRRGGBBAA`).
    /// Opaco per ora: alpha sui caratteri e' rinviata.
    pub fg: u32,
    /// Colore background truecolor (RGBA packed, `0xRRGGBBAA`).
    /// Alpha < 0xFF = trasparente verso il layer 0 (sfondo immagine).
    pub bg: u32,
    /// Quante celle occupa il glifo: `1` = normale, `2` (o piu') = **testa**
    /// di un glifo largo, `0` = **continuazione** della testa a sinistra.
    ///
    /// La continuazione non ha un glifo proprio (il suo `cp` resta lo
    /// spazio): la disegna la testa, che sborda su tutto lo span. Serve al
    /// renderer per non ridipingere il background sopra il glifo largo e al
    /// cursore per non fermarsi in mezzo a un glifo.
    pub width: u8,
}

impl Default for Cell {
    fn default() -> Self {
        Cell {
            cp: b' ' as u32,
            fg: color::DEFAULT_FG,
            bg: color::DEFAULT_BG,
            width: 1,
        }
    }
}

impl Cell {
    /// La cella e' "vuota" (solo spazio: i colori non contano).
    pub fn is_blank(&self) -> bool {
        self.cp == b' ' as u32
    }

    /// La cella e' la continuazione di un glifo largo (nessun glifo proprio).
    pub fn is_cont(&self) -> bool {
        self.width == 0
    }

    /// Celle occupate dal glifo (1 per una cella normale).
    pub fn span(&self) -> usize {
        (self.width as usize).max(1)
    }

    /// Il background della cella e' trasparente (alpha < 0xFF).
    /// La cella ha un background non del tutto opaco (alpha < 255)? Il colore
    /// e' packed `0xRRGGBBAA`: l'alpha e' il byte **basso**.
    pub fn bg_transparent(&self) -> bool {
        (self.bg & 0xFF) < 0xFF
    }
}

/// Zona sporca (inclusiva): `None` = tutto pulito.
#[derive(Clone, Copy, Default)]
pub struct Dirty {
    pub min_col: usize,
    pub min_row: usize,
    pub max_col: usize,
    pub max_row: usize,
    pub any: bool,
}

impl Dirty {
    /// Nuova zona sporca vuota.
    pub fn none() -> Self {
        Dirty {
            min_col: usize::MAX,
            min_row: usize::MAX,
            max_col: 0,
            max_row: 0,
            any: false,
        }
    }

    /// Segna la cella (col,row) come sporca.
    pub fn mark(&mut self, col: usize, row: usize) {
        if !self.any {
            self.any = true;
            self.min_col = col;
            self.max_col = col;
            self.min_row = row;
            self.max_row = row;
            return;
        }
        if col < self.min_col {
            self.min_col = col;
        }
        if col > self.max_col {
            self.max_col = col;
        }
        if row < self.min_row {
            self.min_row = row;
        }
        if row > self.max_row {
            self.max_row = row;
        }
    }

    /// Segna tutto.
    pub fn mark_all(&mut self, cols: usize, rows: usize) {
        if cols == 0 || rows == 0 {
            return;
        }
        self.mark(0, 0);
        self.mark(cols - 1, rows - 1);
    }
}

/// Una **toppa** di pixel ancorata a un rect di celle (ADR-0099): il bitmap e'
/// disegnato **sotto** i glifi delle celle che copre, quindi una cella vuota
/// mostra la toppa e un glifo la copre.
///
/// La griglia **non conosce le metriche del font**: `px_w`/`px_h` sono dati
/// opachi (li valida chi ha il font, la console). `cells` e' la larghezza in
/// celle, che serve alla griglia per il dump e per il clipping.
#[derive(Clone)]
pub struct Segment {
    /// Colonna di partenza (celle).
    pub col: usize,
    /// Larghezza in celle.
    pub cells: usize,
    /// Larghezza in pixel (BGRA, `px_w*4` byte per riga).
    pub px_w: usize,
    /// Altezza in pixel (una fetta di riga: `cell_h`).
    pub px_h: usize,
    /// I pixel, `px_w * px_h * 4` byte BGRA.
    pub bitmap: Vec<u8>,
    /// Forma testuale (dump e copia-incolla): resa al posto delle celle.
    pub alt: Vec<u8>,
}

impl Segment {
    /// Byte occupati (per il conteggio della sessione).
    pub fn bytes(&self) -> usize {
        self.bitmap.len()
    }
}

/// Una riga uscita dalla griglia: le celle **e le sue toppe**. La toppa vive
/// quanto la riga che la contiene (nessuna eviction separata): quando la
/// cronologia scarta la riga, scarta anche i pixel.
struct Row {
    cells: Vec<Cell>,
    segments: Vec<Segment>,
}

/// La griglia del terminale: le celle, il cursore, lo scrollback, la zona
/// sporca.
pub struct Grid {
    cols: usize,
    rows: usize,
    /// Le righe in **ordine logico**, una `Vec` per riga (`lines[r]` = riga r).
    ///
    /// Prima era una `Vec<Cell>` piatta e ogni scroll faceva
    /// `copy_within(cols.., 0)`: una riga che scorreva costava
    /// `(rows-1) * cols * 16` byte — 71 KB a 128x36. Misurato su
    /// `hexdump /font.ttf`: **491 000 cicli TSC per riga** (109 µs), cioe' il
    /// 56% del tempo di un flusso (ADR-0102). Con una riga per `Vec` lo scroll
    /// ruota **i puntatori** delle righe (35 header) e non tocca le celle.
    lines: Vec<Vec<Cell>>,
    /// Buffer di riga da riusare: la riga che esce dallo scrollback torna qui
    /// (`RECYCLE_MAX`), cosi' un flusso non alloca una riga per riga.
    recycle: Vec<Vec<Cell>>,
    /// Le righe uscite dal basso della griglia (dalla piu' vecchia).
    /// `VecDeque`: `pop_front` e' O(1) — con `Vec::remove(0)` ogni scroll
    /// spostava fino a 1000 righe (un `hexdump` da 5 MB = ~650 GB di
    /// memmove).
    scrollback: VecDeque<Row>,
    /// Tetto dello scrollback di **questa** griglia (D8c1: le sessioni del
    /// DE ne chiedono meno: N terminali non devono costare 1000 righe l'uno).
    scrollback_max: usize,
    /// Posizione del cursore (colonna, riga).
    pub cursor: (usize, usize),
    /// Cursore visibile.
    pub cursor_visible: bool,
    /// Le toppe, una lista per riga (parallela alle celle): la riga le porta
    /// con se' nello scroll. Vuota = nessuna toppa (il caso normale).
    segments: Vec<Vec<Segment>>,
    /// Byte occupati dalle toppe (griglia + cronologia): e' la **misura** che
    /// il server usa per il tetto solo-rifiuto, mai per evincere.
    patch_bytes: usize,
    /// Generazione delle toppe: incrementa a **ogni** toppa entrata in griglia,
    /// anche quando **sostituisce** una toppa della stessa misura (il grafico
    /// del monitor a ogni tick). Il server la usa per sapere che c'e' qualcosa
    /// da ridisegnare: i byte totali non cambiano in quel caso, quindi non
    /// bastano a distinguere "toppa nuova" da "toppa riscritta".
    patch_gen: u64,
    dirty: Dirty,
}

impl Grid {
    /// Nuova griglia `cols×rows` (spazi, fg 0x0F su bg 0x00).
    pub fn new(cols: usize, rows: usize) -> Self {
        Self::new_with_scrollback(cols, rows, SCROLLBACK_MAX)
    }

    /// Come [`Grid::new`] ma con un tetto di scrollback esplicito (D8c1: una
    /// sessione del DE tiene 256 righe, il terminale dello schermo 1000).
    pub fn new_with_scrollback(cols: usize, rows: usize, scrollback_max: usize) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let mut lines: Vec<Vec<Cell>> = Vec::with_capacity(rows);
        for _ in 0..rows {
            lines.push(alloc::vec![Cell::default(); cols]);
        }
        Grid {
            cols,
            rows,
            lines,
            recycle: Vec::new(),
            scrollback: VecDeque::new(),
            scrollback_max: scrollback_max.max(1),
            cursor: (0, 0),
            cursor_visible: true,
            segments: Vec::new(),
            patch_bytes: 0,
            patch_gen: 0,
            dirty: Dirty::none(),
        }
    }

    /// Colonne della griglia.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Righe della griglia.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// La cella (col,row).
    pub fn cell(&self, col: usize, row: usize) -> Cell {
        if col >= self.cols || row >= self.rows {
            return Cell::default();
        }
        self.lines[row][col]
    }

    /// Scrive un codepoint nella cella (col,row) con colori truecolor e segna
    /// la zona sporca. Un carattere normale occupa una cella.
    pub fn put(&mut self, col: usize, row: usize, cp: u32, fg: u32, bg: u32) {
        self.put_wide(col, row, cp, 1, fg, bg);
    }

    /// Scrive un codepoint **largo** `width` celle: la testa in (col,row) e
    /// `width-1` continuazioni a destra, tutte segnate sporche (il glifo si
    /// disegna una volta sola, ma occupa l'intero span).
    ///
    /// Prima pulisce ogni span che si sovrappone alla zona: scrivere dentro
    /// una continuazione (o sopra la testa di un glifo largo) non deve
    /// lasciare meta' glifo orfana.
    pub fn put_wide(&mut self, col: usize, row: usize, cp: u32, width: usize, fg: u32, bg: u32) {
        if col >= self.cols || row >= self.rows {
            return;
        }
        let width = width.max(1).min(self.cols - col);

        // Q3 (ADR-0104): **caso normale** — una cella da 1 colonna sopra una
        // cella da 1 colonna. Non c'e' nessuno span da pulire, quindi si
        // scrive e basta. Prima ogni carattere di un flusso pagava
        // `span_at` + `clear_span` + due `dirty.mark`: ~1 660 cicli TSC per
        // carattere, il 47% di un `hexdump` (misurato).
        //
        // La condizione `width == 1` sulla cella **esistente** e' sufficiente:
        // la testa di un glifo largo ha `width >= 2` e una continuazione ha
        // `width == 0`, quindi nessuna delle due passa di qui (e non si
        // lasciano teste orfane).
        if width == 1 {
            let lead = Cell {
                cp,
                fg,
                bg,
                width: 1,
            };
            let line = &mut self.lines[row];
            if line[col].width == 1 {
                if line[col] != lead {
                    line[col] = lead;
                    self.dirty.mark(col, row);
                }
                return;
            }
        }

        // 1) Via gli span sovrapposti (teste e continuazioni che cadono
        //    nella zona che stiamo per scrivere).
        let mut c = col;
        while c < col + width {
            let (start, len) = self.span_at(c, row);
            if len > 0 && start < col + width && start + len > col {
                self.clear_span(start, len, row);
            }
            c = (start + len).max(c + 1);
        }

        // 2) La testa e le continuazioni.
        let lead = Cell {
            cp,
            fg,
            bg,
            width: width as u8,
        };
        let line = &mut self.lines[row];
        if line[col] != lead {
            line[col] = lead;
            self.dirty.mark(col, row);
        }
        for k in 1..width {
            let cont = Cell {
                cp: b' ' as u32,
                fg,
                bg,
                width: 0,
            };
            if line[col + k] != cont {
                line[col + k] = cont;
                self.dirty.mark(col + k, row);
            }
        }
    }

    /// Scrive `cps` come celle da **1 colonna** a partire da (col,row), tutte
    /// sulla stessa riga, con **un solo** `dirty.mark` per riga (Q3,
    /// ADR-0104). E' il percorso veloce del testo normale: un `hexdump` sono
    /// 59 caratteri ASCII per riga e ogni carattere pagava la propria
    /// marcatura di danno.
    ///
    /// `false` = una delle celle di destinazione **non** e' da 1 colonna
    /// (testa di un glifo largo o sua continuazione): non si scrive niente e
    /// il chiamante ripiega su `put_wide`, che ripulisce lo span.
    pub fn put_ascii(&mut self, col: usize, row: usize, cps: &[u32], fg: u32, bg: u32) -> bool {
        if row >= self.rows || col >= self.cols {
            return false;
        }
        let n = cps.len().min(self.cols - col);
        if n == 0 {
            return false;
        }
        let line = &mut self.lines[row];
        // Prima si controlla, poi si scrive: un run a meta' lascerebbe la
        // riga in uno stato che il chiamante non sa.
        for i in 0..n {
            if line[col + i].width != 1 {
                return false;
            }
        }
        for (i, &cp) in cps[..n].iter().enumerate() {
            let cell = Cell {
                cp,
                fg,
                bg,
                width: 1,
            };
            if line[col + i] != cell {
                line[col + i] = cell;
            }
        }
        self.dirty.mark(col, row);
        self.dirty.mark(col + n - 1, row);
        true
    }

    /// Lo span che contiene la cella (col,row): `(testa, celle occupate)`.
    ///
    /// Una cella normale risponde `(col, 1)`; la testa di un glifo largo
    /// `(col, width)`; una continuazione risale alla sua testa.
    pub fn span_at(&self, col: usize, row: usize) -> (usize, usize) {
        if col >= self.cols || row >= self.rows {
            return (col, 0);
        }
        let line = &self.lines[row];
        let w = line[col].width;
        if w >= 1 {
            return (col, w as usize);
        }
        // Continuazione: risali alle continuazioni precedenti, la testa e'
        // la cella prima della prima continuazione.
        let mut first = col;
        while first > 0 && line[first - 1].width == 0 {
            first -= 1;
        }
        let start = first.saturating_sub(1);
        let lead_w = line[start].width.max(1) as usize;
        (start, lead_w)
    }

    /// Quante celle indietreggiare dal cursore in (col,row): 1 davanti a una
    /// cella normale, l'intero span davanti a una continuazione (backspace e
    /// CSI D non si fermano in mezzo a un glifo largo).
    pub fn span_back(&self, col: usize, row: usize) -> usize {
        if col == 0 {
            return 0;
        }
        let prev = col - 1;
        let (start, len) = self.span_at(prev, row);
        if len > 1 && start < prev {
            col - start
        } else {
            1
        }
    }

    /// Pulisce uno span (testa compresa) riportandolo a celle vuote, ognuna
    /// con i propri colori.
    fn clear_span(&mut self, start: usize, len: usize, row: usize) {
        let line = &mut self.lines[row];
        for c in start..(start + len).min(self.cols) {
            let old = line[c];
            if old.cp != b' ' as u32 || old.width != 1 {
                line[c] = Cell {
                    cp: b' ' as u32,
                    fg: old.fg,
                    bg: old.bg,
                    width: 1,
                };
                self.dirty.mark(c, row);
            }
        }
    }

    /// Cancella da (col,row) a fine riga (CSI K). Se il cursore cade dentro
    /// un glifo largo, sparisce lo span intero (niente meta' glifi).
    pub fn erase_from(&mut self, col: usize, row: usize, fg: u32, bg: u32) {
        if row >= self.rows {
            return;
        }
        let mut c = col.min(self.cols);
        let (start, len) = self.span_at(c, row);
        if start < c && len > 0 {
            self.clear_span(start, len, row);
            c = start + len;
        }
        while c < self.cols {
            self.put_wide(c, row, b' ' as u32, 1, fg, bg);
            c += 1;
        }
    }

    /// Pulisce tutta la griglia (azzera le celle, cursore a casa).
    pub fn clear(&mut self) {
        for line in self.lines.iter_mut() {
            for c in line.iter_mut() {
                *c = Cell::default();
            }
        }
        self.segments.clear();
        self.patch_bytes = 0;
        self.cursor = (0, 0);
        self.dirty.mark_all(self.cols, self.rows);
    }

    /// Scorri in alto di una riga: la riga che esce va nello **scrollback**
    /// (D4: serve a conservare il testo al re-adattamento).
    ///
    /// Marca **tutte** le celle sporche: il chiamante ricompone la griglia
    /// (percorso senza shift, T4).
    pub fn scroll_up(&mut self) {
        self.scroll_cells();
        self.dirty.mark_all(self.cols, self.rows);
    }

    /// Scroll del **solo modello** (T4): il chiamante ha gia' spostato i
    /// pixel del framebuffer. Marca solo l'ultima riga (la nuova riga vuota).
    pub fn scroll_up_after_shift(&mut self) {
        self.scroll_model_n(1);
    }

    /// Scroll del modello di `n` righe (T4, feed in blocco): sposta le celle
    /// e marca solo le ultime `n` righe (le uniche nuove). Il chiamante ha
    /// gia' spostato i pixel di `n * cell_h`.
    pub fn scroll_model_n(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        for _ in 0..n {
            self.scroll_cells();
        }
        let rows = self.rows;
        if rows == 0 {
            return;
        }
        let first = rows.saturating_sub(n.min(rows));
        for row in first..rows {
            for col in 0..self.cols {
                self.dirty.mark(col, row);
            }
        }
    }

    /// Il corpo dello scroll. Non tocca il dirty (lo decide il chiamante).
    ///
    /// ADR-0102: **O(1) nelle celle**. La riga che esce viene *mossa* (la sua
    /// `Vec` e' gia' la riga) nello scrollback, le altre salgono ruotando i
    /// **puntatori** di riga (`rotate_left(1)`: 35 `Vec` header) e in fondo
    /// entra un buffer **riciclato** e azzerato. Niente `copy_within` delle
    /// celle (era `(rows-1)*cols*16` byte per riga) e niente allocazione a
    /// regime (il buffer della riga evitta dallo scrollback torna nel pool).
    fn scroll_cells(&mut self) {
        if self.rows == 0 {
            return;
        }
        // Le toppe della riga che esce, prese **prima** della rotazione.
        let exited_segments = self.take_row_segments(0);
        self.lines.rotate_left(1);
        // La nuova ultima riga: buffer riciclato (azzerato) o nuovo.
        let mut recycled = match self.recycle.pop() {
            Some(mut v) => {
                v.resize(self.cols, Cell::default());
                v
            }
            None => alloc::vec![Cell::default(); self.cols],
        };
        for c in recycled.iter_mut() {
            *c = Cell::default();
        }
        let exited = core::mem::replace(&mut self.lines[self.rows - 1], recycled);
        self.scrollback.push_back(Row {
            cells: exited,
            segments: exited_segments,
        });
        if self.scrollback.len() > self.scrollback_max {
            if let Some(old) = self.scrollback.pop_front() {
                // La riga esce dalla cronologia: le sue toppe escono con lei.
                // E' l'unico modo in cui una toppa muore (a parte un resize).
                self.patch_bytes = self
                    .patch_bytes
                    .saturating_sub(old.segments.iter().map(|g| g.bytes()).sum::<usize>());
                // Il suo buffer torna nel pool (mai piu' di due: si consuma
                // una riga per volta).
                if self.recycle.len() < RECYCLE_MAX {
                    self.recycle.push(old.cells);
                }
            }
        }
        // Le toppe seguono la riga: quella uscita e' gia' nello scrollback,
        // le altre salgono di una posizione e l'ultima riga resta senza.
        if self.segments.len() == self.rows {
            self.segments.rotate_left(1);
            if let Some(last) = self.segments.last_mut() {
                last.clear();
            }
        }
    }

    /// Estrae (e contabilizza) i segmenti della riga `row`, lasciandola vuota.
    fn take_row_segments(&mut self, row: usize) -> Vec<Segment> {
        if row >= self.segments.len() {
            return Vec::new();
        }
        core::mem::take(&mut self.segments[row])
    }

    /// Mette una toppa nella riga `row`. Se c'e' gia' una toppa con la
    /// **stessa** `(col, cells)` la **sostituisce**: un'app che ridisegna la
    /// stessa toppa a ogni tick (il monitor a 1 Hz, una GUI animata) non deve
    /// accumulare segmenti fino al tetto di `PATCH_MAX_BYTES` — e' il difetto
    /// per cui il grafico si fermava dopo ~19 tick (443.520 B × 19 > 8 MiB).
    /// Una toppa in una posizione **diversa** si aggiunge in coda (l'ultima
    /// disegnata vince dove si sovrappone). Marca la riga sporca.
    /// `false` = riga fuori griglia o toppa piu' larga della griglia.
    pub fn put_segment(&mut self, row: usize, seg: Segment) -> bool {
        if row >= self.rows || seg.col + seg.cells > self.cols || seg.cells == 0 {
            return false;
        }
        if self.segments.len() < self.rows {
            self.segments.resize_with(self.rows, Vec::new);
        }
        match self.segments[row]
            .iter_mut()
            .find(|s| s.col == seg.col && s.cells == seg.cells)
        {
            Some(slot) => {
                self.patch_bytes = self
                    .patch_bytes
                    .saturating_sub(slot.bytes())
                    .saturating_add(seg.bytes());
                *slot = seg;
            }
            None => {
                self.patch_bytes += seg.bytes();
                self.segments[row].push(seg);
            }
        }
        self.dirty.mark(0, row);
        self.dirty.mark(self.cols.saturating_sub(1), row);
        self.patch_gen = self.patch_gen.wrapping_add(1);
        true
    }

    /// Le toppe della riga `row` (vuoto se nessuna).
    pub fn segments_at(&self, row: usize) -> &[Segment] {
        self.segments.get(row).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// Byte occupati da un segmento esistente alla posizione `(row, col, cells)`,
    /// oppure `0` se non c'e'. Usato da `patch_begin` per non contare due volte
    /// i byte di una toppa che sta per essere **sostituita** (stessa misura:
    /// `patch_bytes` non cambia, quindi il tetto `PATCH_MAX_BYTES` non va
    /// superato per una sostituzione).
    pub fn segment_bytes_at(&self, row: usize, col: usize, cells: usize) -> usize {
        self.segments
            .get(row)
            .and_then(|v| v.iter().find(|s| s.col == col && s.cells == cells))
            .map(|s| s.bytes())
            .unwrap_or(0)
    }

    /// Byte occupati dalle toppe (griglia + cronologia).
    pub fn patch_bytes(&self) -> usize {
        self.patch_bytes
    }

    /// Generazione delle toppe: cambia a ogni toppa entrata in griglia, anche
    /// quando ne **sostituisce** una della stessa misura (i byte non cambiano).
    pub fn patch_gen(&self) -> u64 {
        self.patch_gen
    }

    /// Butta tutte le toppe (uscita dalla tela alternativa, resize).
    pub fn clear_segments(&mut self) {
        self.segments.clear();
        for row in self.scrollback.iter_mut() {
            row.segments.clear();
        }
        self.patch_bytes = 0;
    }

    /// C'e' una zona sporca da ridisegnare?
    pub fn has_dirty(&self) -> bool {
        self.dirty.any
    }

    /// Segna **tutte** le celle come sporche (full repaint, T4).
    pub fn mark_all(&mut self) {
        self.dirty.mark_all(self.cols, self.rows);
    }

    /// Segna come sporche le celle del rettangolo **inclusivo**
    /// `c0..=c1` × `r0..=r1` (clip alla griglia). Serve al compositor del DE
    /// (D8b): quando una finestra si apre o si chiude, la tile `Direct` deve
    /// ridisegnare solo le celle che stanno sotto il suo rect.
    pub fn mark_rect(&mut self, c0: usize, r0: usize, c1: usize, r1: usize) {
        if self.cols == 0 || self.rows == 0 {
            return;
        }
        let c0 = c0.min(self.cols - 1);
        let c1 = c1.min(self.cols - 1);
        let r0 = r0.min(self.rows - 1);
        let r1 = r1.min(self.rows - 1);
        for row in r0..=r1 {
            self.dirty.mark(c0, row);
            self.dirty.mark(c1, row);
        }
    }

    /// La zona sporca e la azzera (la surface la consuma).
    pub fn take_dirty(&mut self) -> Dirty {
        let d = self.dirty;
        self.dirty = Dirty::none();
        d
    }

    /// Riga e colonna del cursore, limitati alla griglia e **agganciati alla
    /// testa** dello span: il cursore non si ferma in mezzo a un glifo largo
    /// (disegnerebbe il blocco sopra meta' icona).
    pub fn cursor_clamped(&self) -> (usize, usize) {
        let col = self.cursor.0.min(self.cols.saturating_sub(1));
        let row = self.cursor.1.min(self.rows.saturating_sub(1));
        let (start, _) = self.span_at(col, row);
        (start, row)
    }

    /// Numero di celle non vuote (il contenuto del terminale).
    pub fn non_empty(&self) -> usize {
        self.lines.iter().flatten().filter(|c| !c.is_blank()).count()
    }

    /// CRC32 del testo (solo i codepoint, nell'ordine): serve da prova
    /// automatica che il testo e' sopravvissuto a un re-adattamento.
    pub fn text_crc(&self) -> u32 {
        self.text_crc_last(usize::MAX)
    }

    /// CRC32 delle **ultime** `limit` celle non vuote (`0` o `usize::MAX` =
    /// tutte).
    ///
    /// Il resize che **cresce** la griglia riporta a video righe di
    /// scrollback che prima erano fuori dallo schermo: il flusso di testo non
    /// cambia, **cresce in testa** (le righe vecchie riappaiono sopra). La
    /// parte che il re-adattamento deve conservare e' la coda: confrontare il
    /// CRC di prima con quello delle ultime `non_empty()` celle di dopo e'
    /// l'invariante giusta ("nessun carattere perso"). Il conteggio delle
    /// celle non lo e' (cresce con lo scrollback riportato a video).
    pub fn text_crc_last(&self, limit: usize) -> u32 {
        let skip = if limit == 0 || limit == usize::MAX {
            0
        } else {
            self.non_empty().saturating_sub(limit)
        };
        let mut crc = 0xFFFF_FFFFu32;
        let mut skipped = 0usize;
        for c in self.lines.iter().flatten() {
            if c.is_blank() {
                continue;
            }
            if skipped < skip {
                skipped += 1;
                continue;
            }
            let mut v = c.cp;
            for _ in 0..4 {
                crc ^= (v & 0xFF) as u32;
                crc = crc.wrapping_mul(0x0100_0193);
                v >>= 8;
            }
        }
        crc
    }

    /// **Ridimensiona** la griglia conservando il testo (D4).
    ///
    /// Il contenuto (scrollback + griglia) viene rilegto come un flusso di
    /// righe e rimesso nella nuova griglia: le righe piu' lunghe della nuova
    /// larghezza si spezzano (reflow da terminale). Se il testo non sta, le
    /// righe piu' vecchie vengono perse.
    ///
    /// **Il cursore mantiene la sua posizione** (riga e colonna): il
    /// contenuto viene ancorato in modo che la riga del cursore resti
    /// dov'era. Prima finiva *sempre* in fondo e il testo era ancorato al
    /// basso: crescendo la finestra tutto il testo scendeva di N righe e il
    /// prompt finiva sul bordo — il terminale "saltava" invece di adattarsi.
    /// Ora la finestra che cresce allarga il terminale e il contenuto resta
    /// fermo; quando il testo non sta piu' (finestra che si restringe) il
    /// fondo e' ancorato al basso e il cursore resta visibile.
    pub fn resize(&mut self, new_cols: usize, new_rows: usize) {
        let new_cols = new_cols.max(1);
        let new_rows = new_rows.max(1);
        if new_cols == self.cols && new_rows == self.rows {
            return;
        }
        // Se la **larghezza** non cambia le righe non si spezzano: le toppe
        // delle righe che sopravvivono restano valide (ADR-0099). Se cambia,
        // il re-wrap puo' spezzare una riga in due e una toppa non si spezza:
        // si scartano tutte.
        let keep_segments = new_cols == self.cols;

        // Il cursore, nel flusso delle righe (scrollback + griglia): la riga
        // che occupa e la colonna (la colonna puo' essere oltre la fine del
        // testo: il cursore a capo).
        let cursor_row = self.cursor.1.min(self.rows.saturating_sub(1));
        let cursor_col = self.cursor.0;
        let cursor_src = self.scrollback.len() + cursor_row;

        // 1) Le righe, dalla piu' vecchia: scrollback + griglia corrente. Le
        //    toppe viaggiano con la loro riga (mosse, non copiate).
        let mut lines: Vec<(Vec<Cell>, Vec<Segment>)> =
            Vec::with_capacity(self.scrollback.len() + self.rows);
        let mut sb = core::mem::take(&mut self.scrollback);
        for row in sb.drain(..) {
            lines.push((trim_row(&row.cells), row.segments));
        }
        let mut old_segments = core::mem::take(&mut self.segments);
        for r in 0..self.rows {
            let cells = trim_row(&self.lines[r]);
            let segs = if r < old_segments.len() {
                core::mem::take(&mut old_segments[r])
            } else {
                Vec::new()
            };
            lines.push((cells, segs));
        }
        // 2) Via le righe vuote in coda (il testo finisce dove finiva), MA
        //    **non oltre la riga del cursore**: il cursore sta spesso su
        //    una riga vuota (dopo l'ultimo testo) e deve restare li' —
        //    senza questo la sua riga sparirebbe dal flusso e il cursore
        //    finirebbe in fondo (il comportamento di prima). Una riga con
        //    una toppa non e' vuota: la toppa e' contenuto.
        while lines.len() > cursor_src + 1 {
            match lines.last() {
                Some((last, segs)) if last.is_empty() && segs.is_empty() => {
                    lines.pop();
                }
                _ => break,
            }
        }
        // Se la riga del cursore era vuota e in coda, e' stata rimossa: il
        // cursore finisce in fondo all'ultima riga (il default sotto).
        let cursor_live = cursor_src < lines.len();

        // 3) Spezza le righe troppo lunghe alla nuova larghezza, tenendo il
        //    posto del cursore (indice piatto della riga + colonna). Le toppe
        //    passano solo se la riga resta intera (larghezza invariata).
        let mut flat: Vec<Vec<Cell>> = Vec::new();
        let mut flat_segs: Vec<Vec<Segment>> = Vec::new();
        let mut cursor_flat: Option<(usize, usize)> = None;
        for (src_idx, (line, segs)) in lines.iter_mut().enumerate() {
            if line.is_empty() {
                flat.push(Vec::new());
                flat_segs.push(if keep_segments {
                    core::mem::take(segs)
                } else {
                    Vec::new()
                });
                // Riga **vuota**: puo' essere quella del cursore (il
                // cursore sta spesso sotto l'ultimo testo). La colonna non
                // si taglia (non c'e' testo): il cursore resta dov'e'.
                if cursor_live && src_idx == cursor_src {
                    cursor_flat = Some((flat.len() - 1, cursor_col));
                }
                continue;
            }
            let mut i = 0;
            while i < line.len() {
                let mut end = (i + new_cols).min(line.len());
                // Mai spezzare una testa dalle sue continuazioni: se il
                // taglio cadrebbe dentro un glifo largo, il glifo intero va
                // alla riga successiva.
                if end < line.len() && line[end].is_cont() && end > i + 1 {
                    end -= 1;
                }
                flat.push(line[i..end].to_vec());
                // La toppa si porta solo se questa e' l'unica fetta della riga.
                let whole = i == 0 && end == line.len();
                flat_segs.push(if keep_segments && whole {
                    core::mem::take(segs)
                } else {
                    Vec::new()
                });
                if cursor_live && src_idx == cursor_src {
                    // Il cursore puo' essere oltre la fine del testo della
                    // riga: in quel caso resta in coda all'ultimo pezzo.
                    let col = cursor_col.min(line.len());
                    if col >= i && col <= end {
                        cursor_flat = Some((flat.len() - 1, col - i));
                    }
                }
                i = end;
            }
        }

        // 4) La nuova griglia: il contenuto ancorato in modo che il cursore
        //    resti sulla sua riga (l'alto se la finestra cresce, il basso se
        //    il testo non sta piu').
        let (flat_cursor, cursor_col) = cursor_flat.unwrap_or_else(|| {
            let last = flat.len().saturating_sub(1);
            let col = flat.last().map(|l| l.len()).unwrap_or(0);
            (last, col)
        });
        let max_start = flat.len().saturating_sub(new_rows);
        // Il cursore deve restare nella griglia (il suo offset piatto non
        // puo' scendere sotto le ultime `new_rows` righe) e si vuole la sua
        // riga di prima: il contenuto e' ancorato di conseguenza.
        let min_start = (flat_cursor + 1).saturating_sub(new_rows);
        let start = flat_cursor
            .saturating_sub(cursor_row)
            .max(min_start)
            .min(max_start);
        let mut lines: Vec<Vec<Cell>> = Vec::with_capacity(new_rows);
        for _ in 0..new_rows {
            lines.push(alloc::vec![Cell::default(); new_cols]);
        }
        let mut segments: Vec<Vec<Segment>> = alloc::vec![Vec::new(); new_rows];
        let mut kept_bytes = 0usize;
        for (dst_row, src) in flat[start..].iter().enumerate() {
            if dst_row >= new_rows {
                break;
            }
            let dst = &mut lines[dst_row];
            let mut c = 0;
            while c < src.len() && c < new_cols {
                let cell = src[c];
                if cell.is_cont() {
                    // Continuazione orfana (il taglio l'ha separata dalla
                    // testa): non ha niente da disegnare.
                    c += 1;
                    continue;
                }
                let span = cell.span();
                if span > 1 && c + span > new_cols {
                    // Il glifo largo non entra nella nuova larghezza: resta
                    // la sola testa (una griglia da 1 colonna non puo'
                    // mostrare icone da 2).
                    dst[c] = Cell { width: 1, ..cell };
                } else {
                    for k in 0..span {
                        if c + k < src.len() {
                            dst[c + k] = src[c + k];
                        }
                    }
                }
                c += span;
            }
            // Le toppe della riga (solo se la riga e' sopravvissuta intera e
            // sta nella nuova griglia).
            if let Some(segs) = flat_segs.get_mut(start + dst_row) {
                for seg in segs.drain(..) {
                    if seg.col + seg.cells <= new_cols {
                        kept_bytes += seg.bytes();
                        segments[dst_row].push(seg);
                    }
                }
            }
        }

        self.cols = new_cols;
        self.rows = new_rows;
        self.lines = lines;
        // I buffer del pool hanno la **vecchia** larghezza: via.
        self.recycle.clear();
        self.segments = segments;
        self.patch_bytes = kept_bytes;
        // Il contenuto ora e' nella griglia: lo scrollback si svuota (le righe
        // piu' vecchie che non ci stanno sono perse, **con le loro toppe**).
        self.scrollback.clear();
        // Il cursore: stessa riga (dove il testo lo lascia), colonna seguita
        // nel reflow.
        self.cursor = (
            cursor_col.min(new_cols.saturating_sub(1)),
            flat_cursor - start,
        );
        // Se il reflow ha lasciato il cursore dentro un glifo largo, si
        // aggancia alla testa: il prossimo carattere non deve nascere in
        // mezzo a un'icona.
        let (lead, _) = self.span_at(self.cursor.0, self.cursor.1);
        self.cursor.0 = lead;
        self.dirty.mark_all(new_cols, new_rows);
    }
}

/// La riga tagliata all'ultimo carattere non vuoto.
///
/// Una continuazione non e' "spazio": e' la coda di un glifo largo, e
/// tagliarla lascerebbe la testa senza span.
fn trim_row(row: &[Cell]) -> Vec<Cell> {
    let mut end = row.len();
    while end > 0 && row[end - 1].is_blank() && !row[end - 1].is_cont() {
        end -= 1;
    }
    row[..end].to_vec()
}

#[cfg(test)]
mod tests {
    //! Il cursore al re-adattamento (D4, host, `cargo test`).
    //!
    //! Il terminale che cresce deve **allargarsi**, non far saltare il
    //! testo: prima il cursore finiva sempre in fondo e il contenuto era
    //! ancorato al basso, quindi al resize la finestra tutto scendeva di N
    //! righe e il prompt finiva sul bordo.

    use super::*;
    use alloc::string::String;

    /// Mette `s` nella riga `row` dalla colonna 0.
    fn put_str(g: &mut Grid, row: usize, s: &str) {
        for (i, b) in s.bytes().enumerate() {
            g.put(i, row, b as u32, color::WHITE, color::BLACK);
        }
    }

    /// Il testo della riga (senza gli spazi finali).
    fn row_str(g: &Grid, row: usize) -> String {
        let mut s = String::new();
        for col in 0..g.cols() {
            let c = g.cell(col, row);
            s.push(if c.cp == 0 {
                ' '
            } else {
                char::from_u32(c.cp).unwrap_or('?')
            });
        }
        s.trim_end().to_string()
    }

    /// Il cursore resta sulla stessa riga (e colonna) quando la griglia
    /// cresce: il testo non scivola.
    #[test]
    fn cursore_mantiene_la_riga() {
        let mut g = Grid::new(10, 5);
        put_str(&mut g, 0, "abc");
        put_str(&mut g, 1, "def");
        put_str(&mut g, 2, "ghi");
        g.cursor = (3, 2); // subito dopo "ghi"
        g.resize(10, 8);
        assert_eq!(g.cursor, (3, 2), "il cursore deve restare dove era");
        assert_eq!(row_str(&g, 0), "abc");
        assert_eq!(row_str(&g, 2), "ghi");
    }

    /// Il cursore su una riga **vuota** (dopo l'ultimo testo: il caso del
    /// banner, senza prompt) resta sulla sua riga: la riga vuota non
    /// sparisce dal flusso.
    #[test]
    fn cursore_su_riga_vuota() {
        let mut g = Grid::new(10, 5);
        put_str(&mut g, 0, "abc");
        g.cursor = (3, 4); // tre righe sotto l'ultimo testo
        g.resize(10, 9);
        assert_eq!(g.cursor, (3, 4), "il cursore resta sulla sua riga");
        assert_eq!(row_str(&g, 0), "abc");
    }

    /// Crescendo la griglia il contenuto resta **in alto** (prima era
    /// ancorato al basso: la riga 0 finiva in fondo).
    #[test]
    fn il_testo_non_scivola() {
        let mut g = Grid::new(10, 5);
        put_str(&mut g, 0, "abc");
        g.cursor = (3, 0);
        g.resize(10, 9);
        assert_eq!(row_str(&g, 0), "abc", "il testo resta dov'era");
        assert_eq!(row_str(&g, 6), "", "il fondo e' vuoto, non il testo");
        assert_eq!(g.cursor, (3, 0));
    }

    /// Il reflow spezza la riga: il cursore resta **sullo stesso testo**
    /// ("j" resta sotto il cursore), non a capo della riga.
    #[test]
    fn reflow_il_cursore_resta_sul_testo() {
        let mut g = Grid::new(10, 3);
        put_str(&mut g, 0, "abcdefghij");
        g.cursor = (9, 0); // sull'ultima lettera
        g.resize(5, 3);
        assert_eq!(row_str(&g, 0), "abcde");
        assert_eq!(row_str(&g, 1), "fghij");
        assert_eq!(g.cursor, (4, 1), "il cursore resta su 'j'");
    }

    /// Crescendo la griglia riappare lo **scrollback**: le celle non vuote
    /// aumentano (le righe vecchie tornano a video), ma il testo di prima
    /// resta **in coda** al flusso. E' l'invariante del re-adattamento (D4,
    /// t63): su un terminale pieno di output il conteggio delle celle non
    /// regge, la coda del flusso si'.
    #[test]
    fn crescendo_riappare_lo_scrollback_ma_il_testo_e_in_coda() {
        let mut g = Grid::new(128, 36);
        let rows = g.rows();
        // 50 righe di output in 36 righe di schermo: le prime 14 escono
        // (scrollback). E' il caso reale del t63 (terminale pieno).
        for r in 0..50 {
            let s = alloc::format!("riga {} di output", r);
            for (i, b) in s.bytes().enumerate() {
                g.put(i, rows - 1, b as u32, color::WHITE, color::BLACK);
            }
            if r + 1 < 50 {
                g.scroll_up();
            }
        }
        g.cursor = (18, rows - 1);
        let ne0 = g.non_empty();
        let crc0 = g.text_crc();

        // Finestra piu' grande: 192x49 (il modeset del t63).
        g.resize(192, 49);

        assert!(
            g.non_empty() > ne0,
            "lo scrollback riportato a video deve aggiungere celle ({} -> {})",
            ne0,
            g.non_empty()
        );
        assert_eq!(
            g.text_crc_last(ne0),
            crc0,
            "le ultime {} celle devono essere il testo di prima, nello stesso ordine",
            ne0
        );
        assert_eq!(row_str(&g, 48), "riga 49 di output");
    }

    /// `text_crc_last`: 0 = tutto (il protocollo di `CONSOLE_STATE`), N = le
    /// ultime N. La trappola e' che `0` deve valere "tutte" e non "nessuna":
    /// con la seconda lettura il CRC tornava `0xFFFFFFFF` e il test t63
    /// confrontava la coda con il CRC del vuoto.
    #[test]
    fn text_crc_last_zero_significa_tutte() {
        let mut g = Grid::new(10, 2);
        put_str(&mut g, 0, "abc");
        put_str(&mut g, 1, "def");
        let all = g.text_crc();
        assert_eq!(g.text_crc_last(0), all);
        assert_eq!(g.text_crc_last(usize::MAX), all);
        assert_eq!(g.text_crc_last(3), {
            let mut h = Grid::new(10, 2);
            put_str(&mut h, 0, "def");
            h.text_crc()
        });
    }

    /// Restringendo la griglia il cursore resta **visibile** (l'ultima
    /// riga): il testo che non sta viene ancorato al basso.
    #[test]
    fn restringendo_il_cursore_resta_visibile() {
        let mut g = Grid::new(10, 10);
        for r in 0..10 {
            put_str(&mut g, r, "0123456789");
        }
        g.cursor = (2, 9);
        g.resize(10, 4);
        assert!(g.cursor.1 < g.rows(), "il cursore deve restare nella griglia");
        assert_eq!(g.cursor, (2, 3), "il cursore finisce sull'ultima riga");
        assert_eq!(row_str(&g, 3), "0123456789");
    }

    // ── Glifi larghi (celle di continuazione) ───────────────────────
    //
    // Un glifo che sborda dalla cella (le icone Nerd Font: l'orologio
    // U+F520 e' 14 px in una cella da 10) occupa due celle. La seconda e'
    // una **continuazione** (`width = 0`): la disegna la testa, il renderer
    // non ci passa sopra col background. Senza questo, la cella dopo
    // cancellava i pixel del glifo (verificato sul framebuffer QEMU).

    /// La testa occupa `width` celle e le continuazioni non hanno un glifo.
    #[test]
    fn glifo_largo_occupa_due_celle() {
        let mut g = Grid::new(10, 2);
        g.put_wide(3, 0, 0xF520, 2, color::WHITE, color::BLACK);
        assert_eq!(g.cell(3, 0).cp, 0xF520);
        assert_eq!(g.cell(3, 0).width, 2, "la testa dichiara lo span");
        assert_eq!(g.cell(4, 0).width, 0, "la seconda cella e' continuazione");
        assert!(g.cell(4, 0).is_cont());
        assert_eq!(g.span_at(4, 0), (3, 2), "la continuazione risale alla testa");
        // Il testo e le celle non vuote contano il glifo **una** volta.
        assert_eq!(g.non_empty(), 1);
        let crc = g.text_crc();
        let mut g2 = Grid::new(10, 2);
        g2.put(3, 0, 0xF520, color::WHITE, color::BLACK);
        assert_eq!(crc, g2.text_crc());
    }

    /// Entrambe le celle dello span sono sporche: il renderer ridisegna
    /// tutta l'icona anche quando cambia solo una delle due.
    #[test]
    fn lo_span_intero_e_sporco() {
        let mut g = Grid::new(10, 2);
        g.put_wide(3, 0, 0xF520, 2, color::WHITE, color::BLACK);
        let d = g.take_dirty();
        assert!(d.min_col <= 3 && d.max_col >= 4, "dirty {}..{}", d.min_col, d.max_col);
    }

    /// Scrivere dentro una continuazione pulisce l'intera testa: non deve
    /// restare meta' icona orfana.
    #[test]
    fn scrivere_su_una_continuazione_pulisce_la_testa() {
        let mut g = Grid::new(10, 2);
        g.put_wide(3, 0, 0xF520, 2, color::WHITE, color::BLACK);
        g.put(4, 0, b'a' as u32, color::WHITE, color::BLACK);
        assert_eq!(g.cell(3, 0).cp, b' ' as u32, "la testa e' stata pulita");
        assert_eq!(g.cell(3, 0).width, 1);
        assert_eq!(g.cell(4, 0).cp, b'a' as u32);
        assert_eq!(g.cell(4, 0).width, 1);
    }

    /// Il reflow non spezza la coppia testa+continuazione: il glifo va
    /// intero alla riga dopo.
    #[test]
    fn resize_non_spezza_la_coppia() {
        let mut g = Grid::new(10, 3);
        put_str(&mut g, 0, "abcd");
        g.put_wide(4, 0, 0xF520, 2, color::WHITE, color::BLACK);
        g.cursor = (6, 0);
        g.resize(5, 3);
        // "abcd" sta nella prima riga, l'icona intera nella seconda.
        assert_eq!(row_str(&g, 0), "abcd");
        assert_eq!(g.cell(0, 1).width, 2, "la testa e' intera sulla riga dopo");
        assert_eq!(g.cell(1, 1).width, 0, "con la sua continuazione");
    }

    /// Backspace/CSI D davanti a una continuazione saltano tutto lo span.
    #[test]
    fn backspace_salta_la_continuazione() {
        let mut g = Grid::new(10, 2);
        g.put_wide(3, 0, 0xF520, 2, color::WHITE, color::BLACK);
        assert_eq!(g.span_back(5, 0), 2, "da dopo l'icona si torna alla testa");
        assert_eq!(g.span_back(4, 0), 1, "da dentro la continuazione si torna alla testa");
        assert_eq!(g.span_back(3, 0), 1, "davanti a una cella normale: 1");
    }

    /// CSI K che parte dentro un glifo largo cancella lo span intero.
    #[test]
    fn erase_from_dentro_un_glifo_largo() {
        let mut g = Grid::new(10, 2);
        g.put_wide(3, 0, 0xF520, 2, color::WHITE, color::BLACK);
        g.erase_from(4, 0, color::WHITE, color::BLACK);
        assert_eq!(g.cell(3, 0).cp, b' ' as u32);
        assert_eq!(g.cell(3, 0).width, 1);
        assert_eq!(g.cell(4, 0).width, 1);
    }

    // ── T4: scroll del modello e dirty ─────────────────────────────────

    /// `scroll_up_after_shift` sposta il modello di una riga e marca **solo**
    /// l'ultima riga (il chiamante ha gia' spostato i pixel).
    #[test]
    fn scroll_after_shift_marca_solo_ultima_riga() {
        let mut g = Grid::new(4, 3);
        g.put_wide(0, 0, b'A' as u32, 1, color::WHITE, color::BLACK);
        g.put_wide(0, 1, b'B' as u32, 1, color::WHITE, color::BLACK);
        g.put_wide(0, 2, b'C' as u32, 1, color::WHITE, color::BLACK);
        let _ = g.take_dirty();
        g.scroll_up_after_shift();
        assert_eq!(g.cell(0, 0).cp, b'B' as u32, "la riga 1 sale in 0");
        assert_eq!(g.cell(0, 1).cp, b'C' as u32, "la riga 2 sale in 1");
        assert_eq!(g.cell(0, 2).cp, b' ' as u32, "l'ultima riga e' vuota");
        let d = g.take_dirty();
        assert!(d.any);
        assert_eq!((d.min_row, d.max_row), (2, 2), "solo l'ultima riga e' sporca");
        assert!(!g.has_dirty(), "take_dirty azzera");
    }

    /// `scroll_model_n(2)` sposta di due righe e marca le ultime due.
    #[test]
    fn scroll_model_n_marca_ultime_n() {
        let mut g = Grid::new(4, 4);
        for (r, ch) in [(0, b'A'), (1, b'B'), (2, b'C'), (3, b'D')] {
            g.put_wide(0, r, ch as u32, 1, color::WHITE, color::BLACK);
        }
        let _ = g.take_dirty();
        g.scroll_model_n(2);
        assert_eq!(g.cell(0, 0).cp, b'C' as u32);
        assert_eq!(g.cell(0, 1).cp, b'D' as u32);
        assert_eq!(g.cell(0, 2).cp, b' ' as u32);
        assert_eq!(g.cell(0, 3).cp, b' ' as u32);
        let d = g.take_dirty();
        assert_eq!((d.min_row, d.max_row), (2, 3), "le ultime due righe");
    }

    /// `scroll_up` (senza shift) marca tutto: il renderer ricompone.
    #[test]
    fn scroll_up_marca_tutto() {
        let mut g = Grid::new(4, 3);
        g.put_wide(0, 0, b'A' as u32, 1, color::WHITE, color::BLACK);
        let _ = g.take_dirty();
        g.scroll_up();
        let d = g.take_dirty();
        assert_eq!((d.min_row, d.max_row), (0, 2));
        assert_eq!((d.min_col, d.max_col), (0, 3));
    }

    /// `mark_rect` (D8b) marca esattamente il rettangolo di celle richiesto
    /// (clip alla griglia), lasciando pulito il resto.
    #[test]
    fn mark_rect_solo_il_rettangolo() {
        let mut g = Grid::new(8, 6);
        let _ = g.take_dirty();
        g.mark_rect(2, 1, 5, 3);
        let d = g.take_dirty();
        assert_eq!((d.min_col, d.min_row), (2, 1));
        assert_eq!((d.max_col, d.max_row), (5, 3));
        // una riga fuori non e' sporca: draw_cell_at ridisegna solo il bbox
        assert!(d.any);
        // clip oltre i bordi non panica e resta dentro la griglia
        g.mark_rect(6, 5, 100, 100);
        let d = g.take_dirty();
        assert_eq!((d.min_col, d.min_row), (6, 5));
        assert_eq!((d.max_col, d.max_row), (7, 5));
        // griglia minima (1x1): il clip porta tutto in (0,0)
        let mut e = Grid::new(0, 0);
        e.mark_rect(3, 3, 9, 9);
        let d = e.take_dirty();
        assert_eq!((d.min_col, d.min_row, d.max_col, d.max_row), (0, 0, 0, 0));
    }

    fn seg(col: usize, cells: usize, bytes: usize) -> Segment {
        Segment {
            col,
            cells,
            px_w: cells * 2,
            px_h: 3,
            bitmap: alloc::vec![0x7F; bytes],
            alt: alloc::vec![b'#'],
        }
    }

    #[test]
    fn toppa_vive_quanto_la_sua_riga() {
        // 4 righe, scrollback 2: la toppa segue la riga e muore con lei, non
        // con un contatore separato (ADR-0099).
        let mut g = Grid::new_with_scrollback(8, 4, 2);
        assert!(g.put_segment(0, seg(1, 2, 24)));
        assert_eq!(g.segments_at(0).len(), 1);
        assert_eq!(g.patch_bytes(), 24);
        // Scroll: la riga 0 va nello scrollback con la toppa.
        g.scroll_up();
        assert!(g.segments_at(0).is_empty(), "la riga 0 vecchia e' uscita");
        assert!(g.segments_at(3).is_empty(), "l'ultima riga nasce vuota");
        assert_eq!(g.patch_bytes(), 24, "la toppa e' viva nello scrollback");
        // Due scroll: la cronologia (2 righe) scarta la riga con la toppa.
        g.scroll_up();
        g.scroll_up();
        assert_eq!(g.patch_bytes(), 0, "la toppa muore con la sua riga");
        // Riga fuori griglia o piu' larga: rifiutata, niente conteggio.
        assert!(!g.put_segment(9, seg(0, 2, 8)));
        assert!(!g.put_segment(0, seg(7, 2, 8)));
        assert_eq!(g.patch_bytes(), 0);
    }

    #[test]
    fn toppa_non_sopravvive_al_reflow() {
        let mut g = Grid::new(8, 4);
        assert!(g.put_segment(2, seg(0, 3, 16)));
        assert_eq!(g.patch_bytes(), 16);
        g.resize(12, 5);
        assert_eq!(g.patch_bytes(), 0, "il reflow sposta le celle: via le toppe");
        assert!(g.segments_at(2).is_empty());
        // `clear` libera tutto (ESC[2J).
        assert!(g.put_segment(0, seg(0, 2, 8)));
        g.clear();
        assert_eq!(g.patch_bytes(), 0);
    }

    #[test]
    fn toppa_conservata_se_la_larghezza_non_cambia() {
        let mut g = Grid::new(8, 4);
        assert!(g.put_segment(0, seg(0, 2, 16)));
        assert!(g.put_segment(3, seg(4, 2, 16)));
        assert_eq!(g.patch_bytes(), 32);
        // Stessa larghezza, meno righe: la toppa della riga 0 resta (le righe
        // non si spezzano), quella della riga 3 esce con la sua riga.
        g.resize(8, 2);
        assert_eq!(g.patch_bytes(), 16);
        assert_eq!(g.segments_at(0).len(), 1);
        assert_eq!(g.segments_at(0)[0].col, 0);
        // Larghezza diversa: il re-wrap puo' spezzare le righe, si scartano.
        g.resize(12, 2);
        assert_eq!(g.patch_bytes(), 0);
        assert!(g.segments_at(0).is_empty());
    }

    #[test]
    fn due_toppe_sulla_stessa_riga_e_ordine() {
        let mut g = Grid::new(8, 2);
        assert!(g.put_segment(1, seg(0, 2, 16)));
        assert!(g.put_segment(1, seg(4, 3, 24)));
        assert_eq!(g.segments_at(1).len(), 2);
        assert_eq!(g.patch_bytes(), 40);
        // L'ultima disegnata vince dove si sovrappone: la cerco dal fondo.
        let segs = g.segments_at(1);
        assert_eq!(segs.iter().rev().find(|s| 4 >= s.col && 4 < s.col + s.cells).map(|s| s.col), Some(4));
    }

    #[test]
    fn toppa_ridisegnata_sostituisce_non_accumula() {
        // Un'app che ridisegna la stessa toppa a ogni tick (il monitor a 1 Hz)
        // non deve accumulare segmenti: altrimenti `patch_bytes` cresce fino
        // al tetto e le toppe vengono rifiutate (~19 tick: 443.520 B × 19 > 8 MiB).
        let mut g = Grid::new(8, 2);
        assert!(g.put_segment(0, seg(0, 4, 32)));
        assert_eq!((g.segments_at(0).len(), g.patch_bytes()), (1, 32));
        // Ristessa toppa (stessa col/cells), byte diversi: sostituisce.
        assert!(g.put_segment(0, seg(0, 4, 32)));
        assert!(g.put_segment(0, seg(0, 4, 32)));
        assert_eq!(
            (g.segments_at(0).len(), g.patch_bytes()),
            (1, 32),
            "sostituisce, non accumula"
        );
        // Una toppa in un'altra posizione resta un secondo segmento.
        assert!(g.put_segment(0, seg(5, 2, 8)));
        assert_eq!((g.segments_at(0).len(), g.patch_bytes()), (2, 40));
        // Ripetere quella a destra non tocca quella a sinistra.
        assert!(g.put_segment(0, seg(5, 2, 8)));
        assert_eq!((g.segments_at(0).len(), g.patch_bytes()), (2, 40));
    }

    #[test]
    fn la_generazione_conta_anche_la_sostituzione() {
        // Il server decide se ridisegnare dalla generazione: una toppa
        // **riscritta** con la stessa misura non cambia i byte totali (il
        // grafico del monitor a ogni tick), ma deve risultare nuova — senza,
        // lo schermo resta fermo fino al primo resize.
        let mut g = Grid::new(8, 2);
        let g0 = g.patch_gen();
        assert!(g.put_segment(0, seg(0, 4, 32)));
        assert!(g.patch_gen() > g0);
        let g1 = g.patch_gen();
        let bytes = g.patch_bytes();
        assert!(g.put_segment(0, seg(0, 4, 32)));
        assert_eq!(g.patch_bytes(), bytes, "la misura non cambia");
        assert!(g.patch_gen() > g1, "ma la generazione si'");
        // Una toppa rifiutata (fuori griglia) non conta.
        let g2 = g.patch_gen();
        assert!(!g.put_segment(0, seg(7, 2, 8)));
        assert_eq!(g.patch_gen(), g2);
    }

    #[test]
    fn segment_bytes_at_trova_la_toppa_della_riga() {
        // Il server lo usa per non contare due volte i byte di una toppa che
        // sta per essere sostituita: deve trovare il segmento **della riga**
        // giusta, con la stessa `(col, cells)`, e 0 altrove.
        let mut g = Grid::new(8, 3);
        assert_eq!(g.segment_bytes_at(0, 0, 4), 0);
        assert!(g.put_segment(0, seg(0, 4, 32)));
        assert!(g.put_segment(1, seg(0, 4, 64)));
        assert_eq!(g.segment_bytes_at(0, 0, 4), 32);
        assert_eq!(g.segment_bytes_at(1, 0, 4), 64);
        assert_eq!(g.segment_bytes_at(2, 0, 4), 0, "riga senza toppa");
        assert_eq!(g.segment_bytes_at(0, 1, 4), 0, "colonna diversa");
        assert_eq!(g.segment_bytes_at(0, 0, 2), 0, "celle diverse");
        assert_eq!(g.segment_bytes_at(9, 0, 4), 0, "riga fuori griglia");
    }

    // ── Scroll O(1) (Q2a, ADR-0102) ──────────────────────────────────

    /// Lo scroll **ruota i buffer** delle righe: nessuna cella viene copiata.
    /// E' la prova strutturale che il costo per riga non e' piu'
    /// `(rows-1)*cols*16` byte (era il 56% di un `hexdump`, misurato).
    #[test]
    fn scroll_ruota_i_buffer_non_copia_le_celle() {
        let mut g = Grid::new(4, 3);
        g.put(0, 0, 'a' as u32, 0xF0F0F0FF, 0x00000000);
        g.put(0, 1, 'b' as u32, 0xF0F0F0FF, 0x00000000);
        let (p0, p1, p2) = (
            g.lines[0].as_ptr(),
            g.lines[1].as_ptr(),
            g.lines[2].as_ptr(),
        );
        g.scroll_up();
        // Le righe 1 e 2 di prima sono la 0 e la 1 di adesso: **stesso buffer**.
        assert_eq!(g.lines[0].as_ptr(), p1, "la riga 1 e' salita senza copia");
        assert_eq!(g.lines[1].as_ptr(), p2, "la riga 2 e' salita senza copia");
        // La riga uscita e' **mossa** nello scrollback (stesso buffer, testo suo).
        let last = g.scrollback.back().expect("la riga uscita e' in cronologia");
        assert_eq!(last.cells.as_ptr(), p0, "lo scrollback riceve il buffer");
        assert_eq!(last.cells[0].cp, 'a' as u32);
        // La nuova ultima riga e' nuova e **vuota ma valida** (`width = 1`:
        // con `width = 0` sarebbe una continuazione e il renderer non la
        // disegnerebbe).
        assert_ne!(g.lines[2].as_ptr(), p0);
        let c = g.cell(0, 2);
        assert!(c.is_blank());
        assert_eq!(c.width, 1, "width 0 = continuazione (mezzo glifo)");
        assert_eq!(g.lines.len(), 3, "invariante: una riga per riga");
    }

    /// Tante righe con scrollback corto: il pool ricicla i buffer (tetto
    /// `RECYCLE_MAX`) e le righe restano tutte della larghezza giusta.
    #[test]
    fn il_pool_ricicla_i_buffer_dello_scrollback() {
        let mut g = Grid::new_with_scrollback(3, 2, 2);
        for i in 0..20u32 {
            g.put(0, 0, b'A' as u32 + (i % 26), 0xF0F0F0FF, 0);
            g.scroll_up();
        }
        assert!(g.recycle.len() <= RECYCLE_MAX, "il pool non cresce");
        assert_eq!(g.scrollback.len(), 2, "tetto della cronologia rispettato");
        assert_eq!(g.lines.len(), 2, "invariante: una riga per riga");
        for line in g.lines.iter().chain(g.scrollback.iter().map(|r| &r.cells)) {
            assert_eq!(line.len(), 3, "ogni riga ha la larghezza della griglia");
        }
    }

    // ── Fast path del put (Q3, ADR-0104) ─────────────────────────────

    /// Il caso normale (cella da 1 colonna sopra una cella da 1 colonna)
    /// tocca **solo** la cella scritta: nessuno span da pulire, un solo
    /// `dirty.mark`. E' la ragione per cui il flusso non paga piu'
    /// `span_at`+`clear_span` per ogni carattere.
    #[test]
    fn il_put_normale_tocca_solo_la_cella_scritta() {
        let mut g = Grid::new(6, 2);
        g.put(0, 0, 'a' as u32, 0xF0F0F0FF, 0);
        g.put(2, 0, 'b' as u32, 0xF0F0F0FF, 0);
        let _ = g.take_dirty();
        g.put(1, 0, 'c' as u32, 0xF0F0F0FF, 0);
        let d = g.take_dirty();
        assert!(d.any);
        assert_eq!(
            (d.min_col, d.max_col, d.min_row, d.max_row),
            (1, 1, 0, 0),
            "una cella, una sola"
        );
        // Riscrivere lo stesso contenuto non sporca niente.
        g.put(1, 0, 'c' as u32, 0xF0F0F0FF, 0);
        assert!(!g.take_dirty().any, "contenuto identico = nessun danno");
    }

    /// Scrivere **sopra un glifo largo** deve ancora ripulire lo span intero
    /// (testa o continuazione): il fast path non si applica (`width != 1`) e
    /// non restano mezze icone.
    #[test]
    fn il_put_sopra_un_glifo_largo_ripulisce_lo_span() {
        let mut g = Grid::new(6, 1);
        g.put_wide(1, 0, 'W' as u32, 2, 0xF0F0F0FF, 0);
        assert_eq!((g.cell(1, 0).width, g.cell(2, 0).width), (2, 0));
        // Sopra la **continuazione**: sparisce tutto lo span.
        g.put(2, 0, 'x' as u32, 0xF0F0F0FF, 0);
        assert_eq!(g.cell(1, 0).width, 1, "la testa e' tornata una cella");
        assert_eq!(g.cell(1, 0).cp, b' ' as u32, "la testa e' vuota");
        assert_eq!(g.cell(2, 0).cp, 'x' as u32);
        // Sopra la **testa**: sparisce la continuazione.
        g.put_wide(3, 0, 'Y' as u32, 2, 0xF0F0F0FF, 0);
        g.put(3, 0, 'z' as u32, 0xF0F0F0FF, 0);
        assert_eq!(g.cell(4, 0).width, 1, "la continuazione e' stata ripulita");
        assert_eq!(g.cell(4, 0).cp, b' ' as u32);
        assert_eq!(g.cell(3, 0).cp, 'z' as u32);
    }

    /// La cronologia resta **in ordine** attraverso rotazioni e ricicli.
    #[test]
    fn scrollback_in_ordine_con_righe_riciclate() {
        let mut g = Grid::new_with_scrollback(2, 2, 3);
        for i in 0..6u32 {
            g.put(0, 0, b'A' as u32 + i, 0xF0F0F0FF, 0);
            g.scroll_up();
        }
        let labels: Vec<u32> = g.scrollback.iter().map(|r| r.cells[0].cp).collect();
        assert_eq!(
            labels,
            vec!['D' as u32, 'E' as u32, 'F' as u32],
            "le tre righe piu' recenti, nell'ordine giusto"
        );
    }
}
