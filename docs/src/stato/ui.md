# Stato — UI, terminale, DE

> Stato corrente dell'area, estratto da `AGENTS.md` (Stadio 0: lo stato
> vive per area, non in un unico file che ogni fase riscrive).
> Repo di destinazione: **velordo-ui**. Le *istruzioni* (convenzioni,
> pitfall, gate) restano in `AGENTS.md`; le decisioni in `docs/src/adr/`.

- **Video (D3, ADR-0060)**: tre ruoli — `gpu` = **driver** (virtio-gpu:
  BAR/MSI-X/risorsa 2D/scanout; pubblica `/dev/display`), `console` =
  **console server** (modello a celle, UTF-8, font TTF rasterizzato a
  runtime, surface pixel|VGA testuale; **sessioni di terminale** e mirror
  seriale, possiede i pixel), `shell` = testo. Il codice di testo vive in `libs/term` (no_std);
  il driver linka solo `term::disp`. Font **Maple Mono NF** (OFL 1.1, in
  `third_party/`) letto dal volume root come oggetto, rasterizzato in punto
  fisso; font fisso 16 px, cella 10x22, griglia dalla risoluzione (128x36 a
  1280x800). `SYS_DMA_ALLOC` prende lo **slot** (0 = staging invariato;
  >= 1 = device buffer contiguo <= 32 MiB, **grant chiuso** all'owner di
  `Service::Console` = 12). Fallback: VGA testuale (`VIRTIO_GPU=0`). Il
  display si parla in **diretta** (IPC per nome col driver: niente device
  FS — il cardo e' single-threaded: un driver che lo blocca mentre serve un
  cliente si deadlocka, e i ring `CLI_*` sono una finestra per processo). Il
  font e' letto tutto in RAM all'avvio (niente I/O FS durante il servizio).
  Nel path pixel la finestra VGA resta vuota ("Booting from ROM"): il
  terminale e' nella console del device virtio-gpu. **Il display di default
  e' il terminale pixel** (D5, ADR-0062): `run.sh` espone `FB_WINDOW`
  (`auto` = default: `-vga none` se si vuole un display grafico **e** il
  device virtio-gpu c'e'; `1` forza `-vga none`; `0` forza la VGA) — con la
  VGA presente QEMU apre la finestra della **console 0 = VGA**, cioe' della
  console *morta* nel path pixel, e il terminale (console 1) resta senza
  finestra: due console, una sola visibile, e quella visibile e' quella
  sbagliata. `RUN_DISPLAY=gtk ./run.sh` mostra **il terminale**;
  per la prova headless: il dump `screendump` del monitor (la superficie
  virtio-gpu; con la VGA presente il dump prende la VGA 720x400).
  **Rasterizzazione** (`libs/term::raster`, punto fisso 16.16): copertura
  esatta in orizzontale + 8 sub-scanline in verticale; **l'ultimo pixel
  parziale di uno span va contato** (`pa..=pb`: con `pa..pb` il testo si
  assottiglia e diventa irregolare, 61-97% dell'inchiostro vero) e la bbox
  usa il `ceil`. Guardia: unit test host fuori dal gate
  (`./scripts/run-unit-tests.sh`).
  **D4 (ADR-0061)**: la risoluzione e' una decisione — il guest comanda
  (`CONSOLE_SET_MODE`) e l'host insiste (config change MSI-X →
  `GPU_DISPLAY_CHANGED` → la console cede e si riadatta). `SYS_DMA_FREE=62`
  (la DMA API puo' liberare: il buffer device si rialloca), scrollback +
  `Grid::resize` (il testo sopravvive), layout centrato (celle intere,
  resto diviso a meta'). Il bound del device buffer si misura sull'host
  (`DMA_DEVICE_PAGES_MAX` = 8192 pagine = 32 MiB, copre 4K, con
  `DMA_SLOT_SPAN` a 32 MiB: le due costanti vanno assieme); oltre il bound
  la console rifiuta *prima* della syscall e tiene la risoluzione corrente
  (il device scala lo scanout). Il `PRESENT` non trasporta i pixel futuri:
  chi ridisegna deve anche **flushare** (`GPU_DISPLAY_STATS` conta i FLUSH
  dopo l'ultimo PRESENT; senza flush lo schermo resta nero fino al tasto).
  Test: `t63` nella suite (usertests 60/60, modeset a 1920x1088 + rifiuto
  oltre-bound + refresh verificato). Prova manuale GTK **fatta**: al resize
  il terminale si aggiorna subito, testo conservato. **D5**: al
  ri-adattamento il **cursore non salta piu' in fondo** (tiene la sua riga,
  il contenuto resta ancorato al testo): unit test host in `libs/term`.
  **D7 (ADR-0066)**: redraw guidato dal danno — T0/T1 (rect di trasferimento,
  `FULL_FLUSH_ONLY` come valvola), T2 (surface senza `volatile` per pixel,
  fill a parole, `blend_row_bgra`) e T3 (bg layer precomposta fondo+immagine,
  composizione a banda: `copy_from` + `draw_ink`, il fill/blend per cella
  sparisce). Frame al login identico a T1 (0 pixel diversi). **T4**: scroll
  a shift di pixel (`shift_rows_up`, solo l'ultima riga ridisegnata) con
  ricomposizione quando la bg non e' riga-invariante o il feed e' in blocco;
  `t64` confronta il CRC del frame dopo shift e dopo `CONSOLE_REPAINT`.
  Bulk: feed > 256 B differisce render+flush ogni 8 write, `hexdump` a
  blocchi da 4000 B, mirror seriale con budget 256 KiB, scrollback
  `VecDeque` (`hexdump /bg.bmp` 5,2 MB: ~38 min → 31 s).
  **Mirror seriale + routing stdout POSIX** (D8c2, ADR-0090): il default
  stdout dei programmi POSIX (`civis::println!` → `print::flush` → hook
  `civis::persona` → `libr::stdio::route_out`) e dei writer nativi
  (`console_write` di login/interpres/comandi) passa da `civis::sess::out`:
  sessione attestata → sessione 0 → seriale, e il **mirror seriale lo fa il
  server** (una sola scrittura per riga, non piu' device + seriale lato
  client). Il redirect (`>`) resta file-only (e non entra nel mirror: il file
  non e' il terminale). Fuori scope dichiarato: il sink PAL
  `std::io::stdout` (`write_console` → `SYS_WRITE`).
  Due trappole emerse dal gate: (a) il terminale **pieno** cambia
  l'invariante del re-adattamento — crescendo la finestra riappare lo
  scrollback, quindi `non_empty` **cresce** (t63: 900 → 1221) e la prova
  giusta e' la **coda** del flusso (`Grid::text_crc_last`; `CONSOLE_STATE`
  prende `w0` = limite); (b) la console ha due classi di peer (chi la monta
  e chi le scrive): `EXIT_NOTIFY` deve re-registrare **solo** per la morte
  del peer FS (`fs_peer_pid()`), o un test che esce la fa entrare in
  `fs_register` mentre cardo aspetta una write → deadlock (ADR-0086).
  Prossimo: il DE.
- **Sessioni di terminale (D8c1, ADR-0089)**: il testo esce dalla console e
  diventa **sessione**. `libs/littera` (`no_std`, zero dipendenze dal sistema)
  = `Session` (griglia `term::Grid`, decoder UTF-8, parser ESC/CSI, coda di
  input, eco) + `Sessions` (`MAX_SESSIONS` 8, id = slot **stabile**, focus,
  attestazioni per pid, attachment per canale; sessione 0 = schermo con
  scrollback 1000, nuove 256). La console tiene il **display** (surface, font,
  danno, T4) e delega con `feed_session(idx, bytes)`; il render disegna solo la
  sessione in `focus` (helper `fgrid_*`). **Lo scroll e' di entrambi**: `put`
  non scrolla, ritorna `Step::NeedScroll`, chi disegna scrolla (modello +
  `shift_rows_up`) e richiama `put` con lo **stesso** codepoint; la sessione
  ricorda l'azione (`Resume::{Newline, Home, WideWrap}`) e la completa — la
  politica T4 (`can_shift`) resta identica. Endpoint: tag `SESS_*`
  (0x9B–0xAE, nessuna syscall/tag di servizio nuovo), capability = **mailbox**
  di una pagina shm (`libs/sess-proto`: OUT `0..2048`, IN `2048..4096`),
  creata dal server e mappata RW dal cliente (`civis::sess`, `Drop` che smappa
  a pagina). **Attribuzione per pid** (`SESS_WHOAMI` → `SYS_PEER_PID`), mai
  handle allo spawn ne' ambiente; **D8f**: se il pid non ha binding/owner la
  risoluzione **risale i padri** (`ps_info.parent`, max 16) — un comando
  lanciato in una tile parla con *quella* tile (prima finiva sulla 0) e resta
  attestazione (la catena la dice il kernel); `SESS_BIND` (≥ `ThirdParty`) per il DE;
  **D8f passo 2** (poi S3.3c/ADR-0094): l'**utente autenticato** vive nel
  **server** (`SESS_AUTH_SET` 0xAF, solo `System`, sulla sessione
  **attaccata**; `SESS_AUTH` 0xB7 in lettura per pid, solo `System`). I tag
  `0xAD`/`0xAE` (`SESS_TOKEN_SET`/`SESS_TOKEN`) sono **ritirati** (i numeri
  non si riusano): nessun token, nessun segreto che viaggia. `VELORDO_SESSION`
  non esiste, login scrive il **nome** sulla 0, il DE lo propaga alle tile
  nuove, `interpres`/`users`/`create-user` non leggono nulla: Identis/Custos
  risolvono il **pid** del chiamante (credenziale locale da `VERIFY`, oppure
  la sessione autenticata via `SESS_AUTH`); **nessuna variabile d'ambiente**
  (S3.3d/ADR-0095: il prompt la chiede al server, `impluvium`/`login` non
  passano piu' `USER`);
  `EXIT_NOTIFY` purga binding/sessioni del morto (mai la 0) con `munmap` **a
  pagina prima** di `shm_destroy`. `/dev/console` e' un **adattatore sulla
  sessione 0** (`DEV_WRITE` → `feed_session(0)`, `CONSOLE_*` → focus): il
  device non e' un secondo canale di testo. `WIN_OPEN` con `w0 = 0` = "la tile
  della mia sessione" (risolta per attestazione, ammessa solo se e' quella in
  focus). Limiti D8c1: focus solo 0 (tile multiple = D8e), `SESS_RESIZE`
  negato sulla sessione in focus (la misura e' del display). **Trappole**:
  `resize`/`echo` hanno la sessione **implicita** nell'attachment (in `w0` va
  la geometria/il flag, non l'id) e `dump_text` si ferma all'ultima riga con
  contenuto o al cursore (le righe vuote in fondo falsano la coda). Test: t74
  (`usertests 70/70`), unit host `littera` 14 + `sess-proto` 3.
- **Ritiro di `/dev/console` (D8c2, ADR-0090)**: il device di testo **non
  esiste piu'**. Login, shell nativa, comandi, personalita' POSIX e `t64`
  scrivono sulla **sessione**; `porta` non inoltra piu' testo (la tastiera
  resta un device di sola lettura: i tasti entreranno nelle sessioni in D8d).
  Decisioni: la mailbox e' **dell'attachment** (una per canale, non per
  sessione — un buffer condiviso si sovrascriverebbe fra il "client copia" e
  il "server copia"; il ring FS era gia' per processo) e `SESS_WRITE.w1` e'
  l'hint di mirror (`0` = entra nel log seriale, `1` = solo schermo: eco,
  ridisegni, test). Il mirror seriale e' del server (sessione in focus, nudo,
  1 MiB per sessione come rete di sicurezza; il budget *per comando* da
  256 KiB resta della shell). Ritiro **loud**: `DEV_CONSOLE` fuori dall'ABI
  (il numero non si riusa), niente `dev_type("console")`, niente
  `fs_register`, niente gestori `DEV_*`; `open("/dev/console")` →
  `ERR_NOTFOUND`, `write` sulla tastiera → `ERR` (frame comunque consumato).
  Il marker `[gate] boot: login-ready` (emesso da `identis-login` **dopo** il
  reply della write del prompt) sostituisce `[login] Nome utente:` nel
  contratto di `run-tests.sh` e `scripts/shell_harness.py`. Sparisce la
  trappola ADR-0086 (ri-registrare il mount su `EXIT_NOTIFY`). Gate invariato
  (70/70, 33/33) + asserzioni strutturali: nessun sorgente cita il device
  (tranne il test che ne prova il ritiro), niente `DEV_CONSOLE`, `t64` non in
  SKIP. **Trappole**: doppio mirror se il client non perde la sua copia nello
  stesso passo; l'eco non entra nel mirror; due punti di `run-tests.sh` piu'
  `wait_login_prompt` da cambiare insieme, e **mai** mentre il gate gira (bash
  rilegge il file per offset: modifica a meta' corsa = errore di sintassi).
- **I tasti sono della sessione (D8d, ADR-0091)**: la tastiera non e' piu' un
  device. `porta` serve i byte con **`INPUT_READ`** (0x49: diretto, sincrono,
  payload nei **registri** — niente ring e niente cardo) a chi ha la
  **capability** (`INPUT_ATTACH` ≥ `ThirdParty`: un `Untrusted` non legge i
  tasti di nessuno); `/dev/input/keyboard` e' **ritirato** (`DEV_KEYBOARD`
  fuori dall'ABI, il numero non si riusa) e resta solo `/dev/kbd` (scancode
  raw, lo legge `porta`). Il **focus owner** — la console in D8d, il DE in D8e
  — si sottoscrive (E0), a ogni hint **drena** e spinge i byte nella coda
  della sessione in focus; il lettore si dichiara con `SESS_READ` e viene
  svegliato dall'hint `SESS_INPUT_EVENT` (0xAA, coalescente: la coda e' la
  verita'). L'**eco resta al lettore** (login/`interpres`/shell POSIX hanno i
  loro editor: `input::attach` spegne l'eco del modello, `SESS_ECHO` e'
  l'opt-in per un consumatore senza editor). `civis::input` non cambia forma
  (`attach`/`read`/`wait`/`wait_until`/`detach`) — cambia dentro, e la shell
  POSIX perde `TERM_FD`. `civis::input::device` e' il lato del focus owner.
  **Trappole**: la **reply va prima dell'hint** (chi inietta e' spesso anche il
  lettore e un hint davanti alla reply fa fallire la sua `send` con
  `UnexpectedMsg` — per questo `ipc::wait_reply` mette gli hint nello stash,
  lezione E2); l'`EXIT_NOTIFY` della console va riconosciuto in `wait_until`
  (riattaccata una volta, o si dorme su una console morta); la console parte
  **prima** di `porta` (attach bounded a boot, poi un tentativo per volta nel
  loop con `recv_timeout` — mai un'attesa bloccante in un server); `t31`/`t74`
  citavano il device e vanno riscritti (o il ritiro passa con i test spenti).
  Test: t75 (`usertests 71/71`), unit host `littera` 16 + `sess-proto` 3 = 173.
- **Tile nel server (D8e1, ADR-0092)**: la console disegna N sessioni in N
  rettangoli. Una tile, nel server, e' `rect + sessione` (+ finestra `Direct` in
  `Layer::Tiles`); l'handle e' `sid + 1` (una tile *e'* una sessione).
  Protocollo `TILE_SET/COMMIT/INFO/DROP/CRC/SCREEN/SIZE` (0xB0–0xB6, solo >=
  `ThirdParty`): `TILE_SET` in **staging**, `TILE_COMMIT` applica in un render +
  flush solo; `w = 0` = tile nascosta (e' cosi' che si fa lo **zoom**);
  `TILE_CRC` prova "solo questa tile e' cambiata". **La geometria e' per tile**:
  `Geom::for_rect` (celle intere dentro il rect, origine in coordinate schermo) +
  `Geom::local` + `Pixel::view` — il clip per tile e' una **vista** (base
  spostata, `width`/`height` del rect), quindi non c'e' un check in piu' nel
  percorso caldo e nessun glifo/ospite puo' scrivere fuori. Il render e' per
  tile; il cursore del terminale e' **solo** della tile in focus. Con **una**
  tile il server si adatta da solo al modeset (D4, come D8c1) e il gate resta
  invariato; con N tile manda `TILE_SCREEN` al DE. **Trappole**: il render era
  "una griglia" in **sei** punti (`render`, `draw_cell_at`,
  `restore_layer0_cell`, `scroll_session`, `cells_rect`/`grid_px_rect` **e
  `feed_session`**, che rendeva solo se la sessione era in focus — trovato da
  `tileprobe`); `Pixel::put_char` e' di `Surface` (la vista si avvolge in
  `Surface::Pixel(view)`); il **layer 0** va traslato nell'origine della tile e
  `copy_from` legge `src` alle stesse coordinate (le bande si copiano sulla
  superficie intera); una tile **nascosta non ridimensiona** la sessione
  (`Geom::for_rect` di un rect vuoto darebbe 1x1 e distruggerebbe il testo allo
  zoom); lo shift T4 e' della **tile** che mostra la sessione. Prova fuori dal
  gate: `./scripts/run-desktop-tests.sh` (`desktop=1`, `tileprobe` in `usr` come
  `posixsock`); il refactor e1.1 e' stato verificato col **CRC del frame
  identico** (t64). Unit host 176 (+ `Geom::for_rect`/`view`, rect impacchettato).
- **Il DE esiste (D8e2, ADR-0092)**: `impluvium` (`sys/bin/impluvium.bin`) e'
  un processo. **D8f**: non e' piu' un servizio di boot — lo spawana il
  **login**, dentro la sessione autenticata (identita' nel server, niente env),
  ed e' il login a essere sorvegliato da init. Non registra un servizio,
  `Service::Impluvium` **non esiste**, kernel intatto.
  Possiede: **albero** (`libs/impluvium-tree`, `Leaf`/`Split{dir,ratio}`,
  **sezione aurea** `GOLDEN = 618`, `MIN_TILE`, somma esatta dell'asse), **layout**
  (`TILE_SET`/`TILE_COMMIT`), **focus** (geometrico, `hjkl`), **tasti** (e' il
  focus owner: legge `INPUT_*` da `porta` e inietta il resto con `SESS_INPUT`,
  mailbox sulla sessione in focus via `SESS_ATTACH`) e la **barra** (finestra
  `Overlay` con blocchi colorati, da due tile in su: con una tile il boot resta
  identico a D8d). Keybinding **Super**: `hjkl` focus, `%`/`"` split, `z` zoom,
  `Shift+q` chiudi. `porta` traccia `LWin`/`RWin` dal `KeyEvent` (che ha
  `state`; `pc-keyboard 0.7` **non** ha i modificatori GUI) e prefissa i tasti
  con `INPUT_SUPER` (0x1C) **nello stesso flusso** (due code = ordine non
  garantito). **Trappole**: `send` e' `Ok` anche su rifiuto (`w0 = !0`); i tag
  usati in un `match` devono essere **importati** o diventano binding
  catch-all (successo con `SESS_ATTACH` in console e con `DEV_WRITE` in porta);
  lo split che crea una sessione deve
  `SESS_CLOSE`rla se il layout lo rifiuta. **D8f**: la shell della tile 0 la
  crea il DE (`spawn_shell(0)` al boot), non piu' il login; le voci
  supervisionate senza servizio richiederebbero il **canale** di nascita o il
  supervisore le vedrebbe "assenti all'avvio" (non ce ne sono piu': il DE e'
  del login). Prova: gate (le 33 check della shell
  girano **attraverso il DE**) + `./scripts/run-desktop-tests.sh` (login via
  monitor, poi keybinding, `t76` che confronta i CRC delle due tile per il bordo).
  Unit host **183** (`impluvium-tree` 7).
- **Componenti e monitor (M1–M4, ADR-0100)**: la base grafica ha il suo livello
  riusabile. `libs/formae` (puro, niente `civis`) = geometria celle↔pixel,
  `Theme`, `Target`/`Frame` (testo **misurato** con `measure`/`snap_x`),
  `Chart` (area con gradiente), `Bar`, `History`, `fmt`. Primo consumatore
  `usr/bin/monitor`: CPU (grafico), RAM (barra), tabella processi, **1 Hz** su
  un `input::wait_until`, tasti `q/p/j/k/s/r`, responsive 47↔128. Prove:
  `scripts/run-monitor-tests.sh` (10 check, anche **pixel**: card dipinta +
  grafico che si muove). **Trappole**: il lettore si dichiara alla `SESS_READ`
  (dentro `input::read`), non con `attach` → il loop **drena prima** di
  attendere (come `fullscreen`); `PatchTarget::text` deve togliere l'origine in
  pixel o il testo di una card non in (0,0) finisce spostato del doppio;
  `tabula::text_styled` ha la guardia sulla riga (una riga in pixel invece di
  celle = index-out-of-bounds). Toppe alpha: `Pixel::blit` compone solo le righe
  con alpha < 255. La tabella e' testo su una **card a celle** (bg per cella),
  non una toppa. **Console**: in `render` il bbox delle celle si **espande alle
  toppe della riga**, o un render parziale (una cella cambiata) ribalta l'intera
  toppa e ridisegna solo il bbox, coprendo il testo delle card fuori dal bbox.
  **Difetti dal primo uso vero**: il delta di CPU per-processo usava il
  **totale globale** (`e.ticks - last_ticks` = negativo → 0 per tutti): ora
  `prev_ticks[pid]`; il campione scattava solo su `Timeout` ma la scadenza si
  spostava **anche su `Event`** (storia a singhiozzo, grafico fermo): ora si
  campiona **sull'orologio** (`now >= next_sample`) e si ridisegna solo se
  serve; una toppa **identica non si rispedisce** (`sent` confronta i byte).
  **E il grafico si fermava dopo ~20 tick per un terzo motivo**: `term::grid::
  put_segment` **accodava** la toppa invece di sostituirla → `patch_bytes`
  cresceva di 443.520 B/tick (la card CPU) e al ~19° superava `PATCH_MAX_BYTES`
  (allora 8 MiB, oggi 16) → `patch_begin` rifiutava. Ora `put_segment` **sostituisce** un
  segmento con la stessa `(col, cells)` (e accoda solo posizioni diverse): ogni
  app che ridisegna una toppa sul posto non accumula.
  **Due ritocchi d'uso**: `Frame::begin()` **azzera la tela a celle**
  (`cells.clear()`), o un testo che si accorcia ("name"→"cpu", un valore
  `100%`→`9%`) lascia la coda vecchia; e la CPU per processo va con **un
  decimale** (con il totale = **somma dei permille per-processo**, così lista e
  totale coincidono — `sumproc=` nel marker).
  **Wallpaper sfasato nella tile**: `put_char` ricomponeva pagina+immagine anche
  sopra un `bg` **opaco colorato** (la tabella), con offset
  `saturating_sub(origine tile)` → il logo ripartiva dall'angolo della tile.
  Ora `put_char` prende `bg_ready`: con la banda del wallpaper già presente
  applica **solo** il bg (opaco copre, traslucido tinge, pagina lascia il
  wallpaper) e **mai** ricompone l'immagine. Sopra: il monitor ha **una sola
  superficie opaca per card** (`TH.card` = `#121622` opaco, alpha 0xFF);
  `draw` riempie header/footer con quella banda opaca, le card sono toppe
  piene e la tabella è testo sopra → il wallpaper sta **intorno** alle card,
  non dentro. `PANEL_ALPHA` (0xF0) resta solo come valore documentato per una
  GUI futura: nella TUI il bg di cella traslucido non viaggia nell'SGR a 24 bit,
  quindi una "card trasparente" via celle non esiste.
  **Tabella stile btop**: bordo box-drawing, **selezione a tutta riga**
  (`fill_styled`), **scrollbar a celle** (track/thumb accent, niente toppa),
  **scroll `j`/`k`** (`offset` insegue `sel`), niente `›`. **Repaint pieno a
  ogni frame**: `tabula::Canvas::invalidate()` (copia ombra a `'\0'`) — il
  differenziale, sotto il riordino continuo della tabella, lasciava celle
  "fantasma" (righe basse con nomi troncati/pid errati); a 1 Hz il repaint
  pieno costa poco e garantisce la convergenza. **Ma il repaint pieno non deve
  toccare l'ultima riga**: scrivere l'ultima cella fa **scorrere** la griglia
  (`NeedScroll`) e le toppe (segmenti per riga) salgono a ogni frame (titolo
  coperto dalla card, barra RAM che sale). Il monitor riempie e invalida
  `rows-1` righe (`invalidate_rows`), l'ultima resta `(' ', BLACK)` in `cur` e
  `shown` → mai emessa.
- **Componenti grafici GTUI (ADR-0106)**: la palette della reference e' un
  **tema** (page `#0B0D14`, `surface`/card `#121622` **opaco** (alpha 0xFF), text `#E8EBF2`,
  dim `#8D96A8`, border `#4A5470`, grid `#1E2438`, track `#2A3350`, accent
  `#5B7CFF`, accent2 `#8B5CF6`, accent3 `#C45CFF`, select `#1E2750`, tinte per
  testo `#8FA6FF`/`#B197FC`/`#DA9AFF`) e la **scala di carico** e'
  blu/viola/magenta (`Theme::level`: 600/850) — niente piu'
  verde/giallo/rosso. Controlli in `formae`: `Chart` a modi (griglia sui
  quarti, base tratteggiata, **bordo tratteggiato**, **griglia verticale a N
  divisioni** via `grid_vertical_count`, area `accent2` al 25%, linea 2 px),
  `Sparkline`
  inline, `Meter` a segmenti contigui, `Gauge` ad anello, `Heatstrip` (una
  cella per valore), `Bar`; il **contratto** e' `Widget` (`cells()` in CELLE,
  `draw` a pixel, `draw_cells` fallback a testo, `label` alt-text). `pictura`
  ha in piu' `lerp` e `Canvas::arc` (AA 4x4, angolo in permille di giro con
  `atan2` intero a tabella di 8 segmenti: **niente `libm`**). Monitor: header
  opaco con `Tab`/`1`-`3` (`focus=` in coda al marker), card CPU (chart 0-1000‰
  ad area violetta `accent2` + linea `accent`, griglia orizzontale e verticale
  a 8 divisioni, bordo tratteggiato), card MEM (gauge + legenda + **una** barra
  segmentata), tabella PROC con **meter a blocchi per riga**
  (`textual::progress`), **sparkline MEM/60s per processo** (RES vera, fondo
  scala automatico), **RES per processo** in forma compatta
  (`formae::fmt::mem_row`: `312K`/`1.2M`/`128M` — sotto il MiB **non** si legge
  "0") e selezione
  `select` + `▶`; la demo `gtui` usa gli stessi componenti. **Memoria
  (G1.5)**: la card MEM ha l'anello (`Gauge::with_segments`, confini
  cumulativi) in **quattro spicchi** — privata `accent`, condivisa `accent2`,
  kernel `accent3`, libera `track` — con legenda a 4 righe e barra impilata
  con gli stessi colori; `ps_info` porta la RES nei **bit 32..64 di `rdx`**,
  `meminfo` usa `rdx` (condivisa) e `r10` (privata unica). **Layout**: riga 0
  header, **righe 1..9** le due card, **riga 10 in giu'** la tabella (niente
  righe vuote: il margine lo danno i bordi grafici). **Card = `card_frame`** (`formae::widget`):
  bordo **grafico** a pixel **a metà della cella di confine** (bordo sx a
  `r.x+cell_w/2`, bordo sup a `r.y+1.5*cell_h-2` = centro cella 1, bordo inf a
  `r.y+h-cell_h/2`: padding esterno e interno di mezza cella) +
  **titolo nella cella 2**, con la linea superiore disegnata **in segmenti**
  (buco di **una cella** prima e dopo il testo: non tocca i glifi) e i bordi
  laterali che chiudono gli **angoli** (da `by0_top` a `by1-1`); il valore e'
  a **due celle dal bordo destro** e il suo buco e' clampato a `bx1 - cell_w/2`
  (mezza cella di linea chiude l'angolo in alto a destra)
  (`TitleAlign::{Left,Center,Right}`) + `value` a destra; ritorna il rect
  interno (dalla cella 2) dove disegnare il contenuto. **Trappole**: la card
  e' una superficie **opaca** e il contenuto si disegna **dentro** il rect
  interno — le celle coperte da una toppa **non ricevono il fondo della cella**
  (ADR-0099), quindi un grafico trasparente lascerebbe vedere la **pagina**;
  se la toppa di card cambia va **rispedito tutto** (la nuova coprirebbe le
  sotto-toppe, che rispetto a `sent` risultano identiche); i meter a celle
  dentro una tabella vanno **senza traccia** (col fondo `track` ogni riga
  diventa una fascia piena e la selezione sparisce); `▣` (U+25A3) **non c'e'**
  in Maple Mono (il logo usa `■`) mentre blocchi, braille e box-drawing ci
  sono tutti; l'etichetta di un gauge e' **testo di cella**, non pixel.
  **Toppe: commit e tetto (G1.4)** — un'app che ridisegna la stessa toppa a
  ogni tick (il grafico del monitor) si gioca tutto qui: (a) il commit si
  misura su `Grid::patch_gen`, che conta anche la **sostituzione** di una
  toppa della stessa misura (i byte totali non cambiano: `patch_bytes()`
  lascerebbe lo schermo fermo fino al primo resize); (b) il tetto
  `PATCH_MAX_BYTES` in `Session::patch_begin` deve **sottrarre i byte esistenti
  su tutte le righe** della patch (`Grid::segment_bytes_at` per riga: una sola
  riga non basta e sembra che il fix non funzioni) — altrimenti a tetto quasi
  pieno ogni tick viene rifiutato; (c) il client aggiorna la cache `sent[i]`
  **solo** se `patch()` e' `Ok`, o un rifiuto non viene mai ritentato
  (`let _ =` nasconde il difetto); (d) la strumentazione che lo ha trovato:
  hash della toppa lato client + `committed`/`gen` lato server.
- **QoS della console (Q1, ADR-0101)**: il frame si disegna **quando serve**,
  non a ogni write. `libs/term::frame::FrameClock` (puro, unit test host):
  scadenza assoluta in tick del PIT, periodo = `FRAME_COST_DUTY (4) x costo
  dell'ultimo render` clampato `[6, 20]` tick (60–200 ms) — un **duty cycle**
  (il disegno resta ~1/4 dei cicli su qualunque hardware). `deadline == 0` =
  nessun frame pendente **e** "mai" per `recv_timeout` (stesso sentinella per
  costruzione). Un feed e' un **flusso** se supera `BULK_FEED_BYTES` (256 B,
  **anche** `screen_only`: la coda di un comando oltre il budget seriale del
  client e' `w1 = 1` ma resta output di un comando, blocchi da 4 KiB) **o** se
  e' mirrorato e ravvicinato (`STREAM_GAP_TICKS` 3 = 30 ms); i flussi
  `frame.schedule(now)` + `stat_coalesced += 1`, tutto il resto (prompt, eco,
  frame differenziale di un'app) rende **subito**. Il pendente lo disegna il
  loop **in testa al giro** (`pump_frame`, perche' i gestori usano `continue`)
  con `recv_timeout(next_deadline())` = min(tastiera, frame); `render()` chiude
  sempre il frame che ha disegnato (`rendered`/`cancel`: i ~12 chiamanti
  sincroni non cambiano e la stima non si falsa); `CONSOLE_FRAME_CRC` e
  `TILE_CRC` chiamano `sync_frame()` (osservano i **pixel**), `CONSOLE_ROW_CRC`
  / `CONSOLE_STATE` / `SESS_*` no (modello). Ritocchi: fast path ASCII in
  `Font::glyph_width_cells` (`cp < 0x80` → 1 cella) e `hexdump` a blocchi da
  4096 B. **Numeri A/B** (TCG, `FB_WINDOW=1`): `hexdump /bg.bmp` 5,2 MB da
  **218 s a ~59 s** (3,7x), render da 9 535 a ~700 (12,4x), quota di disegno
  23% dei cicli (`cyc/render` vs `cyc/model`), schermo che avanza durante il
  flusso. **Trappole**: la coda non mirrorata **e'** bulk (classificare con
  `mirror &&` lasciava `coalesced` fermo); il pump va in testa; `sendkey` di
  QEMU vuole i nomi (`spc`/`ret`/`slash`/`dot`/`shift-minus`/`semicolon`,
  `shift-<c>` per le maiuscole) o il test digita **un altro comando**; il
  prompt `$ ` esiste gia' nel log di boot (conta i prompt, non cercarli).
  Prova: `scripts/run-qos-tests.sh` (fuori dal gate, 7 check); la quota di
  disegno sui cicli si **stampa** (dipende dal costo del modello), l'invariante
  asserita e' il **duty cycle** (fra due stats, 64 flush, devono passare
  almeno `64 x gap` tick). Lo **storico scorrevole** (`Shift+PgUp`) e'
  disegnato in appendice all'ADR e pianificato in `ROADMAP.md`.
- **Scroll O(1) della griglia (Q2a, ADR-0102)**: il modello spendeva il 56% di
  un `hexdump` a spostare la griglia (`cells: Vec<Cell>` piatta +
  `copy_within(cols.., 0)` = **71,7 KB per riga** scorsa; misurato 491 550
  cicli TSC/riga). Ora `lines: Vec<Vec<Cell>>` in ordine **logico** (indice
  fisico = logico) e lo scroll **ruota i puntatori** (35 header): la riga
  uscita va nello scrollback **per move**, in fondo entra un buffer
  **riciclato** e riempito con `Cell::default()` (`recycle`, `RECYCLE_MAX` 2,
  svuotato al `resize`) → zero allocazioni a regime. Le toppe ruotano con la
  riga (prese **prima** della rotazione); `non_empty`/`text_crc_last` usano
  `iter().flatten()` (ordine logico = iterazione, il CRC non cambia).
  **Numeri A/B**: `hexdump /font.ttf` **27,9 → 7,9 s** (3,5x), `bg.bmp`
  **57,9 → 16,9 s** (3,4x), `cyc/scroll` **491 550 → 23 679** (21x), console
  dall'~86% al ~30%. Nuovo collo misurato (prova divisa): FS 0,6 s, **client**
  2,9 s, terminale ~5 s su 7,9 s → prossime leve Q2b (glifo) e Q2c (client).
  **Trappole**: un test che cronometra non puo' dormire (i 6+1 s degli
  screendump finivano nel tempo di `font.ttf`: 21,9 s invece di 8,7); `$(...)`
  mangia i newline finali (comando digitato senza Invio: 200 s di niente);
  `Cell::default()` e non zeri (`width = 0` = continuazione, riga mai
  disegnata); il pool va svuotato al `resize` (larghezza vecchia). Prova:
  `scripts/run-qos-tests.sh` (`QOS_FILE=/font.ttf`).
- **Micro-ottimizzazioni del percorso caldo (Q2b + Q2c, ADR-0103)**: `blend`
  senza divisioni (`(x*257+257)>>16` **esatto** per `x <= 65025`, unit test
  esaustivo sulla copertura: i pixel devono restare bit-identici o cambiano i
  marker CRC) e `glyph_pixels` con il clip calcolato **una volta**
  (`c0..c1` = span ∩ surface, niente bounds check per pixel, puntatore di riga
  avanzato di 4 byte) e `cov == 255` scritto senza leggere il fondo;
  `hexdump_emit` compone la riga (59 B) in stack e accoda con **una**
  `push_str` (output byte-identico). **Risultato onesto**: `cyc/render`
  55 815 145 → **52 029 717** (−7%), end-to-end −2,5%, client **invariato**.
  Perche' poco: il render non e' dominato dai glifi (banda di fondo 4 MB/frame
  ~35%, glifi ~27%, lavoro per cella ~20%) e il client non e' dominato dalla
  formattazione (i 2,9 s di `hexdump > /dev/null` sono FS + write, non
  formattazione). Il collo e' strutturale: `put_cp` ~0,4 us/carattere, render a
  schermo pieno (per costruzione), IPC/FS (un round trip ogni 2 KiB di
  mailbox) → **Q3** in `ROADMAP.md`. Trappola: non attribuire a occhio, la
  prova divisa (`wc -c`, `> /dev/null`, comando intero) e' l'unico modo per non
  ottimizzare il posto sbagliato.
- **Fast path del modello (Q3, ADR-0104)**: il testo normale si scrive a
  **run**. `put_wide` non passa piu' dalla macchina degli span quando la cella
  e' gia' da 1 colonna (testa di glifo largo `width >= 2`, continuazione
  `width == 0`: il check e' sufficiente), e `Grid::put_ascii` +
  `Session::put_run` scrivono un run di ASCII stampabile con **un solo**
  `dirty.mark` per riga. Il run si ferma **prima dell'ultima colonna**: il
  a-capo (e il suo `NeedScroll` + `resume`) resta a `put`, la macchina degli
  stati non si duplica; `put_ascii` **valida prima di scrivere**. Numeri:
  `hexdump /font.ttf` 7 694 → **3 881 ms** (1,98x), `bg.bmp` 16 869 →
  **7 850 ms** (2,15x), modello per carattere ~1 400 → **~400 cicli**;
  dall'inizio `bg.bmp` 57,9 → 7,85 s (7,4x). Effetto collaterale: `cyc/scroll`
  −54% **senza toccare lo scroll** (meno celle toccate = riga in cache: la
  localita' conta quanto le istruzioni). **Trappola**: il test di equivalenza
  era verde e inutile — `Session::new(cols, rows, scrollback, owner)` chiamato
  con gli argomenti sbagliati dava **0 colonne**, `put_run` rispondeva sempre 0
  e confrontava due sessioni vuote: nei test di equivalenza asserire una
  **precondizione**. Leva successiva: **Q4** (chunk > 2 KiB) e **Q5** (render),
  in `ROADMAP.md`.
- **Mailbox di sessione a 4 pagine (Q4, ADR-0105)**: `OUT`/`IN` da 8 KiB
  (16 KiB di shm per sessione, `MAILBOX_PAGES` **derivato** da `MAILBOX_BYTES`:
  il `munmap` vuole la stessa geometria dello `shm_map`). I comandi di sessione
  **dimezzano** (`bg.bmp` 8 869 → 4 547) ma il muro **non cambia** (7 846 vs
  7 850 ms): la write e' sincrona, il round trip *e'* il lavoro del server, non
  l'overhead per chiamata. Diagnostica nuova: `cyc/mirror` (mirror seriale =
  1,22 G cicli, **0,34 s, 4,6%** su `bg.bmp`). **Ottimizzazione sospesa qui**
  (scelta utente): nessuna voce domina — modello 2,5 s, render 1,6 s, FS 1,4 s,
  formattazione+IPC ~2 s, mirror 0,34 s su 7,85 s. Bilancio della serie
  ADR-0101→0105: `hexdump /bg.bmp` **57,9 → 7,85 s** (7,4x), `font.ttf`
  **27,9 → 3,88 s** (7,2x), console dal ~100% al ~30% di CPU. Restano Q5
  (render) e lo storico scorrevole. **Trappola**: un cambio che dimezza i
  comandi puo' essere invisibile se il round trip e' dominato dal lavoro
  dentro — misurare il muro, non il contatore; e il test di geometria non deve
  assumere una pagina sola (`IN_OFF % 4096 == IN_OFF` era vero solo con 1).
- **Sessione a schermo intero (ADR-0098, ADR-0097)**: `littera` onora i
  parametri CSI (`ESC[nA/B/C/D`, `E/F`, `G/d`, `H/f`, `J`/`K` con **modo** di
  default 0, non conteggio), i modi privati (`?25h/l` cursore, `?1049h/l`
  **schermata alternativa senza scrollback**) e segnala il resize:
  `Session::resize` alza `resized`, `SESS_INFO.w1` bit 2 lo riporta e lo
  consuma, l'hint `SESS_INPUT_EVENT.w1 = 1` sveglia il lettore (mandato su
  modeset, `TILE_COMMIT` e `SESS_RESIZE`). `civis::sess::Screen` e'
  la base per un'app (alt screen, `at`, `clear`, `cursor`, `poll_resize`); il
  frame va **solo schermo** (`write_screen`), il mirror resta il transcript.
  **Il frame e' l'unita' di disegno (addendum ADR-0098)**: `at`/`write`/`clear`
  **accodano**, `present()` manda una `SESS_WRITE` (chunk 2048 B) = una feed, un
  render, un flush; `libs/tabula` (`Canvas` a celle con copia ombra) manda il
  **differenziale** (`diff()` = `CUP` per fetta + caratteri). REGOLA: mai un IPC
  per cella — un bordo disegnato cella per cella erano ~660 render+flush per
  tasto e il frame si vedeva arrivare a pezzi (il "lampeggio" di `fullscreen`;
  ora 1 IPC / ~33 B). Una cella = un carattere: la larghezza di un glifo la sa
  solo il font, non una tabella nel canvas. E il throttle **bulk** di
  `feed_session` (> 256 B = output di un comando, render differito) vale solo
  per il testo: un feed `screen_only` (`w1 = 1`) e' un frame e va reso subito
  (senza, il primo frame di un'app resta invisibile fino al primo tasto).
  **Alt screen: lo stato si salva *prima* di sostituirlo** — `enter_alt` legge
  cursore e `cursor_visible` dalla griglia vecchia (leggerli dopo il `replace`
  salva sempre `(0,0)`: all'uscita il prompt tornava in cima invece che sotto
  l'ultimo comando). **Il fondo di una cella ha una sola fonte, la bg layer**: anche fuori dalla
  banda (cursore, percorsi per-cella) si copia la cella dal **wallpaper** in
  coordinate schermo; il percorso legacy `pagina + layer 0` traslava l'origine
  della tile con `saturating_sub` e per una tile spostata (a destra o sotto
  l'inizio dell'immagine) **ripartiva dall'angolo della tile** (scia scura al
  posto del fondo). Prova d'invarianza: frame per differenziale == repaint da
  zero (`CONSOLE_REPAINT`).
  Demo `usr/bin/fullscreen` + `scripts/run-tui-tests.sh` (fuori dal gate: prova
  alt screen, tasti, toppa, modeset→riadattamento 127x36→102x34, ritorno al
  prompt) + **GTUI** `usr/bin/gtui` (log con i rami disegnati in pixel, barra,
  sparkline: le toppe restano nella cronologia e muoiono con le loro righe).
  Modello grafico (ADR-0097): la tile e' una **superficie di pixel**, il testo
  e' una vista a celle (`Geom::for_rect`), una cella contiene glifo **o**
  toppa; la libreria di disegno produce bitmap (una sola, `text` a due teste:
  cella vs font proporzionale); niente toolkit unificato.
  **Toppe (ADR-0099)**: `Segment` per riga che **vive quanto il suo testo**
  (nessuna eviction; tetto `PATCH_MAX_BYTES` **16 MiB solo-rifiuto**
  all'ingresso; era 8 MiB, alzato in G1.4 perche' le tre toppe a superficie
  piena del monitor a 170x62 misurano 8,68 MB), alt-text nel dump, `SESS_STATS.w1` le misura; render
  fondo → toppe → glifi con `blank_over_patch` (una cella vuota **non**
  ridipinge il fondo sopra la toppa); `Grid::resize` **conserva** le toppe se
  la **larghezza** non cambia (le righe non si spezzano) e le **scarta** se
  cambia (il re-wrap puo' spezzare una riga); l'app notificata **ridisegna**
  (`gtui`: `[gtui] resize WxH patches=N`, `N = 0` = non ridisegnato).
  **Coordinate**: il disegno passa dalla **vista** della tile
  (`Pixel::view` + `geom_local`, locali), il **danno** usa `geom` (schermo) —
  come `draw_cell_at`; sbagliarlo funziona solo nella tile in (0,0) e la
  guardia `[console] toppa fuori dalla tile` (una volta) lo dice. Il "terminale come app" resta una migrazione possibile
  perche' `littera` e' indipendente dal display.
