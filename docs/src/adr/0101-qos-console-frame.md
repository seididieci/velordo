# ADR-0101: QoS della console — il frame si disegna quando serve (duty cycle)

## Status

**Accepted** (2026-11-30). Implementato: `libs/term::frame::FrameClock` (con
unit test host), classificazione "flusso" in `feed_session`, loop a scadenza
minima, `sync_frame()` per i tag che osservano i pixel, diagnostica
(`coalesced`, `cyc/model`, `[console] tsc`), fast path ASCII in
`Font::glyph_width_cells`, `hexdump` a blocchi. Prova fuori dal gate:
`scripts/run-qos-tests.sh`.

Dipende da ADR-0066 (danno e flush per rettangolo), ADR-0089/0090/0091
(sessioni e testo come sessione), ADR-0098 (il frame è l'unità di disegno),
ADR-0099 (toppe di pixel).

## Contesto

Il terminale era **render-bound** sotto output di massa. Misura (TCG,
`FB_WINDOW=1`, `hexdump /bg.bmp` da 5,2 MB → ~19 MB di testo):

- un render di tile intera (128x36 = 4608 celle) costa **~78 M cicli TSC**
  (18–25 ms): banda di fondo (memcpy dalla bg layer) + un glifo per cella;
- ogni **write** del client produceva un render: la shell scrive a blocchi da
  ~4 KiB, quindi ~9 500 render per un `hexdump` da 5,2 MB (≈ **44 render/s**);
- il produttore aspettava: la `SESS_WRITE` rende dentro la write, quindi la
  reply arrivava solo a disegno finito;
- il mirror seriale del client si ferma a 256 KiB per comando e la **coda**
  viaggia come `screen_only` (`SESS_WRITE.w1 = 1`): la parte più grande del
  flusso non era nemmeno "mirrorata" e finiva per essere disegnata una volta
  per write come tutto il resto.

Risultato: **218 s** per il file (A/B misurato con il codice pre-ADR-0101
nelle stesse condizioni), console al ~100% del suo tempo a disegnare, e un
frame ogni write significa che il disegno **non ha mai un budget**: qualunque
cosa succeda, la console disegna.

L'obiettivo dichiarato dall'utente è di sistema, non di microbenchmark: *il
sistema deve volare e restare sempre responsivo*. Per il terminale si traduce
in due proprietà: (a) il flusso non paga un disegno per write; (b) **mentre**
il flusso scorre lo schermo avanza (si vede il progresso) e l'input resta
possibile.

## Decisione

### 1. Il frame ha un orologio suo, e il periodo si **misura**

`libs/term::frame::FrameClock` è puro (nessuna dipendenza dal sistema, unit
test host). Tiene una **scadenza assoluta** in tick del PIT (100 Hz: l'unico
orologio che il server ha in mano senza calibrare il TSC) e il **costo
dell'ultimo render misurato**:

```
periodo = FRAME_COST_DUTY(4) × costo_ultimo_render
        clamp [FRAME_MIN_TICKS(6) = 60 ms, FRAME_MAX_TICKS(20) = 200 ms]
```

Il periodo è quindi un **duty cycle**: il disegno resta ~1/4 dei cicli, su
qualunque hardware e a qualunque risoluzione. Un periodo fisso (es. 10 Hz)
sprecherebbe frame quando il render è economico e mancherebbe la scadenza
quando è caro; il costo misurato rende la regola la stessa cosa ovunque.

`deadline == 0` significa **nessun frame pendente** — e `recv_timeout(0)`
significa "mai" (E1/ADR-0083): i due zeri coincidono **per costruzione**, non
per convenzione, quindi non possono divergere.

### 2. Che cos'è un "flusso"

Un feed è un flusso se:

- `bytes.len() > BULK_FEED_BYTES` (256 byte) — **qualunque** feed, mirrorato o
  `screen_only`; **oppure**
- è mirrorato ed è arrivato entro `STREAM_GAP_TICKS` (3 = 30 ms) dal feed
  mirrorato precedente.

Gli altri feed rendono **subito**: il prompt la cui ultima write è di 200 ms
prima, l'eco di un tasto, il frame differenziale di un'app a schermo intero
(ADR-0098). La prima condizione è quella che conta per il throughput: la coda
di un comando, oltre il budget seriale, è `screen_only` ma resta **output di
un comando** (blocchi da 4 KiB), non il frame piccolo e differenziale di
un'app. Distinguere per *dimensione* invece che per flag è ciò che rende la
regola giusta per entrambi.

### 3. Una write in flusso **non disegna**: accende il frame

`feed_session` fa decode + modello (con lo scroll) e poi, se il feed è un
flusso, `frame.schedule(now)` e `stat_coalesced += 1`; la reply è già partita,
quindi il produttore non aspetta il disegno. La backpressure vera resta la
coda dei messaggi del server (8 slot), che è dove deve stare.

`schedule` **non sposta** una scadenza già fissata: N write = 1 frame.

### 4. Il frame pendente lo disegna il **loop**, in testa al giro

```
loop {
    term.pump_frame();                    // scaduto? render + flush
    term.kb_retry();
    match civis::recv_timeout(term.next_deadline()) { ... }
}
```

In testa e non in fondo perché i gestori usano `continue` (un `continue` a
fondo-giro salterebbe il disegno del frame). `next_deadline` è la **minima**
fra il retry della tastiera e la scadenza del frame: così un flusso che si
ferma non lascia lo schermo fermo a metà — il risveglio per scadenza esiste
anche senza nuove write.

### 5. `render()` chiude sempre il frame che ha disegnato

`render()` stesso, in coda, fa `frame.rendered(tick0, now)` se aveva un frame
pendente (misurando il costo) oppure `frame.cancel()`. Così i ~12 chiamanti
sincroni esistenti (resize, repaint, `TILE_COMMIT`, shift dello scroll) non
cambiano e non possono lasciare un pendente stantio. Il costo si misura
**solo** sui frame programmati: un render sincrono (prompt, repaint) non deve
falsare la stima del periodo.

### 6. Chi osserva i **pixel** sincronizza

`CONSOLE_FRAME_CRC` e `TILE_CRC` leggono il framebuffer: chiamano
`sync_frame()` prima, o leggerebbero il frame precedente (il test del DE
confronta due tile subito dopo un commit). `CONSOLE_ROW_CRC`, `CONSOLE_STATE`
e i tag `SESS_*` leggono il **modello**, che è sempre aggiornato: nessun sync.

### 7. Diagnostica: il ciclo si rende leggibile

`[console] stats` prende `coalesced` (write che hanno acceso il frame invece
di disegnare) e `cyc/model` (cicli del modello, normalizzati per frame come
`cyc/render`: il **rapporto** fra i due è la quota di disegno). Una volta al
boot la console stampa `[console] tsc: N MHz` (`tsc_calibrate(3)`): senza, "78
M cicli" non dice se un frame costa 18 ms o 80. La quota
`render/(render+model)` è la proprietà del duty cycle ed è **indipendente
dall'hardware** — è quella che il test asserisce.

### 8. Due ritocchi che il flusso pagava per carattere

- `Font::glyph_width_cells`: fast path `cp < 0x80 → 1 cella`. Il font è
  monospazio e la cella è l'advance dello spazio: per un flusso di testo
  (19 M caratteri) si risparmiano `metrics()` e la ricerca del glifo **per
  ogni carattere**.
- `hexdump` stampa **per blocco letto** (4096 B) invece di accumulare la coda
  fino alla fine: il testo comincia a scorrere subito e il buffer resta ~4 KB
  (il grosso lo scaricava gia' `hexdump_emit` alla soglia dei 4000 B; quello
  che cambia e' la coda, che prima aspettava EOF).

## Conseguenze

### Numeri (A/B, stesse condizioni: TCG, `FB_WINDOW=1`, 1280x800)

| | pre-ADR-0101 | dopo |
|---|---|---|
| `hexdump /bg.bmp` (5,2 MB) | **218 s** (9 535 render) | **57–60 s** (639–767 render) |
| render del flusso | 9 535 | ~700 (**12,4×** meno) |
| `coalesced` | — (non esiste) | ~9 500–10 000 |
| `gap` | — | 6–8 tick (60–80 ms) |
| quota disegno (`render/(render+model)`) | ~100% (1 frame per write) | **23%** |
| echo round-trip a flusso finito | ~0,2 s | ~0,2 s (invariato) |

Il gate resta **6 righe + 33/33**, `run-tui-tests.sh`, `run-monitor-tests.sh`,
`run-desktop-tests.sh` e i 248 unit test host passano senza modifiche al
contratto: il mirror seriale è scritto **prima** di qualunque schedulazione,
quindi le asserzioni sul log non vedono il differimento.

### Cosa **non** è cambiato

- Nessuna syscall e nessun tag nuovi: `SESS_WRITE.w1` resta `0`/`1`.
- Il modello è la verità (scrollback, app a schermo intero, `dump_text`).
- La latenza interattiva: un feed piccolo e non mirrorato rende subito, quindi
  un tasto si vede subito anche **durante** un flusso (l'eco dell'editor è del
  lettore, il modello non la disegna in differita).

### Il prossimo collo di bottiglia (dichiarato, non fatto qui)

La quota di disegno è al 23%: il **modello** è ora il 77% dei cicli (decode
UTF-8 + `put_wide` per cella, che passa da `span_at` e dal marcatore di
danno). Un fast path per le sequenze ASCII semplici (scrivere una riga di
celle da 1 colonna senza scansione degli span) è la prossima leva, ed è un
cambiamento al modello, non al disegno: ADR a parte.

## Alternative scartate

- **Frame a frequenza fissa** (es. 10 Hz): non conosce il costo. Su hardware
  lento manca la scadenza, su hardware veloce spreca disegni — e "quanto è
  lento" cambia con la risoluzione (128x36 vs 190x54). Il duty cycle misura.
- **Scartare/accorpare testo nel client**: il modello è la verità (scrollback,
  `Grid::resize`, app che leggono lo stato). Il taglio va fatto **sul frame**,
  non sul testo.
- **Un timeout nel client**: il client non conosce il costo del server;
  deciderebbe alla cieca.
- **Differire anche i frame `screen_only` piccoli**: sarebbero fino a 200 ms
  in ritardo con la sola colpa di arrivare durante un flusso — è la latenza
  che l'utente sente (un tasto in un'app a schermo intero).

## Trappole (pagate)

1. **La coda di un comando non è mirrorata.** Classificare il flusso con
   `mirror && ...` lasciava il grosso del `hexdump` (dopo il budget di 256 KiB
   del client) a un render per write: `coalesced` **fermo** a 182 mentre i
   render salivano di 64 in 64. Un **blocco lungo è bulk** comunque; il
   `screen_only` piccolo (frame di un'app) resta immediato.
2. **Il pump va in testa al giro.** I gestori usano `continue`: un pump in
   fondo non copre quei percorsi e il frame resta appeso fino al messaggio
   successivo.
3. **Un tag che osserva i pixel deve sincronizzare**, o legge il frame di
   prima (e un test "verde" misura il passato).
4. **Il `sendkey` di QEMU vuole i nomi dei tasti** (`spc`, `ret`, `slash`,
   `dot`, `shift-minus`, `semicolon`): digitando i caratteri grezzi, `hexdump
   /bg.bmp` arrivava alla shell come `hexdump bgbmp` — per due giri il test
   QoS ha misurato **un altro comando**. Le maiuscole vogliono `shift-<c>`.
5. **Il prompt `$ ` esiste già nel log di boot**: "comando finito" non può
   essere "trovo `$ `", deve essere "**conto** i prompt" (o un marcatore
   dedicato); altrimenti la misura del throughput è di 600 ms.

## Appendice — Storico della shell scorrevole (disegnato, non implementato)

Il passo naturale successivo è **rileggere lo scrollback** (`Shift+PgUp`) dal
terminale. Il disegno, già compatibile con questo ADR:

- lo stato è `view: usize` **dentro `term::Grid`** (offset in righe dall'inizio
  dello scrollback; `0` = live). Il renderer continua a leggere **solo** dagli
  accessori (`grid_cell`, `grid_span_at`, `grid_cell_width`, `grid_cursor`,
  `segments_at`) e il rect sporco resta in coordinate di **vista**: il cambio
  di vista passa da `schedule_frame()`, **mai** da un `render()` diretto;
- il cursore si disegna **solo** con `view == 0` (nella storia non c'è);
- le toppe (`Segment`) seguono la stessa mappatura di riga del testo: è la
  ragione per cui la vista deve stare nel modello e non nel renderer;
- ancoraggio **assoluto**: mentre si è scostati, una riga che esce dallo schermo
  fa crescere `view` di uno (il testo sotto gli occhi non si muove); alla
  evizione dallo scrollback `view` si **clampa**;
- protocollo: `SESS_SCROLL` (0xB8, se ancora libero) mandato dal DE
  (≥ `ThirdParty`) sulla sessione **attaccata** — come `SESS_RESIZE`, la
  sessione è implicita nell'attachment;
- qualunque tasto riporta al live; l'alt screen (ADR-0098) forza `view = 0`;
- indicatore: una cella di scrollbar sul bordo e un badge `STORICO` (il testo
  a schermo non deve mai sembrare live quando non lo è).
