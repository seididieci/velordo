# ADR-0104: fast path del modello — il testo normale si scrive a **run**

## Status

**Accepted** (2026-11-30). Implementato in `libs/term/src/grid.rs`
(`put_wide` fast path, `put_ascii`), `libs/littera/src/lib.rs`
(`Session::put_run`) e nel loop di `feed_session` del console server. Segue
ADR-0101/0102/0103; è la leva "Q3" dichiarata in ADR-0103.

## Contesto

Dopo ADR-0101/0102/0103 il tempo di un flusso era così (misurato, `hexdump
/font.ttf`, 2,38 MB → 8,8 MB di testo):

| voce | per frame | totale |
|---|---|---|
| modello | 108–115 M cicli | ~4 s |
| render | 52 M cicli | ~2 s |
| client (FS + IPC) | — | ~2,5 s |

Dentro il modello, il costo per carattere era **~1 400 cicli TSC** (~0,4 µs).
La causa, leggendo il percorso: **ogni** carattere passava da

```rust
Grid::put_wide(col, row, cp, 1, fg, bg)
  → span_at(col,row)          // legge la cella, risale le continuazioni
  → clear_span(start,len,row) // riscrive la cella come ' ' e marca il danno
  → scrive la cella           // e marca il danno un'altra volta
```

cioè la macchina degli **span** (glifi larghi, continuazioni, mezze icone)
anche quando non c'è nessuno span da pulire, **per ogni carattere** di una
riga di testo normale. Un `hexdump` è il caso peggiore e più comune: 59
caratteri ASCII per riga, nessun glifo largo.

## Decisione

### 1. `put_wide`: il caso normale non ha span da pulire

```rust
if width == 1 && line[col].width == 1 {
    if line[col] != lead { line[col] = lead; self.dirty.mark(col, row); }
    return;   // niente span_at, niente clear_span, un danno solo
}
```

La condizione è **sufficiente**: la testa di un glifo largo ha `width >= 2` e
una continuazione ha `width == 0`, quindi nessuna delle due entra qui e non
si lasciano teste orfane.

### 2. `Grid::put_ascii` + `Session::put_run`: un run, un danno

Un *run* di ASCII stampabile (`0x20..=0x7E`) si scrive in blocco:

```rust
pub fn put_ascii(&mut self, col, row, cps, fg, bg) -> bool  // in `Grid`
pub fn put_run(&mut self, cps: &[u32]) -> usize             // in `Session`
```

- `put_ascii` **prima controlla** che tutte le celle di destinazione siano da 1
  colonna, poi scrive: un run a metà lascerebbe la riga in uno stato che il
  chiamante non sa;
- un solo `dirty.mark(col..col+n)` per riga invece di due per carattere;
- `put_run` si ferma **prima dell'ultima colonna**: il a-capo (e il suo
  eventuale `NeedScroll` + `resume`) resta a `put`, che è l'unico posto dove
  quella macchina vive. Un run non duplica mai la logica di wrap/scroll;
- `put_run` ritorna `0` (e il chiamante usa `put`) se: c'è un ESC in corso,
  c'è un'azione di scroll pendente, il carattere non è ASCII stampabile, la
  cella davanti non è da 1 colonna, o siamo sull'ultima colonna.

Nel console il loop diventa:

```rust
while i < cps.len() {
    let run = session.put_run(&cps[i..]);
    if run > 0 { i += run; continue; }
    self.put_cp(idx, cps[i]);   // controlli, ESC, glifi larghi, a capo
    i += 1;
}
```

Per l'ASCII `advance` è 1 **per costruzione**: il font è monospazio e
`Font::glyph_width_cells` risponde 1 sotto `0x80` (fast path di ADR-0101).

## Conseguenze

### Numeri (A/B, TCG, `FB_WINDOW=1`, 1280x800)

| | prima di Q3 | dopo Q3 |
|---|---|---|
| `hexdump /font.ttf` | 7 694 ms | **3 881 ms** (1,98×) |
| `hexdump /bg.bmp` (5,2 MB) | 16 869 ms | **7 850 ms** (2,15×) |
| modello per carattere (`font.ttf`) | ~1 320 cicli | **~410 cicli** (3,2×) |
| modello per carattere (`bg.bmp`) | ~1 497 cicli | **~391 cicli** (3,8×) |
| `cyc/model` per frame (`font.ttf`) | 114 715 255 | **30 047 998** (−74%) |
| `cyc/model` per frame (`bg.bmp`) | 143 943 527 | **74 008 790** (−49%) |

E, dall'inizio di questo lavoro: `hexdump /bg.bmp` **57,9 s → 7,85 s** (7,4×),
`/font.ttf` **27,9 s → 3,88 s** (7,2×).

**Effetto collaterale osservato**: `cyc/scroll` scende da 23 480 a 10 820
(−54%) **senza toccare una riga di `scroll_cells`**. Il fast path tocca meno
celle per carattere, quindi la riga che la rotazione sposta resta in cache:
la località del modello conta quanto il numero di istruzioni.

### Cosa resta

Con il modello a ~0,12 µs/carattere il flusso adesso è **metà render**
(`cyc/render` 49 M su 74 M per frame su `bg.bmp`). Le leve rimaste sono
strutturali e dichiarate in `ROADMAP.md`:

1. **chunk più grandi**: la mailbox di sessione è una pagina (OUT 2 KiB) → un
   round trip IPC ogni 2 KiB; più pagine di shm riducono il costo per write di
   N volte (modifica al layout di `sess-proto`, non una syscall);
2. il **render** a schermo pieno: banda di fondo 4 MB/frame (~35%) + glifi;
   si riduce solo con meno frame (politica del `gap`) o un fondo più economico.

## Trappole (pagate)

1. **Un test che passa su una griglia da 0 colonne non sta testando niente.**
   `Session::new(cols, rows, scrollback, owner)` era stato chiamato con gli
   argomenti in ordine sbagliato: la griglia aveva 0 colonne, `put_run`
   rispondeva sempre `0` e il test di equivalenza confrontava due sessioni
   ugualmente vuote — **verde e inutile**. Lezione: nei test di equivalenza
   asserire anche una **precondizione** (la griglia ha le colonne attese,
   `put_run` consuma davvero) o il verde non dice nulla.
2. **Il run non deve duplicare wrap/scroll.** Fermarsi prima dell'ultima
   colonna costa un `put` per riga (59 caratteri: 1/59 di overhead) e tiene la
   macchina degli stati in un posto solo.
3. **`put_ascii` valida prima di scrivere**, o un glifo largo a metà run
   lascia celle scritte e celle no.
4. **Il check del duty cycle ha bisogno di due righe di statistiche.** Con il
   modello 3× più veloce un flusso da 4 s stampa una sola riga (ogni 64 flush)
   e il confronto temporale non ha la coppia: il test ora lo dichiara `n/a`
   invece di fallire (l'invariante è coperta dagli unit test di `FrameClock`).
