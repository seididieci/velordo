# ADR-0106: Componenti grafici comuni (GTUI) — palette unica, controlli, fallback a testo

## Status

**Accepted** (2026-11-30). Implementati **P1** (palette/token in `formae`),
**P2** (`pictura::lerp` + `Canvas::arc`), **P3** (`Target::arc`), **P4**
(`Sparkline`, `Meter`, `Gauge`, `Heatstrip`, `Chart` a modi, contratto
`Widget`, fallback a testo), **P5** (monitor ristilizzato), **P6** (demo
`gtui`), **P7** (test e gate) e **P8** (questa documentazione).

Dipende da ADR-0097 (modello grafico), ADR-0099 (toppe di pixel), ADR-0100
(`formae`).

## Context

ADR-0100 ha dato il **meccanismo** (`Target`, `Frame`, `Chart`, `Bar`,
`History`, `fmt`) e un primo consumatore (il monitor). Il limite era il
**look**: la palette era una riga guida approssimativa (viola `#A78BFA`,
soglie **verde/giallo/rosso**) e mancavano i controlli che una dashboard usa
davvero — la sparkline inline, la barra a segmenti, l'indicatore ad anello, la
striscia di calore — oltre a un **contratto** comune (misura, fallback, alt
text, focus). Il risultato era che ogni app ridisegnava a mano il proprio
grafico (la demo `gtui` usava `pictura` in diretta con colori locali e il
monitor aveva una barra verde).

La reference condivisa dall'utente (`GTUI — System Monitor, componenti e
dialogo`: pagine *System Monitor*, *Componenti*, *Dialogo*, *Semantica dei
colori*) fissa palette, ruoli, scala di carico e le misure in celle dei
controlli. Va recepita **nei componenti**, non ricopiata nelle app.

## Decision

### 1. La palette e' un **tema**, non un colore sparso

`formae::Theme` porta i token (nomi = ruoli) con i valori della reference:

| token | valore | ruolo |
|---|---|---|
| `page` | `#0B0D14` Midnight | fondo superficie (= default del terminale) |
| `surface` | `#121622` Deep Slate | pannelli/dialoghi opachi |
| `card` | `#121622` Deep Slate | card del monitor: **opaca** (superficie che copre la pagina/wallpaper) |
| `text` / `dim` | `#E8EBF2` / `#8D96A8` | testo / etichette |
| `border` | `#4A5470` | bordi inattivi, linea di base dei grafici |
| `grid` | `#1E2438` | griglia dei grafici |
| `track` | `#2A3350` | parte vuota di barre, meter, gauge |
| `accent` / `accent2` / `accent3` | `#5B7CFF` / `#8B5CF6` / `#C45CFF` | forme: serie 1-3, focus, area |
| `select` | `#1E2750` | fondo della riga selezionata |
| `text_accent` / `_2` / `_3` | `#8FA6FF` / `#B197FC` / `#DA9AFF` | testo: titoli, valori, avvisi |

Con i valori, le **regole**:

- **accenti puri per le forme, tinte chiare per il testo** (`Theme::value`);
- la **scala di carico** sostituisce verde/giallo/rosso: `< 600‰` blu,
  `< 850‰` viola, poi magenta (`Theme::level`, `LEVEL_WARN`/`LEVEL_CRIT`).
  I campi storici `ok`/`warn`/`crit` restano (nomi, non semantica);
- **il colore non e' mai l'unica informazione**: il valore e' scritto accanto,
  la selezione ha `▶`, la legenda ha `■` + nome;
- **massimo tre serie** per grafico; nessun colore deciso fuori dal tema;
- le rampe (`Ramp::HEAT`, `Ramp::LOAD`) sono nel tema: interpolazione con
  `pictura::lerp`, cinque stop, nessuna tabella copiata nei widget.

`Theme::NIGHT` resta come **alias** di `Theme::GTUI`.

### 2. Il contratto: `Widget`

```rust
pub trait Widget {
    fn cells(&self) -> Size;                                 // misura in CELLE
    fn draw(&self, t: &mut dyn Target, r: PxRect);            // pixel (toppa)
    fn draw_cells(&self, c: &mut Cells, rect: CellRect, th: &Theme); // fallback testo
    fn label(&self, out: &mut dyn fmt::Write) -> fmt::Result; // alt-text
}
```

- la misura e' in **celle** (`Chart` 37×5, `Sparkline` 12×1, `Meter` 37×1,
  `Gauge` 10×4, `Heatstrip` N×1, `Bar` 20×1): il font resta **Maple Mono**
  (cella **10×22**), i pixel li da' `Target::grid()`/`measure`, non una tabella;
- `draw` prende `&mut dyn Target` (non un generico) cosi' il trait e'
  **dyn compatible** e un'app puo' tenere un elenco di widget;
- `draw_cells` e' il **fallback a testo**: blocchi `▏▎▍▌▋▊▉█` (un carattere per
  cella, la frazione in ottavi) per meter/barre, **braille** (`U+2800..28FF`,
  due colonne di campioni × quattro righe di punti per cella) per
  sparkline/grafici, `█` colorato per la striscia di calore, testo per il
  gauge. Verificato nel font: blocchi 32/32, braille 256/256, box-drawing
  128/128, `■ ▶ · ⚠ ✓ ✗ ↑↓←→`; **manca `▣`** (U+25A3), quindi il logo usa `■`;
- `label` produce l'alt-text con cui si manda la toppa (`sess::patch(... alt)`)
  e la descrizione per uno screen reader;
- il **focus** e' un segnale condiviso: `widget::card(t, r, radius, th,
  focused)` (bordo = `accent` in focus, `border` altrimenti). `Tab`/frecce/
  `Enter`/`Esc` restano dell'app (immediate mode).

### 3. Primitive nuove (`pictura`)

- `lerp(a, b, t)`: interpolazione lineare, alpha compreso (rami e rampe).
- `Canvas::arc(cx, cy, r, thickness, from, to, color)`: corona circolare
  **antialiasata** (4×4 sub-campioni), angoli in **permille di giro** da ore 12
  in senso orario. Il test d'angolo si fa **una volta per pixel** (al centro),
  con un `atan2` intero a tabella di 8 segmenti (errore < 1‰ di giro §,
  niente `libm`); la copertura e' per sub-campione. `Target::arc` la espone ai
  componenti (`PatchTarget` la inoltra togliendo l'origine della toppa).

Un arco a segmenti sarebbe una scalinata: a 10 celle di larghezza si vedrebbe.

### 4. I controlli

| componente | pixel | fallback |
|---|---|---|
| `Chart` | modi `Area`/`Line`/`Bar`; griglia tratteggiata sui quarti (`grid`), base tratteggiata a meta' (`baseline`), **bordo tratteggiato** (`border_dashed`), **griglia verticale** a N divisioni (`grid_vertical` + `grid_vertical_count`, default 4 = quarti); area `accent2` @ 25% → trasparente; linea **2 px**; glow spento (la reference non ce l'ha) | braille |
| `Sparkline` | polilinea 2 px su una riga, area opzionale; se i campioni sono piu' delle colonne si tiene il **massimo** per colonna (niente aliasing) | braille |
| `Meter` | segmenti contigui, confini sui **cumulativi** (`x_i = x0 + cum·w/max`): la somma delle parti e' esattamente la larghezza | blocchi, colore del segmento dominante |
| `Gauge` | anello (`arc`) traccia + valore, spessore = raggio/3, etichetta centrata a celle intere | etichetta + meter a blocchi |
| `Heatstrip` | **una cella per valore** (larghezza da `Target::grid()`), colore dalla rampa | `█` colorato |
| `Bar` | invariata (capsula proporzionale) | blocchi |

### 5. Le app

- **monitor** (`userland/monitor`): barra superiore opaca con titolo, tabs
  `1 cpu 2 mem 3 proc` e orario/uptime; **righe 1..9** due card affiancate
  (CPU sx, MEM dx) con bordo, e **riga 10 in giu'** la tabella PROC: niente
  righe vuote fra header, card e tabella — il margine lo danno i bordi
  grafici di `card_frame` (mezza cella esterna + mezza interna). card CPU
  (titolo, valore, chart ad **area violetta** `accent2` con linea `accent`,
  griglia orizzontale sui quarti e **verticale a 8 divisioni**, **bordo
  tratteggiato**, fondo scala fisso 0-1000‰); card MEM (titolo, valore, gauge
  ad anello, legenda usata/libera, **una** barra segmentata usata/libera);
  tabella processi con **meter CPU a blocchi per riga**, **sparkline
  MEM/60s per processo** (toppa di 1 riga, storia memoria) e valore `RES`,
  selezione `select` + `▶`, barra dei tasti. `Tab`/`1`-`3` cambiano la card
  in focus (marker `focus=` in coda, campi esistenti invariati).
  L'intestazione della colonna **in sort** porta la **freccia della
  direzione** (`nf-fa-sort_up/down`, U+F0DE/F0DD, una cella: guardia
  `frecce_di_sort_una_cella` in `term::font`), accanto all'etichetta. La
  direzione e' della chiave: `cpu`/`time` scendono, `pid`/`name` salgono;
  `time` non ha una colonna (ordina per tick, non mostrati) e la dice solo
  il marker `dir=`.
- **demo `gtui`** (`testland/gtui`): i controlli sono quelli di `formae`
  (header `Meter`, log con i rami in `pictura` ma colorato dal tema,
  sparkline + meter + heatstrip + gauge nella vetrina); le toppe hanno il
  fondo `TH.page` (= default del terminale), quindi non si staccano.

### 6. La card: bordo grafico + titolo sulla stessa riga

La card e' una **superficie opaca** (`#121622`) con **bordo grafico** disegnato
a pixel e **titolo sulla stessa riga del bordo superiore**: non e' un bordo a
caratteri box-drawing, e il titolo non sta su una riga separata. Il componente
e' `formae::widget::card_frame(t, r, title, value, align, th, focused)`, che:

1. riempie **solo il rettangolo dentro il bordo** con `th.card` (opaco);
2. disegna il bordo **a metà della cella di confine** (non al limite esterno):
   bordo sinistro a `r.x + cell_w/2`, bordo superiore a `r.y + 1.5*cell_h - 2`
   (centro della cella 1, 2 px in alto per centrare il glifo), bordo inferiore
   a `r.y + h - cell_h/2`. Cosi' c'e' padding esterno (mezza cella) e interno
   (mezza cella);
3. scrive `title` nella **cella 2** e `value` a **due celle dal bordo
   destro**; la linea superiore e' disegnata **in segmenti** con un buco che
   va da **una cella prima** del testo a **una cella dopo**: la linea non
   tocca mai i glifi (la C e il `1` restano staccati di una cella). Per il
   valore il buco e' clampato a `bx1 - cell_w/2`, cosi' resta mezza cella di
   linea che chiude l'angolo in alto a destra (simmetrica a sinistra); i bordi
   laterali chiudono gli **angoli** (da `by0_top` a `by1-1`, sovrapposti alle
   linee orizzontali); `TitleAlign::{Left,Center,Right}` sceglie la posizione;
4. ritorna il rect interno (dalla cella 2 in giu', mezza cella dentro i bordi
   laterali) dove l'app disegna il contenuto.

Le celle coperte da una toppa non ricevono il fondo della cella (ADR-0099):
per questo il contenuto (grafico, sparkline, meter, gauge) e' disegnato
**dentro** il rect interno restituito da `card_frame`, e il fondo opaco della
card lo porta la stessa toppa. Se la toppa di card cambia (focus, layout),
l'app **rispedisce tutto** (`bg` di indici nel monitor): la nuova coprirebbe
le sotto-toppe, che confrontate con l'ultimo invio risulterebbero identiche.

### 6.1 Il commit di una toppa: `patch_gen` e il tetto dei byte

Due invarianti del protocollo `SESS_PATCH_BEGIN`/`DATA` sono nati dal difetto
"il grafico si muove solo dopo un resize" (G1.4):

1. **Il commit si misura sulla generazione, non sui byte totali.** Una toppa
   rispedita alla stessa posizione con la stessa misura **sostituisce** il
   segmento: `patch_bytes()` resta identico, ma la toppa e' nuova e va
   disegnata. `Grid::patch_gen` conta ogni `put_segment` riuscito (comprese
   le sostituzioni) e la console ridisegna quando cambia — prima confrontava
   `patch_bytes()` e a byte invariati lo schermo restava fermo fino al primo
   `CONSOLE_REPAINT`/resize.
2. **Il tetto `PATCH_MAX_BYTES` non conta due volte una sostituzione.** Il
   monitor riempie quasi tutto il tetto con le tre toppe del frame; al tick
   dopo `patch_begin` rifiutava la sostituzione perche' sommava i byte nuovi
   a `patch_bytes()` senza togliere quelli del segmento che stava per essere
   rimpiazzato. Il controllo ora sottrae i byte **esistenti su tutte le righe
   della patch** (`Grid::segment_bytes_at` per ogni riga): una sostituzione
   non fa crescere il totale, un'aggiunta nuova si' ed e' ancora rifiutata
   all'ingresso (fail-closed, nessun byte parziale). Il tetto stesso e' salito
   da **8 a 16 MiB**: le tre toppe a superficie piena a 170×62 celle misurano
   8,68 MB, e con l'8 MiB la card PROC (7,33 MB da sola) restava **senza
   bordo** — le celle di testo si vedevano, il frame no.
3. **Un rifiuto non si nasconde.** Il client aggiorna la cache `sent[i]`
   **solo** se `patch()` ha avuto successo: con `let _ =` il frame successivo
   credeva la toppa gia' inviata e non la ritentava mai.

Il costo: un `patch_begin` costa un giro sulle righe della patch (il monitor
ne ha 9). La prova e' in `run-monitor-tests.sh` ("il grafico si muove da
solo") piu' i due unit test host: `toppa_sostituzione_multi_riga_non_sfora_il_tetto`
(littera) e `segment_bytes_at_trova_la_toppa_della_riga` (term::grid), piu'
il check **"la card PROC ha la cornice e la superficie opaca"** in
`run-monitor-tests.sh` (nato da questo difetto; con l'8 MiB il bordo PROC era
0 px, con 16 MiB 1548/1650 px — provato A/B). La suite del monitor si puo'
girare alla geometria reale (`GPU_GEOM=1700x1364`): le coordinate dei check si
calcolano dalle celle dichiarate (`[monitor] start CxR`), perche' il layout e'
**centrato** e i margini dipendono dalla risoluzione.

### 6.2 La memoria in quattro categorie: `Gauge` a spicchi e RES per processo

Il monitor segnava **0 MiB per tutti** i processi: il kernel non esponeva la
memoria per processo. G1.5 chiude il buco e porta la suddivisione nella card
MEM, senza inventare numeri.

**`Gauge` esteso, non un componente nuovo.** `with_segments(&[(u64, Color)],
total)` disegna uno spicchio per segmento sopra il track, con confini
**cumulativi** (`cum*1000/total`): la somma degli archi e' esattamente il giro
(niente accumulo di arrotondamenti) e l'ultimo si clampa a 1000. Senza
segmenti il componente e' quello di sempre (un arco `permille`), quindi la
demo `gtui` non cambia. Nel fallback a celle gli spicchi diventano un
`textual::meter_segments` (barra **impilata** con gli stessi colori).

**Le quattro categorie** (frame da 4 KiB, sommano al totale):

| spicchio | colore | definizione |
|---|---|---|
| `privata` | `accent` | foglie `USER_OWNED` di tutti i processi vivi, **deduplicate** su un bitmap dei frame: un frame COW condiviso da un fork conta **una volta** |
| `condivisa` | `accent2` | frame delle regioni `shm` vive (`SHM_TABLE`) |
| `kernel` | `accent3` | il **resto** di `usata`: page table, kernel heap/stack, immagine kernel, DMA/ring, riserve |
| `libera` | `track` | `meminfo.free` |

Le celle della tabella mostrano la **RES per processo** (le stesse pagine
owned, senza deduplica: due fork mostrano entrambi il frame condiviso) con un
formato compatto (`312K`, `1.2M`, `128M`) — sotto il MiB si scende ai KiB, o
un servizio da 300 KiB tornerebbe a leggere "0". La sparkline `MEM/60s` usa
la RES in pagine con fondo scala **automatico**: mostra la crescita, le righe
non sono confrontabili fra loro (per quello c'e' la torta).

**Perche' la somma dei RES non e' "usata"** (era la perplessita' dell'utente:
43% in card, 0 MiB in tabella): RES conta solo le pagine **private
materializzate**. Restano fuori le page table, lo stack kernel, i ring/DMA,
le riserve (kernel) e le regioni `shm` (condivisa), e le prenotazioni lazy
(`sbrk` senza fault) non sono pagine. Con la torta il conto torna: `privata +
condivisa + kernel = usata`, `usata + libera = totale`.

**Kernel: un walk, non un bookkeeping.** `count_owned_pages(cr3)` legge le
page table (stesso walk di `teardown_user_space`: le entry PML4 condivise col
kernel non sono del processo); `count_owned_pages_unique(cr3, &mut seen)`
deduplica per lo spicchio globale. Walk a ogni `ps_info`/`meminfo`: ~µs con
poche decine di processi, e **interrupts off** attorno a snapshot + walk —
il reclaim gira in `on_tick` e libera le page table di un morto: senza la
guardia si camminerebbe un address space appena liberato. ABI: RES nei **bit
32..64 di `rdx`** di `ps_info` (32 bit di pagine = 16 TiB, nessun registro
nuovo); `meminfo` usa `rdx` (condivisa) e `r10` (privata unica), finora
liberi.

## Consequences

### Positive

- Una sola fonte per i colori: la dashboard, la demo e (domani) la GUI
  cambiano insieme, e i test pixel possono cercare **valori esatti** del tema.
- I controlli hanno lo stesso contratto anche in **celle**: la tabella del
  monitor usa il fallback a testo (blocchi) senza toppe per riga, e lo stesso
  componente resta disponibile in pixel dove serve.
- L'anello e' antialiasato e l'angolo e' intero: niente `libm` in `no_std`.
- Il costo delle toppe e' misurato e controllato (fondo statico + sotto-toppe,
  `patches=8 bytes≈445 KB` per tick a 1 Hz; a 170×62 sono 3 toppe da ~8,5 MB
  perché sono superfici piene — è il tetto che si è dovuto alzare, §6.1).
- Il font non cambia (Maple Mono 10×22): le misure in celle sono della
  reference, i pixel vengono dal target.
- Card opache: il wallpaper sta **intorno** alle card, non dentro. Nessun
  doppio compositing, nessun effetto scurimento.

### Negative

- Le app che disegnano dentro una card devono ricordarsi del clip a
  `inset(2)` (`card_patch`): e' una regola, non un tipo che la impone.
- Il monitor ha piu' toppe e piu' codice di layout: il guadagno e' il look,
  non la semplicita'.
- Limite noto: il bordo della card e' squadrato (`pictura::rect` e' verso
  l'interno); gli angoli arrotondati sono solo sul riempimento. Serve una
  primitiva `round_border` in `pictura` per il bordo arrotondato pixel-perfect.

### Neutral

- Nessuna syscall, nessun tag, nessuna modifica al kernel.
- `formae` dipende solo da `pictura`/`tabula`; `pictura` non conosce i
  componenti.
- La demo `gtui` dipende da `formae` (una dipendenza in piu' per un'app di
  test): e' il prezzo per non avere due copie del gauge.

## Alternatives Considered

- **Tenere `Theme::NIGHT` e aggiungere un tema GTUI** — rifiutato: due palette
  in giro significa che una delle due invecchia; i consumatori sono due, il
  rename e' un `const`.
- **Tenere verde/giallo/rosso per le soglie** — rifiutato: la reference
  definisce la scala **blu/viola/magenta** e il rosso/verde su fondo viola
  stona; il valore e' scritto accanto al colore, quindi non si perde
  informazione.
- **Anello come polilinea di `Target::line`** — rifiutato: 9 px di spessore a
  30 px di raggio diventano una scalinata; l'AA va fatto per pixel.
- **Meter a toppa per ogni riga della tabella** — rifiutato: N toppe per frame
  e una toppa dentro una riga che scorre; il fallback a blocchi costa una
  cella e vive nel differenziale.
- **Fallback a `░▒▓` invece dei blocchi in ottavi** — rifiutato: sono
  caratteri "a trama", non proporzionali; `▏▎▍▌▋▊▉█` da' otto livelli esatti.
- **Scala fissa 0..100 per il grafico CPU** — rifiutato: a carico basso la
  linea si schiaccia sul fondo; resta l'auto-scala (il valore e' scritto).

## References

- ADR-0097 — superficie, celle e toppe
- ADR-0099 — toppe di pixel; il fondo di una cella coperta da una toppa
- ADR-0100 — `formae`, componenti condivisi
- `libs/formae/src/{theme,widget,textual,chart,sparkline,meter,gauge,heatstrip,bar}.rs`
- `libs/pictura/src/lib.rs` (`lerp`, `Canvas::arc`), `libs/formae/src/target.rs`
- `userland/monitor`, `testland/gtui`
- `scripts/run-unit-tests.sh`, `scripts/run-monitor-tests.sh`, `scripts/run-tui-tests.sh`
- reference visiva: `~/Pictures/velordo/GTUI — System Monitor, componenti e dialogo.html`
