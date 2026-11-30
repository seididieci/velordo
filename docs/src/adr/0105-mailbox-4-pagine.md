# ADR-0105: mailbox di sessione a 4 pagine (Q4) — e il punto di rendimento decrescente

## Status

**Accepted** (2026-11-30). Implementato in `libs/sess-proto` (layout), con la
diagnostica `cyc/mirror` nel console server. Chiude la serie di ottimizzazione
del terminale: ADR-0101 (frame a duty cycle), 0102 (scroll O(1)), 0103
(blend/`hexdump`), 0104 (modello a run).

## Contesto

La mailbox di sessione era **una pagina**: `OUT` 0..2048, `IN` 2048..4096,
`MAX_CHUNK = 2048`. Ogni write del client era quindi un round trip IPC
completo ogni 2 KiB. Misurato su `hexdump /bg.bmp` (5,2 MB → 19 MB di testo):
**8 869 comandi** di sessione per un singolo comando della shell.

L'ipotesi era che il costo per chiamata (syscall, due cambi di contesto,
dispatch del server) pesasse: dimezzando i comandi si sarebbe dovuto vedere
qualcosa sul muro.

## Decisione

Mailbox a **4 pagine** (16 KiB), due per metà:

```text
0x0000..0x2000  OUT  client -> server
0x2000..0x4000  IN   server -> client
```

`HALF = 8192`, `MAX_CHUNK = HALF`, `MAILBOX_PAGES = MAILBOX_BYTES / 4096`
(derivato: una sola fonte). Il layout era già centralizzato — il console usa
`SESS_MAILBOX_BYTES = sess_proto::MAILBOX_BYTES` e `civis::sess` mappa/smappa
`MAILBOX_BYTES` — quindi il cambio tocca un file più il test di geometria.

8 KiB per metà non è un numero tondo a caso: è il blocco che un comando di
testo produce (`hexdump` scrive a ~4 KiB) più margine, così un blocco **non**
si spezza più in due comandi.

## Conseguenze

### Il contatore dimezza, il muro no

| | 2 KiB | 8 KiB |
|---|---|---|
| comandi di sessione, `bg.bmp` (`coalesced`) | 8 869 | **4 547** |
| comandi, `font.ttf` | 1 756 | **984** |
| `hexdump /bg.bmp` | 7 850 ms | **7 846 ms** |
| `hexdump /font.ttf` | 3 881 ms | **3 878 ms** |

**Nessun guadagno misurabile.** La ragione è nel protocollo: la write è
**sincrona** — il client resta bloccato nella `send` finché il server non ha
consumato la metà OUT — quindi il tempo del round trip è il tempo di lavoro
del server (decode + celle + render), non l'overhead per chiamata. Dimezzare
le chiamate dimezza un overhead che era già piccolo.

Il cambiamento resta perché è **meno lavoro** (metà shm ops, metà dispatch,
blocchi non spezzati) e perché è la base per blocchi più grandi, ma non è una
vittoria di throughput e va detto.

### La diagnostica che ha chiuso il conto: `cyc/mirror`

Restava una voce senza contatore: il **mirror seriale** (`SYS_WRITE` raw verso
la UART, dentro `feed_session` ma fuori dal timer del modello). Misurata:
**1 218 679 380 cicli** su `bg.bmp` = **0,34 s (4,6%)**. Reale, non dominante:
la UART costa ~1,3 µs/byte e il budget per comando (256 KiB) la tiene a bada.

### Dove va il tempo, adesso (`hexdump /bg.bmp`, 5,2 MB, 7,85 s)

| voce | tempo | nota |
|---|---|---|
| modello (decode + celle) | 2,5 s | di cui **0,8 s** di scroll (rotazione righe) |
| render (schermo pieno per frame) | 1,6 s | banda di fondo 4 MB/frame |
| client: read dal FS (4 KiB per volta) | ~1,4 s | `wc -c` dello stesso file: 0,64 s per 2,38 MB |
| client: formattazione + IPC + copie mailbox | ~2,0 s | residuo |
| mirror seriale | 0,34 s | misurato (`cyc/mirror`) |

**Nessuna voce domina.** È il punto in cui si smette: le prossime leve
(Q5: render, o un modello che salti le righe che escono subito) sono progetti
più grandi con guadagni attesi più piccoli di quello già ottenuto — `hexdump
/bg.bmp` è passato da **57,9 s a 7,85 s** (7,4×) e `/font.ttf` da **27,9 s a
3,88 s** (7,2×), con la console dal ~100% al ~30% di CPU durante il flusso.

## Trappole

1. **Un cambiamento che dimezza i comandi può essere invisibile.** Se il round
   trip è dominato dal lavoro *dentro*, il costo per chiamata è rumore:
   misurare il muro, non il contatore. (Stessa lezione di Q2c, in un'altra
   forma.)
2. **`MAILBOX_PAGES` derivato da `MAILBOX_BYTES`**, non scritto a mano: il
   `munmap` vuole la stessa geometria del `shm_map` e una costante duplicata è
   un leak di frame che si scopre tardi.
3. **Il test di geometria non deve assumere una pagina sola**: asseriva
   `IN_OFF % 4096 == IN_OFF` (vero solo con una pagina). Ora asserisce che
   `IN` comincia a un confine di pagina e che un blocco da 4 KiB sta in un
   comando — la proprietà che conta.
4. **Contare i comandi costa poco, ma va fatto sul campo giusto**:
   `coalesced` misura le write che accendono il frame, non i comandi di
   sessione; per Q4 il numero giusto è quello dei `SESS_WRITE`, che si legge
   dal conteggio delle write del flusso.
