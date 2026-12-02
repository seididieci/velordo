# ROADMAP Velordo

Sorgente unica di **stato** (fasi completate) e **futuro** (Pianificate +
Parcheggiate). La storia dettagliata per fase (decisioni, bug trovati,
lezioni, validazioni) vive in `docs/src/14-cronologia-fasi.md`; i gate
citati li' sono snapshot storici — il gate corrente e' in
`docs/src/11-testing.md`.

Orizzonte (dichiarato, non roadmap): self-hosting — un Velordo capace di
ricompilare se stesso. Ordina le priorita' (storage veloce prima, servizi
fuori dal kernel poi, personalita' per software reale dopo) senza pianificare
nulla da solo.

## Stato (completate 1-57 + E0 + E1 + E2 + N8 + D8a + D8b + D8c1 + D8c2 + D8d + D8e + D8f + S3.3c + S3.3d + S3.4 + Q1 + Q2a + G1 + G1.5)

Gate (un solo boot, ADR-0081): `[testfs] PASS 5/5` + `[testsarca] PASS 64/64` +
`[posixtests] PASS 4/4` + `[identistest] PASS 12/12` + `[usertests] PASS 73/73` +
`[threadtest] PASS 12/12` + `[shell-native] PASS 33/33` (la shell nativa gira
nella stessa QEMU: login via `sendkey`, `--attach-pid`), zero FAIL/PANIC/FAULT;
`./run-tests.sh` stampa `[gate] PASS/FAIL` ed esce `!= 0`. La suite FAT32 e'
**fuori dal gate** (ADR-0059: `scripts/run-fat-tests.sh`).

| Fase | Descrizione | Stato |
|------|-------------|-------|
| 1 | Bare metal Hello World (VGA) + boot PVH | ✅ Completata |
| 2 | Memory Map (PVH) + GDT/IDT | ✅ Completata |
| 3 | Interrupt hardware (PIC/PIT/kbd) | ✅ Completata |
| 4 | Frame allocator + heap kernel (dinamico; direct map 64G da Fase 27) | ✅ Completata |
| 5 | Processi + scheduler preemptive | ✅ Completata |
| 6 | User mode (ring 3) + syscall | ✅ Completata |
| 7 | IPC sincrona send/recv ⭐ | ✅ Completata |
| 8 | init + console server | ✅ Completata |
| 9 | File system server via IPC (ramfs/FAT32/devfs/shell, Fase 9.1-9.6) | ✅ Completata |
| 10 | IPC optimizations (ring msg_queue, bitmask pick_next, SPSC ring FS) | ✅ Completata |
| 11 | Scheduler RT a 32 priorita' + CBS (bandwidth reservation) | ✅ Completata |
| 12 | IPC per nome — registry + channel nel kernel (ADR-0008) | ✅ Completata |
| 13 | IPC asincrono: send/recv non bloccanti, request-id (ADR-0009) | ✅ Completata |
| 14 | Cleanup processi: exit/kill, notifica al parent, slot a generazioni (ADR-0010) | ✅ Completata |
| 15 | Keyboard + Terminal server in userspace (sgancio tastiera/VGA) | ✅ Completata |
| 16 | Disk/ATA driver server in userspace (sgancio ATA/FS) | ✅ Completata |
| 17 | Diritti per-canale lato server (capability su IPC) | ✅ Completata |
| 18 | Shell + utility utente | ✅ Completata |
| 19 | Introspezione (`ps`) + metadati (`stat`) | ✅ Completata |
| 20 | FAT32 scrivibile (persistenza, ADR-0016) | ✅ Completata |
| 21 | Servizi caricati da disco via `spawn_image` (ADR-0017) | ✅ Completata |
| 22 | Detach dalla cascata di morte (emendamento ADR-0010 §6) | ✅ Completata |
| 23/24/25 | Baseline + ottimizzazioni throughput (PIO multi-settore, cache settoriale write-through) | ✅ Completata |
| 26 | `async`/`await` in `libr` sopra IPC asincrona (ADR-0019, 4 passi) | ✅ Completata |
| 27 | Higher-half kernel + direct map (ADR-0020: 27.1/27.2/27.3) | ✅ Completata |
| 28 | `mmap` anonimo nel basso canonico (payoff higher-half) | ✅ Completata |
| 29 | Protezioni di memoria (`mprotect`/NX, fault→kill del processo) | ✅ Completata |
| 30 | Memoria condivisa tra processi (`shm_create`/`shm_map`) | ✅ Completata |
| 30.1 | Ownership + `shm_destroy` (owner-only, refcount, teardown) | ✅ Completata |
| 31 | Loader ELF per-segmento (W^X del binario, ADR-0021) | ✅ Completata |
| 32 | Shared text ELF (segmenti immutabili condivisi, ADR-0022) | ✅ Completata |
| 33 | Infrastruttura COW (frame refcount + COW fault, ADR-0023) | ✅ Completata |
| 34 | `fork` — COW dell'address space (ADR-0024) | ✅ Completata |
| 35 | Hardening (threat model + cancelli kernel, ADR-0025/0026) | ✅ Completata |
| 36 | Identità misurata (hash nel PCB + manifest + policy su identità, ADR-0027) | ✅ Completata |
| 37 | `exec` in-place + shell che lancia programmi (run/jobs/wait, ADR-0028) | ✅ Completata |
| 38 | ATA DMA + IRQ (ADR-0029) | ✅ Completata |
| 39 | Fondamenta posix: registry 8→16 + `Service::Posix`, `libr::posix`, harness t53 (ADR-0030) | ✅ Completata |
| 40 | fd virtuali + redirect file (`> >> < 2> 2>&1`, `R_LSEEK`, `O_TRUNC`/`O_APPEND`, `R_DUP_*` modello B, errori tipati, t54) | ✅ Completata |
| 41 | Parser shell (quoting, `$VAR`, `; && \|\|`, glob) | ✅ Completata |
| 42 | Pipe + waitpid | ✅ Completata |
| 43 | Env/PATH/script (shebang, history; 43a ADR-0033 + 43b ADR-0034) | ✅ Completata |
| 44 | Job control + segnali (44a suspend/resume + fg/bg/Ctrl-Z, ADR-0035; 44b Ctrl-C selettivo + catch, ADR-0036) | ✅ Completata |
| 45 | Indurimento + chiusura posix (policy su identità + sandbox build, ADR-0037) | ✅ Completata |
| 46 | Provider trait filesystem (`LocalFs` + `LocalFsDyn`, `MountedFs::Local`, ADR-0038) | ✅ Completata |
| 47 | Wiring trait per ramfs (U1: open/read/write/readdir/stat/mkdir/delete) | ✅ Completata |
| 48 | Wiring trait per FAT32 (U2: `LocalFsDyn`, fix stat readonly) | ✅ Completata |
| 49 | Terreno pre-ArcaFS (T0: `AnyHandle`, mount-id stabili, `Source`+`fstype`, `Local` vivo, create/truncate nel trait) | ✅ Completata |
| 50 | Orologio P1 (`Service::Time`, `usertime` CMOS+`TIME_NOW`, `mtime` veri ramfs+FAT via trait, t38 esteso) | ✅ Completata |
| 51 | Vocabolario disco P2 (`DISK/R_DISK_LIST+INFO`, IDENTIFY estesa, relay cardo, `libr::disk_*`, t32 esteso, dati S1/S2) | ✅ Completata |
| 52 | Durabilita' P3 (`R_SYNC` modi+barriera, `RIGHTS_SYNC`, `R_STATVFS` nel trait, `SYS_MEMINFO`, contratto, t32/t37 estesi) | ✅ Completata |
| 53 | Misura bulk P4 (audit CAP, sweep 4K/16K/64K ramfs+FAT hot/cold in userbench, tabella costo-vs-dimensione); estensione A/B ArcaFS vs FAT + nativo `R_OBJ_*` vs POSIX, file fino a 4M, cold ArcaFS via `ARCA_SUB_CACHE_FLUSH`, profili `reduced/full`, early-stop, pre-seed fixture 1M/4M su ArcaFS+FAT e modalita' per-size `bench-split.sh` (gruppi con timeout proprio) (2026-10, `13-performance.md`) | ✅ Completata |
| 54 | Integrita' + attrezzi P5 (crate `blake2s`, `R_GET_HASH`, superblock ArcaFS, `negotiate()`→arcafs stub, `arca create` host, `arca list/stat` guest, testsarca 8/8) | ✅ Completata |
| 55 | ArcaFS A1+N0 (`R_OBJ_PUT/GET` + store in-memory, parser GPT per spec, mount MBR/GPT in partizione, `sys` seedato, init dual-mode + doppio pinning FNV/BLAKE2s, fallback FAT provato, testsarca 13/13, t58) | ✅ Completata |
| 56 | Gestione utenti — Fase 3.1: protocollo Identis (`libs/identis-proto`: framing, magic, codici), **token di sessione** emesso da Identis al login, `IDENTIS_ADD_USER` (0x71) con validazione server-side del nome, `IDENTIS_LIST` (0x72), transazione **legata al canale** (BUSY + retry: il secondo client non corrompe piu' il buffer), client `create-user` (hash in locale, token da env `VELORDO_SESSION`), gate `identistest` 11/11 (ADR-0058) | ✅ Completata |
| 57 | **FAT fuori dal boot e dalla suite** (ADR-0059): ArcaFS unico filesystem di sistema (init carica **tutto** da ArcaFS: `SvcMeta.path` sparisce, `inject-bins.sh` cancellato, `identis`/`login` ora pinnati come gli altri), suite FAT32 **fuori dal gate** (run dedicato `scripts/run-fat-tests.sh`), test migrati su ArcaFS con device **scoperti** per magic/UUID (mai per lettera), superblock **v4** (192 B: `label` + `mountpoint` dichiarato, il campo mountpoint era morto), tool host `arca create --label/--mountpoint` + `arca set`, uuid ArcaFS esposto dal driver disco (by-uuid 16 hex), gate 6 righe + shell 10/10 | ✅ Completata |
| E0 | **Eventi, non polling — input della tastiera** (ADR-0082): `/dev/input/keyboard` risponde subito, quindi l'evento e' un messaggio — `porta` registra i sottoscrittori (`INPUT_ATTACH`/`INPUT_DETACH`, 0x46/0x47) con focus **LIFO** e manda `INPUT_NOTIFY` (0x48, hint coalescente) al titolare; il client dorme in `recv()` (`civis::input::wait`) e drena il device fino a 0 (`civis::input::read`). **Kernel intatto**; `interpres`/`identis-login`/`create-user` non pollano piu' (via `wait_input_tick`, `INPUT_FUTEX` e lo `spin_loop()` nudo). Gate `[shell-native] PASS 32/32` con due guardie CPU `< 5%` (prompt principale 1,0%, `create-user` 2,0%) | ✅ Completata |
| E1 | **`recv` con deadline — un messaggio *oppure* il tempo** (ADR-0083): `SYS_RECV` prende `arg1` = tick assoluto di scadenza (`0` = mai, compatibile: nessun chiamante cambia); timeout = `rax = -2` **senza consumare messaggi**, e **la coda vince** (un messaggio in gara si consegna sempre). La scadenza vive nel PCB (`recv_deadline`) e la scandisce `on_tick` accanto ai futex: nessuna tabella di timer, nessuno slot orfano. Meccanismo: `civis::ipc::recv_timeout`, `task::Sleep` + `Receivable::deadline()` (`block_on`/`run` armano la deadline minima, `Join` propaga quella dei figli), `input::wait_until`. Vittoria: la shell tiene l'**orologio del prompt vivo mentre dorme** (repaint in-place di 8 cifre, nessun prompt ridisegnato, un risveglio al secondo) e `useruptime` usa `block_on(Sleep)` al posto del futex-timer. Gate: t71/t72 (`usertests 68/68`) + 33° check della shell (l'ora avanza al prompt fermo) | ✅ Completata |
| E2 | **Eventi di rete — il client dorme sull'hint di `net`** (ADR-0084): tag `NET_EP_EVENT` (0x8C, coalescente, fire-and-forget) dal servizio `net` al proprietario dell'endpoint quando scrive slot nuovi nel ring RX; `civis::net::{wait, pending}` + `Endpoint::{pending, wait}` sopra `recv_timeout` (E1) — **una sola** attesa, ring = verità, messaggi estranei nello stash di `civis::ipc` (mai persi). Migrati `netecho`, `dns` (loop + upstream), `siit`, `netbroker`, `Stream` (DoT/TLS) e `libr::sock::recvfrom`: **zero risvegli a tick** (`rg futex_wait libs/civis/src/net libs/tls-net` → 0, gate strutturale nello script di rete); restano solo i retry di boot e il tick del servizio `net` (timer TCP/NDP + poll del driver → N8). Vittoria: `run-net-tests.sh` PASS con la sola API a eventi + DoT invariato (`dot: PASS` ×2, `dotfail: PASS`) | ✅ Completata |
| G1 | **Componenti grafici GTUI — palette e controlli** (ADR-0106): la palette della reference diventa **tema** (Midnight `#0B0D14`, Deep Slate `#121622`, Ice/Slate, border/grid/track, accenti `#5B7CFF`/`#8B5CF6`/`#C45CFF`, tinte per testo, `select`) e le soglie passano alla **scala di carico** blu/viola/magenta (600/850). `card` e' **opaco** (nella TUI il bg di cella traslucido non viaggia nell'SGR a 24 bit; il wallpaper sta intorno alle card, non dentro). In `formae`: `Chart` a modi con griglia e base tratteggiate, `Sparkline` inline (massimo per colonna), `Meter` a segmenti contigui (partizione esatta), `Gauge` ad anello antialiasato, `Heatstrip` a celle, `Bar`; **contratto** `Widget` (misura in celle, disegno a pixel, **fallback a testo** blocchi/braille, alt-text, bordo di focus). `pictura`: `lerp` + `Canvas::arc` (AA 4×4, `atan2` intero). Monitor ristilizzato (header opaco con tabs `1 cpu 2 mem 3 proc`, card CPU con chart area 0-100‰+meter, card MEM con gauge+legenda+barra segmentata usata/libera, tabella PROC con meter CPU per riga e **sparkline MEM/60s per processo**+`RES`; **card = `card_frame`**: bordo **grafico** a pixel (`stroke_centered`: 1 px sulle linee di confine, padding dentro e fuori) + **titolo sulla stessa riga del bordo superiore**, `TitleAlign::Left` di default, valore a destra, contenuto nel rect interno sotto il bordo) e demo `gtui` sugli stessi componenti; toppe da ~1,0 MB a ~445 KB/tick con fondo statico + sotto-toppe. Verifica: unit 291/291, `run-monitor-tests.sh` 21/21, `run-tui-tests.sh` PASS, gate invariato | ✅ Completata |
| G1.5 | **Memoria per processo e in quattro categorie** (ADR-0106 §6.2): `ps_info` espone la **RES** (pagine private `USER_OWNED` di ogni processo, walk read-only delle page table, bits 32..64 di `rdx`) e `meminfo` la **suddivisione** (privata unica deduplicata, condivisa = regioni `shm`, kernel = il resto di usata); `Gauge` **esteso** con `with_segments` (confini cumulativi, caso singolo invariato) → card MEM a **4 spicchi** (privata/condivisa/kernel/libera) con legenda a 4 righe e barra impilata; tabella con **RES compatta** (`312K`/`1.2M`/`128M`, `formae::fmt::mem_row`) e sparkline `MEM/60s` su scala comune. Verifica: unit 298/298, `run-monitor-tests.sh` 24/24 a 127×36 e `GPU_GEOM=1700x1364`, gate 73/73 + shell 33/33 | ✅ Completata |
| N8 | **RX a eventi — il driver sveglia `net`** (ADR-0085): tag `NET_RX_EVENT` (0x8D, fire-and-forget) dal driver `netdev` al servizio quando il ring RX condiviso passa da vuoto a non vuoto (canale appreso al `NET_ATTACH`); il servizio dorme su `recv_timeout(Net::next_deadline())` — retransmission TCP, TIME_WAIT, RS/echo, aging NDP — e non manda piu' `NET_POLL` a ogni tick. Fix latente: `Conn::rto_expired` contava anche una connessione **inattiva** (dopo `MAX_RETRIES` poll la chiudeva): ora solo spazio di sequenza non confermato. Il driver drena anche il ring TX su IRQ. Vittoria: `run-net-tests.sh` PASS + **CPU idle 0,0%** (boot dedicato, soglia 5%) + tag `NET_POLL` **rimosso** dall'ABI (E: la guardia e' il compilatore) | ✅ Completata |

## Lavoro recente (commit più recenti)

> Il lavoro si e' spostato da S2.5 (rustc nativo) sulla shell nativa e sui
> miglioramenti del terminale. Ecco cosa e' cambiato negli ultimi commit:

- **Interprete nativo — UI/UX** (`userland/interpres/`): prompt truecolor con palette
  personalizzata (Electric Blue per user@hostname, Slate per orologio), glifi
  Nerd Font (⚡ HIGH VOLTAGE + USER env, 🕐 U+F520 CLOCK, ✓/✗ status),
  sostituzione glifi (`U+23F0` → `U+F520` → `U+231B STOPWATCH`)
- **Interprete nativa — Input fluido** (`userland/interpres/src/main.rs`): lettura da
  `/dev/input/keyboard` con `recv_poll()` + futex wait (1 tick deadline) per
  evitare busy-wait; refresh token automatico su `R_TOKEN_INVALID`; password
  mascherata con eco sicura
- **Term — Glyph rendering** (`libs/term/`): wide characters support,
  glyph-aware cursor advancement, cell clipping per Nerd Font icons (evita
  overflow), placeholder tests per `glyph_width_cells` logic
- **Futex — Fix CPU 100%** (`kernel/src/ordo/sched/futex.rs`,
  `userland/uptime/src/main.rs`): rimosso early-return quando l'unico processo
  ready chiama `futex_wait`; gli interrupt hardware (PIT a 100 Hz) continuano
  a girare e risvegliano i waiter alla scadenza; `ticks_used` di pid=8 (useruptime)
  sceso da 230 a 0
- **Attese input — futex nei prompt** (`flavours/posix/shell/src/term.rs`,
  `userland/interpres/src/main.rs`, ADR-0067): la POSIX shell spinava in
  `kbd_read_byte` (CPU host 99,7% al prompt `$ `) e la shell nativa aveva perso
  la futex in `read_line_from_keyboard` (99,7% ai prompt `create-user`);
  ora un `wait_input_tick()` (futex, deadline 1 tick) porta entrambi a
  ~0%. Guardia CPU (`/proc/<qemu>/stat`) nelle fasi `base` e `native`.
  **Superato da E0** (ADR-0082) per la shell nativa: il futex a 1 tick era
  ancora polling; `interpres`/`identis-login`/`create-user` ora dormono su
  `INPUT_NOTIFY` di `porta` (la POSIX shell resta sul futex, personalità)
- **Console — Layer 0 sfondo** (`userland/console/`): immagine bitmap centrata
  con composizione alpha (ADR-0063), margini griglia, fallback colore pagina
- **Console — Danno e rect di trasferimento** (`userland/console/`, `userland/gpu/`,
  `libs/term/`): `GPU_DISPLAY_FLUSH` porta il rettangolo danneggiato (T1,
  ADR-0066); il tasto singolo passa da 4 MB a ~10 KB per flush (−90% di
  tempo). `[console] stats:` misura ogni 64 flush (T0). Fix trovato in
  validazione: `TRANSFER_TO_HOST_2D.offset` deve essere `y*stride + x*4`,
  non 0
- **DoT — `dns` in `mode = dot`** (N6.3, ADR-0072): `libs/tls-net`
  (`TcpStream` + `SystemClock`) condiviso con `tlsprobe`, framing RFC 7858
  nel core, una connessione per query con endpoint persistente, CA da
  `sys:ca.der` e fail-closed (SERVFAIL) su TLS/certificato invalido. Prova in
  QEMU: due query DoT (query + reconnect) e una con certificato fuori trust →
  SERVFAIL, tutto in un boot solo. Verificato anche contro un resolver
  **pubblico** (Quad9 `2620:fe::fe:853`, catena DigiCert G3): upstream
  esplicito via `NET_DNS_UPSTREAM` e anchor = **root**
  (`third_party/ca/DigiCertGlobalRootG3.der`). In coda, un limite trovato
  solo con `net=1`: shared text a 16 slot sotto i ~20 binari vivi → sharing
  mai attivo e fallback privato silenzioso; ora `TEXT_MAX = MAX_PIDS` (128,
  bound provabile), slot libero cercato prima di allocare, `full` in `r10`
  di `text_stats` e log `[text] tabella piena` una-tantum per episodio
- **TLS 1.3 — adattatore `libs/tls`** (N6.2, ADR-0072): crate puro sopra
  `embedded-tls` 0.19 (`rustpki`+`rsa`+`p384`+`alloc`), trasporto e orologio
  iniettati, DRBG ChaCha20 (RDRAND con gate CPUID), verifica catena +
  hostname, `CERT_SIZE` 4 KiB fail-loud. Prova **reale** in QEMU
  (`testland/tlsprobe` + `scripts/run-tls-tests.sh`) contro un server TLS
  sull'host, ALPN `dot`: handshake + record applicativo PASS. Sul percorso
  è emerso un **bug TCP**: `next_tx` spediva dati in `SynSent` (ACK=0 →
  passt resetta); invisibile sul loopback perché il SYN+ACK è sincrono.
  Corretto in `libs/net/src/tcp/conn.rs`, con unit test di regressione
- **Comandi esterni + client DNS nativo** (`userland/{users,logout,dns-resolve}`,
  ADR-0075): `users`/`logout` escono dalla shell come programmi nel bucket
  `usr` (la shell non conosce piu' `identis:config`); il token passa ai figli
  via `VELORDO_SESSION` con `civis::pack_args`. `dns-resolve <nome> [aaaa]`
  e' il primo client DNS lanciabile dall'utente: slot via
  `net_ep::Layout::IPV4`, query/parse da `libs/net::dns`, rcode distinti,
  attesa futex. Il loop di attesa del figlio ora esce solo su `EXIT_NOTIFY`
  (prima usciva su qualunque messaggio). Validando e' emerso che `logout`
  **non funzionava** nemmeno come built-in: init non era raggiungibile da un
  processo ri-parentato e `handle_bounce` non rispawnava il login
  (`pid = -1` dopo `LoginGate`); ora init si registra come `Service::Init`,
  `init_bounce` lo risolve per nome e il bounce rispawna. Corretto anche
  `Display` di `net::Ipv6Addr` (`:::1`). I dati strutturati (`VELORDO_DATA`)
  sono rinviati: il WIP non trasportava payload
- **E0 — eventi, non polling** (`libs/civis/src/input.rs`,
  `userland/porta/`, ADR-0082): l'ultimo salto dell'input era polling —
  `/dev/input/keyboard` risponde subito (`0` = vuoto), quindi `porta` non
  diceva *quando* arrivava un tasto e i lettori si svegliavano ogni tick
  (`create-user` girava proprio a vuoto, `spin_loop()` nudo). Ora i tag
  `INPUT_ATTACH`/`INPUT_DETACH` (0x46/0x47, focus **LIFO** in `porta`) e
  `INPUT_NOTIFY` (0x48, hint coalescente): il client si blocca in `recv()` e
  drena il device finche' `read` non ritorna 0 (`civis::input`).
  **Kernel intatto**; CPU al prompt **1,0%** (shell) e **2,0%**
  (`create-user`), gate `[shell-native] PASS 32/32` con due guardie `< 5%`
- **E1 — `recv` con deadline** (`kernel/src/ordo/sched/ipc.rs`,
  `libs/civis/src/{ipc,task,input}.rs`, ADR-0083): `SYS_RECV` prende `arg1` =
  tick assoluto di scadenza (`0` = mai, quindi i ~40 chiamanti esistenti non
  cambiano una riga), timeout = `rax = -2` senza consumare messaggi e **la coda
  vince** (un messaggio arrivato mentre il timer scadeva si consegna: mai un
  evento perso per un timer). La scadenza vive nel PCB (`recv_deadline`) e la
  scandisce `on_tick` accanto ai futex — nessuna tabella di timer, nessuno slot
  orfano. Lato meccanismo `recv_timeout` + `task::Sleep` + `Receivable::deadline()`
  (l'executor dorme sulla deadline **minima** fra i task, `Join` propaga quella
  dei figli) e `input::wait_until`. Vittoria: l'orologio del prompt **avanza
  mentre la shell dorme** (repaint in-place di 8 cifre, nessun prompt
  ridisegnato — il gate conta i `" > "`) e `useruptime` usa `block_on(Sleep)` al
  posto del futex-timer; gate `usertests 68/68` (t71/t72) + `[shell-native] PASS
  33/33` (33° check: l'ora avanza al prompt fermo)

## Pianificate

Voci con scope e vittoria dichiarati (non date).

- [x] **Q1 — QoS della console: il frame si disegna quando serve** (ADR-0101,
      completata 2026-11-30): il terminale era **render-bound** sotto output di
      massa (un render di tile intera ~78 M cicli TSC, una volta **per write**).
      `libs/term::frame::FrameClock` (puro, unit test host): scadenza assoluta
      in tick del PIT e periodo = `4 x costo_ultimo_render` clampato
      `[6, 20]` tick — un **duty cycle**, uguale su TCG e KVM. Un feed e' un
      **flusso** se supera 256 B (**anche** `screen_only`: la coda di un
      comando dopo il budget seriale del client) o se e' mirrorato e
      ravvicinato (<= 30 ms); i flussi accendono il frame pendente, tutto il
      resto (prompt, eco, frame differenziale di un'app) rende **subito**. Il
      loop disegna il pendente **in testa al giro** (`recv_timeout` sulla
      scadenza minima fra tastiera e frame); `render()` chiude sempre il frame
      che ha disegnato (misurando il costo), `CONSOLE_FRAME_CRC`/`TILE_CRC`
      sincronizzano prima di leggere i pixel. Ritocchi: fast path ASCII in
      `Font::glyph_width_cells`, `hexdump` a blocchi, diagnostica `coalesced`
      + `cyc/model` + `[console] tsc`. Vittoria misurata A/B (TCG,
      `FB_WINDOW=1`): `hexdump /bg.bmp` (5,2 MB) da **218 s a ~59 s** (3,7x),
      render da 9 535 a ~700 (12,4x), quota di disegno **23%** dei cicli,
      schermo che **avanza** durante il flusso, gate 6 righe + 33/33 e
      TUI/monitor/desktop invariati. Prova: `scripts/run-qos-tests.sh` (fuori
      dal gate). Prossima leva dichiarata: il **modello** (77% dei cicli).

- [x] **Q2a — scroll O(1) della griglia** (ADR-0102, completata 2026-11-30):
      il modello spendeva il 56% di un `hexdump` a **spostare la griglia**:
      `cells: Vec<Cell>` piatta + `copy_within(cols.., 0)` = 71,7 KB per riga
      scorsa (misurato: **491 550 cicli TSC per riga**, 109 µs; `font.ttf` =
      142 927 righe = 15,6 s su 27,9). Ora una `Vec` per riga in ordine
      **logico** (`lines[r]`, indice fisico = logico) e lo scroll **ruota i
      puntatori** (35 header): la riga uscita va nello scrollback **per move**,
      in fondo entra un buffer **riciclato** e azzerato (`Cell::default()`,
      `RECYCLE_MAX` 2, svuotato al resize) → zero allocazioni a regime. Le
      toppe ruotano con la riga (prese prima della rotazione) e gli iteratori
      piatti (`non_empty`, `text_crc_last`) restano in ordine logico. Vittoria
      misurata A/B: `hexdump /font.ttf` **27,9 s → 7,9 s** (3,5x), `bg.bmp`
      **57,9 s → 16,9 s** (3,4x), `cyc/scroll` **491 550 → 23 679** (21x),
      console dall'~86% al ~30% di CPU. Gate, TUI, monitor, desktop e 251 unit
      test invariati. Nuovo collo misurato con una prova divisa: FS 0,6 s,
      **client** (formattazione) 2,9 s, terminale ~5 s su 7,9 s.

- [x] **Q2b — disegno del glifo** (ADR-0103, completata 2026-11-30):
      `blend()` senza divisioni (`(x*257+257)>>16` e' **esatto** per
      `x <= 65025`, unit test esaustivo sulla copertura: i pixel devono
      restare bit-identici o cambiano i marker CRC) e `glyph_pixels` con il
      clip calcolato **una volta** (nessun bounds check per pixel, puntatore di
      riga avanzato di 4 byte) e copertura piena (`cov == 255`) scritta senza
      leggere il fondo. **Risultato misurato: `cyc/render` 55 815 145 →
      52 029 717** (−7%), end-to-end −2,5%. Meno del previsto perche' il
      render non e' dominato dai glifi: ~16 000 cicli/cella si spiegano con la
      **banda di fondo** (4 MB/frame, ~35%), glifi ~27%, lavoro per cella ~20%.

- [x] **Q2c — formattazione nel client** (ADR-0103, completata 2026-11-30):
      la riga di `hexdump` si compone in un buffer di stack (59 B) e si accoda
      con **una** `push_str` (era un `push` per nibble). Output **byte
      identico**. **Non misurabile** end-to-end: i 2,9 s attribuiti alla
      "formattazione" sono in gran parte read dal FS (0,6 s) e ~2 200 write su
      `/dev/null`. Resta come lavoro in meno per byte.

- [x] **Q3 — fast path del modello: il testo normale si scrive a run**
      (ADR-0104, completata 2026-11-30): `put_wide` non passa piu' dalla
      macchina degli span quando la cella e' gia' da 1 colonna (la testa di un
      glifo largo ha `width >= 2`, una continuazione `width == 0`: il check e'
      sufficiente) e un **run** di ASCII stampabile si scrive in blocco
      (`Grid::put_ascii` + `Session::put_run`) con **un solo** `dirty.mark` per
      riga; il run si ferma **prima dell'ultima colonna**, cosi' il a-capo (e
      il suo scroll con `resume`) resta a `put` e la macchina degli stati non
      viene duplicata. Vittoria misurata: `hexdump /font.ttf` **7 694 → 3 881
      ms** (1,98x), `bg.bmp` **16 869 → 7 850 ms** (2,15x); modello per
      carattere ~1 400 → **~400 cicli** (3,5x); `cyc/model` per frame −74%
      (`font.ttf`) e −49% (`bg.bmp`). Effetto collaterale: `cyc/scroll` −54%
      **senza toccare lo scroll** (il modello tocca meno celle, la riga resta
      in cache). Dall'inizio del lavoro: `bg.bmp` **57,9 s → 7,85 s** (7,4x),
      `font.ttf` **27,9 s → 3,88 s** (7,2x).

- [x] **Q4 — mailbox di sessione a 4 pagine** (ADR-0105, completata
      2026-11-30): `OUT`/`IN` da 8 KiB (16 KiB di shm per sessione),
  `MAILBOX_PAGES` derivato. I comandi di sessione **dimezzano** (`bg.bmp`
  8 869 → 4 547, `font.ttf` 1 756 → 984) ma il **muro non cambia** (7 846 vs
  7 850 ms; 3 878 vs 3 881 ms): la write e' sincrona, quindi il round trip e'
  il lavoro del server, non l'overhead per chiamata. Resta come lavoro in meno
  e base per blocchi piu' grandi. Nello stesso giro: diagnostica `cyc/mirror`
  (mirror seriale = **1,22 G cicli, 0,34 s, 4,6%** su `bg.bmp`: misurato, non
  dominante). **Ottimizzazione sospesa qui**: nessuna voce domina piu' (modello
  2,5 s, render 1,6 s, FS 1,4 s, formattazione+IPC ~2 s, mirror 0,34 s su 7,85
  s). Bilancio della serie: `bg.bmp` **57,9 → 7,85 s** (7,4x), `font.ttf`
  **27,9 → 3,88 s** (7,2x), console dal ~100% al ~30% di CPU.

- [ ] **Q5 — render a schermo pieno** (ADR-0103/0104): con il modello a
      ~0,12 us/carattere il flusso e' meta' render (`cyc/render` ~49 M/frame su
      `bg.bmp`): banda di fondo 4 MB/frame (~35%), glifi ~27%, lavoro per cella
      ~20%. Leve: fondo uniforme quando il wallpaper lo permette, `gap` piu'
      largo (meno frame, meno fluido), o un blit della banda ristretto alle
      colonne con inchiostro.

- [ ] **Storico della shell scorrevole (`Shift+PgUp`)** (disegno in ADR-0101
      appendice, non implementato): `view: usize` in `term::Grid` (offset in
      righe dall'inizio dello scrollback, `0` = live), ancoraggio **assoluto**
      mentre si e' scostati (una riga che esce fa crescere `view`; clamp
      all'evizione), renderer che legge **solo** dagli accessori e rect sporco
      in coordinate di vista, cambio di vista via `schedule_frame()` (mai
      `render()` diretto), cursore disegnato solo con `view == 0`, toppe
      mappate sulla stessa riga. Protocollo: `SESS_SCROLL` (0xB8) dal DE
      (>= `ThirdParty`) sulla sessione **attaccata**; qualunque tasto torna al
      live, alt screen forza `view = 0`; indicatore a celle (scrollbar +
      badge `STORICO`). Vittoria: `Shift+PgUp`/`Shift+PgDn` mostrano la storia
      senza perdere il live, il testo a schermo non sembra mai live quando non
      lo e'; gate e suite del terminale invariati.

- [x] **E1 — `SYS_RECV` con deadline** (ADR-0083, completata 2026-11-19):
      `ipc_recv_until(deadline)` + `recv_deadline` nel PCB + sweep in `on_tick`
      accanto ai futex, timeout `-2`, **la coda vince**, arg1 di `SYS_RECV`
      (0 = mai); `civis::recv_timeout`, `task::Sleep` + `Receivable::deadline()`
      (deadline minima in `block_on`/`run`, `Join` propaga), `input::wait_until`.
      Test: t71 (scade; un messaggio in gara non si perde), t72 (`Sleep` in
      `run`/`block_on`) → usertests 68/68 + 33° check shell. Vittoria: l'orologio
      del prompt avanza **mentre la shell dorme** (repaint in-place, un risveglio
      al secondo), `useruptime` su `block_on(Sleep)`.
- [x] **E2 — eventi di rete** (ADR-0084, completata 2026-11-19):
      `NET_EP_EVENT` coalescente al proprietario dell'endpoint,
      `civis::net::{wait, pending}` + `Endpoint::{pending, wait}` sopra
      `recv_timeout` (E1) e stash dei messaggi estranei. Migrati `netecho`,
      `dns` (loop + upstream), `siit`, `netbroker`, `Stream` (DoT/TLS) e
      `libr::sock::recvfrom`. Vittoria: `run-net-tests.sh` PASS con la sola
      API a eventi + gate strutturale `rg futex_wait libs/civis/src/net
      libs/tls-net` → 0 (nei servizi restano i retry di boot).
- [x] **N8 — RX a eventi, il driver sveglia `net`** (ADR-0085, completata
      2026-11-20): `NET_RX_EVENT` (0x8D) su transizione vuoto→non vuoto del
      ring RX del driver, `Net::next_deadline` (TCP/TIME_WAIT/RS/echo/NDP) e
      `recv_timeout(next_deadline().unwrap_or(0))`; niente `NET_POLL` a tick,
      kick `NET_TX` solo con frame in coda, driver che drena il TX su IRQ.
      Corretto `Conn::rto_expired` (chiudeva una connessione inattiva).
      Vittoria: `run-net-tests.sh` PASS + CPU idle 0,0% + tag `NET_POLL`
      rimosso dall'ABI (compilatore come guardia); 2 unit test host nuovi.
- [x] **L0a — LAPIC minimale + convivenza PIC** (completata, ADR-0056;
      prerequisito video/MSI-X): enable LAPIC da MSR `0x1B` (xAPIC MMIO),
      pagina 2M UC, LINT0 ExtINT (PIC invariato per IRQ0/1/14/15), TPR 0,
      LINT1 NMI, LVT timer/error mascherati, vettore MSI `0x50` per `Gpu`,
      spurious `0xFF`, tag `IRQ_NOTIFY_GPU` (0x44). Vittoria conseguita:
      gate PIC/PIT/tastiera/disco invariato + marker
      `[lapic] base=0xfee00000 id=0 svr=0x1ff` + selftest `int 0x50`.
- [x] **L0b — trasporto virtio-gpu modern + MSI-X + `GET_DISPLAY_INFO`**
      (completata, ADR-0057; segue L0a): `SYS_MAP_MMIO=61` (finestra device
      `0xFE00_0000` → `FS_BLOCK+0x270_000`, UC e non-owned, **solo owner di
      `Service::Gpu`**); `gpu` riceve il conf PCI `0xCF8-0xCFF` via `rector`;
      enumerazione `1af4:1050`, BAR1 4K (MSI-X) e BAR4 16K (modern, 64-bit),
      `VIRTIO_F_VERSION_1`, controlq split-ring in polling su una pagina
      `SYS_DMA_ALLOC(1)`, MSI-X con entry 0 = config change
      (`addr=0xFEE00000`, `data=0x50`, `msix_config=0`,
      `queue_msix_vector=0xFFFF`), ramo `IRQ_NOTIFY_GPU` (ISR →
      `events_read`/`events_clear`), primo comando reale
      `GET_DISPLAY_INFO`, fallback VGA totale (`VIRTIO_GPU=0`). Vittoria
      conseguita: marker `[gpu] virtio-gpu 1af4:1050 @00:04.0`,
      `[gpu] display info: 1280x800 enabled=1`, gate invariato, login
      `root/root` SUCCESS; config change MSI-X validato a mano con GTK.
      Prossimo: D3 (console/font su framebuffer).
- [x] **D3 — console virtuale: driver `gpu` + servizio `console` + font TTF**
      (completata, ADR-0060): tre ruoli separati — `gpu` = **driver**
      (virtio-gpu, pubblica `/dev/display`), `console` = **console server**
      (modello a celle, UTF-8, font TTF rasterizzato a runtime, surface
      pixel|VGA testuale; serve `/dev/console` e possiede i pixel), `shell`
      = testo. Il codice di testo e' **estratto** in `libs/term` (no_std), non
      spostato nel driver. `SYS_DMA_ALLOC` prende lo **slot** (0 = staging
      invariato; >= 1 = device buffer <= 4 MiB — alzato a 32 MiB in D4 —
      **grant chiuso** all'owner
      di `Service::Console` = 12): il device vuole la memoria **contigua**.
      Font **Maple Mono NF** (OFL 1.1, in `third_party/`) letto dal volume
      root come oggetto, rasterizzato in **punto fisso** (`cmap` formato 4 e
      12 → le icone Nerd), font fisso 16 px, cella 10x22, griglia dalla
      risoluzione (128x36 a 1280x800). Copertura: esatta in orizzontale,
      **8 sub-scanline** in verticale; l'ultimo pixel parziale di uno span
      va contato (il bug che rendeva il testo assottigliato e irregolare —
      61-97% dell'inchiostro vero, ADR-0060 appendice) e la bbox usa il
      `ceil`; guardia: unit test host `scripts/run-unit-tests.sh`, fuori dal
      gate. Fallback: **VGA testuale** (80x25);
      il VGA *grafico* (VBE/real-mode) e' rinviato. Vittoria conseguita:
      marker `[console] surface: pixel 1280x800 grid=128x36` +
      `[gpu] scanout: 1280x800`, rendering **bit-identico** al host
      (BLAKE2s della riga del banner), gate invariato, `test-shell-all.sh`
      10/10, fallback `VIRTIO_GPU=0` pulito, 6/6 boot stabili.
      Il display si parla in **diretta** (IPC per nome col driver, niente
      device FS): il cardo e' single-threaded e un driver che lo blocca
      mentre serve un cliente si deadlocka (idem i ring `CLI_*`, una per
      processo). Il font e' letto tutto in RAM (niente I/O FS mentre la
      console serve `/dev/console`).
- [x] **D4 — modeset e host-sync: chi comanda la risoluzione** (completata,
      ADR-0061): il **guest comanda** (`CONSOLE_SET_MODE`: la finestra
      dell'host segue la risoluzione scelta) e **l'host insiste** (config
      change MSI-X → `GPU_DISPLAY_CHANGED` → la console cede e si riadatta).
      Aggiunti: `SYS_DMA_FREE=62` (la DMA API puo' liberare: il buffer
      device si rialloca), scrollback + `Grid::resize` con riflow (il testo
      **sopravvive** al ri-adattamento), layout **centrato** (celle intere,
      resto diviso a meta': 1280x800 → 4 px sopra/sotto). Il ri-adattamento
      e' transazionale (buffer nuovo nello slot alternato, il vecchio si
      libera dopo il `PRESENT`). Il bound del device buffer si misura
      sull'**host** (`DMA_DEVICE_PAGES_MAX` 1024 → 8192 pagine = 32 MiB,
      copre 4K, con `DMA_SLOT_SPAN` a 32 MiB): la prova manuale con GTK ha
      mostrato che a 4 MiB il primo resize della finestra faceva fallire il
      riadattamento (1145/2040 pagine); oltre il bound la console rifiuta
      *prima* della syscall, spiegando, e tiene la risoluzione corrente.
      Il secondo giro della prova manuale ha trovato che dopo il resize lo
      schermo restava **nero fino al primo tasto**: il `PRESENT` trasferisce
      il buffer *com'è in quel momento* (appena azzerato), quindi chi
      ridisegna deve anche **flushare** — lezione "disegnare ≠ mostrare",
      con la guardia `GPU_DISPLAY_STATS` (PRESENT + FLUSH dopo l'ultimo
      PRESENT) verificata da t63. Vittoria conseguita: il **nuovo test t63**
      nella suite (usertests 59/59: modeset a 1920x1088 → griglia
      ricalcolata, testo conservato, oltre-bound rifiutato, refresh
      verificato, risoluzione ripristinata), gate invariato,
      `test-shell-all.sh` 10/10. La prova **manuale** con GTK (config
      change vero: resize della finestra) e' stata fatta in **tre giri**: il
      1° ha trovato il bound del device buffer a 4 MiB (→ §3bis), il 2° lo
      schermo nero fino al primo tasto (→ §3ter), il 3° ha **confermato**
      che il terminale si aggiorna **subito** e che il testo si conserva.
      D4 chiusa.
      **Prossimo**: console server con mirror seriale e routing POSIX
      stdout→device (l'hook `persona`), poi il desktop environment.
- [x] **D5 — display di default + login-gate** (completata, ADR-0062): il
      **terminale pixel e' la console 0** (`FB_WINDOW=auto` → `-vga none`
      quando si vuole un display grafico e il device virtio-gpu c'e': con la
      VGA presente QEMU apriva la finestra della console **morta** e il
      terminale restava senza finestra), il **login e' il gate** (3
      tentativi, la shell parte **solo** dopo l'autenticazione, uscita
      != 0 = accesso negato) e `init` lo **supervisiona come un getty**
      (`Service::Login` = 13, `OnDeath::LoginGate`: riavvio con backoff e
      tetto ai riavvii, i servizi invece si riavviano sempre). Il backspace
      ora cancella **in ogni campo** (prima solo nel campo mascherato:
      nel campo username lo schermo mostrava piu' caratteri di quanti ne
      restassero nel buffer — si autenticava una stringa diversa da
      quella mostrata) e il **mirror seriale e' byte-fedele** (il percorso
      raw usa `send_raw`: il driver UART espande il backspace in "BS SP
      BS" e la sequenza di cancellazione (3 byte) arrivava sul filo come
      7). Vittoria conseguita: `RUN_DISPLAY=gtk ./run.sh` mostra il
      terminale, un login fallito **non** apre la shell e l'utente trova
      un altro prompt, il gate resta invariato (6 righe, zero
      FAIL/PANIC/FAULT) e i **casi nuovi del terminale** (cursore che
      non salta in fondo al resize, eco del backspace) sono coperti dai
      **unit test host** di `libs/term` (fuori dal gate).
- [x] **D6 — sfondo immagine del terminale (layer 0)** (completata,
      ADR-0063): `/bg.bmp` (585x135, BITMAPV5 BGRA con alpha) e' uno
      **strato sotto il testo**, non un'immagine incollata sopra. Lo stack
      e' fondo di pagina `#0B0D14` (su **tutta** la superficie, margini
      della griglia compresi) → immagine centrata **composta con il suo
      alpha** (lo sfondo trasparente del BMP lascia il colore di pagina:
      la banda dell'immagine non si vede come rettangolo) → glifo blendato
      sul pixel vero. Una sola primitiva (`Pixel::blend_bgra_span`) serve i
      tre percorsi (fondo pieno, cella vuota, cella con carattere): il
      testo ricompone la cella e disegna sopra, senza ridisegnare lo
      schermo. Gli offset si ricalcolano all'avvio **e a ogni resize**
      (D4). Tre bug trovati sul framebuffer vero e coperti da unit test
      host: righe del BMP senza `* 4` (solo la riga 0 tornava),
      convenzione colore `0xRRGGBBAA` letta al contrario (fondo che
      accumulava verso il rosso), blend del glifo su `bg_color` invece del
      pixel di destinazione (alone nero). Vittoria: frame identico al BMP
      composto (0 pixel diversi su 78.975) e gate invariato (6 righe, zero
      FAIL/PANIC).
- [x] **D7 — redraw del terminale: danno e rect di trasferimento (T0/T1)**
      (completata, ADR-0066): ogni scrittura della console trasferiva la
      superficie intera (4 MB) al device; ora trasferisce **solo il
      rettangolo di danno** (`GPU_DISPLAY_FLUSH` porta `x,y,w,h` in pixel,
      `(0,0)` = full per compatibilita'). Il danno ha un unico punto di
      dichiarazione (`draw_cell_at`), si espande di 1 cella (sbordo glifo) e
      si clippa alla superficie; `flush_display` non fa IPC con danno vuoto,
      `flush_display_full` resta obbligatorio dopo `PRESENT`/resize (I4).
      T0 misura con `[console] stats:` ogni 64 flush. Risultato: tasto
      singolo ~424 KB → ~10 KB (`cyc/flush` ~6,5M → ~300–470K, ≈ −90%).
      **Bug trovato e corretto**: `TRANSFER_TO_HOST_2D` con `offset = 0`
      copiava la striscia in alto a sinistra in ogni rect fuori
      dall'origine; il driver ora manda `offset = y*stride + x*4` (semantica
      QEMU/Linux). A/B headless rect-vs-full al prompt di login: **0 pixel
      diversi** su 1280×800. Gate invariato (6 righe, zero
      FAIL/PANIC/FAULT).
- [x] **D7/bis — T2/T3: memoria della surface e composizione a banda**
      (completata, ADR-0066): T2 toglie il `volatile` per pixel (il
      framebuffer e' RAM normale, la coerenza e' il `FLUSH`), fill a parole
      (`u32`/`u64`) e `blend_row_bgra`; T3 precompone la **bg layer**
      (fondo di pagina + immagine, una volta sola) e il render copia una
      banda con `copy_from` disegnando solo l'inchiostro (`draw_ink`): il
      fill e il blend del BMP per cella spariscono. Le celle con bg
      colorato/trasparente restano sul percorso completo. Frame al login
      identico a T1 (**0 pixel diversi**); unit test host 45/45.
- [x] **D7/ter — T4: scroll a shift di pixel + bulk (hexdump)** (completata,
      ADR-0066): lo scroll sposta i pixel del framebuffer (`shift_rows_up`) e
      ridisegna solo l'ultima riga, invece di ricomporre tutte le celle; con
      bg non riga-invariante (wallpaper) o feed in blocco ricompone. `t64`
      confronta il CRC del frame dopo shift e dopo `CONSOLE_REPAINT` (uguali).
      Due bug trovati: `shift_rows_up` chiamato con `gh - cell_h` (due righe
      ferme) e glifo che sbordava nei margini (clip verticale alla cella).
      Bulk: feed > 256 B differisce render+flush ogni 8 write, `hexdump` legge
      e scrive a blocchi da 4000 B, mirror seriale con budget 256 KiB,
      scrollback `VecDeque`. `hexdump /bg.bmp` (5,2 MB): da ~38 min a **31 s**.
      Gate 6 righe, zero FAIL; `[usertests] 60/60`; unit test 48/48.
- [x] **Console — mirror seriale + routing stdout POSIX → `/dev/console`**
      (completata): il default stdout dei programmi POSIX (`civis::println!`
      → `print::flush` → hook `civis::persona` → `libr::stdio::route_out`)
      non finiva piu' nel vuoto: `route_out` aveva il ramo default
      (`STDIO[1] < 0`) a `false` e `print::flush` cadeva su
      `sys::write(CONSOLE_OUT)`, che nel kernel (`kernel/src/syscall/misc.rs`)
      scrive **solo sul seriale** — il terminale mostrava la shell (che
      scrive esplicitamente sul device) ma non l'output dei programmi
      (`runhello`). Fix in `flavours/posix/libr/src/stdio.rs`: il ramo default
      apre lazy `/dev/console` (fd cachato, 0 = non risolto) e scrive
      **device + mirror seriale** (stesso pattern dei writer nativi
      `console_write` di login/interpres). Le due meta' sono inscindibili: un
      `true` senza mirror fa perdere le righe PASS del gate (il gate legge il
      seriale). Fail-open: console non apribile → `false` → `print::flush`
      scrive il seriale come prima. Il redirect (`>`, `STDIO[1] >= 0`) resta
      file-only. Console, kernel, `porta` e shell nativa **intatti**.
      **Vittoria**: `runhello` dalla shell appare nel terminale **e** nel log
      seriale (nessun output perso); gate invariato (6 suite + shell nativa,
      `[posixtests] PASS 4/4` e `runhello: hello` ancora sul seriale);
      `scripts/test-shell-redirect.py` invariato. Fuori scope dichiarato: il
      sink PAL `std::io::stdout` (`write_console` → `SYS_WRITE`).
      Due bug latenti del terminale corretti (ADR-0086): t63 confrontava
      `non_empty` prima/dopo il modeset, ma crescendo la finestra riappare lo
      scrollback (le celle **aumentano**): ora la prova e' la coda del flusso
      (`Grid::text_crc_last`, `CONSOLE_STATE` con `w0` = limite); e
      l'`EXIT_NOTIFY` della console re-registrava a **ogni** morte di peer,
      deadlock con cardo quando moriva un client (ora solo per il peer FS).
- [x] **S3.2a — Shell nativa REPL minima + gestione utenti** (completata, 2026-10): programma interattivo
      **nativo** (meccanismo, niente POSIX) su `/dev/input/keyboard` +
      `/dev/console`. Comandi: `help`, `users`, `create-user <nome>`,
      `logout`/`exit`. Il token di sessione passa dal login alla shell via
      env (`VELORDO_SESSION`) e da li' ai programmi che lo chiedono: cosi'
      `create-user` (oggi creato ma non lanciato da nessuno) diventa un
      comando. `exit` esegue il logout se non ha altri padri (login ->
      shell -> exit -> login); solo quando sara' lanciata da un DE si
      aggiungera' il logout per chiudere la sessione del DE. La shell e'
      userspace (ring 3) e linka la std Velordo: niente obbligo di `no_std`.
      Identis-login spawna ora `sys/bin/interpres.bin` invece della shell POSIX.
      **Implementazione corrente** (`userland/interpres/src/main.rs`, ~640 righe):
        - **Prompt truecolor** con palette personalizzata (Electric Blue per
          user@hostname, Slate per orologio, Ice per default)
        - **Glifi Nerd Font**: ⚡ (HIGH VOLTAGE + USER), 🕐 (U+F520 CLOCK),
          ✓/✗ (status ultimo comando)
        - **Orologio in tempo reale** dal servizio Time (`TIME_NOW` IPC)
        - **Refresh token automatico**: su `R_TOKEN_INVALID` la shell richiede
          nuovamente credenziali senza perdere il contesto
        - **Input fluido**: `/dev/input/keyboard` con `recv_poll()` + futex
          wait (1 tick deadline) per evitare busy-wait; backspace con eco
          mascherata per password
        - **Autenticazione sicura**: BLAKE2s-256 calcolato in locale, la
          password non lascia mai il processo shell
      Vittoria: dalla console si crea un utente e l'utente nuovo si autentica
      con la sua password. File: `userland/interpres/` (nuovo),
      `userland/identis-login/` (modificato).

- [ ] **S3.2b — Valori e capability**: i comandi restituiscono
            valori/strutture (`File`, `Directory`, `Channel`, `Process`,
            `Socket`, `Device`), non solo byte. Se l'output non e' catturato
            in una variabile (`let f = ...`), il valore viene stampato
            serializzato. La shell tiene una tabella di handle in memoria.
      - **Trasporto dei dati strutturati** (ADR-0075 lo dichiara non-obiettivo
            finche' non c'e' il consumatore): il figlio restituisce record al
            parent sul canale di nascita, la shell li raccoglie e li lega a
            una variabile. Serve un formato che **trasporti davvero** il
            payload (nome + tipo + valore), un CRC di integrita', e un loop
            di attesa che distingua i tag da `EXIT_NOTIFY` (gia' fatto in
            `try_execute_external`). Il WIP di `feature/net_tool` aveva un
            abbozzo (`Value`, FNV-1a, `TAG_DATA`/`TAG_DONE`/`TAG_ERROR`,
            blob `[HEADER][RECORDS][DATA][CRC]`, record da 11 byte) mai
            collegato: `send_record` inviava solo la lunghezza. Vittoria
            dichiarata: `let A = exec("dns-resolve", "example.com")` produce
            un valore interrogabile nell'interprete, e la modalita' testuale
            resta identica quando la variabile non c'e'.
      - **S3.2c — Pipeline di valori**: operatori `|>`, `filter`, `map`,
            `each` che compongono valori (non byte attraverso parser).
            Esempio: `fs.list("/src") |> filter(.extension == "rs") |>
            map(fs.read) |> each(print)`.
      - **S3.2d — Interprete Rust-like**: `let`, `for`, `if`, blocchi,
            tipi basilari. Esempio:
            `let files = fs.list("/tmp"); for f in files { if f.size >
            1MiB { fs.remove(f) } }`.
      - **Std**: non e' necessario `no_std`. La shell e' userspace (ring 3),
            non un modulo kernel, quindi puo' linkare la **std Velordo**
            (target `x86_64-unknown-velordo`, S1.3/S2.x gią chiuse): `println`,
            `Vec`, `String`, `HashMap`, `std::fs` sopra cardo, argv/env,
            thread/futex. La convenzione `#![no_std]` vale per il kernel e
            per `libs/civis`, non per i binari userspace.
      - **Dipendenze aperte**: `build ./kernel` richiede la toolchain
            nativa (S2.5, aperta); `net.connect` richiede lo stack rete
            (stub, non previsto). Gli esempi `build` / `net.connect` sono
            illustrazione dell'interattivita', non requisiti di S3.2.

      Vittoria: S3.2a chiude il debito di `create-user` non lanciato da
      nessuno (Fase 3.1); S3.2b/S3.2c/S3.2d portano la shell verso la REPL
      tipizzata capability-oriented.

- [x] **S3.2b — Bucket eseguibili + diritti EXECUTE** (chiusa Fase 1, aperta Fase 2): la shell
      lancia programmi esterni cercandoli in bucket ArcaFS di tipo `bin`, non
      tramite PATH hardcodato. Tre sottofasi:

  - **[x] S3.2b-1 — Bit `RIGHTS_EXECUTE`** (Fase 1, completata): aggiungere
        il nuovo bit `RIGHTS_EXECUTE = 0x1000` (bit 12) alla bitmask dei diritti per-canale.
        Il bit e' controllato quando la shell tenta lo spawn di un binario da
        ArcaFS (prima dello `spawn_image`). Se il canale non ha EXECUTE per il
        bucket → `ERR_DENIED`. Modifiche:
        - `syscall-numbers/src/lib.rs`: nuovo cost `RIGHTS_EXECUTE = 0x1000`,
          opcode `R_RIGHTS_EXECUTE` (iniziale `0x26`, **spostato a `0x37` in
          S3.2b-4**: collideva con `R_OBJ_PUT`; payload
          `[bucket_len][bucket]\0[key_len][key]\0`), errore
          `ERR_DENIED = !0u64 - 12`
        - `libs/civis/src/lib.rs`: riesporta `RIGHTS_EXECUTE`, `R_RIGHTS_EXECUTE`, `ERR_DENIED`
        - `cardo/src/rights.rs`: `handle_rights_execute()` — verifica READ +
          EXECUTE per il canale, scrive reply nel response ring
        - `cardo/src/server.rs`: dispatch `R_RIGHTS_EXECUTE` →
          `handle_rights_execute()`
        Vittoria: la shell puo' verificare se un utente ha il permesso di
        eseguire un binario da ArcaFS. Zero nuove syscall, zero regressioni.

  - **[x] S3.2b-2 — Tipi di bucket + endpoint `BIN_LIST`** (Fase 2, completata): cardo
        distingue i bucket per tipo (`object`, `block`, `bin`) e fornisce un
        endpoint per elencare quelli eseguibili. Modifiche:
        - Tabella interna `bucket_types: BTreeMap<String, &'static str>` in cardo
          (popolata dal seed SYS_SEED: tutti i bucket con `.bin` nel path = "bin";
          **superato da S3.2b-4**: tabella esplicita, solo `usr` = `binary`)
        - Nuovo tag IPC `BIN_LIST` (0x41): nessun payload, w0=w1=0 → cardo
          filtra bucket tipo "bin" → scrive risposta nel response ring del client
          (nomi separati da `\n`)
        - Seed esistente: `vela`→object, `sys`→bin, `tst`→object (da SYS_SEED)
        Vittoria: la shell chiede a cardo "quali bucket sono eseguibili?" e
        riceve la lista. Zero variabili d'ambiente, zero PATH hardcodato.

  - **[x] S3.2b-3 — Shell integration** (Fase 3, completata): la shell esegue
        programmi esterni **direttamente** (senza comando `run`): se il comando
        non e' built-in (help, users, create-user, logout/exit), prova a
        eseguirlo come programma esterno. Modifiche:
        - `libs/civis/src/ipc.rs`: wrapper `bin_list()` → invia BIN_LIST a cardo,
          legge risposta dal response ring (nomi bucket separati da `\n`)
        - `userland/interpres/src/main.rs`: funzione `try_execute_external(program, args)`:
          1. Chiama `civis::ipc::bin_list()` per scoprire i bucket eseguibili
          2. Itera i bucket, cerca `<bucket>/<programma>` con `obj_get`
          3. Verifica EXECUTE con cardo (`R_RIGHTS_EXECUTE`) → `ERR_DENIED` = negato
          4. Se autorizzato: `spawn_image(&obj, &meta)` per eseguire il programma
        - `execute_command()`: branch `_` → `try_execute_external(cmd, args)`;
          se ritorna `false` → "Comando non trovato: X"
        - Importato `BIN_LIST` e `R_RIGHTS_EXECUTE` da civis nella shell
        Vittoria dichiarata per S3.2b-1/2/3: la shell puo' verificare i permessi di
        esecuzione (R_RIGHTS_EXECUTE), scoprire i bucket eseguibili (BIN_LIST) ed
        eseguire programmi esterni digitando direttamente il nome del programma. Gate:
        build verificata, zero regressioni.

  Vittoria dichiarata per S3.2b-1/2/3: la shell puo' verificare i permessi di
  esecuzione (R_RIGHTS_EXECUTE), scoprire i bucket eseguibili (BIN_LIST) ed
  eseguire programmi esterni digitando direttamente il nome del programma. Gate:
  build verificata, zero regressioni.

  - **[x] S3.2b-4 — Bucket `binary` piatti + `runhello` end-to-end** (chiusa,
        ADR-0064): il tipo `binary` e' un namespace **piatto** di soli
        eseguibili (niente sottocartelle, niente `PATH`). Solo `usr` e'
        `binary` (`runhello`, `arca`, `cuuser`, chiavi senza `.bin`);
        `sys`/`vela`/`tst` restano `object`. Fix del percorso completo:
        reply obbligatoria in `BIN_LIST` (la shell restava in
        `BlockedOnReply`), `bin_list` single-shot (niente doppio consumo),
        `RIGHTS_ALL = 0x1FFF` (include EXECUTE), `R_RIGHTS_EXECUTE = 0x37`
        (0x26 collideva con `R_OBJ_PUT`), un solo frame di risposta per op,
        payload EXECUTE col formato condiviso `arcafs::wire::obj_prefix`,
        shell che passa `argv` via `pack_args`. Vittoria: dalla shell nativa
        `runhello hello` stampa `runhello: hello`, il padre riceve l'exit e
        le op FS successive (`users`) restano funzionanti. Gate: 6 righe
        PASS, zero FAIL/PANIC.

- [ ] **Multi-engine + auto-mount dichiarativo** (ADR-0059 §6): oggi un
      solo `DiskEngine` globale e' legato al volume root, quindi un **secondo
      volume ArcaFS si monta ma e' uno stub non leggibile** (la directory
      vuota che sembrerebbe montata e' una promessa non mantenuta). Serve:
      (a) un engine per volume (la tabella dei mount tiene il suo), (b) il
      **probe** che legge il `mountpoint` dichiarato nel superblock v4 e
      monta il volume lì (ZFS-style: ogni volume dichiarato viene montato,
      con le guardie: superblock che verifica, path valido, niente
      collisione, la root mai, la policy esplicita vince), (c) la
      **discovery by-label** (USB: una chiavetta con la sua etichetta). E'
      il prerequisito del supporto USB.
- [x] **S3.3 — Hardening utenti** (debiti dichiarati in ADR-0058): (a)
      **proteggere il bucket `identis:config`** in cardo (path protetto ->
      solo il canale del servizio Identis: i channel id sono simmetrici,
      basta `service_lookup(Service::Identis)` + confronto `m.channel`) —
      **fatta** (ADR-0096): il dato e' `sys:identis`, writer unico Identis,
      **lettura** guardata (`policy::read_allowed`) e l'elenco lo serve
      `IDENTIS_LIST` (`nome:ruoli`, pull a 4 byte) invece del bucket;
      (b) ACL per utente sul bucket home `usr:<nome>` (grant runtime
      Identis -> cardo: "il canale Y e' la sessione di alice"); (c) token
      bearer -> **attestazione per pid/sessione** (ADR-0094, **fatta**):
      `SESS_AUTH_SET` 0xAF / `SESS_AUTH` 0xB7 (solo `System`), `0xAD`/`0xAE`
      ritirati; Identis lega il pid a un `VERIFY` riuscito e risolve per
      sessione (`SESS_AUTH` + ancestry), Custos risolve i ruoli via
      `IDENTIS_WHOAMI {w1 = pid}`; nessun segreto viaggia; (d) bucket home
      `usr:<nome>` (layout: chiave file vs dir emergente); (e) cifratura del
      bucket utente (rinviata). Restano aperte (b), (d), (e) e `su`/cambio
      utente; Vittoria di (c): nessuna identita' copiabile, il login/DE
      propagano un **nome** e la morte loro (o della sessione) la porta via.
      **(f) S3.3d — niente identita' in ambiente** (ADR-0095, **fatta**):
      `USER` sparisce da login/DE/shell, il prompt chiede il nome alla
      sessione (`civis::sess::auth`), il DE non ricorda piu' l'utente. `su`
      come shell annidata **valutato e scartato** (Le tre esigenze — scalare,
      seconda sessione, declassare — sono coperte da consenso per azione,
      tile-sessione e classe dell'immagine); la forma utile
      (`runas <utente> -- prog`, identita' per albero di processi) e'
      parcheggiata con i suoi trigger.
- [ ] **ArcaFS/object-store** (dopo T0/Fase 49): filesystem avanzato stile
      btrfs/zfs — snapshot, niente partizionamento, layout adattivo per tipo
      di device (hdd/ssd/emmc), raid avanzato, monitoring (SMART), COW su
      disco; hook futuro per distribuzione nativa (ceph/glusterfs-like).
      Sessione A0 completata: bozza in `arcafs.md` (modello, indice,
      formato, API, mapping, diritti, quota, tool, multi-device, swap,
      vector, logging §15) + piano OS-first P1–P5 (§13). P1/50 chiusa
      (orologio), P2/51 chiusa (vocabolario disco + dati S1/S2), P3/52 chiusa
      (durabilita': contratto + barriera + sensori), P4/53 chiusa (misura
      bulk: tabella costo-vs-dimensione in `13-performance.md`), P5/54 chiusa
       (integrita' + attrezzi: BLAKE2s, content_hash, `arca create`/`list`,
       `negotiate()`→arcafs stub, testsarca 8/8). A1+N0/55 chiusa
       (object store in-memory, mount MBR/GPT in partizione, `sys`
       seedato, init dual-mode + pinning FNV/BLAKE2s, testsarca 13/13).
       Prossimo: stesura di dettaglio + ADR per A2, poi 56.
       Vittoria: spec scritta + primo mount.
- [x] **56 (A2)** (completata: 56.1 versioni in RAM 21/21; 56.2a casa `arcafs/`
       + formato on-disk + allocatore + `R_ARCA_DEBUG` 27/27; 56.2b B+tree COW +
       commit shadow+flip su disco, backend unico 32/32; 56.2c recovery/orphan-GC
       + tabella snapshot persistente + sys-dal-volume all'avvio 33/33): COW +
       snapshot/clone + GC + rollback/retention persistenti. Packing S1/S2 e
       `R_OBJ_MGET` (se 53 lo chiede) restano rinviati (i marker dir non
       servono piu': 56.3, emergenti + set RAM).
       Vittoria conseguita: rollback vero (persistente, sopravvive al kill);
       retention log implementabile (sblocco 57).
- [x] **56.3 (namespace POSIX su ArcaFS)** (completata, ADR-0042):
  dir emergenti (esistono ⟺ chiavi col prefisso nel bucket `ns`) + set
  transient in RAM per le `mkdir` (`mkdir` mai su disco, `rmdir`
  mai-esistita = errore, vuote perse al restart); vista POSIX in
  `userland/cardo` via motore globale a uuid combaciante (`ArcaWith`,
  mai dati altrui); `scan_prefix` nel B+tree; `R_SYNC GROUP` = commit;
  suite 40/40 → 50/50.
  Vittoria conseguita: file/dir su volume ArcaFS + intatti dopo kill.
- [x] **57 (L1) logging** (chiusa, ADR-0039; L0 cancellato senza implementarlo:
      la ragione — ArcaFS non esisteva — e' estinta): `vestigia`
      (`Service::Vestigia` = 10, embedded boot-TCB, spawn parallelo a block prima
      di fs) RAM-first con `LOG_FLUSH` di init (handshake FS + backdate/re-key
      pre-Time + riversamento incrementale + dual-write), bucket per identita'
      (`peer_info`, mai dichiarato), `!idx` per la latest post-restart, seal
      via snapshot, client `libr::log` su anelli condivisi (cancello leggero,
      mai handshake FS), regola non-POSIX. testsarca 33→40 (registrato,
      append+latest own-bucket, 1024B, rifiuti, seal+delete, stats con
      flush-proof, bounce+rewarm).
      Vittoria conseguita: log persistenti nativi con retention via snapshot+GC.
- [x] **D8a Compositore del DE — crate `musivum`** (ADR-0087, completata 2026-11-23):
      crate `no_std` puro, zero dipendenze, testabile sull'host: `Rect` half-open,
      `Damage` (unione/bounding box), `Surface` BGRA, `Wallpaper` (fondo del DE,
      fetta in coordinate locali), `Window` (id/owner/rect/clip/backing/layer/z/
      visibile) e `Compositor` (composizione per livelli, `Backing::Direct` =
      pixel già nel buffer destinazione, `Owned` = blit con clip, degradazione
      sicura oltre `MAX_REMAINING`). Innesto in `userland/console`: una sola
      tile (`Layer::Tiles`, `Backing::Direct`, grande quanto lo schermo) che
      scrive direttamente nel device buffer; `Term.bg_layer` e `Term.damage`
      spariscono a favore del `wallpaper` e del danno del compositor.
      Pixel-identica: `build_bg_layer` ricostruisce il wallpaper una volta,
      T4 shift invariato, `test_uniform_bg` conservato. Host unit test
      (z-order, clipping ai bordi, unione del danno, finestra fuori schermo,
      `Direct` preserva i pixel) in `scripts/run-unit-tests.sh` (131 → 153 test).
      Zero nuove syscall, zero kernel change, zero driver change (grant DMA già
      chiuso a `Service::Console`). Verifica: gate `[gate] PASS` (6 suite +
      shell nativa 33/33, zero FAIL/PANIC/FAULT, zero `[munmap]`), t64
      (scroll vs repaint) verde, login frame identico.
      Vittoria conseguita: meccanismo di composizione isolato e testabile;
      `console` pixel-identica con una tile sola; pronto per D8b (protocollo
      `WIN_*` + `civis::win`).

- [x] **D8b Finestre del compositor — protocollo `WIN_*` e `civis::win`**
      (ADR-0088, completata 2026-11-23): tag `WIN_*` (0x94–0x9A, nessuna
      syscall nuova) e client nel meccanismo `civis::win`
      (`open`/`commit`/`set_rect`/`set_surface`/`raise`/`close`/`stats`,
      errori `WinError`). Il **server** (console) crea lo shm della superficie
      e lo mappa RO; il cliente lo mappa RW: le pagine sono le stesse, il
      compositor legge i pixel vivi. `WIN_OPEN` con un handle di tile → finestra
      in `Layer::TileGuests` clippata alla tile (handle inesistente = negato:
      la tile è una capability); apertura **non visibile** finché il primo
      `WIN_COMMIT` non mostra. La tile `Direct` viene **ridisegnata** su
      open/close (`Grid::mark_rect` + `repaint_tile_area`), quindi chiudere una
      finestra restituisce il frame **byte-identico** (verificato da t73).
      `EXIT_NOTIFY` chiude tutte le finestre del processo morto (leak shm
      impossibile per costruzione). Limite superficie = 64 frame shm (256 KiB),
      rifiutato prima della syscall. In D8b una sola tile (id `1`) e floating
      non implementato (0x96–0x98 rispondono `!0`; policy in D8f/D8g).
      Verifica: gate `[gate] PASS` (6 suite + shell nativa, **usertests 69/69**
      con t73, zero FAIL/PANIC/FAULT, zero `[munmap]`), unit host 154 (term 41,
      musivum 22, …). Vittoria conseguita: un processo disegna in una finestra
      senza syscall nuove e senza leak; t73 prova open→commit→close con CRC
      identico.

- [x] **D8c1 Sessioni di terminale — `littera` e l'endpoint di sessione**
      (ADR-0089, completata 2026-11-24): il testo esce dalla console e diventa
      **sessione**. `libs/littera` (nuovo crate `no_std`, zero dipendenze dal
      sistema) = `Session` (griglia `term::Grid`, decoder UTF-8, parser
      ESC/CSI, input, eco) + `Sessions` (tabella `MAX_SESSIONS = 8`, id
      stabile, focus, attestazioni per pid, attachment per canale); nessuna
      nozione di display. Lo **scroll** resta una decisione di entrambi: `put`
      ritorna `Step::NeedScroll`, chi disegna scrolla (modello + shift di
      pixel, T4) e richiama `put` con lo stesso codepoint, la sessione
      completa l'azione (`Newline`/`Home`/`WideWrap`).
      Endpoint di **sessione** con 15 tag (0x9B–0xA9, nessuna syscall nuova,
      `SERVICE_COUNT` resta 20) e capability = **mailbox** di una pagina shm
      (`libs/sess-proto`: OUT/IN da 2048 B), creata dal server e mappata RW dal
      cliente; client nel meccanismo `civis::sess` (`create`/`whoami`/
      `attach_default`/`bind`/`write`/`read`/`resize`/`echo`/`info`/`state`/
      `dump`/`close`/`stats`/`test_input`). **Attribuzione per pid**:
      `SESS_WHOAMI` risolve per `SYS_PEER_PID`, nessun handle allo spawn,
      nessun ambiente; `SESS_BIND` (DE, ≥ `ThirdParty`) lega un figlio
      appena nato; `EXIT_NOTIFY` purga binding e sessioni del morto (mai la 0)
      con `munmap` a pagina **prima** di `shm_destroy`.
      `/dev/console` diventa un **adattatore sulla sessione 0** (`DEV_WRITE` →
      `feed_session(0)`, `CONSOLE_*` → focus): il gate non cambia, il device
      non è un secondo canale di testo. `WIN_OPEN` con `w0 = 0` significa **"la
      tile della mia sessione"**, risolta per attestazione. Limiti dichiarati
      in D8c1: focus solo sulla 0 (le tile multiple sono D8e), `SESS_RESIZE`
      negato sulla sessione in focus (la misura la decide il display, D4),
      scrollback 1000 per la 0 e 256 per le nuove.
      Verifica: gate `[gate] PASS` (6 suite + shell nativa 33/33, **usertests
      70/70** con t74, zero FAIL/PANIC/FAULT, zero `[munmap]`), unit host 171
      (littera 14, sess-proto 3). Vittoria conseguita: N sessioni di terminale
      esistono e si servono per capability, il testo non passa più da cardo,
      zero modifiche al kernel e al resto del sistema.

- [x] **D8c2 Ritiro di `/dev/console` — il testo è una sessione** (ADR-0090,
      completata 2026-11-24): il device di testo **non esiste più**.
      Login, shell nativa, comandi, personalità POSIX e `t64` scrivono sulla
      **sessione**; cardo e `porta` escono dal percorso del testo.
      Decisioni nuove: la mailbox è dell'**attachment** (una per canale, non
      per sessione: con un buffer condiviso la write di un cliente può essere
      sovrascritta fra il suo "copia" e il "copia" del server — il percorso FS
      non aveva mai avuto il problema perché il ring è per processo); il
      **mirror seriale** è del server (la sessione in focus, formato nudo,
      1 MiB per sessione come rete di sicurezza — il budget *per comando* da
      256 KiB resta della shell, che è l'unica a sapere cos'è un comando); le
      write "solo schermo" non entrano nel mirror (`SESS_WRITE.w1`).
      `civis::sess::{out, out_screen}` sono il sink di stdout: sessione
      attestata (`SESS_WHOAMI`) → sessione 0 (`SESS_ATTACH_DEFAULT`) →
      seriale, con cache invalidata su restart della console.
      Ritiro **loud**: `DEV_CONSOLE` fuori dall'ABI (il numero non si riusa),
      `dev_type` senza `"console"`, niente `fs_register`, niente gestori
      `DEV_*`; `open("/dev/console")` → `ERR_NOTFOUND`, `write` sulla tastiera
      → `ERR` (frame comunque consumato). Il marker `[gate] boot: login-ready`
      sostituisce la stringa di UX nel contratto del gate (`run-tests.sh` +
      `shell_harness.py`). Sparisce la trappola ADR-0086 (ri-registrare il
      mount su `EXIT_NOTIFY` del peer FS).
      Verifica: gate `[gate] PASS` (6 suite + shell nativa 33/33, usertests
      70/70, unit host 171, zero FAIL/PANIC/FAULT, zero `[munmap]`) + tre
      asserzioni strutturali nuove (nessun sorgente cita il device, niente
      `DEV_CONSOLE`, `t64` ha girato davvero). Zero kernel, zero syscall,
      zero servizi.

- [x] **D8d I tasti sono della sessione — input come capability** (ADR-0091,
      completata 2026-11-24): la tastiera smette di essere un device.
      `porta` serve i byte con **`INPUT_READ`** (0x49: diretto, sincrono,
      payload nei **registri**, niente ring e niente cardo) a chi ha la
      **capability** — `INPUT_ATTACH` ora richiede classe ≥ `ThirdParty`, quindi
      `Untrusted` non legge i tasti di nessuno. `/dev/input/keyboard` si
      **ritira** (mount via, `DEV_KEYBOARD` fuori dall'ABI — il numero non si
      riusa, `dev_type("keyboard")` via); resta `/dev/kbd` (scancode raw), che
      è l'ingresso del driver. Il **focus owner** (la console in D8d, il DE in
      D8e) si sottoscrive, a ogni hint drena e spinge i byte nella coda della
      sessione in focus; il lettore si dichiara leggendo (`SESS_READ`) e viene
      svegliato dall'hint **`SESS_INPUT_EVENT`** (0xAA, coalescente: la coda è
      la verità). L'**eco** resta del lettore (login, `interpres`, shell POSIX
      sono editor di linea): `input::attach` spegne l'eco del modello e
      `SESS_ECHO` resta l'opt-in per un consumatore **senza** editor.
      `civis::input` non cambia forma (`attach`/`read`/`wait`/`wait_until`/
      `detach`): cambia dentro — sessione invece del device — e la shell POSIX
      perde `TERM_FD` (l'ultimo fd del vecchio percorso). Gli **hint non sono
      risposte**: `ipc::wait_reply` li mette nello stash invece di fallire con
      `UnexpectedMsg` (lezione E2, applicata al percorso sincrono).
      Verifica: gate `[gate] PASS` (6 suite + shell nativa 33/33, **usertests
      71/71** con t75, unit host 173, zero FAIL/PANIC/FAULT, zero `[munmap]`)
      + due asserzioni strutturali nuove (nessun sorgente cita il device,
      niente `DEV_KEYBOARD`). Vittoria conseguita: i tasti arrivano alla
      **sessione**, non al testo, e cardo è fuori anche dal percorso
      dell'input; il DE (D8e) ha già il ruolo che gli serve — è il focus owner.

- [x] **D8e2 `impluvium` — il DE esiste** (ADR-0092, seconda metà di D8e;
      completata 2026-11-24): il DE è un **processo** (`sys/bin/impluvium.bin`,
      spawmano da init dopo `porta`, supervisionato **per canale** — non
      registra un servizio, quindi `Service::Impluvium` non esiste e il
      **kernel resta intatto**). Possiede: l'**albero** delle tile
      (`libs/impluvium-tree`: `Leaf`/`Split{dir,ratio}`, **sezione aurea**
      `GOLDEN = 618` — la foglia che si splitta tiene il 61,8%, stile `dwindle`
      di Hyprland — con `MIN_TILE` e somma esatta dell'asse), il **layout**
      (`TILE_SET`/`TILE_COMMIT`), il **focus** e i **tasti**: si sottoscrive a
      `porta` (`INPUT_ATTACH`, è il focus owner) e inietta il resto con
      `SESS_INPUT` (mailbox sulla sessione in focus, `SESS_ATTACH`). Keybinding
      `Super`: `hjkl` = focus geometrico, `%`/`"` = split, `z` = zoom,
      `Shift+q` = chiudi. `porta` traccia `LWin`/`RWin` dal `KeyEvent` (che ha
      lo stato; `pc-keyboard 0.7` non ha i modificatori GUI) e prefissa i tasti
      con `INPUT_SUPER` (0x1C, stesso flusso = ordine garantito). Chrome: barra
      in `Layer::Overlay` (una finestra del DE, blocchi colorati, niente testo —
      titoli in D8f) che compare da due tile in su: con una tile il boot resta
      identico a D8d.
      Verifica: gate `[gate] PASS` (6 suite + shell nativa 33/33 — il login e la
      shell funzionano **coi tasti che passano dal DE** — usertests 71/71, CRC
      del frame di t64 identico, zero FAIL/PANIC/FAULT, zero `[munmap]`), unit
      host **183** (`impluvium-tree` 7: sezione aurea, contiguità, split
      annidato, focus `hjkl`, zoom, rimozione, minimo), e
      `./scripts/run-desktop-tests.sh` verde: `tileprobe` (server) + i keybinding
      digitati dal monitor (`split Col -> tile=2 focus=1`, `zoom on/off`,
      `focus 0 (h)`, `close 0 -> tile=1`). **Lo split avvia una shell vera**
      (`SESS_CREATE` → verifica+`obj_get` → `spawn_image` → `suspend` →
      `SESS_BIND` → `resume`, layout e focus prima dello spawn) e la morte della
      shell chiude la tile; l'**eco non va nel vuoto** (`queue_input` ecoa solo
      con un lettore dichiarato: niente più testo fantasma nelle tile senza
      programma). **Il confine fra le tile si vede** (D8e3): bordo di 2 px
      *dentro* il rect (griglia inset, due tile adiacenti fanno 4 px), scuro
      sulle tile inattive e **accento** su quella in focus — disegnato dalla
      console (rect e focus li ha già, nessun tag nuovo); la **barra è stata
      tolta** (mangiava una riga, il bordo fa meglio) e `t76` prova che il bordo
      segue il focus coi CRC di entrambe le tile. Con una tile sola o zoomata
      non c'è bordo. Restano: titoli in testo, puntatore/floating (D8f).

- [x] **D8e1 Tile nel server — N sessioni in N rettangoli** (ADR-0092, prima
      metà di D8e; completata 2026-11-24): la console disegna **N** sessioni.
      Una tile, nel server, e' `rect + sessione` (+ finestra `Direct` in
      `Layer::Tiles`); l'handle e' `sid + 1`. Protocollo
      `TILE_SET/COMMIT/INFO/DROP/CRC/SCREEN/SIZE` (0xB0–0xB6, ≥ `ThirdParty`):
      staging + commit (un render e un flush), `w = 0` = tile nascosta (lo
      zoom e' un layout), `TILE_CRC` per-tile (la prova "solo questa e'
      cambiata"). **Geometria per tile**: `Geom::for_rect` (celle intere nel
      rect, origine in coordinate schermo), `Geom::local`, `Pixel::view` — il
      clip per tile e' una **vista** della superficie, non un check in piu'
      nel percorso caldo. Render per tile, cursore solo nella tile in focus,
      shift T4 ristretto al rect. Con **una** tile il server si adatta da solo
      al modeset (gate invariato); con N manda `TILE_SCREEN` al DE.
      Verifica: **CRC del frame identico** a prima del refactor
      (`0xe8264257`, 4 096 000 byte, 735 celle — t64), gate `[gate] PASS` (6
      suite + shell nativa 33/33, usertests 71/71, zero FAIL/PANIC/FAULT, zero
      `[munmap]`), unit host 176, e `./scripts/run-desktop-tests.sh`
      (`desktop=1`, `tileprobe` in `usr`): due tile affiancate, la prima non
      cambia di un pixel mentre la seconda scrive, zoom/unzoom, focus,
      `TILE_DROP`. **Trappola trovata dal probe**: `feed_session` rendeva solo
      se la sessione era in focus — il sesto punto del "render e' una griglia".
      Prossima: **D8e2** (`impluvium`: albero a sezione aurea, tastiera al DE,
      keybinding Super, spawn per foglia, chrome overlay).

- [x] **D8f Il login è il capo della sessione** (ADR-0089/0092, D8f):
      `identis-login` non è più un lanciatore one-shot: dopo l'autenticazione
      scrive il token nella sessione 0 (`SESS_TOKEN_SET`, solo `System`), spawna
      `impluvium` dentro la sessione (solo `USER` in env, token nel server), e
      resta vivo in `recv` aspettando la morte del DE = fine sessione; allora
      azzera il token della 0 ed esce 0. `init` supervisiona il login con
      `OnDeath::LoginGate` aggiornato: **uscita 0 = sessione conclusa → prompt
      subito** (contatore fallimenti azzerato); **uscita != 0 = accesso negato
      → backoff e tetto ai riavvii**. Il DE (ora un processo dell'utente, non un
      servizio di boot) crea la shell della tile 0 (`spawn_shell(0)` con
      `USER`) e, per ogni split, copia il token (`SESS_TOKEN` → `SESS_TOKEN_SET`)
      sulla sessione nuova prima di spawnare, così `users`/`create-user`
      funzionano in ogni tile. Zero cambiamenti al kernel.
      Verifica: gate `[gate] PASS` (6 suite + shell nativa 33/33, usertests
      71/71, zero FAIL/PANIC/FAULT, zero `[munmap]`), `./scripts/run-desktop-tests.sh`
      verde (login via monitor, poi keybinding del DE), e `interpres`/`users`/
      `create-user` che leggono il token dal server (`SESS_TOKEN`) con
      `t74`/`t75` verdi. `VELORDO_SESSION` non esiste più.

- [x] **S3.4a/b Diritti ereditari all'avvio** (ADR-0093, completata
      2026-11-25): un figlio **non ha più diritti del padre**. Kernel:
      `SpawnMeta` 56→64 B con `rights` packed (floor di classe bit 0..8,
      maschera ops bit 8..40, `0` = eredita), `class_floor`/`ops_ceiling` nel
      PCB, `create_user` con `floor = max(padre, richiesto)` / `ops = padre &
      richiesta` e rifiuto se `floor ≤ class(immagine) ≤ classe_del_padre`,
      `exec` che **conserva** floor e ops (monotonia), `spawn_copy`/`thread`
      che li copiano esplicitamente, `SYS_PEER_INFO` con i diritti packed in
      `r10`. Cardo: `ceiling_for = policy & peer_info_ops` (fail-closed su
      `0`). Shell nativa: floor `ThirdParty` ai figli (un `Untrusted` è
      rifiutato dal kernel, un `exec` verso `System` non eleva).
      Verifica: `t77` nel gate (7 punti: spawn/exec nudi, fork+exec, thread,
      spawn per nome, attenuazione annidata, init invariato) → `usertests
      72/72`; `t67`/`t68` adattati (non possono più spawnare `System` da
      `tst`: provano il rifiuto); **hardening**: `SYS_TRUST_IMAGE` e
      `SYS_SPAWN` per nome chiedono anche la classe `System`, e
      fork/thread copiano `image_class` dal padre. Probe `usr/bin/floorprobe`
      e `usr/bin/floorposix` fuori gate (`scripts/run-rights-tests.sh`:
      `Untrusted`/`System` rifutati, `ThirdParty` ammesso, anche dalla
      personalità POSIX). **Subtree ereditario**: cardo tiene `pid → subtree`
      e all'handshake risale i padri (`ps_info.parent`) per ereditare il
      prefisso di path; `subtreehelper`+`subtreechild` in `t77` (dentro `tmp`
      sì, fuori no). Gate: `[gate] PASS`, zero FAIL/PANIC/FAULT.
      **Trappola**: ogni via di creazione (`create_user`, `exec_current`,
      `create_spawn_copy`, `create_thread`) va bonificata, o il default
      permissivo riapre la falla senza errori di compilazione.

- [x] **58 Personalità POSIX separata** (58.1–58.6, ADR-0041): meccanismo
      neutro in `libs/civis` (ex `libs/libr`), personalità in
      `flavours/posix/{libr,server,shell,cli,tests}`. 58.1 (docs/ADR), 58.2
      (rename `libr`→`civis`), 58.3 (estrazione crate + inversione hook
      `entry!`/`route_out`/redir-magic), 58.4 (spostamento package in
      `flavours/posix/{server,shell,cli}`, output in `flavours/posix/build`),
      58.5 (suite `userposixtests` in `flavours/posix/tests`, gate
      `[posixtests] 4/4`, usertests 54/54) e 58.6 (chiusura docs) chiusi.
       Vittoria: `rg "posix::" libs/civis/src` = zero; una seconda personalità
       riusa `civis` invariato.
- [x] **Root su volume (Fase 2: C/A/D1/D2/E)** (chiusa, ADR-0043): ArcaFS
      come `/` scelto per UUID (`root=UUID=`, terzo drive sempre attaccato),
      ramfs solo su `/tmp`, `/fat` montato per dati (niente fallback).
      C: seed build-time (volume 32MiB, 90 voci, fail-loud; derivate MBR/GPT
      adeguate). A: mount root catch-all (`target ""`, `/dev` escluso),
      motore legato al volume root, parità errori IsDir/Exists su Arca.
      D1: init carica i servizi per object_id (bucket `vela` = driver per
      `io_ranges`, `sys` = servizi, `usr` reserved; tree `/bin`, `/bin/posix`,
      `/usr/bin`; PATH `/usr/bin:/bin`), fallback FAT rimosso. D2: suite via
      oggetti `tst`, helper via path `/test` (dogfood VFS). E: shell suite
      verde (harness col drive root + overlay arca per `--jobs`), testsarca
      50/50 pieni (drive GPT per 12-13, 22-32 su `sdc` root in bucket isolati,
      41-50 su mount root esplicito; parser MBR fuori dal gate, vedi
      `11-testing.md`).
      Vittoria conseguita: gate 5/5+7/7+50/50+4/4+54/54 + shell 10/10, zero
      fallback FAT in init e nella shell.
- [x] **59 (A3 quota + subvolumi)** (chiusa, ADR-0044): subvolume = bucket
       con budget blocchi dati (`quota_blocks`, 0 = illimitato; `used`
       misurato esatto: catene overflow distinte di tutte le versioni +
       pinnati snapshot anche a nome cancellato; nodi indice/inline/meta
       fuori quota per disegno); enforcement pre-allocazione su put/patch/
       rollback/clone (`ERR_NOSPC` → `Error::NoSpace` → ENOSPC); tabella
       nella foglia meta (`quota/<bucket>`, persiste via meta+commit);
       sub-op `QUOTA_SET`/`QUOTA_GET` su `R_ARCA_DEBUG` (solo motore disco);
       testsarca 50→54 (over-budget tipizzato, indipendenza, persistenza
       dopo bounce, used con snapshot/delete) + unit host su `MemStore`.
       Vittoria conseguita: quota che scatta davvero + gate invariato.
- [ ] **59+ (A4–A8, V1, B1)** (dopo A3, come da `arcafs.md` §13): ABAC
       engine, device-awareness, RAID, tool completo, rete; servizio
       vettoriale e backend VM/block fuori dal FS, mai dentro.
       Vittoria: una fase alla volta, ciascuna col suo gate.
- [x] **S0 survey self-hosting** (chiusa, ADR-0045): strategia cross-build
       su host + ultimo miglio nativo; nodo thread deciso con dati (rustc
       spawna 32 thread anche per hello → S-T prerequisito duro, tcc gira
       senza); linker = rust-lld dal sysroot, tcc come `cc` di bootstrap;
       gap PAL in tabella (MUST: rename, chdir/getcwd, symlink, chmod,
       thread/TLS/futex; DEFER: net, backtrace, dynamic-lib); sizing
       (hello ~85 MB RSS, sysroot ~200–400 MB → volumi/RAM da crescere).
       Prossimo: S1 (MUST senza thread + PAL single-thread).
- [x] **S1.3 PAL std Velordo + hello nativo** (chiusa, ADR-0047):
       `target_os = "velordo"` (`singlethread`, liste `no_threads`),
       alloc bump su sbrk, console su SYS_WRITE, Instant su ticks, RDRAND,
       `_start`+`lang_start`, sysroot assemblato (rlib+rmeta), hello std
       (println/Vec/Mutex/HashMap/Instant) verde via test-shell-std.py
       (6/6, fuori gate default con SKIP). Rinviati a S2: thread/fs/net/
       SystemTime/test-harness, `singlethread = false`.
       Vittoria conseguita: std gira nativo. Prossimo: S2 (sysroot nativo
       + rustc).
- [x] **Bonifica POSIX negli interni + ADR-0048 scope S2** (chiusa):
       `SYS_FORK`→`SYS_SPAWN_COPY` (45), `O_*`→`OPEN_*`,
       `SEEK_*`→`SEEK_START/CURRENT/END`, maniglie `CONSOLE_OUT/ERR`
       (numeri 1/2 invariati), `OsStr` proprio, costanti FS morte (3-7)
       eliminate; wrapper `fork()` resta nel flavour. Principio ADR-0048:
       niente POSIX dentro (solo personalita'), gate `rg` verificabili.
       Survey+L0+L1: strada A percorribile (Os::Other by-design, std
       compila + 1 riga build.rs, arm foglia per-crate, linker nostro con
       trigger, due target, panic abort, pipe riusata). Vittoria S2:
       rustc nativo che ricompila un programma sostanzioso. Prossimo:
       S2.0 (argv/env).
- [x] **S2.0 argv+env PAL** (chiusa): `sys/args` + `sys/env` (modello
       hermit, `OsStringExt` nostro) + `sys/paths` (getcwd/chdir veri su
       S1.1, temp `/tmp`; exe/home unsupported) + envp derivato in
       `pal::init`; `_start` naked (fix: il prologo falsava RSP con
       argc>0). Kernel/shell invariati. test-shell-std.py 6→10
       (argv/env/set_var/cwd), fuori gate con SKIP. Prossimo: S2.1
       (mmap/munmap/mprotect + free).
- [x] **S2.1 allocatore segregated-fit** (chiusa): `libs/valloc` (no_std,
       Provider astratto) + `tools/alloc-fuzz` (differenziale host:
       81k op single+8-thread, zero leak/corruzioni); classi O(1),
       slab a classe pura con ritorno munmap, large diretti, spinlock,
       stats; PAL via COPY_MAP + `alloc_stats`. Kernel invariato
       (file-backed rinviato a S2.4). test-shell-std.py 10→13
       (churn/overalign/stats). Prossimo: S2.2 (`std::fs`).
- [x] **S2.2 `std::fs` sopra cardo** (chiusa): `libs/vfscli` condivisa
       (estratto `civis`, commit checkpoint + gate) + PAL `sys/fs`
       (sagoma hermit, provider raw, honest-Err); generatore numeri ABI
       in `apply.py` (zero duplicati) + VA in `syscall-numbers`;
       test-shell-std.py 13→17 (fs roundtrip/len/readdir su `/tmp`).
       set_readonly no-op (firma () di std).
- [x] **S2.3 thread + sync + TLS** (chiusa): PAL `sys/thread` (TCB in cima
       allo stack, entry naked + jmp, join su futex, Dekker al detach,
       sleep/yield su deadline, parallelism=1) + `sys/sync/futex`
       (Mutex/RwLock/Condvar/Once/Parker gratis) + TLS a chiavi modello
       xous (tabella via RSP, registro 32 slot, dtor dal trampolino) +
       target `singlethread=false`; `Command` slitta in S2.4 (vuole IPC).
       test-shell-std.py 17→24 (sum=1000, condvar, once, tls main/child).
- [x] **S2.4 process/`Command` + pipe** (chiusa): `sys::pipe` (riuso
       `vfscli`, `std::io::pipe` stabile; TEST_POLICY per i diritti
       Fase 45) + `sys::process` (fork+exec, wait EXIT_NOTIFY, `output()`
       con capture, stdin echo) + stdio fd-override (`VELORDO_FD*`) +
       lock pipe globale. Lezioni: run_out vs run lunghi (run_until su
       DONE); notify solo al leader (wait non-leader muto); no setenv nel
       figlio (append env nel blocco). `net` resta stub (deciso).
       test-shell-std.py 24→30. Prossimo: S2.5 (staticone + linker).
- [x] **S-T thread kernel 1:1 + TLS + futex** (chiusa, ADR-0046): thread =
       PCB con gruppo (cr3/canali/fd/heap/VMA condivisi col leader, stack/
       TSS/FS/coda propri); pool 32→128 (bitmask u128, TSS pool, VMA 64);
       FSGSBASE per TLS user (`+fsgsbase` in run.sh); futex WAIT/WAKE +
       deadline a tick (walk presenza con bit U, sweep in on_tick);
       lifecycle di gruppo (kill/suspend/resume/exec/fork) + IPC di gruppo
       (sender leader, wake preciso per waiting_req); suite `threadtest`
       11/11 (create/stack/TLS/joins/timeout/wake/IPC/fd/stress-32).
       Vittoria conseguita: programmi multithread nativi + gate invariato.
       Prossimo: S1.
- [ ] **S2.5 rustc nativo** (PAUSA — lavoro spostato su shell nativa): S2.5a spike+decisioni
       (ADR-0048: staticone Cranelift, target singolo, scala graduata) e
       S2.5b FPU eager (ADR-0049, threadtest 12/12) chiuse; S2.5c layout VA
       (stack +512M, FS +1T, MAX_PAGES 64K, W+X a coppie) + exec streaming
       (niente staging in heap; fix: PCB cr3 aggiornato, reclamo col vecchio
       corrompeva l'allocator) chiusa, gate 6/6; staticone cross-compilato
       (99 MB static-PIE, `--version`+hello ok). S2.5d spawn streaming
       (SPAWN_IMAGE_MAX 128 MiB, BIGSTACK 8 MiB) + run in guest chiusa:
       staticone gira (Usage + driver thread, exit puliti), sysroot da
       risolvere; fix `is_user_range` al leader, `panic_output` visibile,
       RDRAND-fallback; mistero `table[1]=3` risolto (lock stdio →
       `current_id()` pre-init: mai println prima di `init.init()`).
       S2.5e spawn argv (`SpawnMeta` 56 B, layout dual-base via direct map)
       + `--version` in guest (`rustc 1.100.0-nightly`, exit 0) chiusa,
        gate 6/6 (60/60 testsarca con range + prefix-overwrite + append
        test). S2.5f/F0 range read
       ArcaFS chiusa (cursore LRU, invalidazione su mutazione; append
       guest-side O(n^2) documentato: file grandi solo da seed host).
       S2.5f/F1 staticone su ArcaFS CHIUSA: payload `tool/rustc.bin` nel
       bucket `ns` (seed condizionale `RUN_S25=1`, volume 384 MiB), s25fuse
       legge a slice da 4 KiB via range read F0 e spawna — 100 135 752 B in
       ~47.5 s (~2.1 MB/s), `--version` exit 0, FAT fuori dal percorso.
       Misura: il tetto e' il round trip seriale (1 IPC a cardo per slice da
       4 KiB + 19 IPC DMA per blocco da 64 KiB, `DISK_MAX_SECTORS` = 7), non
       ArcaFS → candidato W7 (DMA multi-pagina + payload piu' grandi).
        Prossimo: F2 (mini-sysroot: rlib/rmeta in `/usr/lib/velordo` +
       compilazione `--emit=obj` in guest) poi sonda `rust-lld` host per
       il link (se regge si evita il linker proprio di ADR-0048).
- [x] **S2.5w scrittura ArcaFS** (extent variabili + cache cardo + epoche
      minime; prima di S2.5f/F1: il write path O(n^2) non regge sysroot e
      output rustc in guest): W1 L0-lite + invariante immutabilita' CHIUSA
      (stat-vs-get in `ns_write` con merge esplicito nel prefix-overwrite,
      `ov_write` con link all'indietro; baseline op-count host 68K→50K op
      (-26%), bound regressione in test; quota-skip non serve: `quota_check`
      salta gia' il walk a bucket senza quota; test58 prefix-overwrite,
      gate 6/6); W2 extent dinamici CHIUSA (ADR-0050: PrimRec kind EXTENT
      12 inline + nodi MAP in catena all'indietro, kind PACKED riservato,
      ARCA_VERSION 2; write a granularita' blocco con condivisione +
      liveness al trim/delete in batch; migrazione legacy al primo write;
      alloc_run con affinita' ultimo-run; host 24/24 con opcount lineare
      2 MiB ~33K op + FakeVol fedele al volume; quota_blocks_for con MAP
      oltre inline; XSTATS via ARCA_DEBUG; test59 append 512K bound ~1100
      tick; retry throttled ring cardo→block contro backpressure burst;
      bug trovati: riuso nodi MAP in avanti insano, double-free su drop
      multipli, seqs_of cieca ai buchi pinnati, fresh-truncate perso nel
      ramo Ext, stima quota; gate 6/6); W3 cache in cardo CHIUSA (ADR-0051:
      write-through a un livello nel `VolumeStore`, classi dal tipo nodo,
      MFU 2-bit + LRU, cap da `SYS_MEMINFO`, evict-on-free, hit/reads in
      XSTATS: hit 99.8% in gate, test59 1100→~850 tick; niente readahead
      sincrono (beneficio zero); stack hash in heap + firewall dopo caccia
      con `-Z emit-stack-sizes`; gate 6/6); W4 epoche minime CHIUSA
      (ADR-0052: due contratti — fd-write a epoca con close/SYNC/soglia
      256K/eta' 500 tick, API senza fd sincrona; epoca GLOBALE per volume,
      non per-fd: un commit salva tutte le write dirty insieme; crash =
      ultimo commit durevole, epoca aperta persa in blocco, orfani
      recuperati dalla GC al bind; choke unico `commit_or` con invariante
      commit⟹pulita; test60 kill-mid recovery: B/C durevoli, A persa,
      allocatore sano; fix test: rimontare /arca esplicito dopo il bounce —
      il root mount catch-all falsa la chiave `arca/...`; diagnostica
      `reachable=` sul fallimento GC; gate 6/6); W5 packing sub-blocco
      stesso-bucket (chiusa, ADR-0053: tipo nodo PACKED, header
      `[used:u16][refs:u16][blen:u8][bucket]`, bump-alloc per bucket con
      `pack_cur` ricostruito al bind, free eager per refcount + sweep GC al
      bind; oltre il blocco -> extent, solo verso l'alto; misura spazio
      sysroot via XSTATS esteso); W6 blocchi 64 KiB e rimozione cap 16 MiB
      (chiusa, ADR-0054: `ARCA_BLOCK_SIZE` 65536, `ARCA_VERSION` 3, nessun
      cap oggetto, bound `EXT_BLOCKS_MAX` blocchi ~17 GiB, rimosso rifiuto
      `EXT_BLOCKS_MAX` da `ext_entries`; test62 file grande 512 KiB).
      Vittoria: gate 6/6 a ogni sottofase (62/62 testsarca) +
      append 512K bound sotto gate (test59 <6000 tick su QEMU/PIO; opcount
      host su 512 oggetti da 4 KiB) + N file piccoli in M<N blocchi dati.
- [x] **S2.5w/P4 follow-up — write-path ArcaFS (Fase 0/1)** (chiusa,
      2026-10): strumentazione `ARCA_SUB_IO_STATS` + righe `[bench-io]` per
      attribuire il costo (nodi, free, header-ext, IPC/settori); free a UN
      settore (non piu' 64 KiB) e header-ext di free/GC persistita al commit
      (gli alloc restano sincroni per non corrompere la catena freelist dopo
      crash). Su KVM, 1M POSIX hot `153.65G -> 130.75G` (-14.9%, IPC
      `89.167 -> 69.364`, settori `574.108 -> 440.836`), cold
      `156.38G -> 138.25G` (-11.6%), nativo 1M `166.87G -> 129.62G`
      (-22.3%); gate 6/6 e `append512` `6571 -> 5697` tick (bound 6000).
      Il 4K non mostra guadagno (dominato dai nodi; da rimisurare con
      `RUNS=3`). Restano W7 (DMA multi-pagina / payload piu' grandi) e
      write-back a epoche. Dettagli e caveat in `13-performance.md`.

- [x] **Rete N1 — virtio-net + IPv6/NDP/ICMPv6 (ping6)** (completata,
      ADR-0068/0069): stack in userspace — `libs/net` core `no_std` 100% safe
      (Ethernet/IPv6/ICMPv6/NDP, SLAAC, RA guard, neighbor cache, IID
      randomizzato, no DAD; 4 unit test host), `userland/netdev` driver
      virtio-net (1 RX + 1 TX, 64 descrittori, 2048 B, no offload, MSI-X,
      ring condiviso via shm), `userland/net` servizio (attach, poll, SLAAC,
      ping6). Kernel: `Service::Net=14`/`NetDev=15`, `MSI_VECTOR_NET=0x51`,
      finestra MMIO per servizio, grant DMA per NetDev. Test
      `scripts/run-net-tests.sh` (fuori dal gate, `passt`): indirizzo
      `2a01:e11:2430:7af0:...`, RA da `fe80::3a07:16ff:fe2c:71ea`, **echo
      reply**. Gate invariato (6 righe, zero FAIL).
- [x] **Rete N2 — UDP + endpoint a capability + ring** (completata,
      ADR-0068/0069): `libs/net` core UDP (header, parse/write, checksum su
      pseudo-header IPv6 obbligatorio), `Ipv6Addr::LOOPBACK`/`is_loopback`,
      `FrameSink::deliver()` per consegna locale, `Net::send_udp()`.
      `userland/net` servizio: endpoint table (max 8), `NET_EP_OPEN/TX/CLOSE/
      STATS` (tag `0x6F`/`0x73`/`0x81`/`0x82`), shm ring SPSC per endpoint
      (RX service→client, TX client→service), policy `sys:net.conf`
      (fail-closed, porta ben nota solo se configurata), `EXIT_NOTIFY`
      cleanup. `userland/netecho`: server echo UDP su porta 7 (spawn solo
      `net=1`). `testland/netudp`: probe ephemeral→`::1:7` con validazione
      echo. Test `scripts/run-net-tests.sh` (fuori dal gate, `passt`): richiede
      sia `[net] echo reply` (N1) sia `[netudp] risultato: PASS` (N2).
      Costanti: `NET_EP_RING_SLOTS=16`, `NET_EP_SLOT_SIZE=2048`,
      `NET_PROTO_UDP=17`, `NET_ECHO_PORT=7`.
- [x] **Rete N3 — TCP minimale, API stream a capability** (completata,
      ADR-0068/0069): `libs/net` core TCP (header 20 byte, parse/write,
      checksum su pseudo-header IPv6, flag SYN/ACK/FIN/RST), `NEXT_TCP=6`,
      dispatch `on_frame` per `NEXT_TCP`, `Net::send_tcp()`. `userland/net`:
      endpoint TCP (LISTEN/CONNECT), stati TCP semplificati, consegna locale
      di segmenti TCP nel ring RX del destinatario, invio remoto diretto
      (frame Ethernet+IPv6+TCP costruito dal servizio). `userland/netecho`:
      endpoint UDP porta 7 + TCP LISTEN porta 8, handshake SYN→SYN+ACK.
      `testland/net3`: probe TCP endpoint→`::1:8`, validazione invio SYN
      accettato dal servizio. Test `scripts/run-net-tests.sh` richiede
      anche `[net3] risultato: PASS`. Gate invariato (6 righe, zero FAIL);
      unit test host 63/63 (+6 TCP).
- [x] **Rete N4 — Traduttore IPv4 SIIT/NAT64** (completata, ADR-0068/0069):
      `libs/net/src/siit.rs` (core puro: parsing header IPv4, scrittura
      header UDP/TCP su IPv4 con checksum su pseudo-header IPv4, conversione
      indirizzi IPv6↔IPv4 SIIT `64:ff9b::/96`, 5 unit test host).
      `userland/siit`: servizio traduttore (`Service::Siit` slot 16),
      endpoint UDP porta 30000 per risposte, tabella NAPT bounded (max 16
      connessioni), API `SIIT_EP_OPEN/TX/CLOSE` (tag `0x84`/`0x85`/`0x86`).
      `testland/net4`: probe UDP verso indirizzo IPv4 in formato SIIT,
      valida accettazione da `siit`. Test `scripts/run-net-tests.sh`
      richiede anche `[net4] risultato: PASS`. Gate invariato (6 righe,
      zero FAIL); unit test host 68/68 (+5 SIIT).
      Kernel: `Service::Siit = 16`, `SERVICE_COUNT = 17`. Il kernel resta
      neutro: il traduttore è un servizio userspace, nessuna syscall di rete
      aggiunta.
- [x] **Rete N5 — Resolver DNS plain** (completata, ADR-0068/0069):
      `libs/net/src/dns.rs` (core puro: header RFC 1035, encode/decode nome,
      query, record A/AAAA, compressione puntatori, 4 unit test host).
      `userland/dns`: servizio risolutore (`Service::Dns` slot 17), endpoint
      UDP porta 53, tabella statica N5 (`example.com` → `93.184.216.34`,
      `ipv6.example.com` → `2001:db8::1`), NXDOMAIN per i nomi assenti,
      API `DNS_EP_OPEN/TX/CLOSE/STATS` (tag `0x87`/`0x88`/`0x89`/`0x8A`).
      `testland/dns` (bin `dnsprobe`): probe UDP, query A per `example.com`
      e validazione di `93.184.216.34`. Test `scripts/run-net-tests.sh`
      richiede anche `[dns] risultato: PASS`. Gate invariato (6 righe,
      zero FAIL); unit test host 72/72 (+4 DNS).
      Kernel: `Service::Dns = 17`, `SERVICE_COUNT = 18`. Il kernel resta
      neutro: nessuna syscall DNS, tutto in userspace sopra `net`.
- [x] **Rete N6.0 — Inoltro upstream DNS plain UDP** (completata,
      ADR-0068/0069): primo pezzo di N6, nella forma che avrà il DoT.
      Semantica: tabella statica N5 sempre vincente; nome fuori tabella +
      upstream configurato → inoltro; upstream muto/invalido → SERVFAIL
      (mai NXDOMAIN silenzioso); config assente/invalida → N5 puro.
      Config `sys:dns.conf` (`upstream = auto|<ipv6>`, `port`,
      `mode = plain|dot|off`, `timeout_ms`; `mode = dot` riconosciuta e per
      ora degradata a statica con log). `upstream = auto` risolve il default
      router col nuovo tag IPC `NET_ADDR` (0x8B, selettore link-local/
      global/router, 16 byte in due parole). Trasporto: endpoint UDP
      effimero, single-flight, attesa bloccante con deadline, `txid`
      rimappato e validazione su sorgente/`QR`/id. `Ipv6Addr::parse`
      (RFC 4291) con 2 unit test host. Fix NDP: la cache dei vicini non si
      butta più a 30 s ma diventa **STALE** (MAC usabile) con NS di verifica
      ogni secondo e scarto dopo 3 senza risposta; le NA senza opzione
      target-LL (passt) confermano col MAC Ethernet sorgente. Test:
      `dnsprobe` fa due fasi (`example.com` statica + `upstream.test` →
      `198.51.100.7`); `run-net-tests.sh` avvia un responder DNS Python su
      `[::]:5353` e richiede `[dns] upstream: PASS` (fuori dal gate; il
      seed di `sys:dns.conf` è gated su `NET_DNS_UPSTREAM_PORT`). Gate
      invariato (6 righe, zero FAIL); unit test host 75/75 (+2 parse,
      +1 NDP stale). Kernel invariato.
- [x] **Rete N6.1 — TCP reale (client + listener)** (completata,
      ADR-0068/0069): macchina a stati pura in `libs/net/src/tcp/conn.rs`
      (10 stati, `data_base`, finestra 2–4 segmenti, go-back-N su RTO
      1s→2s→4s max 3, FIN/RST/TIME_WAIT, ricezione solo in-order), wiring nel
      layer `Net` (tabella di 16 connessioni identificata da **id**, `NEXT_TCP`
      → `on_segment`, `tcp_poll`, loopback nel core, RST su porta sconosciuta),
      listener con backlog 4 e figli (`EV_ACCEPT = 5` con
      `[ep_id:2][ring_id:4]`), `netecho` riscritto (niente più SYN+ACK
      applicativo), `net3` che valida handshake **ed** eco end-to-end,
      `testland/nettcp` (query DNS over TCP su rete reale, opzionale: passt
      non inoltra TCP al loopback dell'host). Semantica `NET_EP_TX` TCP: 0 =
      preso in carico, `!0` = buffer pieno; slot TX con `EV_FIN` = chiusura
      ordinata. Bug veri corretti: segmenti di controllo non serializzati,
      FIN sbagliato di un seq, sorgente loopback, criterio listener,
      SYN+ACK del figlio, ring del figlio azzerato dal client, stack overflow
      del servizio (buffer su heap). Unit test host 96/96 (`libs/net` 48).
      Net tests PASS; gate 6/6, zero FAIL/PANIC/FAULT.
- [x] **Rete N6.2.0 — SSE2 nello userland** (completata, ADR-0071):
      target separato `targets/x86_64-unknown-velordo-user.json`
      (`-mmx,+sse,+sse2,+fxsr,-avx,-avx2`, niente soft-float) per servizi
      nativi, test suite e flavour POSIX; `build_one` passa
      `--target <json> -Zjson-target-spec` e la var rustflags diventa
      `CARGO_TARGET_X86_64_UNKNOWN_VELORDO_USER_RUSTFLAGS` (i
      `.cargo/config.toml` dei crate user puntano allo stesso JSON). Il kernel
      resta `x86_64-unknown-none` soft-float. Motivazione misurata: con SSE2
      disabilitato LLVM non legalizza i vettori a 128 bit e
      `poly1305`/`polyval`/`aes`/`curve25519-dalek` non compilano (errore
      `Do not know how to split the result of this operator`); il kernel però
      salva già XMM (`CR4.OSFXSR` + `fxsave`/`fxrstor` per pid, S2.5b).
      Con SSE2 LLVM emette libcall `mem*` invece di espanderle inline: i
      simboli stanno in `libs/civis/src/rt.rs` (bulk `rep movsb`/`rep stosb`,
      taglie piccole `movdqu`), **non** `compiler-builtins-mem` (la sua
      versione `rep movsb`+`rep movsq` costa +46% su `testsarca` append
      512 KiB sotto TCG). Vittoria: `./run-tests.sh` 6/6, zero
      FAIL/PANIC/FAULT, net tests e shell base/native verdi col nuovo target;
      nessun bloat (cardo 313872 B contro 317968 B del target vecchio).
- [x] **Rete N6.2 — `libs/tls` (adattatore TLS 1.3)** (completata,
      ADR-0072): crate **puro** (trasporto e orologio iniettati) sopra
      `embedded-tls =0.19.0` (`default-features = false`, features
      `rustpki`+`rsa`+`alloc`: `webpki` è std-only, `rsa` serve alle catene
      RSA), `transport` (trait + adapter `embedded_io`), `drbg` (ChaCha20
      seminato da RDRAND con gate CPUID, fallback `rdtsc`, reseed 1 MiB),
      `trust` (`CertVerifier` con `TlsClock`, `CERT_SIZE` 4 KiB fail-loud,
      buffer record 16640/16384), `session` (`connect`/`Session` con
      `write_all` + `flush`). Feature `civis-clock` = `SystemClock` su
      `civis::time::wall_secs()`: i test host girano senza (12 test).
      `testland/tlsprobe` (stack grande) + `scripts/run-tls-tests.sh`:
      handshake TLS 1.3 **reale** in QEMU contro un server sull'host
      (certificati generati da `tools/tls-test-certs`, server Python `ssl`,
      ALPN `dot`), catena **e** hostname verificati, record applicativo
      (HTTP) validato. Tre bug veri trovati/chiusi: (a) `Provider` a
      align 16 non allocabile sull'heap civis (align ≤ 8) → wrapper
      `ChaCha8`; (b) `Provider` sullo stack invece del `Box` (4.9 KiB);
      (c) **TCP**: `next_tx` spediva dati in `SynSent` con ACK=0 → passt
      resettava (invisibile sul loopback). Vittoria: `[tlsprobe] risultato:
      PASS` + `alpn='dot'` lato server; unit test 109/109; net tests PASS;
      gate 6/6, zero FAIL/PANIC/FAULT.
- [x] **Rete N6.3 — DoT dentro `dns`** (completata, ADR-0072):
      `libs/tls-net` (glue: `TcpStream` sull'endpoint `net` +
      `impl tls::Transport` + `SystemClock`; `libs/tls` resta puro e perde
      la feature `civis-clock`), un trasporto `&mut T` è ancora un
      `Transport` (la sessione non consuma il socket), `forward_dot()` con
      framing RFC 7858 (`frame_tcp`/`tcp_prefix_len` in `libs/net::dns`,
      unit test), una connessione per query ma **endpoint persistente**
      (ring mappato una volta; `EV_ABORT` libera lo slot TCP e azzera
      `conn_id`); su RST un endpoint CONNECT non viene più liberato (il
      client resterebbe con un ring smappato). Config `sys:dns.conf` con
      `sni`, CA obbligatoria da `sys:ca.der`; `mode = dot` mal configurato o
      TLS/certificato invalido → **SERVFAIL** (mai NXDOMAIN, mai plaintext).
      Prova in `scripts/run-tls-tests.sh` (un solo boot): `[dns] dot: PASS`
      ×2 (query + reconnect), `[dns] dotfail: PASS` con certificato fuori
      trust, `alpn='dot'` lato server e quarta connessione senza handshake.
      Bug veri: dati TCP in `SynSent` (ACK=0), endpoint liberato su RST,
      eventi stantii al reconnect. Unit test 111/111; net tests PASS; gate
      6/6, zero FAIL/PANIC/FAULT. ADR-0072 → Accepted.
- [x] **Rete N7.0 — client di rete nel meccanismo** (completata, ADR-0074):
      il lato client del protocollo a endpoint era copiato in otto posti con
      tre politiche di backpressure diverse (drop silenzioso, errore, retry)
      e due modelli di cursore. Nuovo crate `libs/net-ep`: formato degli slot
      in **una** definizione (layout parametrico IPv6/IPv4, `check` sul `len`,
      cursore di ring), puro, zero dipendenze, `#![forbid(unsafe_code)]`,
      6 test host. `civis::net`: `Endpoint` (open/attach/send/recv/drain/
      stats/close) e `Stream` TCP blocking (il trasporto di `libs/tls-net`,
      che resta un newtype per la orphan rule), con invarianti unici — TX a
      cursore locale e `Full` esplicito (mai drop silenzioso), RX avanzata
      solo dopo la copia, slot corrotti consumati e saltati, nessun buffer
      grande sullo stack. Migrati `netecho`, `dns` (upstream), `libs/tls-net`,
      `testland/{netudp,net3,nettcp}`; `siit`, il server `net` e il lato
      client di `dns` usano il codec. Bug latente corretto per costruzione:
      `netudp` usava un metadata di 31 byte (funzionava per caso). Nessuna
      syscall/tag/ABI nuova, kernel invariato. Verifica: unit host 117/117,
      net tests PASS (echo, netudp, net3, net4, dns, upstream), TLS/DoT PASS,
      gate 6/6 e zero FAIL/PANIC/FAULT.
- [x] **N7.1 — Socket POSIX sopra `civis::net`** (completata, ADR-0076):
      la personalità POSIX espone `socket/connect/send/sendto/recv/recvfrom/
      close` sopra il client di rete del meccanismo (N7.0). **Nessuna syscall,
      nessun tag, kernel intatto**: `libr::sock` è solo un consumatore di
      `civis::net`. Opzione (b) dichiarata: i fd `64..72` sono riservati alle
      socket (tabella statica in `libr`), i fd < 64 restano ai file; la
      tabella fd unificata è il follow-up. Solo `AF_INET6` (`AF_INET` →
      `EAFNOSUPPORT`: il percorso IPv4 via `siit` è un follow-up). Errori come
      `-errno` (nessun `errno` globale nel meccanismo). Dettagli che sono
      invarianti: backpressure `Full` → `-EAGAIN` (mai drop silenzioso);
      su TCP gli eventi di controllo (`SynAck`/`Accept`) non sono dati — il
      primo giro del probe ha trovato che un `recv` li trattava come 0 byte
      (= EOF), ora si scartano e `Fin`→0, `Rst`→`-ECONNRESET`; attese idle con
      `futex_wait` a 1 tick (ADR-0067). Vittoria conseguita: il probe
      `testland/posixsock` (spawnato da init solo con `net=1`, dopo
      `dnsprobe`) fa echo UDP (`netecho:7`) e TCP (`netecho:8`) con le sole
      API POSIX → `[posixsock] udp PASS`, `[posixsock] tcp PASS`,
      `[posixsock] risultato: PASS` in `scripts/run-net-tests.sh`; seedato
      anche in `usr/bin/posixsock.bin` per l'uso manuale dalla shell. Gate
      invariato (6/6, zero FAIL/PANIC/FAULT).
- [x] **Sicurezza — bucket di fiducia protetti** (completata, ADR-0077, fase 0):
      `policy::write_allowed` nel choke point di cardo applica tre regole
      (prima `DEFAULT_UNKNOWN_OPS` 0x19F includeva `WRITE` e `disk_put` non
      controllava il bucket: **qualunque** processo poteva riscrivere
      `sys:ca.der`, `usr/*`, `tst/*`, il namespace `ns` e i path `bin/`,
      `usr/bin/`, `identis:config`): operazioni amministrative
      (snapshot/rollback) solo con `ceiling == ALL`; target protetti (bucket
      `sys`/`usr`/`tst`/`ns`, prefissi `bin/`, `usr/bin/`, `test/`) solo con
      `ceiling == ALL` o init (pid 1); carve-out per owner di servizio
      (`identis:` → Identis, bucket `log` → Vestigia, classificati
      all'handshake via `peer_pid`/`service_pid`). Vittoria conseguita: un
      processo ignoto (`foreign`) riceve `ERR_DENIED` su `obj_put(b"sys", …)`
      e su `open(bin/vestigia.bin, TRUNC)`; letture e scritture lecite
      restano verdi; gate 6/6 (t57 esteso).
- [x] **Identità — digest crittografico e manifest come dato** (completata,
      ADR-0078, fase 1): `ImageId` = BLAKE2s-256 troncato a 128 bit
      (`syscall-numbers::ImageId`, una sola misura in `elf::load`, riusata da
      text table e PCB), `peer_info` a 128 bit (`rdi`+`rsi`), `FNV-1a` resta
      solo come checksum ArcaFS. Manifest e policy sono **dati**:
      `sys:manifest` (`nome <blake2s hex>`), `sys:policy` e `sys:test-policy`
      (`hi lo mask nome`), seedati da `arca-tool.sh` e letti a runtime da init
      (fail-closed: senza manifest nessun servizio da disco), cardo (dal
      proprio motore, prima del READY) e usertests (t51/t58). Vittoria
      misurata: `touch` su un servizio + build → **il kernel non si
      ricompila** (servivano due fix di build: `.bin` identici non riscritti,
      `kernel/build.rs` non osserva più la dir `userland/build` che contiene
      `target/`). Gate 6/6, net tests PASS, zero FAIL/PANIC/FAULT.
- [x] **Identità — firma Ed25519 dei binari** (completata, ADR-0078, fase 2):
      `libs/sig` (`ed25519-compact` `=2.6.1`, `no_std`,
      `default-features = false`) con dominio `VELORDO-IMAGE-V1\0`, sidecar
      `[VSIG][key_id:8 LE][sig:64]` (76 B) e verifica incrementale;
      `tools/sign` host (keygen/pubkey/digest/sign/verify) e
      `scripts/sign-bins.sh` agganciato a `seed_bin` (l'unica mappa
      file→bucket): `sys`/`vela` → chiave `system`, `usr` → `thirdparty`.
      **La firma è sul contenuto**, non sul path: namespace `sig` indicizzato
      dal digest BLAKE2s-256 (`sig:<64 hex>`), una voce per immagine — le
      copie in `sys`/`vela`/`usr`/`ns` condividono la firma, una copia
      manomessa non la eredita. ArcaFS **non cambia** (v4; il sidecar nel
      record è la strada del v5, ADR a parte). Anchor come dato `sys:anchor`
      (`key_id pubkey classe nome`, `key_id` ricalcolata dalla pubkey, 8
      chiavi max). Verifica in cardo (`verify.rs`, cache su
      ImageId+key_id+sig, `#[inline(never)]`) e risposta `R_RIGHTS_EXECUTE`
      con `w0` = verdetto e `w1` = `ImageClass` (`syscall-numbers`).
      Semantica: firma **obbligatoria** in `sys`/`vela`/`usr` (assente →
      `ERR_DENIED`), altrove assente → `Untrusted`; sidecar malformato, chiave
      ignota o firma non valida → **sempre** negato (mai downgrade a "non
      firmato"). `sig`/`vela` entrano nei bucket protetti (ADR-0077).
      Chiavi di **test** in `tools/sign/keys/*-test-only.key`, sostituibili
      via `VELORDO_SIGN_KEY_SYSTEM`/`_THIRDPARTY`. Vittoria: t66 (7 casi:
      system/third-party/untruested, non firmato in `vela`, byte flippato con
      sidecar altrui, `key_id` azzerato, oggetto assente) — `usertests 62/62`.
      Limiti dichiarati: `libr::exec` POSIX legge per path e non chiede il
      verdetto (si chiude in fase 3), TOCTOU verifica→spawn (fase 3 con la
      classe nel PCB), rotazione/revoca manuali, chiavi di test nel repo.
      **Bug trovato**: l'anchor scrive `%016x` (BE) mentre il sidecar usa LE —
      il primo giro scartava tutte le righe; parse corretto `from_be_bytes`.
- [x] **Privilegi — classi e spawn attestato** (completata, ADR-0079, fase 3):
      trust table nel kernel (32 voci, `SYS_TRUST_IMAGE = 64` registrabile
      **solo** da cardo/init), `image_class` nel PCB, classe **ricalcolata**
      dal kernel sui byte caricati (lookup `ImageId`) — TOCTOU chiuso senza
      crypto nel TCB: se i byte cambiano tra la verifica di cardo e il load
      l'id non combacia e la classe cade su `Untrusted`. Cardo registra
      l'identità verificata in `R_RIGHTS_EXECUTE`; il path POSIX passa da
      `bucket="ns"` + key = path (il **VFS** detiene la verità sui path, e
      `mandatory` vale anche per prefissi `bin/`/`usr/bin/`). `libr::exec` e la
      shell verificano prima di eseguire (`libr::verify_exec`); init verifica
      prima di ogni `spawn_image` da disco (fail-closed); embedded e init sono
      `System` per costruzione. Gate strutturali su classe `System`:
      `service_register` (tranne `Test`), `dma_alloc` slot ≥ 1, `map_mmio`,
      `io_ranges`. `peer_info` riporta la classe in `rdx`
      (`civis::peer_info_class`). Vittoria: **t67** (helper firmato `system`
      in `tst` → `System`; non firmato → `Untrusted`; copia con un bit diverso
      → `Untrusted`; usertests `Untrusted` non registra `Service::Net`) →
      `usertests 63/63`, gate 6/6, shell `run`/`native`/`source` PASS.
      Limiti dichiarati: fase 4 (`io_ranges` dal manifest) e file fuori dal
      namespace (FAT, `Untrusted`).
- [x] **Privilegi — `io_ranges` e bisogni dal manifest** (completata,
      ADR-0079, fase 4): le porte I/O dei driver sono un **dato**:
      `sys:manifest` ha una terza colonna `<io>` (`-` o `start-end[,...]`,
      tabella `IO` in `gen-service-hashes.sh`), cardo la parsa
      (`policy::manifest_io`) e registra classe **e** porte insieme
      (`TrustIo` in `SYS_TRUST_IMAGE`, `count` + 4 range). `create_user`
      prende i range dalla trust entry; **`SpawnMeta.io_ranges` è ignorato**
      (nessun chiamante si allarga le porte) e `exec` riapplica le porte del
      nuovo contenuto. I binari **embedded** (`block`: ATA + PCI + BM, 6
      range) restano eccezione dichiarata (partono prima di cardo; la loro
      slice non è troncata a `TRUST_IO_MAX`). Hardening incluso:
      **`SYS_SPAWN` per nome è solo init** (prima chiunque poteva spawnare
      `block` e ottenere le porte ATA). Vittoria: t68 (`ioprobe` firmato
      `system` con manifest `80-80` legge `0x80` → exit 0; la stessa sonda con
      `SpawnMeta.io_ranges = 0x2F8` fa `#GP`) → `usertests 64/64`, gate 6/6,
      shell `run`/`native`/`source` PASS; `block` continua a fare PIO ATA e
      gpu/console/kbd/usertime/netdev prendono le porte dal manifest, zero
      rebuild del kernel. Limiti: porte embedded compilate, revoca a caldo
      assente, conf PCI senza IOMMU (ADR-0026).
- [x] **Policy — identità, ruoli e `Custos`** (completata, ADR-0080, fase 5):
      nuovo servizio `Custos` (`Service::Custos = 18`, `SERVICE_COUNT = 19`)
      con `CUSTOS_QUERY`/`GRANT`/`STATUS`; unico writer di **`sys:caps`**
      (deviazione dichiarata da `sys:policy`: cardo legge la capability
      direttamente, niente IPC di policy nel loop FS). Ruoli multipli in
      Identis (`nome:hash:ruolo[,ruolo...]`, retrocompatibile) + `WHOAMI`
      live: la sessione porta solo l'identità. Autorità
      `min(richiesta, ruoli del chiamante)`: root concede tutto, un admin
      solo il proprio dominio, un `user` nulla; `CUSTOS_GRANT` è autorizzato
      via ruoli live. `net` non ha più lo stub `policy_allow_wk`: bind delle
      porte note via `CUSTOS_QUERY` con cache per `(identità, porta)`,
      fail-closed (effimere ≥ 49152 sempre libere). Cardo: carve-out
      `sys:caps` (solo Custos/init **anche con `RIGHTS_ALL`**) e
      difesa-in-profondità `ceiling_for` (una riga `RIGHTS_ALL` servizi non
      promuove un'immagine non `System`). Vittoria: t69 (`usertests 65/65`,
      gate 6/6, zero FAIL/PANIC/FAULT) + run di rete dedicato
      (`scripts/run-net-tests.sh` PASS, out-of-gate): `netecho` binda 7 e 8
      per grant seedato, un'identità senza riga è negata, revoca effettiva;
      unit host 125/125. Limiti: `CAP_HW_*`/`CAP_NET_USE` dichiarative,
      consenso `usr:<nome>:consent` e broker rinvíati alla fase 6.
- [x] **Policy — broker di rete e grant runtime** (completata, ADR-0080,
      fase 6): `userland/netbroker` (`Service::NetBroker = 19`,
      `SERVICE_COUNT = 20`), API a ring `BROKER_OPEN/TX/CLOSE/STATS`
      (`0x90`–`0x93`, client `civis::broker`, formato slot in `net-ep`).
      **Tetto strutturale per classe** (non una tabella): `net` e `siit`
      leggono `peer_info_class` e negano ogni endpoint a `Untrusted` — il
      broker è l'unica strada. Broker: allowlist di porte (7/8/30000), rate
      limit per identità, audit in Vestigia, backpressure senza drop
      silenzioso, uscita IPv4 via `siit` (`proto = NET_PROTO_IPV4`) e
      destinazioni globali solo con consenso + grant (`CUSTOS_AUTHORIZE`,
      deciso all'apertura). **Consenso per immagine**:
      `CUSTOS_AUTHORIZE=0x83` (`policy admin ∩ consenso`) e
      `CUSTOS_CONSENT=0x84` (scrittura con token di sessione, revoca),
      `usr:consent` (tabella autorevole) + `usr:<nome>:consent`
      (provenienza), carve-out `consent_writer` in cardo; nella shell nativa
      `consent <prog> on|off` + avviso al lancio. Vittoria: t70
      (`usertests 66/66`, gate 6/6, zero FAIL/PANIC/FAULT); nel run di rete
      dedicato `netudp`/`net3`/`net4` (`tst`, quindi `Untrusted`) navigano
      **solo** via broker. Il tentativo diretto da `Untrusted` è negato da
      `net` (t69/t70). Limiti: rate limit e audit in RAM (restart azzera i
      contatori), consenso senza scadenza, prompt `s/n` al lancio rinviato
      alla fase 7 (DE + S3.3(c)).
- [x] **Gate end-to-end — la shell nativa nello stesso boot** (completata,
      ADR-0081): il bug della shell non verificata (ADR-0080 fase 6) era
      passato inosservato perché la fase `native` di `test-shell-all.sh`
      esisteva ma era **fuori dal gate**. `run-tests.sh` ora avvia `run.sh`
      con `SERIAL=file:…` + `MONITOR=unix:…` (due env nuove, default
      invariato), aspetta `[login] Nome utente:` (fine suite, al posto del
      timeout esterno), fa il login via `sendkey` e si attacca alla **stessa**
      QEMU (`Shell.attached` + `--attach-pid`): stessi **31 check** del run
      autonomo (`run_checks()` condiviso), niente secondo boot né secondo
      seed. Gate autoverificante: 6 righe di suite + `[shell-native] PASS
      31/31` + zero `FAIL|PANIC|#.* FAULT`, `[gate] PASS/FAIL` ed exit code
      reale. Valvole `GATE_SHELL=0`, `GATE_TIMEOUT` (600), `SHELL_TIMEOUT`
      (900). `SHELL_KVM=auto|0|1` allinea il timing dell'harness
      all'acceleratore (il gate passa `KVM`); il ramo TCG usa
      `-cpu qemu64,+fsgsbase,+rdrand,+rdseed` come `run.sh` (bug latente:
      `qemu64` liscio non ha i tre flag e lo userland non partirebbe).
      Vittoria: `KVM=1 ./run-tests.sh` → `[gate] PASS`, 31/31, exit 0
      (~290 s wall: suite 104 s guest + shell ~145 s); prova negativa
      (verifica rimossa da `identis-login`) → `[gate] FAIL`. Costo
      dichiarato: la shell gira sul volume post-suite (`users` mostra anche
      `alice`).
- [ ] **Rete N6.4** (pianificata, ADR-0068/0069/0072): DoH sulla stessa
      API di trasporto; VT-d/IOMMU.
      Config `sys:net` con policy di subtree in cardo (`sys:identis` rinomina
      `identis:config`, chiude il debito ADR-0058).

- [x] **Stadio 0 — igiene per il lavoro parallelo (multi-agente)** (completata
      la parte meccanica): il collo di bottiglia non era il numero di repo ma i
      **file condivisi**. Misurato su 80 commit: `docs/src/14-cronologia-fasi.md`
      65, `AGENTS.md` 63, `ROADMAP.md` 51 — due agenti su fasi diverse
      confliggevano in **quasi ogni** branch, e `AGENTS.md` (1358 righe, di cui
      786 di stato) entrava intero in ogni contesto. Fatto: (a) **discovery dei
      binari** — `scripts/velordo-manifest.py` deduce i 64 binari freestanding
      dalla convenzione «`Cargo.toml` + un solo `src/*.ld`», nome = package,
      output = `<package>.bin`; le 5 eccezioni (`net.bin`, `shell.bin`,
      `threadtest.bin`, `out_dir` della suite POSIX, `flags_env` del bench) sono
      dati **locali al crate** in `[package.metadata.velordo]`, quindi
      aggiungere un servizio **non tocca nessuno script** (prima: 3 file);
      `build_userland`/`build-tests`/`build-posix` perdono 63 righe di elenco e
      diventano 3 righe di `build_all`. (b) **stato per area** in
      `docs/src/stato/{ui,net,meccanismo,sistemi}.md` (778 righe spostate,
      `AGENTS.md` 1358 → 593) con la mappa dei futuri repo. Vittoria verificata:
      i **64 `.bin` sono byte-identici** prima/dopo (sha256) e il gate resta
      verde. Trappola trovata dalla verifica: con `IFS=tab` `read` **collassa i
      campi vuoti** e `BENCH_FEATURES` finiva in `out_dir` → separatore `\x1f`.
      Resta: backlog su Gitea (issue/project) e split della cronologia
      (append-only, conflitto banale a fine file) — non bloccanti.

- [ ] **Stadio 1 — tre repo: `velordo-base`, `velord`, `velordo` (dist)**
      (pianificata): `syscall-numbers` + `blake2s` + `sig` in `velordo-base`
      (il pavimento che serve a **entrambi i lati dell'anello**: il kernel non
      può dipendere dal meccanismo né viceversa; l'ABI si versiona con tag,
      additiva per costruzione perché «i numeri non si riusano»), il kernel da
      solo, e un repo di distribuzione che pinna tutto (submodule + `[patch]`
      per lo sviluppo atomico) e tiene gate, `scripts/`, `testland/`, `docs/`.
      Vittoria: `velord` si compila **senza** nessun crate utente (artefatto via
      `VELORDO_BINS`), il gate gira identico dal dist.

- [ ] **Stadio 2 — il boot TCB è un modulo PVH, non `include_bytes!`**
      (pianificata, premessa **già verificata**): il kernel embedda rector,
      cardo, block e vestigia da `../userland/build/*.bin`, quindi non si
      compila da solo e **ogni modifica a cardo rilinka il kernel**. Il
      protocollo c'è già: `hvm_start_info.nr_modules`/`modlist_paddr` erano
      dichiarati e **mai letti** (`kernel/src/boot_info.rs`). Provato in QEMU
      11.1.3: `-kernel velord -initrd build-meta/boot.img` riempie la
      `modlist` — 1 modulo a `0xff57000`, 524 592 B, contenitore `VELBOOT\0`
      con i 4 ELF integri, boot identico fino a `[gate] boot: login-ready`,
      zero FAIL/PANIC/FAULT. Formato: `[magic][version][count][name/off/len]`
      (`kernel/src/boot_img.rs`, `scripts/build-boot-img.py`). Vittoria:
      `velord` non conosce nessun crate utente (né in compilazione né a
      runtime), `velordo-system` produce `boot.img` e si versiona da solo.
      Il kernel conosce i **nomi**, non i crate.

## Desiderata (idee dichiarate, da raffinare)

Direzione scelta, non ancora pianificata riga per riga. Le voci qui sotto
hanno un ordine concordato ma **non** una data: si prendono in quest'ordine.

1. **Sessione a schermo intero** — **fatta** (ADR-0098): alt-screen senza
   scrollback, CSI con parametri (conteggi, CUP, ED/EL, cursore), `SESS_INFO`
   bit 2 = "geometria cambiata" e hint `w1 = 1`; `civis::sess::Screen` e
   `usr/bin/fullscreen` provato da `scripts/run-tui-tests.sh` (modeset chiesto
   dall'app → 127x36 → 102x34, riadattamento da solo). Base per editor e
   monitor. **Addendum**: il **frame è l'unità di disegno** — `Screen` accoda e
   `present()` manda una feed, `libs/tabula` (canvas a celle con copia ombra)
   manda il differenziale: un tasto = 1 IPC / ~34 byte (prima ~660, il
   lampeggio).
2. **Canvas di testo / toppe** — **fatta** (ADR-0099: `SESS_METRICS`,
   `SESS_PATCH_BEGIN/DATA`, `littera` con staging + tetto solo-rifiuto,
   `term::grid` con i segmenti che scorrono nella cronologia, libreria
   `pictura`, prima **GTUI** `usr/bin/gtui`: log con i rami disegnati in pixel
   + barra + sparkline). La libreria produce **bitmap** (il testo resta
   `sess::out`); il disegno a schermo resta della console. `resize`: le toppe
   si conservano a larghezza invariata e si scartano se cambia (l'app,
   notificata, ridisegna — `gtui` lo fa; provato con **split mentre l'app
   gira**).
3. **Monitor di sistema** (btop-like) — **fatta (M1–M4, ADR-0100)**: la
   libreria di componenti `libs/formae` (puri: geometria celle↔pixel, `Theme`,
   `Target`/`Frame`, `Chart` ad area con gradiente, `Bar`, `History` ad anello,
   `fmt`) e il primo consumatore `usr/bin/monitor` (card CPU con grafico, card
   RAM con barra, tabella processi, **1 Hz** su `input::wait_until`, tasti
   `q`/`p`/`j`/`k`/`s`/`r`, layout responsive 47↔128 colonne). Dati veri:
   delta `ticks_used`/parete (idle escluso), `meminfo`, `ps_info`,
   `get_ticks`. **Zero kernel.** Prova `scripts/run-monitor-tests.sh` (tick
   senza tasti, pausa, sort, selezione, pixel della card, uscita). La card
   **Network** e' condizionale: oggi non esiste un contatore di traffico
   system-wide (`NET_EP_STATS` e' per endpoint, serve `net=1`) — follow-up
   dichiarato, niente numeri finti.
4. **Base grafica (analisi prima)** — cursore, widget, componenti, rendering.
   Architettura dichiarata in **ADR-0097** (superficie a pixel, cella =
   glifo|toppa, compositing annidato, niente toolkit unificato, la porta per il
   "terminale come app" resta aperta):
   - **una tile grafica e' una superficie di pixel confinata al rect della
     tile**: niente griglia, niente scroll — il testo e la grafica sono due
     modalita' della stessa tile, e lo spazio e' quello del rect (musivum ha
     gia' `Backing::Direct` e il clip per tile);
   - il **mouse non esiste**: serve un driver PS/2 aux (IRQ12) prima di
     qualsiasi widget; il puntatore lo compone chi disegna (console/musivum),
     il bersaglio lo decide il DE;
   - **le immagini inline invece scorrono**: sono pixel *dentro* la griglia
     (celle, scrollback, T4), quindi restano un caso a parte — non vanno
     confuse con le finestre grafiche.
5. **Config di sistema** (tool) — TUI sopra 2 (poi GUI sopra 4). Un namespace
   `sys:*` con **un writer per bucket** (si parte da `sys:identis`, ADR-0096) e
   lo schema del dato; il tool parla con il servizio proprietario, non scrive
   `sys:*` direttamente.

## Parcheggiate

Idee senza trigger (non date, solo su pressione reale).

- [ ] **Monitor: toppe a superficie piena** (ADR-0106 §6.1): a 170×62 celle le
      tre toppe del monitor sono 8,5 MB e vengono rispedite **a ogni tick**
      (ogni byte del frame entra nella toppa, testo compreso). Costo accettato
      a 1 Hz (`cyc/render` ~98 M, ~3% CPU), ma e' il collo se il monitor sale
      di frequenza o di risoluzione. Trigger: monitor a > 1 Hz, o 4K (dove il
      tetto di 16 MiB non basta piu'). Strada: cornice + fondo **statici**
      (rispediti solo su focus/resize) e tabella come **celle** vere, con la
      riga selezionata come toppa di 1 riga (il fondo `select` di celle vuote
      sopra una toppa non si dipinge, ADR-0099: per questo oggi si usa
      `PatchTarget::cells_mut` dentro la toppa).
- [ ] **Consenso con prompt utente** (ADR-0080, fase 7): dialogo al primo
      avvio di un processo che chiede risorse (rete, hardware), legato alla
      sessione e al ruolo. Prerequisiti: **DE** (meccanismo `musivum` pronto in
      D8a, zero finestre; il consenso interattivo richiede D8d/D8f) e
      **S3.3(c)** token → capability per-canale (senza, il consenso sarebbe
      rubabile col bearer). Fino ad allora la decisione resta statica per ruolo
      (fase 6).
- [ ] **`runas <utente> -- prog`** (identita' per albero di processi, ADR-0094
      §per-pid): verifica credenziali, `SESS_AUTH_SET` sul **proprio** pid,
      `exec` del programma. Niente shell annidata, niente `exit` da
      reinventare. Trigger: (a) far girare un tool/build come utente non-root;
      (b) il DE apre una tile come un altro utente (che pero' e' identita' di
      **sessione**, gia' possibile). `su` (nested shell) **non** va fatto:
      vedi ADR-0095 §Alternative.
- [ ] audio AC97+CBS (primo client servizio PCI, chiude ADR-0007 davvero)
- [ ] server-run async block (quando l'overlap DMA lo richiede)
- [ ] Strato 3 credenziali
- [ ] ext2/ATAPI/write-back/read-ahead/`DISK_STATS`/generazioni PID/thread
      (solo su pressione reale)
- [ ] OOM-kill a load (negativa ADR-0028)
