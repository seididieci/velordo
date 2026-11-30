# ADR-0102: scroll O(1) della griglia — una riga per `Vec`

## Status

**Accepted** (2026-11-30). Implementato in `libs/term/src/grid.rs` (storage a
righe, scroll per rotazione, pool di buffer), con 3 unit test host e la misura
A/B sul sistema vero. Supersede il paragrafo "Il prossimo collo di bottiglia"
di ADR-0101.

## Contesto

ADR-0101 ha smesso di disegnare a ogni write: il frame si disegna quando serve
e il flusso ora spende il tempo nel **modello**. Misurando il modello per
parte (`cyc/scroll`, nuovo) il conto era netto:

| | prima |
|---|---|
| `hexdump /font.ttf` (2,38 MB, 149 040 righe) | **27,9 s** |
| righe scorse | 142 927 |
| cicli TSC **per scroll** | **491 550** (109 µs) |
| tempo passato a scorrere | **15,6 s** (56% del comando) |
| `hexdump /bg.bmp` (5,2 MB, 326 604 righe) | 57,9 s, di cui ~35 s di scroll |

La causa era la rappresentazione: `Grid` teneva `cells: Vec<Cell>` piatta e
ogni riga che scorreva faceva

```rust
let first = self.cells[..self.cols].to_vec();  // alloc + copia 2 KB
self.cells.copy_within(self.cols.., 0);        // 35 righe x 128 celle x 16 B = 71,7 KB
```

Cioè **O(rows × cols) per riga**: quadratico nel volume di output a schermo
fisso. Un terminale host questo non lo fa — tiene un buffer circolare di righe
— ed è una delle ragioni per cui `hexdump` là sembra istantaneo.

## Decisione

### 1. Una `Vec` per riga, in ordine **logico**

```rust
lines: Vec<Vec<Cell>>,   // lines[r] = riga r; invariante: lines.len() == rows
```

L'indice **fisico** resta uguale al **logico**: `self.lines[row][col]`.
Nessuna aritmetica di rotazione nel percorso caldo, e nessuna classe di bug
"assumo che la riga r stia a `r * cols`" (che il compilatore non vede).

### 2. Lo scroll **ruota i puntatori**, non le celle

```rust
self.lines.rotate_left(1);                       // 35 Vec header = 840 B
let exited = core::mem::replace(               // la riga esce **mossa**
    &mut self.lines[self.rows - 1],
    recycled_zeroed_row,                       // dal pool
);
self.scrollback.push_back(Row { cells: exited, segments });
```

La riga che esce dallo schermo **e' gia'** un `Vec<Cell>`: va nello scrollback
per move, senza copia. In fondo entra un buffer **riciclato** e riempito con
`Cell::default()`.

### 3. Pool di righe (zero allocazioni a regime)

`recycle: Vec<Vec<Cell>>` (tetto `RECYCLE_MAX = 2`) raccoglie il buffer della
riga evitta dallo scrollback: si consuma una riga per scroll e se ne libera una
per eviction, quindi il flusso va a **zero `malloc`**. Il pool si svuota nel
`resize` (i buffer hanno la vecchia larghezza).

### 4. Le toppe seguono la riga, come prima

`segments` resta una lista per riga e ruota con lo scroll: la riga uscita
prende le sue toppe **prima** della rotazione (`take_row_segments(0)`), le
altre salgono, l'ultima resta vuota.

### 5. Gli iteratori piatti restano in ordine logico

`non_empty()` e `text_crc_last()` usano `self.lines.iter().flatten()`: con una
riga per elemento l'ordine logico **e'** l'ordine di iterazione, quindi il CRC
del testo (e la sua semantica "le ultime N celle") non cambia — è ciò che ha
permesso di verificare il refactor con `t64` e i test di D4.

## Alternative scartate

- **`Vec<Cell>` piatta + offset `top`** (riga logica r → fisica `(top+r) % rows`):
  costa +2 operazioni **per accesso** (22 M accessi per un `hexdump`: 19 M
  scritture di cella + 3 M letture nel render) e sposta il rischio nel punto
  sbagliato (ogni indice va ricordato). Gli scroll sono ~150 volte meno
  numerosi degli accessi.
- **`VecDeque<Vec<Cell>>` per le righe**: azzera anche gli 840 B per riga, ma
  mette un `head + i` in ogni accesso. Non conviene finché il collo è il
  modello, non lo scroll.

## Conseguenze

### Numeri (A/B, stesse condizioni: TCG, `FB_WINDOW=1`, 1280x800)

| | prima (ADR-0101) | dopo (ADR-0102) |
|---|---|---|
| `hexdump /font.ttf` (2,38 MB) | 27,9 s | **7,9 s** (3,5×) |
| `hexdump /bg.bmp` (5,2 MB) | 57,9 s | **16,9 s** (3,4×) |
| `cyc/scroll` (per riga) | 491 550 (109 µs) | **23 679** (6,7 µs) |
| tempo di scroll, `font.ttf` | 15,6 s | 0,8 s |
| allocazioni per riga | 1 | **0** |
| memoria | 72 KB + scrollback | **identica** (36 righe separate + pool ≤ 2) |

Il console server è passato dall'~86% di CPU a ~30% durante il flusso.

### Dove si è spostato il collo (misurato con una prova divisa)

`hexdump /font.ttf` (2,38 MB), dopo Q2a:

| strato | tempo |
|---|---|
| `wc -c /font.ttf` (solo FS, 2,38 MB) | 0,6 s |
| `hexdump /font.ttf > /dev/null` (client: formattazione + write) | 2,9 s |
| `hexdump /font.ttf` (client + terminale) | 7,9 s |

Quindi il terminale costa ~5 s per 8,8 MB di testo (~1,8 MB/s) e il **client**
2,9 s. Attenzione: quel «client» è read dal FS (0,6 s) + ~2 200 write su
`/dev/null` + formattazione; ADR-0103 ha poi mostrato che la formattazione non
è la voce dominante. Le leve successive sono dichiarate là (`put_cp` per
carattere, chunk più grandi).

### Niente da cambiare fuori dalla griglia

Nessuna ABI, nessun tag, nessuna syscall. `littera` e il console server usano
solo accessori (`cell`, `span_at`, `put*`, `scroll_up`, `segments_at`,
`text_crc*`), quindi il blast radius è **`grid.rs`** più un contatore di
diagnostica nel server (`cyc/scroll`, `scrolls`).

## Trappole (pagate)

1. **Il tempo misurato includeva i `sleep` del test.** Il test QoS dormiva 6+1
   secondi per tre screendump *dentro* la finestra cronometrata: `font.ttf`
   risultava 21,9 s quando ne durava 8,7. I dump ora si fanno **mentre** si
   aspetta il prompt, e il cronometro si ferma al primo prompt.
2. **`$(...)` mangia i newline finali**: `send_text "$(printf 'hexdump %s\n' $FILE)"`
   digitava il comando **senza Invio** e il test è rimasto 200 s ad aspettare
   un comando mai eseguito. L'`\n` va aggiunto fuori dalla sostituzione.
3. **`Cell::default()`, non zeri**: `width = 0` significa "continuazione di un
   glifo largo" — una riga nuova azzerata così non verrebbe disegnata (mezzo
   glifo sul fondo). C'è un test dedicato.
4. **Pool e `resize`**: i buffer riciclati hanno la larghezza vecchia; il pool
   si svuota nel ridimensionamento.
5. **Ordine nello scroll**: le toppe della riga uscita vanno prese **prima**
   della rotazione, o finiscono sulla riga sbagliata.
6. **La verifica del duty cycle non è una quota di cicli.** "render ≤ 40% dei
   cicli" era calibrata sul modello di prima; ora che il modello è 3× più
   economico la quota sui **cicli** sale (~33%) senza che il duty cycle sia
   violato. L'invariante giusta è temporale: fra due righe di statistiche (64
   flush) devono essere passati almeno `64 × gap` tick — indipendente
   dall'hardware e da quanto costa il modello.
