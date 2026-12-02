# AGENTS.md - Istruzioni per Agenti AI

## Contesto del Progetto

Velordo è un **microkernel x86_64** scritto in Rust (ADR-0005). Architettura
microkernel: il kernel contiene scheduling, IPC, gestione della memoria e
routing degli interrupt; driver e servizi (console, file system, devfs, shell)
sono processi userspace che comunicano via IPC per nome con reply implicita,
supporto async e trasferimento dati zero-copy su ring SPSC per-processo. Lo
scheduler è unico RT a 32 priorità con Constant Bandwidth Server (CBS) per la
bandwidth reservation.

**Obiettivo**: un microkernel con isolamento dei servizi in userspace, IPC ad
alte prestazioni (per-nome, async, zero-copy) e CPU time garantito sotto carico.

**Orizzonte (dichiarato, non roadmap)**: self-hosting — un Velordo capace di
ricompilare se stesso. Non pianifica nulla da solo, ma ordina le priorita'
(storage veloce prima, servizi fuori dal kernel poi, personalita' per software
reale dopo). Stato e backlog vivono in `ROADMAP.md` (sorgente unica: tabella
completate, voci PIANIFICATE con scope e vittoria dichiarati, "Parcheggiate"
per le idee senza trigger); la storia dettagliata in
`docs/src/14-cronologia-fasi.md`.

## Stack Tecnico

| Componente | Scelta |
|------------|--------|
| Architettura | Microkernel (ADR-0005) |
| Language | Rust nightly (x86_64-unknown-none) |
| Bootloader | stub PVH custom (kernel/src/boot.asm), niente GRUB |
| Testing | QEMU (qemu-system-x86_64, `-kernel` + nota PVH) |
| Documentazione | mdbook |
| Target | x86_64 bare-metal |

NB: `vga.rs`/`serial.rs` sono DEBUG FACILITY temporanee in-kernel; migreranno
al console server userspace quando esiste l'IPC (ADR-0005 §3).

### File di contesto per agenti AI

- **`CONTEXT.md`** — mappa completa del progetto: struttura crate, ABI syscall,
  meccanismi IPC, architetture chiave, servizi utenti, vincoli critici, gate test.
  Leggere questo file prima dei sorgenti riduce drasticamente il consumo di token
  e contesto in nuove sessioni.
- **`AGENTS.md`** (questo file) — istruzioni operative: convenzioni, testing,
  pitfall, checklist fase. È **corto di proposito**: lo stato non vive qui.
- **`docs/src/stato/{ui,net,meccanismo,sistemi}.md`** — stato per area. Leggi
  solo quello che serve al task: è la mappa dei futuri repo.
- **`ROADMAP.md`** — stato fasi + pianificate + parcheggiate.

## Build Commands

```bash
# Build kernel + boot in QEMU (PVH)
./run.sh

# Build kernel only (release)
cargo build --release

# VGA visibile in locale
RUN_DISPLAY=gtk ./run.sh

# Build documentation
cd docs && mdbook build

# Serve documentation locally
cd docs && mdbook serve
```

## Coding Conventions

1. **Sempre** usare `#![no_std]` e `#![no_main]` nei moduli kernel
2. **Volatile** per tutti gli accessi MMIO (VGA, LAPIC, ecc.)
3. **Spin locks** per sincronizzazione (no std::sync)
4. **`hlt`** negli idle loop (mai `loop {}` vuoto)
5. **EOI** sempre dopo interrupt handlers
6. **Comments** solo quando necessario (il codice deve essere auto-esplicativo)
7. **Naming**: snake_case per funzioni/variabili, PascalCase per tipi
8. **Error handling**: usare `Result<T, E>` dove possibile, `unwrap()` solo in init
9. **Stratificazione meccanismo/personalita' (ADR-0025, ADR-0041)**: il
   MECCANISMO e' il crate `libs/civis` (neutro: sys/ipc/heap/task/fs/spawn/
   print/args, `error`); la PERSONALITA' POSIX e' `flavours/posix/libr`
   (`posix`/`stdio`/`fork`/`exec`). `Error` vive nel meccanismo
   (`civis::error`). Il confine e' una dipendenza Cargo e l'unico aggancio
   meccanismo→personalita' e' l'hook `civis::persona` (routing stdout,
   installato da `libr::entry!`). REGOLA: il meccanismo non usa mai POSIX
   (verifica `rg "posix::" libs/civis/src` → zero).
10. **Niente POSIX dentro (ADR-0048)**: POSIX appare SOLO come personalita'
    in `flavours/posix` (compatibilita'); mai nel kernel, nel meccanismo
    (`civis`, ABI syscall, PAL `std`) o nei servizi nativi. La PAL si adatta
    a Velordo, mai il contrario (nessuna syscall nasce per `std`/POSIX;
    noun test per le nuove). Gate: `rg "posix::" libs/civis/src kernel/src`
    → zero; `rg "os::unix" pal/` → zero. Bonificate le coincidenze
    (`SYS_SPAWN_COPY`, `OPEN_*`/`SEEK_*`, maniglie `CONSOLE_*`, `OsStr`
    proprio); residui documentati in ADR-0048 (numeri 1/2, ELF, verbi
    open/read/write, fd-protocol).

## File Structure

```
velordo/
├── kernel/         # Il kernel stesso
│   ├── src/
│   │   ├── main.rs     # Entry point Rust (rust_main)
│   │   ├── boot.asm    # Stub PM32 -> long mode (NASM)
│   │   ├── vga.rs      # VGA text mode
│   │   ├── serial.rs   # UART debug
│   │   └── ...         # Altri moduli
│   ├── Cargo.toml
│   └── linker.ld       # Include la nota PVH per il boot QEMU
├── libs/
│   ├── civis/          # meccanismo di sistema condiviso (ex libr): sys/ipc/heap/
│   │                   #   fs/spawn/print/args/net + hook `persona` (ADR-0041)
│   ├── identis-proto/  # protocollo IPC di Identis (ruoli, WHOAMI)
│   ├── musivum/        # compositor del DE (D8a, ADR-0087): layer, clip, danno
│   ├── littera/        # sessione di terminale (D8c1, ADR-0089): modello +
│   │                   #   ANSI + input, senza display
│   ├── sess-proto/     # layout della mailbox di sessione (D8c1, ADR-0089)
│   ├── pictura/        # primitive bitmap delle toppe (D8, ADR-0099)
│   ├── tabula/         # canvas a celle + differenziale (ADR-0098 addendum)
│   ├── formae/         # componenti di disegno TUI/GUI (ADR-0100): geometria,
│   │                   #   Theme, Target/Frame, Chart, Bar, History, fmt
│   ├── net/            # core rete puro (Ethernet/IPv6/NDP/TCP/SIIT/DNS)
│   ├── net-ep/         # formato degli slot dei ring endpoint (N7.0, ADR-0074)
│   ├── custos-proto/   # protocollo IPC di Custos (ADR-0080 fase 5)
│   ├── sig/            # firma Ed25519 delle immagini (ADR-0078 fase 2)
│   ├── tls/ tls-net/   # TLS 1.3 puro + newtype `TcpStream` (N6.2/N6.3)
│   └── vela/           # codice driver condiviso (hub/block/input/gpu)
├── flavours/
│   └── posix/          # personalita' POSIX (ADR-0041)
│       ├── libr/       # crate `libr`: errno/stdio/fork/exec/sock + `entry!` (hook)
│       ├── server/     # posix-server (userposix.bin)
│       ├── shell/      # shell POSIX (usershell.bin)
│       ├── cli/        # programmi lanciabili POSIX (runhello)
│       ├── build/      # output .bin del flavour (generato)
│       └── tests/      # suite test della personalita' (Fase 58.5)
├── syscall-numbers/    # Costanti syscall + costanti condivise (kernel+user)
├── targets/            # Target spec rustc custom (S1.0: x86_64-unknown-velordo.json per PAL std S1.3)
├── pal/                # PAL std Velordo (S1.3, ADR-0047): velordo/{new,apply.py} + build/ (generato, gitignored)
├── scripts/
│   ├── boot.asm        # MBR 16-bit (riserva, non usato dal path PVH)
│   ├── build_common.sh # build_one() condivisa (freestanding PIC)
│   ├── build-userland.sh  # servizi nativi -> userland/build (+ build-posix)
│   ├── build-posix.sh  # binari POSIX -> flavours/posix/build
│   ├── build-tests.sh  # binari test suite -> testland/build
│   ├── arca-tool.sh    # seed del volume (manifest/policy/anchor/sig + binari)
│   ├── sign-bins.sh    # firma per bucket + anchor (ADR-0078 fase 2)
│   └── putc16.inc
├── run.sh              # build userland + testland + kernel + QEMU (PVH)
├── userland/           # servizi NATIVI: init, block, cardo, gpu, kbd, vela,
│   │                   #   porta (servizio tastiera, D8d: niente device),
│   │                   #   vestigia, time, uptime, console (console server
│   │                   #   D3 + sessioni), custos (policy per identita',
│   │                   #   ADR-0080), monitor (dashboard TUI a 1 Hz sopra
│   │                   #   `formae`, ADR-0100);
│   │                   #   tools/arca (nativo, linka `libr` solo per
│   │                   #   l'entry/redirect)
│   └── build/          # output .bin dei servizi nativi
├── libs/term/          # terminale (D3, ADR-0060): protocollo display (`disp`)
│                       #   + modello a celle/UTF-8/font TTF rasterizzato/
│                       #   surface pixel|VGA testuale (no_std)
├── blake2s/            # BLAKE2s-256 proprio (RFC 7693, no_std) — P5
├── arcafs/             # casa ArcaFS (56.2a): tag/wire/formato condivisi guest/host — P5/A1/A2
├── tools/arca/         # tool host `arca create` (std, P5)
├── tools/sign/         # tool host: chiavi e firme delle immagini (std, ADR-0078)
│                       #   keys/*-test-only.key = chiavi di TEST (mai produzione)
├── testland/           # TEST SUITE + repro + demo (nessun binario "utente")
│   │                   #   demo, testfs, testfat, testsarca, hogheap, devreader,
│   │                   #   usertests (+ helper usertest-client/usertest-spin);
│   │                   #   srv/cli: demo storiche Fase 7 NON piu' buildate
│   │                   #   (basate su IPC per PID, rimosse in Fase 12)
│   └── build/          # output .bin dei test
├── docs/               # Documentazione mdbook
│   ├── src/            # Capitoli (mdbook src) + adr/ (decisioni, source unica)
│   │                   # + 14-cronologia-fasi.md (storia dettagliata per fase)
│   ├── book.toml
│   └── book/           # output build mdbook
├── ROADMAP.md          # Stato (tabella completate) + Pianificate + Parcheggiate
└── AGENTS.md           # Questo file
```

**Layout moduli (Cleanup)**: ogni crate ha `main.rs`/`lib.rs` sottile (solo attr, `mod`, import, `_start`/panic o re-export) + moduli tematici (`cardo`: mount/ramfs/ftable/rights/rings/handlers/server; `civis`: ipc/spawn/sys/print/tsc/fs/* + facade che riesporta tutti i path `civis::X`; `libr`: posix/stdio/exec/fork; kernel: `ordo/` (`sched/`+`aegis`), `relay/` (`channels`), `arc/` (`vmm_user/`+`phys_mem`+`heap`+`vmm`), `syscall/` con facade e `main.rs` intoccato); i figli usano `use super::*;` (+`use crate::*;` se annidati) e i cross-riferimenti sono path espliciti (`handlers::handle_open`), mai glob dai parent. Costanti/tag condivisi stanno in `syscall-numbers` via `civis`, mai duplicati nei crate.

## Stato corrente

Gate (un solo boot, ADR-0081): `[testfs] PASS 5/5` + `[testsarca] PASS 64/64` + `[posixtests] PASS 4/4` + `[identistest] PASS 12/12` + `[usertests] PASS 73/73` + `[threadtest] PASS 12/12` + `[shell-native] PASS 33/33` (la shell nativa gira nella **stessa** QEMU del gate: login via `sendkey` e `--attach-pid`, `scripts/test-shell-native.py`), zero FAIL/PANIC/FAULT; il gate stampa `[gate] PASS/FAIL` ed **esce != 0** (vedi `docs/src/11-testing.md`). Le fasi POSIX restano storiche dal login nativo (ADR-0062). La suite FAT32 e' **fuori dal gate** (ADR-0059): `scripts/run-fat-tests.sh`.

Lo **stato per area** vive in `docs/src/stato/` (Stadio 0: era qui dentro, 785
righe che ogni fase riscriveva). Leggi solo l'area su cui lavori — la colonna
destra è il repo di destinazione quando i pezzi si separeranno:

| Area | File | Repo futuro |
|---|---|---|
| Video, terminale, sessioni, tile, DE, monitor, QoS | [`docs/src/stato/ui.md`](docs/src/stato/ui.md) | `velordo-ui` |
| Rete (IPv6/TCP/TLS/DNS/broker) | [`docs/src/stato/net.md`](docs/src/stato/net.md) | `velordo-net` |
| Meccanismo (IPC, input a eventi, `recv` con deadline) | [`docs/src/stato/meccanismo.md`](docs/src/stato/meccanismo.md) | `civis` |
| Identità, privilegi, personalità POSIX | [`docs/src/stato/sistemi.md`](docs/src/stato/sistemi.md) | `velordo-system` |

- **Stato e futuro**: `ROADMAP.md` (sorgente unica: tabella completate, Pianificate, Parcheggiate).
- **Storia dettagliata**: `docs/src/14-cronologia-fasi.md` (log per fase: decisioni, bug trovati, lezioni, validazioni).

## Important Notes

- **Non usare** `std` - solo `core` e `alloc`
- **Testare sempre** con QEMU prima di commit
- **Documentare** ogni decisione architetturale in ADR
- **Aggiornare** `ROADMAP.md` quando si chiudono o aggiungono fasi (stato +
  Pianificate/Parcheggiate); la storia dettagliata va in
  `docs/src/14-cronologia-fasi.md`, mai in questo file
- **Checklist di fine fase (docs anti-marcio)**: nello stesso commit della
  fase aggiornare `docs/src/11-testing.md` (gate corrente + riga test se la
  suite cresce), `docs/src/06-syscalls.md` (tabella numeri + wrapper se ci
  sono nuove syscall), `docs/src/SUMMARY.md` (se ADR/capitoli nuovi),
  `run-tests.sh` (commento gate), `ROADMAP.md` (riga stato) e
  `docs/src/14-cronologia-fasi.md` (voce di fase); i gate delle
  fasi passate restano snapshot storici (mai "corretti" al nuovo totale).
  Un solo gate corrente: `11-testing.md` + AGENTS Testing + `run-tests.sh`.
- **Crate consentite**: solo `no_std`-compatible
- **Kernel higher-half: FATTO (ADR-0020, Fase 27)** — kernel a `-2G+1M`
  (`0xFFFF_FFFF_8010_0000`, LMA 1M) + direct map `[0,64G)` a pagine 2M a
  `0xFFFF_8880_0000_0000`; `PML4[0] = 0` a runtime (NULL-deref faulta).
  Conversioni via `kernel/src/addr.rs` (`phys_to_virt`/`virt_to_phys`/
  `kern_*`); RSP0 e stack su VIRT alte. Dettagli e trappole in `04-memory.md`.
- **TSS per-processo** (ADR-0006): ogni processo ha il proprio TSS con I/O
  bitmap. I driver userspace dichiarano le proprie porte in `io_ranges`
  (`user_binary.rs::NAMED_BINARIES`); chi non ha range non tocca porte.
- **IPC per nome: registry + channel nel kernel** (ADR-0008, Fase 12): i peer
  non si indirizzano piu' per PID. Ogni processo parla su un **`Channel`**
  (coppia bidirezionale creata da `spawn` per i figli, o da `service_lookup`
  per i servizi registrati per nome con `service_register`). Il canale 0 = il
  parent. `civis` risolve `Fs`/`Console`/`Devfs` per nome. I messaggi viaggiano
  per channel_id; `reply` e' implicita al messaggio corrente (via `reply_chan`),
  mai per PID. La morte di un endpoint invalida i suoi canali e libera lo slot
  servizio → riavvio/riuso sicuri. Lo slot canale 0 NON si assegna mai (id 0 =
  sentinella `CHANNEL_PARENT`: assegnarlo faceva risolvere i messaggi al parent
  sbagliato).
- **Hardening (Fase 35, ADR-0026 + Fase 36, ADR-0027)**: cancelli per un avversario "programma
  locale malevolo" — (1) `kill` solo parent/init (i test di restart guidano il
  caos via `init_bounce`, non killano i server direttamente); (2) i servizi di
  sistema si registrano solo da figli di init (`Test` aperto per la suite);
  (3) `map_physical`/`map_in` solo frame del sistema (ring/scratch/VGA), mai
  RAM arbitraria; (4) `FS_REGISTER` solo prefix sotto `/dev/`, replace di un
  driver vivo solo da init-child o dallo STESSO binario (`SYS_PEER_PID` 46 per
  attribuire, `SYS_PEER_INFO` 47 per l'identita'). Strato 2 (Fase 36): hash
  FNV-1a nel PCB misurato allo spawn, manifest generato a build-time verificato
  da init pre-spawn; il kernel resta neutro (ADR-0025: POSIX e' personalità, non
  struttura). Il manifest esclude i binari che lo incorporano (rector/cardo:
  hash di sé = ciclo instabile, mai fixpoint). (6) **Identità crittografica e
  manifest come dato (ADR-0078, fase 1)**: `ImageId` = BLAKE2s-128
  (`syscall-numbers::ImageId`, una misura in `elf::load`, riusata da text
  table e PCB), `peer_info` a 128 bit (`rdi`+`rsi`); `FNV-1a` resta solo
  checksum ArcaFS. `sys:manifest` / `sys:policy` / `sys:test-policy` sono
  **dati** seedati da `arca-tool.sh` e letti a runtime (init fail-closed senza
  manifest, cardo dal proprio motore prima del READY). Corollario di build:
  `build_one` non riscrive `.bin` identici (temp fuori dalla dir) e
  `kernel/build.rs` elenca i singoli `.bin`, mai la dir `userland/build`
  (contiene `target/`) — senza, il kernel si ricompila comunque. (7) **Firma
  Ed25519 delle immagini (ADR-0078, fase 2)**: `libs/sig` (formato sidecar
  `[VSIG][key_id:8 LE][sig:64]`, dominio `VELORDO-IMAGE-V1\0`, verifica
  incrementale; `ed25519-compact` `no_std`), `tools/sign` host e
  `scripts/sign-bins.sh` agganciato a `seed_bin` (`sys`/`vela` → chiave
  `system`, `usr` → `thirdparty`). La firma e' sul **contenuto**: namespace
  `sig` indicizzato dal digest BLAKE2s-256 (`sig:<64 hex>`), una voce per
  immagine — copie in `sys`/`vela`/`usr`/`ns` condividono la firma, una copia
  manomessa no. ArcaFS resta v4 (il sidecar nel record e' la strada del v5).
  Anchor come dato `sys:anchor` (`key_id` ricalcolata dalla pubkey); verifica
  in cardo (`verify.rs`, cache su ImageId+key_id+sig) e `R_RIGHTS_EXECUTE`
  risponde `w0` = verdetto, **`w1` = `ImageClass`**. Firma obbligatoria in
  `sys`/`vela`/`usr`; altrove assente = `Untrusted`; sidecar malformato,
  chiave ignota o firma invalida = **sempre** negato (mai downgrade). `sig` e
  `vela` in `protected_bucket`. Chiavi di **test** in
  `tools/sign/keys/*-test-only.key` (override
  `VELORDO_SIGN_KEY_SYSTEM`/`_THIRDPARTY`); t66 nel gate (`usertests 63/63`).
  (8) **Classi di privilegio nel PCB (ADR-0079, fase 3)**: trust table nel
  kernel (32 voci) registrabile **solo** da cardo/init via
  `SYS_TRUST_IMAGE = 64`; il kernel **ricalcola** l'`ImageId` sui byte
  caricati allo spawn/exec e fa lookup → `image_class` nel PCB (default
  `Untrusted`; mai ereditata da exec). Cardo registra l'identità verificata in
  `R_RIGHTS_EXECUTE` (il path POSIX passa da `bucket="ns"` + key = path: il
  **VFS** detiene la verità sui path, `mandatory` vale anche per prefissi
  `bin/`/`usr/bin/`). `libr::exec`/shell verificano prima di eseguire
  (`libr::verify_exec`); init verifica prima di ogni `spawn_image` da disco
  (fail-closed). Gate strutturali su classe `System`: `service_register`
  (tranne `Test`), `dma_alloc` slot ≥ 1, `map_mmio`, `io_ranges`. Embedded e
  init sono `System` per costruzione. `peer_info` riporta la classe in `rdx`
  (`civis::peer_info_class`). **TOCTOU chiuso senza crypto nel kernel**: se i
  byte cambiano tra verifica e load l'id non combacia → `Untrusted` (t67).
  **Trappola**: il gate `service_register` richiede **lineage e** classe —
  usertests (figlio di init ma `tst` non firmato) è `Untrusted`.
  (9) **Porte I/O dal manifest (ADR-0079, fase 4)**: `sys:manifest` porta una
  terza colonna `<io>` (`-` o `start-end[,...]` esadecimale; tabella `IO` in
  `gen-service-hashes.sh`); cardo la parsa in `policy::manifest_io` e registra
  classe **e** porte insieme (`TrustIo` in `SYS_TRUST_IMAGE`). `create_user`
  prende i range dalla trust entry; **`SpawnMeta.io_ranges` è ignorato**
  (nessun chiamante si allarga le porte). `exec` riapplica le porte del nuovo
  contenuto. I binari **embedded** (`block`, ATA + PCI + BM: 6 range) tengono
  i range compilati — partono prima di cardo e la loro slice non è troncata a
  `TRUST_IO_MAX`. **`SYS_SPAWN` per nome è solo init** (prima chiunque poteva
  spawnare `block` e prendersi le porte ATA). t68: `ioprobe` firmato `system`
  con manifest `80-80` legge `0x80` (exit 0) e, dichiarando `0x2F8` in
  `SpawnMeta`, fa `#GP` (la dichiarazione è ignorata). **Trappola**: un
  binario di test fuori da `userland/build`/`flavours/posix/build` non entra
  nel manifest generato — la riga va aggiunta da `arca-tool.sh`
  (`manifest-io.txt`); init ignora la terza colonna, cardo la legge.
  Limiti: porte embedded compilate, revoca a caldo assente, conf PCI senza
  IOMMU (contenimento nullo, ADR-0026); file fuori dal namespace (FAT)
  restano `Untrusted`. **Trappola**: la `key_id`
  e' BE (`%016x`) in `sys:anchor` e LE nel sidecar — il parser usa
  `from_be_bytes` lato anchor. (5) **Bucket di fiducia
  protetti (ADR-0077, fase 0)**: `policy::write_allowed` in cardo, dopo il
  tetto e il subtree — admin ops (snapshot) solo con `ceiling == RIGHTS_ALL`;
  bucket `sys`/`usr`/`tst`/`ns`/`sig`/`vela` e path `bin/`, `usr/bin/`,
  `test/` solo con
  `RIGHTS_ALL` o init; carve-out per owner di servizio (`identis:` → Identis,
  bucket `log` → Vestigia), classificato all'handshake e purgato su
  `EXIT_NOTIFY`. Senza, il default `0x19F` (che include WRITE) lasciava a
  chiunque la riscrittura di `sys:ca.der` e dei binari. Catena
  identità/privilegi: ADR-0078 (fasi 1–2 fatte: digest + manifest come dato +
  firma Ed25519, verifica in cardo), ADR-0079 (fasi 3–4 fatte: classi
  System/ThirdParty/Untrusted nel PCB via `SYS_TRUST_IMAGE`, porte I/O dal
  manifest, gate strutturali, `SYS_SPAWN` solo init, t67/t68), ADR-0080
  (fase 5 fatta: `Custos` = `Service::Custos = 18`, unico writer di
  **`sys:caps`** — deviazione dichiarata da `sys:policy`, che resta la
  tabella ops di cardo; cardo legge `sys:caps` direttamente con il carve-out
  `caps_writer` = solo Custos/init **anche con `RIGHTS_ALL`**; ruoli multipli
  `nome:hash:ruolo[,ruolo...]` + `IDENTIS_WHOAMI` live; `net` fa bind delle
  porte note via `CUSTOS_QUERY` con cache per (identità, porta) e
  fail-closed; t69). **Fase 6 fatta**: `NetBroker` = `Service::NetBroker = 19`
  (`SERVICE_COUNT = 20`) con `BROKER_OPEN/TX/CLOSE/STATS` (`0x90`–`0x93`,
  client `civis::broker`, slot in `net-ep`), allowlist di porte + rate limit
  per identità + audit in Vestigia + uscita IPv4 via `siit`; **tetto
  strutturale per classe**: `net` (`NET_EP_OPEN`) e `siit` (`SIIT_EP_OPEN`)
  negano ogni endpoint a `Untrusted` (`peer_info_class`) — nessuna tabella
  può riaprirlo, il broker è l'unica strada. **Consenso per immagine**:
  `CUSTOS_AUTHORIZE=0x83` (`policy admin ∩ consenso`), `CUSTOS_CONSENT=0x84`
  (scrittura solo con identita' attestata), `usr:consent` (tabella autorevole,
  carve-out `consent_writer` in cardo) + `usr:<nome>:consent` (provenienza);
  shell nativa `consent <prog> on|off`; t70, `usertests 66/66`. I probe
  che parlano con `net` in diretta (`nettcp`, `tlsprobe`, `posixsock`) sono
  `usr`/`ThirdParty` (provano il trasporto, non la policy); `netudp`/`net3`/
  `net4` restano `tst`/`Untrusted` e passano **solo** dal broker.
- **IPC reply implicita**: la reply del server va al peer del canale del
  messaggio correntemente elaborato (fissato da `recv` in `reply_chan`), non
  all'ultimo `send`. Piu' client concorrenti su un server sono quindi
  supportati (fix 9.2.2 generalizzato ai canali). Un request-id esplicito lato
  server / `reply_to` e' rimandato: la Fase 13 (async) usa un request-id come
  campo interno del messaggio, senza toccare l'ABI dei registri.
- **IPC asincrono (Fase 13, ADR-0009)**: `send_async` (33) NON blocca e
  ritorna il `req_id` (>= 1); `recv_nonblock` (34) non blocca. Il `req_id` e'
  un campo INTERNO di `PendingMsg` (signed: >= 0 richiesta, < 0 risposta a
  `-req_id`), assegnato dal mittente via `req_next`. La reply del server resta
  implicita: il kernel alla `reply` guarda il target — `BlockedOnReply` →
  `reply_slot` (sync); altrimenti accoda una risposta con `req_id = -reply_req`
  (async). Trasparente a cardo/console/devfs. Vincoli primo passo: no mix
  sync/async in volo per processo; risposte FIFO (`wait_reply` non riordina);
  FS async = 1 op in volo (guard `FS_PENDING`: il formato frame del ring non ha
  lunghezza payload esplicita); reply async persa se la msg_queue del target
  (8 slot) e' piena (log nel kernel).
- **Process lifecycle (Fase 14, ADR-0010, implementata)**: exit/kill kernel-side
  in DUE tempi — (1) "morte logica" immediata (`Scheduler::terminate`): stato
  `Terminated`, release di CBS/servizi/canali, risveglio dei peer bloccati in
  `send` sincrono verso il morto (`waiting_pid`), cascata sulla discendenza,
  accodamento al reclaim; (2) teardown fisico differito (`drain_reclaim` a inizio
  `on_tick`): stack kernel, slot TSS, address space user (foglie PTE `owned`,
  vedi sotto) → poi notifica `EXIT_NOTIFY` a TUTTI i peer e PID nel free-set.
  Notifica DOPO il teardown: nei loop spawn/exit il pool non si esaurisce. Riuso: PID
  (`MAX_PIDS` = 128 concorrenti, processi + thread 1:1 nello stesso pool),
  slot TSS, canali (`None`) e server CBS (`None`).
  `kill(pid, code)` (35): killabile qualunque processo user tranne init/kernel/
  self. Morte di init → panic documentato. `usertestcli` ha i modi CHURN/KILLME/
   SRVDIE/SYNCWAIT/MNTDIE/OPENDIE/MAPHAMMER/FLOOD; suite 21/21 → 31/31 (t22 churn riuso+leak, t23
   kill+notifica, t24 notifica unificata async+sync, t25 morte driver +
   re-registrazione, t26 morte client senza close + smoke, t27 init-restart devfs,
   t28 restart cardo end-to-end, t29 map-flap isolation, t30 fairness sotto flood).
  **Notifica unificata (14.10)**: DOPO il
  teardown il kernel notifica TUTTI i peer (non solo il parent), ciascuno sul
  canale che li collegava (`die_peers` nel PCB, max 31); `wait_reply` ritorna
  `WaitReplyError::ServerDied{pid,code}` (mai attesa infinita), `fs_collect`
  filtra per canale (`wait_reply_chan`), `drain_stray` scarta senza reply.
  Semantica "UN peer e' morto" (notifiche stale filtrate per pid/canale);
  `Service::Test` = slot usa-e-getta per t24. Retry/init-restart rimandati.
- **Address space teardown e bit "owned" (Fase 14)**: le PTE delle pagine user
  hanno il bit AVL `0x200` (owned) se di proprieta' del processo (code copiato,
  stack user, ring, heap demand-zero). `map_physical`/`map_in` NON lo settano
  (pagine iniettate: VGA, ring di altri processi, scratch). `teardown_user_space`
  libera solo le foglie owned e le page-table private (entry PML4 diverse da
  quelle del kernel), mai i frame altrui.
- **Ring SPSC per-processo, niente piu' buffer FS** (Fase 10.2, sostituisce
  9.6): ogni processo alloca DUE pagine ring (syscall **`sys_ring_alloc` (26)**,
  che riusa il numero del vecchio `fs_buf_alloc`) mappate a `USER_FS_BUFFER`
  (request) e `USER_RESP_RING` (response), e le registra presso cardo con una
  IPC register-only (`FS_BUF_REG`). Ogni operazione FS = 1 frame nel request
  ring `[tag:4][w0:8][w1:8][payload]` + `send(FS_NOTIFY)`; cardo consuma
  SEMPRE l'intero frame (header + payload) e scrive 1 response frame
  `[result:8][w1:8][payload]` — **ECCEZIONE: per i WRITE remoti cardo NON
  consuma il frame** (dedicato `handle_write_remote`): il payload resta nel
  request ring e il driver (console/devfs) lo legge direttamente (mappato con
  `map_in` (27), mapper generico cross-process) avanzando la tail lui stesso.
  Per i READ remoti il driver scrive il response frame nella response ring del
  client (zero copie in ogni percorso). Ring a pagina singola: dati
  `[0x0000..0xFF8)` = 4088 B, head a `0xFF8`, tail a `0xFFC`; capacity reale
  4087 B (free = CAP-1) → civis splitta read/write > ~4000 B in piu' round
  trip. Il kernel NON e' nel percorso dati; slot (`fs_slots`) e syscall FS
  kernel-side (3-7, 23, 24) rimossi.
- **Registrazione driver via ring**: devfs/console si registrano con
  `FS_REGISTER` (0x30) scrivendo un frame `R_REGISTER` nel proprio request
  ring (NON il tag FS_NOTIFY); cardo legge il prefix dalla request ring del
  driver (primo elemento della coppia `(req, resp)` registrata — attenzione a
  non confonderlo col response ring).
- **Memoria condivisa: owner + destroy (Fase 30.1, ADR-0073)** — `shm_create`
  registra l'owner e prende il riferimento iniziale (`refs = 1`);
  `shm_destroy` (63) e' owner-only: marca `destroyed` (i `shm_map` successivi
  falliscono) e rilascia il ref owner; i frame restano vivi finche' l'ultimo
  `munmap`/teardown non scende a 0. Il teardown rilascia i ref owner del
  processo morto: creazione senza `shm_map` non e' piu' un leak. `net`/`dns`/
  `siit` `free_endpoint` lo chiamano; i client non distruggono (solo
  `munmap`).
- **Reattivita' shell**: a valle del boot i soli processi `Normal` sono i
  servizi interattivi (console, fs, devfs, shell), tutti bloccati in attesa IPC;
  init resta bloccato in `recv`, `useruptime` e' `Low`. Quantum scheduler = 2
  tick (20 ms). Ordine spawn di init: log+disk in parallelo, poi fs/time,
  flush al log, gpu (registra `Gpu`, kbd la raggiunge per nome), uptime/
  devfs, quindi i test in SEQUENZA (ognuno atteso
  fino a `TEST_DONE` sul canale di nascita), usershell per ultimo (interattivo).
- **I test girano in sequenza, la shell e' ultima**: usertestfs/usertestfat/
  testsarca/posixtests/usertests condividono la ramfs di cardo (path e file di
  lavoro) e l'output seriale; la sequenza rende PID e risultati deterministici.
  `posixtests` (`flavours/posix/tests`) precede `usertests` (t54 prima dei drop
  di diritti di t34). Con il buffer
  per-processo (9.6) la race della vecchia shared buffer e' eliminata (la suite
  t15 churn devfs concorrente gira davvero in parallelo). init spawa i test uno
  alla volta e attende il `TEST_DONE` (canale 0x7E) da ciascuno sul canale di
  nascita prima dello spawn successivo.
- **Processi Low e server idle**: i server Normal (fs/shell) in coda di `recv`
  vuota e senza altri runnable diventano `Ready` in tight-loop (fix anti-
  deadlock); una fascia `Low` non e' quindi schedulabile finche' girano. Per
  questo il test di priorita' e' **High vs Normal** (Low usato solo da
  `useruptime` in boot reale).
- **Robustezza scheduler (fix pre-esistenti)**: (1) i wait in userland NON fanno
  busy-loop su syscall (`get_ticks`) — che maschera gli interrupt (IF=0) e
  affama il timer — e le attese **idle** (prompt di input) dormono con
  `futex_wait` a deadline di 1 tick (ADR-0067: processo `Blocked`, PIT attivo,
  CPU ~0%); restano spin puri IF=1 solo i bound brevi e certi (`spin_esc` delle
  continuazioni ESC, `wait_fg`/`cancel_job` durante un comando foreground;
  `usertestspin`/`utcbstest` fanno batch da 512 spin puri tra due
  `get_ticks`); (2) `ipc_recv` controlla
  la coda e marca `Blocked` sotto lo STESSO lock (chiusa la race check-then-
  block / lost-wakeup); (3) i wait da IRQ (kbd) usano `pending_wake`: `wake`
  imposta il flag se il processo non e' ancora bloccato, `block_current` lo
  consuma e non si blocca; `block_current` ripristina `Ready` se non c'e'
  nessun altro runnable.
- **Read: solo i byte restituiti sono significativi**: ogni client ha una
  pagina FS propria (mai riusata da altri, Fase 9.6) → niente residui di slot/
  buffer condivisi che finivano nelle risposte di altri device (il vecchio
  bug `/dev/zero`).
- **Heap on-demand in civis** (single allocator): niente piu' `static [u8; N]`
  nei binari user. `civis/src/heap.rs` e' l'UNICO allocatore (free-list first-fit
  con split+coalescenza) ed espone `#[global_allocator]`; i crate user che
  alloccano non definiscono allocatori propri. L'heap parte vuoto a
  `USER_HEAP_BASE` (= `USER_STACK_TOP`) e cresce via la syscall **`sbrk` (25)**,
  che riserva solo VA (`heap_brk`): le pagine vengono materializzate **lazy** dal
  page-fault handler (demand-zero, come brk/mmap di Linux). Binari
  sensibilmente piu' piccoli (es. cardo 132→66 KiB).
- **Kernel heap riservato nel frame allocator**: la regione di 4 MiB del kernel
  heap deve essere marcata `used` nel bitmap fisico (`phys_mem::reserve` in
  `main.rs`). Senza questa riserva i frame della regione finivano ai processi e
  venivano sovrascritti → corruzione della free-list del kernel heap (alloc
  falliti o hang; il fix e' alla radice dei fallimenti dell'heap lazy).

## Testing

```bash
# Tile e DE (D8e, FUORI dal gate: il layout lo dispone solo >= ThirdParty)
./scripts/run-desktop-tests.sh   # tileprobe + keybinding del DE via monitor

# Monitor di sistema (M4, ADR-0100, FUORI dal gate: prende la tela della sessione)
./scripts/run-monitor-tests.sh   # 1 Hz senza tasti, pausa, sort, selezione, Tab/focus, gauge, pixel, cornice PROC, uscita
# GPU_GEOM=1700x1364 ./scripts/run-monitor-tests.sh  # stessa suite alla geometria reale (i check si adattano)

# QoS della console (Q1, ADR-0101, FUORI dal gate: timing/CPU): hexdump 5,2 MB,
# coalescing, duty cycle (gap), quota di disegno <= 40%, schermo che avanza
./scripts/run-qos-tests.sh

# Unit test host dei crate condivisi (FUORI dal gate: millisecondi, no boot)
./scripts/run-unit-tests.sh   # term, musivum (D8a), littera + sess-proto (D8c1), pictura + tabula (toppe e canvas a celle), formae (componenti: palette, chart/sparkline/meter/gauge/heatstrip/barra, fallback a testo, ADR-0100/0106), net (IPv6/NDP/TCP/SIIT/DNS + framing RFC 7858), net-ep, broker-proto, valloc, syscall-numbers, impluvium-tree, blake2s, sig, tls, term::frame, term::grid, term::surface: 299 test

# Test in QEMU (output seriale, esce con Ctrl-C)
./run.sh

# Verifica build
cargo build --release

# Build dei binari user (test suite inclusa)
./scripts/build-userland.sh && ./scripts/build-tests.sh

# Test selftest (feature flag)
cargo build --release --features selftest

# Verifica la mappa di memoria dinamica a diverse dimensioni RAM
# (QEMU -m 4G/16G/32G: la RAM sale sopra 4 GiB per il PCI hole)
timeout 6 qemu-system-x86_64 -m 4G -display none -serial stdio -no-reboot \
  -kernel target/x86_64-unknown-none/release/velord

# Produzione (default): niente test, shell subito usabile
timeout 60 ./run.sh > /tmp/boot.log

# Bench throughput su KVM (Fase 23, mai nel gate): 3 run di riferimento
./scripts/bench.sh > /tmp/bench.log
rg '\[bench\]' /tmp/bench-run1.log /tmp/bench-run2.log /tmp/bench-run3.log

# Gate di regressione (un solo boot, ADR-0081): 6 righe di suite + shell
# nativa, ZERO FAIL/PANIC/FAULT. Il prompt del login e' il segnale di fine
# suite; da li' il gate si attacca alla stessa QEMU e gira i 33 check della
# shell (`[shell-native] PASS 33/33`). Il gate stampa `[gate] PASS/FAIL` ed
# esce != 0: niente piu' timeout esterno che chiude il boot.
# (ADR-0059: la suite FAT32 e' fuori dal gate -> scripts/run-fat-tests.sh)
#   [testfs] PASS 5/5
#   [testsarca] PASS 64/64
#   [posixtests] PASS 4/4
#   [identistest] PASS 12/12
#   [usertests] PASS 73/73
#   [threadtest] PASS 12/12
#   [shell-native] PASS 33/33
# KVM=1 accelera (-enable-kvm -cpu host, opt-in; senza /dev/kvm resta TCG).
# Valvole: GATE_SHELL=0 (solo suite), GATE_TIMEOUT (600), SHELL_TIMEOUT (900).
timeout 1800 ./run-tests.sh > /tmp/boot.log 2>&1
rg '\[gate\] PASS' /tmp/boot.log
test "$(rg -c 'FAIL|PANIC|#.* FAULT' /tmp/boot.log)" = "0"
```

## Documentation

- Ogni ADR deve essere nel formato `docs/src/adr/NNNN-title.md` (source unica:
  il libro mdbook li legge da li'; nessuna copia altrove)
- Ogni nuovo componente deve avere documentazione in `docs/src/`
- Aggiornare il SUMMARY.md quando si aggiungono nuovi capitoli
- Usare mdbook per la documentazione pubblica

## Common Pitfalls

1. **Dimenticare EOI**: dopo ogni interrupt, mandare End of Interrupt al PIC
2. **Deadlock con spin locks**: un interrupt handler non può prendere un lock già preso
3. **Dimenticare volatile**: gli accessi MMIO devono essere volatile
4. **Stack alignment**: x86_64 richiede 16-byte alignment per SSE
5. **Busy waiting**: usare `hlt` invece di `loop {}` negli idle loop
6. **Stack cardo 16 KiB + LTO**: con `lto` (cardo) l'inlining fonde i frame
   del loop con le catene chiamate (btree/volume/seed/FAT) e sfonda la
   guardia (#PF user-mode). Regola: buffer grandi in `Box`, handler/seed e i
   livelli btree/volume `#[inline(never)]` (firewall). Vale per chi tocca
   `userland/fs` e `arcafs::btree`.
7. **DMA e cache settoriale (block)**: i path DMA di `DISK_READ`/`DISK_WRITE`
   devono fare fill della cache dopo `finish_dma`, o le letture raw cached
   (`DEV_READ`→`node_read`) servono dati stale mentre le scritture su disco
   sono fresche (fix 56.2c). Il PIO (`node_read_multi`/`node_write_multi`) lo
   fa già; i due path devono restare coerenti.
8. **Seriale: `send` vs `send_raw`**: il driver `uart_16550` espande il
   backspace (0x08/0x7F) in "BS SP BS" — comportamento da **console**.
   Sul percorso **raw** (`serial::_write_bytes`, da cui passa `sys_write`)
   il byte deve arrivare sul filo identico ("byte in = byte sul filo" = audit):
   lì si usa `send_raw` (D5/ADR-0062). Con `send()` la sequenza di
   cancellazione (3 byte) arrivava come 7 e il mirror seriale non combaciava
   col terminale.
9. **Attese di input in userland: eventi, non polling (E0/ADR-0082, ADR-0067)**:
   i lettori della tastiera (`interpres`, `identis-login`, `create-user`) si
   bloccano in `civis::input::wait()` (un `recv` sull'`INPUT_NOTIFY` di
   `porta`), mai in `spin_loop()` ne' in un `futex_wait` a 1 tick. Se
   `civis::input::read` ritorna 0 si chiama `wait`; il notify e' un **hint**,
   dopo ogni risveglio si **drena** il device finche' non ritorna 0 (mai
   mettere i byte nel notify: la coda async e' 8 slot). Restano a tick solo
   le attese senza un produttore che notifica (es. retry di servizio, attach
   durante un riavvio); lo spin puro solo per bound di microsecondi
   (continuazioni ESC) e comandi foreground (`wait_fg`/`cancel_job`). La fase
   shell `native` campiona la CPU di QEMU: prompt principale e `create-user`
   sotto il **5%** (un busy-wait e' ~100%; `base` resta a 50%).
10. **SSE2 userland e `mem*` (ADR-0071)**: lo userland compila con
    `targets/x86_64-unknown-velordo-user.json` (SSE2), il kernel resta
    `x86_64-unknown-none` soft-float. Con SSE2 LLVM **non** espande più
    `memcpy`/`memmove`/`memset`/`memcmp` inline: emette libcall, e i simboli
    sono nostri in `libs/civis/src/rt.rs` (bulk `rep movsb`/`rep stosb`,
    taglie piccole `movdqu`). Non abilitare
    `-Zbuild-std-features=compiler-builtins-mem`: la sua versione
    (`rep movsb`+`rep movsq`+`rep movsb`) è +46% su `testsarca` append 512 KiB
    sotto QEMU TCG. Conseguenza: **ogni crate user deve linkare `civis`**
    (senza, link fallisce con `undefined symbol: memcpy`). Se si aggiunge un
    crate che non linka `civis`, o si aggiunge la dipendenza o si forniscono
    i simboli. I target JSON sono pinnati: `-Zjson-target-spec` +
    `[unstable] json-target-spec = true` nei `.cargo/config.toml`.
    **Allineamento RSP**: con SSE2 ogni `movaps` su uno slot 16-allineato
    assume l'ABI SysV (RSP ≡ 8 mod 16 all'ingresso). I tre punti che calcolano
    l'RSP iniziale sono stati tutti corretti (thread: `(stack & !0xF) - 8`;
    `layout_argv`: `arr` arrotondato a 16 con `argc` dispari; main:
    `USER_STACK_TOP - 24`): se ne aggiungi un quarto, verifica la parità o lo
    userland muore con `#GP` code 139 — che **non** è `FAIL`/`PANIC`/`FAULT`,
    quindi il gate lo vede solo come riga `PASS` mancante.
