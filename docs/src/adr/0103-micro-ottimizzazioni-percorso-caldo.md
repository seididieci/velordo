# ADR-0103: micro-ottimizzazioni del percorso caldo — blend senza divisioni, riga di `hexdump` in stack

## Status

**Accepted** (2026-11-30). Implementati **Q2b** (`libs/term/src/surface.rs`:
`blend` senza divisioni, `glyph_pixels` con clip calcolato una volta e
copertura piena senza lettura del fondo) e **Q2c**
(`flavours/posix/shell/src/cmd_info.rs`: la riga di `hexdump` si compone in un
buffer di stack e si accoda con **una** `push_str`).

Segue ADR-0101 (frame a duty cycle) e ADR-0102 (scroll O(1)). Il risultato
onesto è **piccolo**: −7% sui cicli di render, non misurabile sul client,
−2,5% end-to-end. Questo ADR esiste soprattutto per la **misura** che spiega
perché: il collo è ora strutturale, e va attaccato altrove.

## Contesto

Dopo ADR-0102 il tempo di un flusso si divide così (misurato, `hexdump
/font.ttf`, 2,38 MB → 8,8 MB di testo, 127 frame):

| voce | per frame | totale (≈) |
|---|---|---|
| **modello** (`cyc/model`: decode + `put_cp` + scroll) | 108–115 M cicli | ~4 s |
| **render** (`cyc/render`) | 52–56 M cicli | ~2 s |
| **client** (formattazione + IPC + FS) | — | ~2,5 s |
| FS (`wc -c` dello stesso file) | — | 0,6 s |

I due candidati erano: il `blend` dei glifi (tre **divisioni intere** per pixel
d'inchiostro) e la formattazione dell'`hexdump` (un `push` per nibble, ~59 per
riga).

## Decisione

### 1. `blend` esatto senza divisioni

`x / 255` si fa con `(x * 257 + 257) >> 16`, **esatto** per ogni `x ≤ 65025`
(= `255 × 255`, il massimo del prodotto `b·(255−cov) + f·cov`). L'identità è
verificata da un unit test **esaustivo** sulla copertura (0..=255) su 7 colori
incrociati: se un solo valore cambiasse, cambierebbero i pixel del terminale e
con loro i marker CRC dei test.

Sotto TCG una divisione intera è emulata (decine di cicli); qui se ne facevano
**tre per pixel** e i pixel d'inchiostro sono ~350 000 per frame.

### 2. `glyph_pixels`: il clip si calcola **una volta**

Prima ogni pixel pagava `px >= x + w`, `py < y`, `py >= y + ch` e due accessi
`get`/`put` **bounds-checked**. Ora:

- le colonne visibili si calcolano una volta (`c0..c1`, intersezione fra span
  e bordo della surface) e il ciclo interno non fa **nessun** controllo;
- la riga si salta intera se cade fuori dalla cella o dalla surface;
- il puntatore di riga si calcola una volta (`py*stride + x*4`) e si avanza di
  4 byte;
- **copertura piena (`cov == 255`)**: il blend darebbe esattamente `fg`, quindi
  si scrive senza leggere il fondo (niente read-modify-write).

### 3. `hexdump`: la riga in stack, una `push_str`

`hexdump_emit` compone i 59 byte della riga (8 di indirizzo + `": "` + 16×3 +
`'\n'`) in un `[u8; 64]` e li accoda con una `push_str` (`from_utf8_unchecked`:
sono solo cifre esadecimali, `':'`, `' '`, `'\n'`). La tabella nibble→carattere
si costruisce da `civis::hex::encode_nibble` (una sola fonte per il caso).

## Conseguenze

| | prima | dopo |
|---|---|---|
| `cyc/render` (per frame, stesse condizioni) | 55 815 145 | **52 029 717** (−7%) |
| `hexdump /font.ttf` end-to-end | 7 886 ms | **7 694 ms** (−2,5%) |
| `hexdump /font.ttf > /dev/null` (client) | 2 921 ms | **2 921 ms** (invariato) |
| formato dell'output | — | **byte-identico** (4 443 righe su 4 443, 0 malformate) |

E il dato che conta: **il render non è dominato dai glifi**. Con 3 200 celle
disegnate per frame, 52 M cicli sono **~16 000 cicli per cella**, che si
spiegano solo così:

- la **banda di fondo** (T3) ricopia il wallpaper sopra la zona sporca:
  4 MB per frame a schermo pieno (~35% del render);
- glifi e blend (~27%);
- il lavoro per cella nel renderer (`span_at`, `add_damage`, `draw_cell_at`,
  vista della tile: ~20%).

E il **client** non è dominato dalla formattazione: `hexdump > /dev/null`
include 2 200 write su `/dev/null` e 580 read dal FS — 2,9 s che non si muovono
di un millisecondo riscrivendo la formattazione.

### Dove si è spostato il collo (e perché Q2b/Q2c non bastano)

| voce | costo per unità | su `font.ttf` |
|---|---|---|
| `put_cp` nel modello | ~0,4 µs/carattere | ~3,7 s |
| render a schermo pieno | ~16 ms/frame | ~2 s |
| IPC + FS del client | ~0,5 ms/write | ~2,5 s |

Nessuna delle tre è più "una divisione di troppo": servono interventi
strutturali, dichiarati in `ROADMAP.md` come **Q3**:

1. **fast path ASCII nel modello**: `Session::put` chiama `span_at` e
   `clear_span` per **ogni** carattere; per una sequenza di celle da 1 colonna
   su una riga senza glifi larghi si può scrivere un *run* di celle
   direttamente (il caso di un `hexdump`: 100% ASCII, nessun glifo largo).
2. **chunk più grandi**: la mailbox di sessione è **una pagina** (OUT 2 KiB):
   ogni 2 KiB è un round trip completo. Un `MAX_CHUNK` più grande (più pagine
   di shm) riduce di N volte il costo per write — è una modifica al layout di
   `sess-proto`, non una syscall.
3. il render resta ~2 s *per costruzione* finché il testo scorre più veloce del
   frame: quando 464 righe passano fra due frame, tutto lo schermo è nuovo e
   non c'è niente da riusare (lo shift T4 si applica solo se i pixel sono
   aggiornati).

## Trappole

1. **Il blend nuovo deve essere bit-exact.** `blend` alimenta i pixel, i pixel
   alimentano i marker CRC (`t64`, `TILE_CRC`, `[console] fb blake2s`): un
   arrotondamento diverso di 1 renderebbe "diverso" un frame che deve essere
   identico. Da qui il test esaustivo sulla copertura invece di un campione.
2. **Il clip del glifo deve riprodurre esattamente i tre `continue` di prima**
   (span orizzontale, cella verticale, bordo della surface). Un clip più largo
   scrive fuori dalla cella (pixel orfani sulla riga sopra, che la banda della
   riga vicina poi cancella: frame diversi fra shift e repaint); uno più
   stretto lascia metà glifo.
3. **`start_x` può superare la larghezza della surface** (`p.width - start_x`
   negativo): il clamp a 0 di `c1` evita l'underflow — senza, `c0 >= c1` non
   scatta e si scrive fuori.
4. **Non fidarsi dell'attribuzione a occhio**: la "formattazione" che sembrava
   costare 2,9 s era in gran parte IPC e FS. La prova divisa (`wc -c`,
   `> /dev/null`, comando intero) è l'unico modo per non ottimizzare il posto
   sbagliato.
