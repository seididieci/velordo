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
| `card` | `surface` @ α`0xF0` | card del monitor: traslucida (overlay sul wallpaper) |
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
| `Chart` | modi `Area`/`Line`/`Bar`; griglia tratteggiata sui quarti (`grid`), base tratteggiata a meta' (`border`); area `accent2` @ 25% → trasparente; linea **2 px**; glow spento (la reference non ce l'ha) | braille |
| `Sparkline` | polilinea 2 px su una riga, area opzionale; se i campioni sono piu' delle colonne si tiene il **massimo** per colonna (niente aliasing) | braille |
| `Meter` | segmenti contigui, confini sui **cumulativi** (`x_i = x0 + cum·w/max`): la somma delle parti e' esattamente la larghezza | blocchi, colore del segmento dominante |
| `Gauge` | anello (`arc`) traccia + valore, spessore = raggio/3, etichetta centrata a celle intere | etichetta + meter a blocchi |
| `Heatstrip` | **una cella per valore** (larghezza da `Target::grid()`), colore dalla rampa | `█` colorato |
| `Bar` | invariata (capsula proporzionale) | blocchi |

### 5. Le app

- **monitor** (`userland/monitor`): barra superiore con le card (quella in
  focus e' **piena**, `select`), card CPU (chart ad area con griglia e base,
  sparkline inline accanto al valore, meter del carico), card MEM (gauge ad
  anello + legenda + meter usata/libera + heatstrip della storia), tabella
  processi con **meter a blocchi per riga** (fallback a testo, nessuna toppa
  per riga) e selezione `select` + `▶`, barra dei tasti. `Tab`/`1`-`3` cambiano
  la card in focus (marker `focus=` in coda, campi esistenti invariati).
- **demo `gtui`** (`testland/gtui`): i controlli sono quelli di `formae`
  (header `Meter`, log con i rami in `pictura` ma colorato dal tema,
  sparkline + meter + heatstrip + gauge nella vetrina); le toppe hanno il
  fondo `TH.page` (= default del terminale), quindi non si staccano.

### 6. Le toppe dentro una card devono **ridipingere il fondo**

Regola già vera in ADR-0099 e resa esplicita qui: una cella coperta da una
toppa **non riceve il fondo della cella** (una cella vuota sopra una toppa non
si ridipinge). Quindi una toppa trasparente mostra la **pagina**, non la card.
Conseguenza: la card si disegna come

1. una toppa di **fondo** (superficie + bordo + titolo), spedita solo quando
   cambia (focus, layout, numeri lenti);
2. tante **sotto-toppe** piccole (grafico, sparkline, meter, gauge, heatstrip)
   che si ridipingono il proprio rettangolo con `TH.card` prima di disegnare.

Se la toppa di fondo cambia, l'app **rispedisce tutto** (`bg` di indici nel
monitor): la nuova coprirebbe le piccole, che confrontate con l'ultimo invio
risulterebbero identiche. Misura: card CPU+MEM come una toppa sola
~1,0 MB/tick; con fondo statico + sotto-toppe ~445 KB/tick (il grafico, che
anima, resta la voce dominante).

## Consequences

### Positive

- Una sola fonte per i colori: la dashboard, la demo e (domani) la GUI
  cambiano insieme, e i test pixel possono cercare **valori esatti** del tema.
- I controlli hanno lo stesso contratto anche in **celle**: la tabella del
  monitor usa il fallback a testo (blocchi) senza toppe per riga, e lo stesso
  componente resta disponibile in pixel dove serve.
- L'anello e' antialiasato e l'angolo e' intero: niente `libm` in `no_std`.
- Il costo delle toppe e' misurato e controllato (fondo statico + 6 sotto-toppe,
  `patches=8 bytes≈445 KB` per tick a 1 Hz).
- Il font non cambia (Maple Mono 10×22): le misure in celle sono della
  reference, i pixel vengono dal target.

### Negative

- Due composizioni di `card` (fondo + sotto-toppe) possono scurire
  leggermente una sotto-toppa: la card e' al 94%, il doppio strato sposta di
  ~1/255 sui canali. Invisibile, ma e' un effetto e non una scelta.
- Le app che disegnano dentro una card devono ricordarsi del fondo
  (`widget::card`/`card_patch`): e' una regola, non un tipo che la impone.
- Il monitor ha piu' toppe (8) e piu' codice di layout: il guadagno e' il
  look, non la semplicita'.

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
