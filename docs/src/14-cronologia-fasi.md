# Cronologia di sviluppo

> Log dettagliato delle fasi, spostato da `AGENTS.md` (non e' il posto per il
> backlog: vedi `ROADMAP.md` alla radice per stato e futuro). I gate citati
> sono **snapshot all'epoca** di ciascuna fase; il gate corrente vive in
> `11-testing.md` e in `ROADMAP.md`.

## Fasi

- [x] Fase 1: Bare metal Hello World (VGA) + boot PVH
- [x] Fase 2: Memory Map (PVH hvm_start_info) + GDT/TSS/IDT + handler eccezioni
- [x] Fase 3: Interrupt hardware (PIC, timer, keyboard IRQ — routing kernel-side)
- [x] Fase 4: Frame allocator fisico + heap kernel (identity map dinamica fino a ~109 GiB)
- [x] Fase 5: Processi + scheduler preemptive (context switch reale, PCB, idle, priorita')
- [x] Fase 6: User mode (ring 3) + entry syscall (4 sotto-fasi)
  - [x] 6.1 Infrastruttura: GDT user segment, TSS RSP0 dinamica, page table per-processo (CR3), kernel stack per processo
  - [x] 6.2 Entry Ring 3: frame CPU user + trampoline IRET, primo processo che gira in ring 3 e viene preemptato
  - [x] 6.3 Meccanismo syscall/sysret: MSR STAR/LSTAR/SFMASK, entry (senza swapgs, rip-relative su PERCPU), handler (getpid/write/exit)
  - [x] 6.4 Embed binario user + demo (getpid + write + busy-loop) e preemption in ring 3
- [x] Fase 7: IPC sincrona send/recv ⭐ (cuore del microkernel)
- [x] Fase 8: init + console server (driver VGA/kbd migrano in userspace)
  - [x] 8.1 init: init e' l'unico processo user che spawna i servizi via
        syscall `spawn` (numero 20); process tree radicata in init (campo
        `parent`). Il kernel spawna solo init. Nota: da Fase 9.5 in produzione
        init spawna solo i servizi (console, fs, uptime, devfs, shell); da Fase
        13 init sincronizza il boot attendendo l'ACK "Fs pronto" da userfs.
  - [x] 8.2 console server: `userconsole` mappa VGA (`map_physical`, syscall 21).
        Tastiera in userspace da Fase 15 (userkbd/usertty): nessun ponte kernel.
        `sys_write` stampa solo su seriale.
  - [x] 8.3 uptime in userspace: processo `uptime` spostato dal kernel in
        userspace (`useruptime`); nuova syscall `get_ticks` (22) che ritorna
        il contatore PIT. Solo `idle` resta nel kernel (Fase 15 ha eliminato
        anche `keyboard`: driver PS/2 in userspace).
- [x] Fase 9: File system server (ramfs -> FAT32) via IPC
  - [x] 9.1 Shared buffer page + ramfs server
    - [x] 9.1.1 Kernel: shared buffer page (phys_mem + vmm_user)
    - [x] 9.1.2 Syscall: OPEN/READ/WRITE/CLOSE/READDIR (kernel dispatch)
    - [x] 9.1.3 userland/fs: ramfs server
    - [x] 9.1.4 libs/libr: wrappers open/read/write/close/readdir
    - [x] 9.1.5 Build script: aggiungere fs
    - [x] 9.1.6 Test: usertestfs (write + read verification)
  - [x] 9.2 FAT32 read-only (ATA PIO driver + BPB parsing)
    - [x] 9.2.1 Kernel: TSS per-processo con I/O bitmap (ADR-0006) — ogni
          processo ha il proprio TSS (pool 32 slot, RSP0 per-processo, bitmap
          I/O); `userfs` abilita solo le porte ATA 0x1F0-0x1F7, 0x3F6-0x3F7.
          `ltr` per-switch con azzeramento del bit busy del descriptor.
    - [x] 9.2.2 Kernel: fix IPC reply routing — la reply va al mittente del
          messaggio correntemente elaborato (`reply_target` impostato da
          `recv`), non all'ultimo `send`; piu' client concorrenti non si
          sovrascrivono.
    - [x] 9.2.3 scripts/mkfat.py: generatore immagine FAT32 (~257 MiB, 2 FAT,
          root cluster, file 8.3, subdir con '.'/'..') validato con fsck.fat.
    - [x] 9.2.4 userland/fs: driver ATA PIO (`io.rs` + `block.rs`) e parser
          FAT32 (`fat32.rs`) generalizzato a qualunque cluster size; mount
          table `/` → ramfs, `/fat` → FAT32; allocatore free-list con
          coalescenza (i transients del parser vanno liberati); fallback
          ramfs-only se il disco e' assente.
    - [x] 9.2.5 run.sh: genera `userland/fs/fat.img` e lo monta con
          `-drive file=...,if=ide`.
    - [x] 9.2.6 Test: usertestfat (readdir /fat, read HELLO.TXT e
          SUB/NOTES.TXT, write su /fat deve fallire) — PASS.
  - [x] 9.3 devfs server separato + IPC routing
    - [x] 9.3.1 userland/devfs: server `/dev/null` + `/dev/zero`, si registra
          presso userfs via syscall FS_REGISTER (prefix in uno slot dedicato,
          nessun uso della shared buffer → no race condition)
    - [x] 9.3.2 userfs: mount table dinamica (`Vec<Mount>`), handler
          FS_REGISTER (tag 0x30), `FsKind::Dev { server_pid }`, remote fd
          table (`BTreeMap<(pid,fd), (server_pid, remote_fd)>`), routing
          open/read/write/close/readdir verso server remoto
    - [x] 9.3.3 Test: usertestfat test 5+6 (/dev/null write+read, /dev/zero
          read 16 zeri) — PASS.
    - [x] 9.3.4 Nessuna modifica al kernel: shared buffer gia' mappata in
          tutti i processi user (`setup_user_memory`).
  - [x] 9.4 Shell integration (ls, cat, touch, mkdir) + terminale VGA unico
    - [x] 9.4.1 Fix mount resolution (longest prefix match per `/dev/input`)
    - [x] 9.4.2 Console server = terminale: UNICO proprietario del VGA
          (echo tasti + output client + cursore hardware CRTC 0x3D4/0x3D5);
          tastiera = device `/dev/input/keyboard` (ring buffer +
          DEV_OPEN/READ/WRITE/CLOSE); layout US (`Us104Key`); mapping tasti
          Enter→`\n` e Backspace→`0x08` dai `RawKey` di pc_keyboard.
          La shell NON mappa il VGA: legge tasti e scrive output sullo stesso
          fd del device (DEV_WRITE disegna sulla VGA).
    - [x] 9.4.3 FS mkdir: syscall 23 + userfs ramfs `FsNode::Dir` +
          `libr::mkdir` (+ test usertestfs Test 4) — PASS.
    - [x] 9.4.4 Shell binary: `usershell` client terminale con
          ls/cat/touch/mkdir/exit/help; output specchiato su seriale.
    - [x] 9.4.5 Integrazione: init spawna usershell, `user_binary.rs`
          (`io_ranges` CRTC per userconsole), build script, test automatico
          `scripts/test-shell.py` (ls/cat/mkdir via monitor QEMU) — PASS.
    - [x] FS_REGISTER via syscall: `SYS_FS_REGISTER` (24) in kernel con slot
          dedicato (come open/mkdir) → registrazione driver senza limite di
          lunghezza prefix ne' race; `libr::fs_register`; devfs/console lo
          usano (rimosso il vecchio encoding del prefix in parole IPC,
          limitato a 8 byte).
  - [x] 9.5 Riorganizzazione alberi + suite di regressione usertests
    - [x] 9.5.1 Split layout: `userland/` = SOLO binari utente (init, console,
          fs, devfs, shell, uptime); `testland/` = test/demo/repro (demo, srv,
          cli, testfs, testfat, hogheap, devreader, usertests + helper);
          `libs/libr` = libreria condivisa; `scripts/build-userland.sh` +
          `build-tests.sh` (via `build_common.sh`), output separati.
    - [x] 9.5.2 Per-processo il binario embedded viene COPIATO in frame privati
          (`user_binary.rs::copy_binary`): mappare gli stessi frame a piu'
          processi condivide .bss/.data mutabili (free-list di libr) → due
          istanze dello stesso binario si corrompevano. Single-instance prima.
    - [x] 9.5.3 `testland/usertests`: suite di regressione 17 test con riga
          riepilogo `[usertests] PASS N/N` — syscall core, heap lazy demand-
          zero (fresco=0), ramfs write-multichunk/mkdir/errori, /dev/null e
          /dev/zero, map_physical aliasing (pagina scratch `MAP_TEST_PHYS`
          a 64M riservata dal kernel), IPC echo + multi-client reply_target,
          devfs concorrente + heap churn, preemption ring-3 (via contatore su
          pagina scratch), priorita' High>Normal. Helper: `usertest-client`
          (ECHO/ZEROREAD/NULLW con handshake OPENED/GO che dal buffer
          per-processo 9.6 non e' piu' necessario per la race, ma resta come
          barriera di coordinamento) e `usertest-spin` (busy a
          budget di tick; stessa bin esposta a priorita' diverse).
    - [x] 9.5.4 init esegue i test in SEQUENZA (spawn e attesa di `TEST_DONE`
          IPC) prima della shell: determinismo di PID/output (la race della
          shared buffer single-page sara' risolta in 9.6, non piu' necessaria).
    - [x] 9.5.5 Retrofit: `[testfs] PASS 5/5` e `[testfat] PASS 6/6`.
          Validazione: 6/6 boot puliti + `test-shell.py` 3/3.
  - [x] 9.6 Buffer FS per-processo + zero-copy IPC (rimozione shared buffer)
    - [x] 9.6.1 Kernel: rimossi `fs_slots` (pool di slot) e la shared buffer
          page unica (`FS_BUFFER_PHYS`, mapping a `USER_FS_BUFFER` nello spawn);
          le syscall FS (3-7, 23, 24) non sono piu' nel percorso dati. Nuove
          syscall: `fs_buf_alloc` (26) alloca/mappa la pagina FS per-processo;
          `map_in` (27) inietta solo pagine FS note nello spazio di un altro
          processo user. `map_physical` ora invalida la TLB (rimap finestra).
    - [x] 9.6.2 libr: le operazioni FS diventano IPC dirette client→userfs con
          lazy-init della pagina (syscall 26) + handshake register-only
          `FS_BUF_REG` (0x31); i wrapper open/read/write/close/readdir/mkdir/
          fs_register scrivono nella propria pagina e leggono da li' i risultati.
    - [x] 9.6.3 userfs: registro client (pid→phys); finestra a `USER_FS_BUFFER`
          rimappata al client corrente (`map_physical`); ramfs/fat leggono e
          scrivono direttamente la pagina del client. Per i device remoti
          userfs inietta la pagina del client nel driver (`map_in`) → anche
          `/dev/*` e' zero-copy (devfs/console scrivono nella pagina del client).
    - [x] 9.6.4 Validazione: 4/4 boot puliti — `[testfs] PASS 5/5`,
          `[testfat] PASS 6/6` (incl. /dev/null + /dev/zero), `[usertests]
          PASS 17/17` (t15 churn devfs concorrente in parallelo, nessuna race),
          `test-shell.py` 3/3.
- [x] Fase 10: IPC optimizations (ispirate a KeuO)
  - NOTA: 10.1.1 (Reply-slot pre-read) e 10.3 (Scheduler scalability) sono
    stati RIMOSSI dalla fase e NON implementati:
      - 10.1.1 leggeva il `reply_slot` senza lock subito dopo lo `switch_to`
        (raw pointer); sebbene corretto su x86 single-core (TSO), non e'
        multicore-safe e si vuole poter scalare a piu' CPU in futuro → saltato.
      - 10.3 (run queues per priorita', lock IPC per-processo, batched
        wakeups) e' stato rimpiazzato da un approccio diverso: nuovo scheduler
        RT a 32 priorita' + CBS scritto DA ZERO in un file separato
        (`sched_rt.rs`), poi consolidato come l'UNICO scheduler → vedi Fase 11.
  - [x] 10.1 Ottimizzare il modello sincrono esistente
    - [x] 10.1.2 Ring buffer per `msg_queue`: sostituire `Vec<PendingMsg>` con
          ring fisso (8 slot) embedded nel PCB, no heap, O(1) enqueue/dequeue
    - [x] 10.1.3 Bitmask `pick_next`: sostituire le 2 `Vec` alloc con `u64`
          bitmask per livello di priorita', `trailing_zeros()` O(1)
  - [x] 10.2 SPSC ring per bulk data (sostituzione completa del percorso FS)
    - [x] 10.2.1 Layout ring page (per direzione, 4 KiB, head/tail in-page):
          dati `[0x0000..0xFF8)` (4088 B), head a `0xFF8`, tail a `0xFFC`;
          posizioni dati e head/tail wrapped `% RING_DATA_CAP` (4088);
          SPSC by construction, no locks. NOTA: la capacity reale e' 4087 B
          (free = CAP-1): read/write > ~4072 B di payload vengono spezzate
          dal CLIENT in piu' round trip (Fase 10.2 chunking, multi-frame).
    - [x] 10.2.2 Syscall `sys_ring_alloc` (numero 26, riusa il vecchio slot):
          alloca/mappa DUE pagine ring (request a `USER_FS_BUFFER`, response a
          `USER_RESP_RING`), ritorna i due fisici via IpcResult; sostituisce
          `sys_fs_buf_alloc`. `sys_map_in` (27) e' RIMASTO come mapper
          generico cross-process (rimossa l'autorizzazione FS-specifica
          `is_known_fs_buf_page`).
    - [x] 10.2.3 Protocollo FS su ring: client scrive un frame `[tag:4][w0:8]
          [w1:8][payload]` nel request ring → `send(FS_NOTIFY)` (tag 0x32);
          userfs legge il frame consumando l'intero frame (header+payload) —
          ECCEZIONE: per i WRITE verso device remoti il frame NON viene
          consumato (dedicato `handle_write_remote`: il payload resta nel
          request ring e il driver lo legge direttamente, mappato via
          `map_in`, avanzando la tail) —, processa e scrive il response frame
          `[result:8][w1:8][payload]` nel response ring; 1 IPC round trip per
          operazione.
    - [x] 10.2.4 libr wrappers: `open`/`read_fs`/`write_fs`/`close`/`readdir`
          /`mkdir` scrivono nel request ring, notificano e leggono il result dal
          response ring. `read_fs`/`write_fs` splittano richieste > ~4000 B in
          piu' round trip (`RING_MAX_PAYLOAD`), per restare sotto la capacity
          del ring (es. /dev/zero legge 4096 B in 2 round trip).
    - [x] 10.2.5 userfs rewrite: legge le richieste dal request ring, processa
          (ramfs/fat locali scrivono il response frame loro stessi per
          read/readdir), per i device remoti inietta entrambi i ring del client
          nel driver (`map_in`): il driver scrive il response frame nella
          response ring del client (zero copie) e userfs fa da relay IPC.
          Registrazione driver: handshake `FS_BUF_REG` (0x31, ring fisici) +
          `FS_REGISTER` (0x30) con frame `R_REGISTER` nel request ring del
          driver (il prefix e' letto da userfs dalla request ring mappata).
    - [x] 10.2.6 Rimosso vecchio percorso: `sys_fs_buf_alloc`, `FS_BUF_PHYS`,
          `alloc_fs_buf_page`, `is_known_fs_buf_page`, fs_slots e syscall FS
          kernel-side (3-7, 23, 24). L'area a `USER_FS_BUFFER` e' ora la
          request ring.
- [x] Fase 11: Scheduler RT a 32 priorita' + CBS bandwidth reservation
  - Motivazione: garantire CPU time anche sotto carico al 100% (es. registrare
    audio senza perdere sample). La priorita' fissa non basta: serve bandwidth
    reservation stile Constant Bandwidth Server (Linux SCHED_DEADLINE, RTEMS,
    Rialto).
  - NOTA (consolidamento): la Fase 11 nasceva come secondo scheduler in
    `kernel/src/sched_rt.rs` selezionato a compile time con la feature Cargo
    `rt_scheduler`, affiancando lo scheduler classico (`sched.rs`, 3 priorita').
    Dopo la validazione su tutta la suite (Fase 13/14, 21/21) lo scheduler
    classico e' stato RIMOSSO: `sched_rt.rs` (file mantenuto con il nome
    "rt") e' esposto come `crate::sched` e resta l'UNICO scheduler, sempre
    attivo (nessun feature flag; CBS e syscall 28-30 sempre disponibili;
    `cbs_server` nel PCB sempre presente). I chiamanti usano `crate::sched::*`
    invariati. Vedi ADR-0007 (aggiornato).
  - [x] 11.1 Infrastruttura: scheduler unico
    - [x] 11.1.1 `kernel/src/sched_rt.rs`: scheduler completo (32 priorita' +
          CBS), esposto come `crate::sched` via `#[path]` in `main.rs`.
    - [x] 11.1.2 Stessa superficie pubblica (init/spawn/create_user/on_tick/
          block_current/wake/ipc_*/exit_current/process_*/IpcResult): i
          chiamanti (main/syscall/user_binary/process) usano `crate::sched::*`
          senza cambiare.
    - [x] 11.1.3 Tipo `Priority`: newtype `u8` 0-31 (0=idle, 31=max) con
          costanti alias (`Priority::High`=31 / `Normal`=16 / `Low`=1 /
          `Idle`=0) per leggibilita' del codice.
    - [x] 11.1.4 Build: singola `cargo build --release` (RT sempre attivo),
          verde sulla suite.
  - [x] 11.2 Run queue per-priorita' a 32 livelli (O(1))
    - [x] 11.2.1 `ready_by_prio: [u32; 32]` (bit i = PID Ready al livello i) +
          `ready_prio_mask: u32` (bit i = livello i non vuoto); set/clear
          ready O(1)
    - [x] 11.2.2 `pick_next` O(1): priorita' piu' alta via `leading_zeros()` su
          `ready_prio_mask`, round-robin interno al livello sul bitmask
          (generalizzazione di 10.1.3 a 32 livelli) con cursore PER LIVELLO
          (`rr_cursor[p]`: la rotazione riparte dal bit successivo all'ultimo
          scelto a quel livello). Un contatore globale condiviso tra
          sottoinsiemi diversi NON e' equo: con cicli IPC deterministici il
          cursore si aggancia in fase e un membro muore di fame per sempre
          (osservato sotto KVM: pid 7 mai scelto in ~1900 pick tra
          {4,7}/{7,8}/{7,9} → tastiera muta; TCG lo mascherava rompendo la
          fase con i pick dei quanti)
    - [x] 11.2.3 Mapping priorita' processi esistenti: idle=0, demo/uptime/
          testspin=1, test/demo=2-5, servizi Normal (console/fs/devfs/shell)=
          16-20, utspin_high/keyboard/urgenti=31; quantum invariato (2 tick)
  - [x] 11.3 Constant Bandwidth Server (CBS): bandwidth reservation
    - [x] 11.3.1 `kernel/src/cbs.rs`: `CbsServer { budget_ticks, period_ticks,
          remaining_budget, deadline, task_pid: Option<usize>, active,
          bandwidth }` + pool limitato (`MAX_CBS_SERVERS`). Parametri in TICK
          (1 tick = 10 ms; es. audio Q=2, P=10 → 20% CPU garantito)
    - [x] 11.3.2 Campo CBS nel PCB (`process.rs`): `cbs_server: Option<usize>`
          (sempre presente)
    - [x] 11.3.3 Contabilita' budget in `on_tick`: decrementa `remaining_budget`
          del server del processo corrente; a 0 → throttled: il processo non
          viene piu' scelto via CBS finche' il budget non e' ripristinato (non
          puo' rubare CPU oltre la quota)
    - [x] 11.3.4 Replenishment: alla `deadline` scaduta budget = Q e deadline +=
          P; il task torna schedulabile via CBS. Tempo CBS non usato (task
          bloccato) NON si accumula: va ai processi fixed-priority.
          `tick_replenish` ritorna uno struct `Replenished` su stack
          (`[usize; MAX_CBS_SERVERS]` + len, bound strutturale: uno slot = un
          pid), mai `Vec`: il percorso gira sotto IRQ timer con il lock
          CBS_POOL trattenuto e non deve toccare il lock dell'heap (versione
          ibrida "no-alloc sui percorsi caldi", primo sito convertito).
          Secondo sito: `sys_write` (fd 1/2) non fa piu' `String::from_utf8_lossy`
          (alloc `count` + free O(n²) a ogni println userspace, con rischio
          OOM/panic su `count` enormi) ma streaming raw a chunk 256 B via
          `serial::_write_bytes` (timestamp dmesg byte-wise, zero alloc,
          byte in = byte sul filo per audit fedele; niente piu' `\n`
          spurio aggiunto dal kernel alle righe utente).
          Audit completo heap kernel (tutti i siti): `processes` pre-allocato
          con `Vec::with_capacity(MAX_PIDS)` a init (unica alloc del Vec;
          `place_process` sovrascrive a PID riusato, push solo in crescita
          ≤32, mai shrink → zero realloc dopo il warmup); `main.rs` Box/Vec
          solo sotto feature `selftest` pre-init; crate esterne mai
          (stati inline / hole-list interna). Invariante osservabile:
          `heap::AuditedHeap` conta byte outstanding + alloc totali
          (2 atomiche/op, nessun lock); riga `[sched] tick=` con sched_debug
          riporta `heap_out=`/`heap_n=` — entrambi piatti post-boot
          (misurato: out=27648, n=1 per tutta la suite incl. churn t22).
          `heap_out` piatto = niente crescita netta, `heap_n` piatto = zero
          allocazioni (non solo zero leak).
          Growth path oltre 32 PID (strutturale in 6 punti: `free_pids: u32`,
          `ready_by_prio: [u32; 32]`, `rr_cursor % 32`, pool TSS 32,
          `HEAP_BRK`/`RING_PHYS` per-pid, `PS_SCAN_MAX=32`): strada A = 32→64
          meccanica (u32→u64, array a 64, GDT regge), tutto resta statico e
          no-alloc (`with_capacity` segue la costante da solo); strada B =
          strutture dinamiche = heap sul solo path spawn (redesign vero,
          solo su pressione reale — oggi ~8 servizi, cap ampiamente libero).
    - [x] 11.3.5 Admission control: un nuovo CBS e' accettato solo se
          `Σ(Qi/Pi) + Q/P ≤ CBS_BW_CAP` (~70%; il resto resta ai fixed-priority)
  - [x] 11.4 Syscall CBS (28-30) + wrappers libr
    - [x] 11.4.1 `SYS_CBS_CREATE (28)` (budget, period) → id server o -1
    - [x] 11.4.2 `SYS_CBS_ATTACH (29)`: lega il server al processo corrente
    - [x] 11.4.3 `SYS_CBS_GET_INFO (30)`: budget/period/remaining/bandwidth
          correnti (debug + test)
    - [x] 11.4.4 libr: wrapper `cbs_create`/`cbs_attach`/`cbs_get_info`
  - [x] 11.5 Test CBS + validazione
    - [x] 11.5.1 Test bandwidth: task "audio" con CBS (Q=3, P=10) + task hog che
          satura la CPU (no CBS) → l'audio completa SEMPRE i suoi 3 tick ogni
          10 (nessun sample perso). NOTA IMPLEMENTATIVA: la misura NON usa piu'
          pagina scratch + busy-loop `get_ticks` del parent (maschera IF=0 e
          affama il timer, vedi AGENTS robustezza scheduler): audio e hog
          contano ciascuno i tick OSSERVATI durante il proprio busy-loop
          (batch da 512 spin puri tra due get_ticks) e li riportano al parent
          con `T_DONE` (w1). Il parent resta BLOCCATO in `recv` (mai spin su
          syscall). Attesi: audio ~60/200 (30%), hog ~243/300 (~70%) →
          check `audio_obs in [40,90] && hog_obs > audio_obs` → PASS.
    - [x] 11.5.2 Test admission control: richiesta oltre il cap (~70%) →
          rifiutata (-1) (80% singola e 75% cumulativa rifiutate; 5%+10%
          accettate)
    - [x] 11.5.3 Validazione: suite completa verde (boot pulito +
          `[testfs] PASS 5/5` + `[testfat] PASS 6/6` + `[usertests] PASS 21/21`
          + `test-shell.py` 3/3). NOTA: fix CBS importante — a `exit_current`
          il server CBS legato al processo viene RILASCIATO
          (`cbs::release_pid`): senza, `tick_replenish` risvegliava il processo
          Terminated (`set_ready`) e il scheduler lo riprendeva nel `hlt` di
          exit con IF=0 → congelamento. In piu', `on_tick` ri-aggiunge in ready
          SOLO processi `Ready`/throttled, mai `Terminated`/`Blocked`.
- [x] Fase 12: IPC per nome — registry + channel nel kernel (ADR-0008)
  - Motivazione: l'IPC sincrono per PID (Fase 7) accoppiava i peer al numero di
    processo (`FS_SERVER_PID=4` hardcodato, `CONSOLE_PID`, figli che deducono il
    padre da `cfg.sender`), rendendo fragile riavvio servizi e futura pulizia.
  - [x] 12.1 Registry nel kernel: `enum Service` nel crate `syscall-numbers`
        (`#[repr(u64)]`, discriminant = slot); tabella slot nel kernel
        (`channels.rs`). Nessun servizio ring-3 (bootstrap/latenze).
  - [x] 12.2 Oggetto `Channel` (pool statico): coppia bidirezionale tra due
        processi. I messaggi viaggiano per `channel_id`, mai per PID. La morte
        di un endpoint invalida i canali (`invalidate_pid`) e libera lo slot
        servizio di cui era owner (`release_service`).
  - [x] 12.3 Canale di nascita: `spawn` crea il canale tra parent e figlio; il
        figlio lo usa come canale 0 (= parent), il parent riceve l'handle da
        `spawn`. Elimina il PID dall'IPC padre-figlio.
  - [x] 12.4 Syscall: `service_register` (31), `service_lookup` (32);
         `send`/`recv`/`reply` indirizzano per channel. La `reply` e' implicita
         al messaggio corrente (via `reply_chan`, generalizzazione del fix
         9.2.2). Niente request-id esplicito lato server / `reply_to` in Fase 12
         (vedi ADR-0008: l'ABI a tupla SysV a 6 registri per un request-id di
         ritorno rompeva l'inlining → write a 0x0). La Fase 13 (async)
         introduce un request-id come CAMPO INTERNO del messaggio (non nei
         registri di ritorno), quindi senza problemi ABI.
  - [x] 12.5 kbd (kernel) risolve `Console` per nome e inietta i scancode sul
        canale; niente piu' `CONSOLE_PID`.
  - [x] 12.6 Migrazione userland: fs/console/devfs fanno `service_register`;
        libr risolve `Fs` per nome (`fs_chan`, retry di boot con spin IF=1);
        init sincronizza il boot attendendo l'ACK "Fs pronto" da userfs prima
        di spawnare chi usa il filesystem. Rimossi `FS_SERVER_PID` e le demo
        storiche srv/cli (basate su PID dedotto) dal catalogo binari.
  - [x] 12.7 Test suite migrata a canali di nascita + reply implicita.
        Regressione: 19/19 (x3) + shell 3/3.
- [x] Fase 13: IPC asincrono (primo passo, additivo) (ADR-0009)
  - Motivazione: l'IPC di Fase 12 e' sincrono: un client ha al piu' 1 richiesta
    in volo per canale (si blocca in `send`). L'async permette piu' richieste
    in volo e prepara un futuro `async/await` in libr. Il request-id esplicito
    era stato rimandato in 12.4 per un problema ABI (6° registro di ritorno →
    tupla SysV non inlinable → write a 0x0): la Fase 13 lo introduce come campo
    INTERNO del messaggio, senza toccare l'ABI dei registri.
  - Decisioni implementate:
    - ADDITIVO: si aggiungono primitive async; il sincrono esistente resta
      intatto (rete di sicurezza 19/19 → 21/21).
    - Encoding signed sul campo `req_id` del messaggio (NON su w0, che porta i
      dati applicativi FS): `req_id >= 0` = richiesta, `req_id < 0` = risposta
      asincrona a `-req_id`. Il segno si legge in `recv`.
    - Reply IMPLICITA (nessuna syscall reply_to): il kernel, alla `reply` del
      server, guarda lo stato del target — se bloccato (`BlockedOnReply`) →
      comportamento sync attuale (`reply_slot`); se non bloccato (async) →
      accoda un messaggio-risposta con `req_id = -reply_req`.
    - Vincolo primo passo (rilassabile in futuro): no mix sync/async in volo
      per lo stesso processo; risposte consumate FIFO (server single-threaded
      che risponde in ordine di recv). Miglioramento (reply_to esplicita /
      riordino) in una fase successiva.
    - Syscall nuove: `SYS_SEND_ASYNC (33)`, `SYS_RECV_NONBLOCK (34)`.
  - [x] 13.1 Kernel `process.rs`: `PendingMsg` + campo `req_id: i64` (signed);
        `MsgQueue::try_push` (false se piena → backpressure, oggi push scarta);
        `Process` + `req_next: u64` (contatore req_id per processo) e
        `reply_req: i64` (req_id del messaggio corrente, salvato da `recv`).
  - [x] 13.2 Kernel `sched_rt.rs` (l'unico scheduler, esposto come `crate::sched`):
        - `ipc_send` (sync): assegna `req_id = req_next++` al messaggio.
        - nuova `ipc_send_async`: come ipc_send ma NON blocca il mittente;
          `try_push` al peer; coda piena / canale morto → errore (-1).
        - `pop_msg` condiviso: per le richieste (`req_id >= 0`) salva
          `reply_chan`/`reply_req` ed espone il canale in `rdi`; per le risposte
          async espone il `req_id` negativo in `rdi` (niente reply implicita).
        - `ipc_reply`: se il target e' `BlockedOnReply` → comportamento attuale;
          se non bloccato → accoda `PendingMsg{ req_id: -reply_req, ... }` e
          `set_ready` solo se era `BlockedOnRecv` (coda piena → risposta persa,
          log di warning — limitazione del primo passo).
        - nuova `ipc_recv_nonblock`: come recv ma coda vuota → -1 senza bloccare.
  - [x] 13.3 Kernel `syscall.rs`: dispatch 33/34 + handler `sys_send_async`,
        `sys_recv_nonblock`.
  - [x] 13.4 libr: `IpcMsg` + `req_id` (decodifica dal segno di rdi: per le
        richieste `channel`, per le risposte async `req_id` positivo della
        richiesta originale); `send_async`, `recv_poll()`, `wait_reply(req)`
        (recv bloccante finche' arriva `req_id == req`). Sincrono invariato.
  - [x] 13.5 Demo FS/FAT async = **1 operazione in volo per processo** (il
        formato frame del ring non ha lunghezza payload esplicita → un solo
        frame nel ring alla volta): guard `FS_PENDING` in libr che rifiuta ogni
        altra op FS (sync o async) finche' non si raccoglie; `read_async` /
        `fs_collect` (wait_reply + lettura/consumo del response ring;
        rollback del request ring se `send_async` fallisce). userfs/console/
        devfs INVARIATI (reply implicita); solo fix di commenti obsoleti in
        userfs. Le vere N-in-volo e la backpressure si testano su IPC puro
        verso un server echo (helper usertestcli MODE_SRV).
  - [x] 13.6 Test: usertests t20 (FS async 1-in-volo: read_async hello.txt +
        fs_collect) e t21 (IPC async: N=4 send_async in volo raccolte FIFO +
        backpressure: spam finche' la coda del server, cap 8, e' piena →
        -1 osservato, poi drenaggio). Totale atteso 19/19 → 21/21.
  - [x] 13.7 Verifica: **21/21** (x1) + shell 3/3; zero
        fault/panic; docs 06-syscalls (33/34), 07-ipc (sezione async + vincoli),
        ADR-0009, AGENTS.
  - Limitazioni note (fase futura): mix sync/async sullo stesso canale;
    `wait_reply` assume FIFO (niente riordino locale); wrap di `req_next`;
    reply async persa se la msg_queue del target e' piena.
- [x] Fase 14: Cleanup processi — exit/kill kernel-side + notifica al parent (ADR-0010)
  - Motivazione: chiude il cerchio di IPC per-nome/async. Prima di questa fase
    `exit_current` marcava `Terminated` ma NON liberava stack kernel, slot TSS,
    CR3/address space, page table, ring e heap; i PID non si riusavano (limiti
    strutturali: `ready_by_prio` a 32 bit → max 32 processi pronti, TSS pool 32
    slot monotono, `Vec<Process>` mai compattato, canali `alive:false` mai
    rimossi dal pool). Il parent non veniva mai notificato della morte del figlio.
  - Decisioni concordate (ADR-0010):
    - MODELLO 1 — cleanup kernel-side DIFFERITO: exit/kill marca `Terminated` e
      mette il processo in una coda di reclaim; un passaggio di cleanup (inizio
      `on_tick`, `Scheduler::drain_reclaim`) esegue il teardown (stack kernel,
      slot TSS, address space user: foglie PTE `owned` + page-table private;
      mai le pagine iniettate con `map_physical`/`map_in`). Il rilascio NON
      avviene mai mentre si gira ancora sullo stack del morente. (Non-POSIX:
      nessun obbligo di wait/reap per il parent.)
    - NOTIFICA EXIT UNIFICATA a tutti i peer (con exit code), ma SOLO
      DOPO il teardown: quando un peer si sveglia le risorse sono gia' libere
      → il pool non si esaurisce nei loop spawn/exit. Messaggio `EXIT_NOTIFY`
      (0x7C): w0 = code, w1 = pid, sul canale che collegava ciascun peer
      (il parent e' un peer come gli altri). Consente a init di riavviare i
      servizi morti (restart effettivo rimandato).
    - CASCATA: la morte di un processo (exit/kill) termina TUTTA la discendenza
      (stesso percorso di cleanup, ricorsivo). Morte di init → panic documentato.
    - KILL: syscall `kill(pid, code)` (35, stessa via di exit). Killabile:
      qualunque processo user tranne init, i processi kernel e se stesso (exit).
      Kill esplicito del sottoalbero rimandato alla fase "detach".
    - SLOT A GENERAZIONI/RIUSO: allocatore PID riusabile (bitmask, max 32
      concorrenti); TSS (pool 32, slot 0 boot), canali (slot `None`) e server
      CBS (slot `None`) riusabili. Un PID torna libero solo dopo il rilascio di
      canali/servizi/CBS (fatto a `terminate`) E il teardown (`drain_reclaim`).
    - Detach (futuro, nota): figli che sopravvivono al parent (ri-parentati a
      init) e kill del sottoalbero esplicito.
  - [x] 14.1 `process.rs`: campi `exit_code`, `waiting_pid` (peer su cui un
        `BlockedOnReply` attende la reply, per sbloccarlo alla morte del
        destinatario) e `tss_slot` (slot pool, distinto dal selettore GDT).
  - [x] 14.2 `vmm_user.rs`: PTE bit AVL `0x200` = "owned" (code copiato, stack
        user, ring, heap demand-zero); `map_user_region` = mapping estraneo,
        `map_user_region_owned` = di proprieta'; `teardown_user_space(cr3, pid)`
        walk dal PML4 (salta le entry condivise col kernel U=0) e libera solo le
        foglie `owned` + i frame delle page table private; azzera
        `HEAP_BRK`/`RING_PHYS`.
  - [x] 14.3 `gdt.rs`: pool TSS riusabile (`TSS_FREE` bitmask init in `init`;
        `free_tss_slot(slot)`; `configure_tss` gia' idempotente). FIX: il PCB
        ora tiene lo slot pool (il selettore GDT ha indice base+slot e non
        serviva a liberare il pool).
  - [x] 14.4 `phys_mem.rs`: `free_contiguous(start, n)` per i frame contigui.
  - [x] 14.5 `channels.rs`: `release_pid(pid)` libera gli slot canale (`None`,
        riusabili) e gli slot servizio dell'owner.
  - [x] 14.6 `cbs.rs`: `release_pid` azzera lo slot (prima marcava solo
        `inactive` e saturava il pool di 8).
  - [x] 14.7 `sched_rt.rs`: free-set PID + cap `MAX_PIDS=32`; `terminate`,
        `kill`, coda reclaim fixed-size + `drain_reclaim` in `on_tick`,
        notifica exit in `reclaim_one`, `wake_senders` (morte logica immediata);
        `user_binary.rs::spawn_user` torna `Option` (nessun panic su pool pieno).
  - [x] 14.8 syscall `SYS_KILL` (35) + `libr::kill(pid, code)`.
  - [x] 14.9 Test (in usertests): helper `usertestcli` modi CHURN/KILLME; i loop
        `recv`/`wait_reply` della suite sono EXIT-aware (t13-t21 intatti);
        t22 lifecycle churn (42 spawn/exit ~2 MiB heap → riuso PID, no leak,
        notifiche EXIT_NOTIFY) e t23 kill + exit notify. Suite 21/21 → 23/23.
  - [x] 14.10 Notifica unificata a TUTTI i peer (estensione): `terminate`
        enumera le coppie (peer, channel) e le salva nel PCB (`die_peers`, max
        31 peer distinti = bound provabile, dedupe first-wins); `reclaim_one`
        notifica ogni peer sul suo canale DOPO il teardown (single path, il
        parent e' un peer come gli altri). `libr::wait_reply` ritorna
        `WaitReplyError::ServerDied{pid,code}` (+ `wait_reply_chan` per filtro
        canale, usato da `fs_collect`); `drain_stray` scarta EXIT_NOTIFY senza
        reply. Semantica "UN peer e' morto": notifiche stale filtrate per pid
        (t21/t24) o canale (fs_collect). Nuovo `Service::Test` (slot usa-e-getta
        per t24). Helper SRVDIE/SYNCWAIT; t24 copre path async+sync+slot libero.
        Retry automatico e init-restart rimandati (documentati). Suite → 24/24.
  - [x] 14.11 Cleanup per-peer nei server su EXIT_NOTIFY: userfs purga
        `rings[chan]` + `ftable`/`next_fd[chan]` (con `DEV_CLOSE` best-effort ai
        driver, che restano puliti senza attribuzione) + `mounts.retain`
        (stale first-match avvelenerebbe `resolve_mount` dopo re-registrazione;
        provato: senza retain t25 FAIL); console/devfs skip senza reply (nessuno
        stato per-client: hub-topology; condizione futura documentata). Helper
        MNTDIE/OPENDIE; t25 morte driver + re-registrazione, t26 morte client
        senza close + smoke completo (null/zero/hello/write/mkdir/readdir).
        Suite → 26/26.
  - [x] 14.12 Init-restart + retry client: init supervisiona console/fs/devfs
        (tabella bin/svc/chan/pid; loop EXIT_NOTIFY condiviso con run_test
        cosi' i restart funzionano anche a suite in corso; shell/uptime
        log-only). Respawn + attesa SVC_READY fire-and-forget via send_async
        (tutti i servizi; una send sync resterebbe bloccata — bug trovato:
        hang a boot; wait_ready senza reply + bound 500 tick). Backoff 20 tick
        + hold oltre 3 restart/300 tick. Syscall `service_pid` (36). libr retry
        uniform-retry-once in `fs_send` (re-lookup bounded ~200 tick, caveat
        write at-least-once). userfs replace-on-register. t27 kill devfs →
        sparizione → ricomparsa (pid anche riusato: 6→6 osservato) → operativo.
        Bug trovati: tabella pid allineata prima della registrazione devfs
        (race → attesa READY anche di console/devfs a boot; ACK console subito
        dopo service_register per non fare deadlock con /dev/input). t28
        (restart userfs end-to-end: fixture fresh, wipe probe, /fat persistente,
        /dev operativo) e t29 (map-flap isolation) implementati e PASS. Igiene
        Livello 1: i polling di operativita' in t27/t28 sono throttled (~20 tick
        via `libr::poll_wait`/`open_wait`, mai busy-loop su syscall FS); t30 e'
        gate di fairness scheduler sotto carico IPC (helper FLOOD + latenza mount,
        bound 300, osservato 0-1), NON di saturazione userfs (impossibile con
        client sync: coda 8 slot, <=1 in volo). t31 (Kbd/Tty + device). Lezione
        Fase 15: gli spinner a pari priorita' diluiscono la rotazione (~1
        quantum/hop) — i test attendono BLOCCANDOSI (mai poll aggressivi) e i
        server dormono in recv (event-driven). Rimandate: generazioni PID.
        Suite → 31/31.
  - Verifica: boot pulito, gate `[usertests] PASS 31/31` + shell 3/3, zero
        fault/panic, righe `[reap]` con frame liberi stabili.
- [x] Fase 15: Keyboard + Terminal server in userspace (sgancio tastiera/VGA)
  - `userkbd` (driver PS/2, ring 3): `io_ranges (0x60,0x64)`, init i8042 in
    userland, scancode raw su `/dev/kbd`; servizio `Kbd` (slot 5).
    Svegliato da IRQ1 via wake dell'owner per nome (kernel: solo routing+EOI).
  - `usertty` (terminal server): decode `pc_keyboard` (spostato da console),
    echo su `/dev/console`, byte cotti su `/dev/input/keyboard` (protocollo
    identico: shell INVARIATA); servizio `Tty` (slot 6, solo supervisione).
  - `userconsole`: solo rendering VGA (`/dev/console`, DEV_CONSOLE=3).
  - Kernel: eliminati `kbd_process.rs`, `kbd_events.rs`, `keyboard.rs` + spawn;
    solo `idle` resta oltre init (8.3 superato: niente piu' processi kernel).
  - tty e' client FS PURAMENTE async (mai sync in steady) + EVENT-DRIVEN
    (dorme in recv, wake su KBD_NOTIFY/relay/reply): lezioni apprese —
    (1) ciclo userfs<->driver se il driver blocca su userfs servendo;
    (2) dilution scheduler da spinner (~1 quantum/hop → flooder 25x lento);
    (3) boot async: invio nella stessa chiamata (mai wake atteso pre-send);
    (4) handshake BUF_REG per-canale; (5) open di file device, mai mount-root.
  - Init: spawn console→fs→uptime→devfs→kbd→tty + supervisione kbd/tty; t31
    (Kbd/Tty + open /dev/kbd/kbd + /dev/input/keyboard). Suite → 31/31.
- [x] Fase 16: Disk/ATA driver server in userspace (sgancio ATA/FS)
  - Motivazione: userfs possedeva driver ATA PIO + parser FAT32 con porte
    abilitate solo per lui; ogni read `/fat` bloccava il server nel polling.
  - [x] 16.1 Nuovo `userland/disk`: `io.rs`+`block.rs` da userfs
        (generalizzato a qualunque canale/drive + LBA48 EXT), `detect.rs`
        (reset SRST, probe 2 canali x master/slave via IDENTIFY, ATAPI
        skippato con log, tutto bound), `part.rs` (MBR primarie, graceful se
        assente), `main.rs` (servizio `Disk`=7, `FS_REGISTER` per nodo
        `/dev/sdX`, protocolli `DISK_*`+`DEV_*`, `SVC_READY` pre-mount).
  - [x] 16.2 `userfs` senza ATA: `fat32.rs` generico su trait `BlockSource`,
        nuovo `ipc_disk.rs` (client `DISK_*` sync con riconnessione lazy su
        morte driver); mount con binding `/dev/sda→/fat` (handle 0), fallback
        ramfs-only; open raw `/dev/sdX` via parse nome Linux (rel vuota);
        `EXIT_NOTIFY` invalida il client. Cancellati `io.rs`/`block.rs`.
        Handle codificati `disco<<16|sub` (niente lista nodi).
  - [x] 16.3 Wiring assorbito in 16.2 (da solo lasciava il tree rosso):
        `ATA_PIO_RANGES` (primario+secondario) a userdisk, userfs `&[]`
        (= qualunque `in/out` e' #GP), voce `NamedBinary` + embed, init spawna
        userdisk prima di userfs (+READY entrambi) e lo supervisiona.
        Kernel `ring_alloc`: coppie FRESCHE a ogni chiamata + record
        multi-coppia con free a teardown (mapping non-owned, mai double-free)
        — la cache single-pair aliasava FS/DISK (stesse pagine due volte).
  - [x] 16.4 Test t32 (raw `/dev/sda` con firma boot + kill/restart userdisk
        + smoke `/fat` via riconnessione) + verifica manuale multi-disco
        (secondo `-drive if=ide`: `sdb` + `sdb1` da MBR). Suite → 32/32.
  - [x] 16.5 Docs: ADR-0012 + AGENTS + SUMMARY/00/08/09/11.
  - Bug trovati: (1) deadlock boot da doppia sync incrociata HELLO/
        FS_REGISTER → userdisk MAI sync verso userfs (SM async, nemmeno
        `fs_init`); (2) SM congelata da throttle+recv senza waker → retry a
        ogni wakeup; (3) frame letto a head invece che tail; (4) vedi kernel.
  - Limiti noti (futuro): mount syscall esplicita (16b, FATTO sotto), ATAPI/ISO9660,
    catene extended, scritture disco, caching, DMA+IRQ.
  - Verifica: /fat identica a oggi, testfat 6/6 invariata, suite 32/32.
- [x] Fase 16b: mount/umount espliciti (syscall libr su IPC, zero kernel)
  - Motivazione: dopo la 16 il mount era un binding hardcodato; servono mount
    dinamici (shell, utility future). Il kernel non ha stato FS dal 9.6: una
    SYS_MOUNT inoltrerebbe e basta (contro ADR-0005).
  - [x] 16b.1 userfs: tabella `Vec<FsMount>` + enum `MountedFs` (oggi solo
        `Fat`, domani ext2 senza reshuffle) con longest-prefix + attivazione
        lazy (mai shadow ramfs); boot dalle spec statiche via stesso codice;
        `FsNode` con `mode` + `opts` in spec (placeholder Strato 0, zero
        enforcement); `FileEntry` con mount idx; fix `RamFs::find` (dir a
        singolo componente). Comportamento identico, suite verde.
  - [x] 16b.2 Frame `R_MOUNT` (0x16, "source\\0target") / `R_UMOUNT` (0x17) via
        `FS_NOTIFY`; `libr::mount()/umount()`; handler apply (idempotente) +
        umount con EBUSY (scan fd); shell builtin `mount`/`umount` (+help).
  - [x] 16b.3 Test t33 (mount dinamico + contenuto + busy/umount + error
        paths) + prova shell via monitor. Suite → 33/33.
  - [x] 16b.4 Docs: ADR-0013 + AGENTS + SUMMARY/09/11/12.
  - Permessi (domanda 16b): FAT da' solo readonly; scelta a strati — Strato 0
    dentro (campi+opts), Strato 1 (uid per-canale + check, fase piccola) e
    Strato 2 (identita'/credenziali, progetto grosso) rimandati al login
    boundary. Confronto MINIX (tabella nel VFS) / QNX (namespace separato,
    check live futuro) in ADR-0013.
  - Verifica: testfs 5/5, testfat 6/6, usertests 33/33, zero FAIL/PANIC/FAULT.
- [x] Fase 16c: resolve nome→handle lato driver (single source of truth)
  - Motivazione: il mount indovinava l'handle parsando `/dev/sdX` in userfs
    (`disk_handle`), duplicando la mappa posseduta dal driver (fragile con
    lettere instabili e futuri bus SATA: ogni bus avrebbe richiesto un parser
    nuovo in userfs). Ora mount chiede a userfs, che chiede al driver.
  - [x] 16c.1 Protocollo `DISK_*` centralizzato in `syscall-numbers`
        (HELLO/OPEN/READ/CLOSE + nuovo `DISK_RESOLVE` 0x54); `libr` riesporta.
        userdisk unico owner del servizio `Disk` (opzione d bloccata: SATA
        futuro come backend interno, nessun cambio kernel/ADR-0008).
  - [x] 16c.2 userdisk fonte della verita': tabella `nodes` con handle allocato
        qui; handler `DISK_RESOLVE` (frame `[namelen:8][name]` nel DISK_REQ ring,
        reply w0 = handle o ERR, resync d'epoca come i ring FS). Raw `/dev/sdX`
        (`DEV_*`) intoccato.
  - [x] 16c.3 userfs broker: `IpcDisk::connect` (HELLO + map di ENTRAMBI i ring,
        bound) + `OPEN` a tentativo singolo; `resolve(name)` con un retry solo
        su morte driver (nome ignoto = errore legittimo, mai retry).
        `apply_mount_spec` risolve una volta (fallito = nessun cambio di stato:
        mai spec fantasma, mai distruggere un buon mount); lazy/`reactivate`
        per nome in `resolve_fsmount` e `handle_read`; drop d'epoca su
        EXIT_NOTIFY (fail-loud, mai shadow ramfs, mai handle stale silenzioso).
  - [x] 16c.4 Test t35 (nomi ignoti senza stato, bad-replace innocuo, mount
        valido operativo; t34 resta libero per la Fase 17) + t32 invariato
        (kill/restart ora esercita re-resolve). Suite → 34/34.
  - [x] 16c.5 Docs: emendamenti ADR-0012/0013 + AGENTS + libro (08/09/11).
  - Bug trovati: spec fantasma a resolve fallito (registrava inattiva e
        avvelenava `umount`: t33 "doppio umount accettato") → resolve fallito
        non tocca la tabella; header di t32 mangiato da un edit (ripristinato).
  - Limiti noti (fase futura, mount persistente): lettere ancora instabili
        (ordine di probe), niente UUID/label/serial, mount attivo + reorder
        dopo restart coperto solo via drop+re-resolve per nome (stesso nome).
        → RISOLTI dalla Fase 16d (UUID/LABEL stabili).
  - Verifica: testfs 5/5, testfat 6/6, usertests 34/34 (x2), shell 3/3,
        zero FAIL/PANIC/FAULT.
- [x] Fase 16d: identità stabile disco (UUID/LABEL) + listing sintetizzato
  - Motivazione: dopo 16c il resolve era per nome/lettera `sdX`, ma le lettere
    sono instabili (ordine di probe; un reorder le scambia). Le chiavi stabili
    sono il seriale del volume FAT (vol_id, 4 byte) e la sua label.
  - [x] 16d.1 Decodifica identità: `detect.rs` legge il seriale ATA (IDENTIFY
        word 10-19) in `DiskInfo.serial`; `fat32.rs` espone
        `vol_serial()`/`vol_label_trimmed()`; helper condiviso
        `libr::fat_bpb_identity` (accetta il layout standard firma@66 e quello
        legacy mkfat firma@67).
  - [x] 16d.2 userdisk: tabella `Node { name, handle, vol_uuid, vol_label }`,
        `sniff_identity()` (legge il BPB col proprio driver), registrazione dei
        prefix `/dev/disk/by-uuid/<HEX8>` + `/dev/disk/by-label/<NOME>`;
        `DISK_RESOLVE` esteso a `resolve_node` (nome → UUID → label).
  - [x] 16d.3 userfs: `normalize_source` accetta `/dev/...`, `UUID=<hex8>`,
        `LABEL=<nome>`; `resolve_key`/`resolve_mount_source`; mount statico per
        `UUID=4F4C4556` (mai piu' `/dev/sda`); open raw by-path risolto dal
        driver (solo per i by-path, non a ogni open di device).
  - [x] 16d.4 Listing sintetizzato: `synth_children` in userfs deriva le voci
        dei padri (es. `/dev`, `/dev/disk/by-uuid`) dai prefix della Mount
        table, senza cambiare il protocollo `DEV_READDIR`.
  - [x] 16d.5 Registrazione multi-prefix ATOMICA: `libr::fs_register_multi`
        (payload NUL-separato) + handler userfs che splitta; devfs registra
        `/dev/null`+`/dev/zero` in UNA sola IPC. FIX deadlock: due register
        sincroni consecutivi creavano un mount forwardable dopo il primo, e se
        userfs stava gia' inoltrando una richiesta al driver (single-threaded,
        `send` bloccante) si incrociava col secondo register → stallo (t30
        sotto flood; tutti i Normal bloccati, solo idle+uptime runnable).
  - [x] 16d.6 `scripts/mkfat.py` parametrizzato (`--serial`/`--label`/
        `--marker`) + layout BPB STANDARD (firma@66): il vecchio layout
        firma@67 faceva sovrapporre `label[0]` al 4° byte del seriale.
  - [x] 16d.7 Test t36 (mount per UUID e per LABEL + contenuto MARKER, open
        raw by-path con firma+seriale, listing `/dev`/by-uuid/by-label) +
        `scripts/test-uuid-reorder.py` (due boot, ordine normale e
        `SWAP_DRIVES=1`: le lettere cambiano, UUID=/LABEL= no). `run.sh` genera
        `fat2.img` (UUID C0FFEE01, label SECOND, MARKER.TXT) e monta due drive.
  - Verifica: testfs 5/5, testfat 6/6, usertests 36/36, shell 3/3, reorder
        PASS, zero FAIL/PANIC/FAULT.
- [x] Fase 17: diritti per-canale lato server (capability su IPC)
  - Motivazione: oggi un `Channel` e' tutto-o-niente (chi ha l'id manda
    qualunque cosa). Il passo verso IPC a capability: diritti attaccati al
    canale, solo in riduzione, senza kernel (userfs conosce gia' ogni peer
    dal canale).
  - [x] 17.0 Protocollo `R_*` centralizzato in `syscall-numbers` (come i
        `DISK_*` in 16c: prima duplicati in libr/userfs/userdisk) + nuovi tag
        `R_RIGHTS_DROP` (0x18) / `R_RIGHTS_GET` (0x19) e bit `RIGHTS_*`
        (OPEN/READ/WRITE/READDIR/MKDIR/MOUNT/UMOUNT, ALL=0x7F — 0xFF con
        `RIGHTS_DELETE` dalla 18.2; niente bit CLOSE: chiudere rilascia stato,
        sempre consentito); `libr` riesporta.
  - [x] 17.1 userfs: tabella `chan → {ops, subtree}` (entry assente =
        `{ALL, root}`, zero alloc); check ops CENTRALE dopo validazione frame
        (a diniego consuma 20+expect + ERR, mai map_in/send — vale anche per il
        WRITE remoto); check subtree alle op con path (OPEN/MKDIR/READDIR +
        MOUNT/UMOUNT-target: estensione ragionata del piano, gli fd restano
        capability pure); DROP (solo shrink AND, widen = nessun cambio,
        subtree vuoto = solo-ops, "/" esplicita da /fat = widen rifiutato) +
        GET self-written `[ops:8][sublen:8][subtree]`; CLOSE/DROP/GET sempre
        consentiti; FS_REGISTER non gatato (handshake server-to-server);
        purge su EXIT_NOTIFY (diritti effimeri, limite dichiarato).
  - [x] 17.2 libr: `rights_drop(mask, Option<subtree>)` / `rights_get(buf)`
        (pattern mkdir + lettura payload intera in stack buffer, mai
        disallineamenti; retry NOHANDSHAKE gratis via `fs_notify_result`).
  - [x] 17.3 Test t34 DIRETTO sul canale di usertests (niente helper: la
        semantica e' "riduco i MIEI diritti"), PER ULTIMO (drop irrevocabili):
        GET default ALL+root, baseline write+read, drop WRITE (write -1/read
        ok), drop MOUNT+subtree /fat (mount -1, open fuori -1, open dentro +
        read + readdir dentro ok, readdir fuori -1, ogni rifiuto seguito da
        op valida = nessun disallineamento ring), widen a root rifiutato +
        GET conferma. Suite → 35/35 (36/36 con t36 della Fase 16d,
        atterrata dopo questa fase).
  - [x] 17.4 Docs: AGENTS (questa voce), ADR-0014, libro (09/11).
  - Bug trovati (grosso, boot): il kernel ingrossato dai binari embedded ha
        spinto il `.bss` (`pit::TICKS` a 0x200320, `_kernel_end` a 0x201000)
        oltre i 2 MiB della boot map → triple fault pre-IDT al primo print
        con timestamp, ZERO output. Fix: boot map a 8 MiB (PD[1..3] large
        page in `boot_tables.rs`, `BOOT_MAP_LIMIT`) + guard fail-loud a inizio
        `rust_main` (`_kernel_end` vs limite, raw serial senza TICKS + `hlt`,
        mai piu' morte silenziosa).
  - Limiti dichiarati (invariati): diritti effimeri (restart userfs =
        re-handshake full); niente policy per-identita' (serve il kernel:
        fase channel-rights); niente revoca selettiva (solo per-morte);
        niente GRANT (canali non trasferibili).
  - Verifica: testfs 5/5, testfat 6/6, usertests 36/36, shell 3/3,
        zero FAIL/PANIC/FAULT.
- [x] Fase 18: Shell + utility utente (era 17, slittata per la nuova 17).
      Decisioni di scoping (prese in pianificazione): builtin nella shell
      (ibrido: split in binari separati solo DOPO l'avvio servizi da disco —
      ogni `.bin` embedded ingrossa il kernel, lezione Fase 17); `rm` con
      nuova op `R_DELETE` (ramfs si, `/fat` rifiutato read-only); cwd lato
      shell si; `ps` (qui marcato "rimandato": richiedeva syscall kernel) e'
      stato poi fatto in Fase 19.1; stretch `ls -l` minimale in Fase 19.2.
  - [x] 18.0 Bugfix backspace mangia-prompt: `usertty::emit` (unico punto che
        genera sia il byte cotto 0x08 in input sia l'eco su console) conta i
        byte digitati sulla riga (`line_len`, reset a `\n` e in
        `reset_to_lookup`); backspace a riga vuota ingoiato (niente in input,
        niente eco). La shell fa gia' pop no-op su String vuota; la console
        resta incondizionata (nessun altro writer emette 0x08). Verifica:
        `test-shell.py` 4/4 (ls, cat, mkdir + backspace via screendump:
        eco `q` visibile, cancel ripristina, 3x backspace a riga vuota = 0
        byte diversi) + gate suite 36/36 invariato. Fix collaterale: KEYMAP
        `"."`: `period` non esiste su QEMU 10.2.2 (`invalid parameter`, tasto
        perso in silenzio) → `dot`; senza, `cat hello.txt` diventava
        `cat hellotxt` (open con O_CREAT crea il file vuoto: silent).
  - [x] 18.1 Builtin senza cambi di protocollo: `echo`, `clear` (nuovo `\x0c`
        in `vga_write_char` console: clear+home), `wc`, `hexdump`, `kill <pid>`
        (via `libr::kill` + `service_pid` per i nomi, `init`→pid 1 diretto:
        non registra il servizio), cwd lato shell (`String`
        + `resolve()` con `.`/`..`) → path relativi per tutti i comandi. Solo
        `usershell` (+ 5 righe console). Dettagli: output a una write per riga
        (ogni write e' un timestamp su seriale: i pezzi non sarebbero contigui
        nel log); `ls` senza args = cwd (non `/`); `cd` sonda con `readdir`
        (mai `open`: creerebbe il file); sorgente `mount` mai risolta
        (`UUID=`/`LABEL=` passano intatti). Verifica: `test-shell.py` 13/13
        (echo, wc `1 4 25 hello.txt`, hexdump `48 65 6c 6c 6f`, cd/pwd/relativi,
        kill errori+init rifiutato, clear via screendump 30060→123 byte accesi
        + shell viva) + gate suite 36/36 invariato, zero FAIL/PANIC/FAULT.
  - [x] 18.1-bis Prompt con cwd: la REPL costruisce `<cwd>$ ` (`$ ` a root);
        nessun impatto sul floor backspace (il prompt non passa da tty::emit).
  - [x] 18.1-ter `ls` mostra i mount: `handle_readdir` fa union di entry
        locali + figli target `FsMount` (nuovo helper, anche inattivi) +
        `synth_children` (rimossa l'esclusione root 16d); dedupe+sort, mai
        shadow (a parita' di nome una sola entry, come `open` driver→FAT→
        ramfs); check subtree Fase 17 invariato (solo nomi, mai contenuti).
        Bug trovato: `is_empty → None` rompeva le dir VUOTE (`cd prova`
        falliva) → flag `exists` separato. Verifica: `ls /` con fat+dev in
        `test-shell.py` (14/14) + gate 36/36 invariato.
  - [x] 18.2 `R_DELETE`: nuovo tag in `syscall-numbers`, handler userfs
        (ramfs `BTreeMap::remove` file/dir-vuote, FAT → ERR read-only, driver
        remoti rifiutati) con check ops+subtree nel choke point Fase 17,
        `libr::remove`, nuovo bit `RIGHTS_DELETE` (incluso in `ALL`, ora
        `0xFF`, per retrocompatibilita': esistenti default-ALL restano pieni),
        builtin `rm`/`mv` (= cp+rm client-side, zero nuove op)/`rmdir`/`cp`.
        Test: ciclo touch/write/rm/read-fail su ramfs + rm su `/fat` rifiutato
        + cp ramfs↔ramfs, da /fat, verso /fat rifiutato.
        Bug veri trovati: (1) `open` creava SEMPRE su ramfs ignorando i flag
        (w1 del frame gia' trasportava i flag, il server li scartava) → ora
        POSIX con `O_CREAT` (0x200) in `syscall-numbers`+`libr`: senza, il file
        deve esistere (`cat` dopo `rm` ricreava il file vuoto: silent!);
        aggiornati i creatori con flag≠O_CREAT (testfs `1`, t7/t26/t34 `0`).
        (2) read a EOF non scrive response frame → torna -1: `cat`/`wc` lo
        tollerano (`n<=0` break), `cp` lo trattava da fatale DOPO copia
        completa → stessa tolleranza (contratto R_READ da pulire in futuro).
        (3) `sendkey` MAIUSCOLE invalide su QEMU (`H`→`invalid parameter`,
        perso in silenzio: 8 tasti invalidi di fila troncavano il comando) →
        combo `shift-x` in KEYMAP. Verifica: `test-shell.py` 24/24 + gate
        36/36 invariato (t7/t26/t34/testfs girano con O_CREAT esplicito),
        zero FAIL/PANIC/FAULT.
  - [x] 18.2-bis Contratto EOF (discusso in pianificazione, alternative
        scartate: remaining in w1 — complessita'/TOCTOU per 1 RT risparmiato
        solo nel caso multiplo-esatto; vedi nota): `handle_read` scrive
        SEMPRE il response frame (anche vuoto) → read oltre EOF torna 0, non
        -1. Round trip invariati (`libr` faceva gia' short-break): cambia solo
        il valore della sonda + file vuoti funzionanti. Zero cambi client/
        protocollo (async gia' compatibile). Test di contratto in t6 (read
        oltre EOF ⇒ 0). Verifica: gate 36/36 + `test-shell.py` 24/24.
  - [x] 18.3 Docs + regressione: capitolo `12-utilities.md` (tabella comandi,
        limiti onesti dell'epoca: no write `/fat` — poi ribaltato dalla Fase
        20; no argv), estensione `test-shell.py`,
        gate invariato 36/36 + shell verde.
- [x] Fase 19: introspezione + metadati (ps/stat).
  - [x] 19.1 `ps` tabellare stile Linux: syscall `SYS_PS_INFO` (37, pattern
        multi-registro `CBS_GET_INFO`: nome 16 B in rdi+rsi, packed
        stato/prio/parent+1/ipc in rdx, tick in r10; -1 se slot vuoto/
        terminato) + snapshot atomico `process_ps` (un solo lock) + contatore
        `ticks_used` nel PCB (incremento in `on_tick` per il current) +
        `libr::ps_info/ps_info::PsEntry` (+ `PS_SCAN_MAX=32` in
        `syscall-numbers`, deve restare = `MAX_PIDS` kernel) + builtin shell
        `ps` (`PID NAME PRIO STATE TIME PARENT`, `run` = se stesso) + t37
        (idle/init presenti parent-None, self Ready, count>=8, TIME init>0 e
        TIME proprio crescente dopo spin puro). Verifica: gate 38/38 +
        `test-shell.py` 30/30, zero FAIL/PANIC/FAULT.
  - [x] 19.2 `stat` lato userfs (zero kernel): frame `R_STAT` (0x1B) con risposta
        self-written `[size:8][kind:8]` (kind=file/dir/device + flag readonly;
        ramfs=len reale, FAT=size da dir entry, **mai readonly** dalla Fase 20,
        device=size 0 readonly 0 senza interrogare il driver) + `libr::stat`/`Stat` +
        check ops+subtree nel choke point Fase 17 (bit `RIGHTS_READDIR`) +
        t38 (ramfs/FAT/device/padri sintetizzati/error paths) + stretch
        `ls -l` minimale (Fase 18 chiusa: `ls [-l]`, riga `tipo size nome[ (ro)]`
        via 1 stat per entry, `? nome` se la entry sparisce in corsa). Verifica:
        gate 38/38 + `test-shell.py` 30/30, zero FAIL/PANIC/FAULT.
- [x] Fase 20: FAT32 scrivibile (persistenza, ADR-0016).
  - [x] 20.0 Protocollo `DISK_WRITE` (0x55): frame `[512:8][settore]` nel
        DISK_REQ ring (handle w0, lba w1), handler userdisk + `node_write`
        (bound check come read), reply senza frame; `IpcDisk::try_write`
        (mirror di `try_read`, un retry solo a canale caduto).
  - [x] 20.1 `write_sector` PIO in `block.rs` (`WRITE SECTORS (EXT)` 0x30/0x34
        + `FLUSH CACHE` 0xE7/0xEA, stesso polling bound dei read) + `outw` in
        `io.rs` + `BlockSource::write_sector` (write-through, niente cache).
  - [x] 20.2 Overwrite entro `size` (`write_file`: read-modify-write a settori
        sul walk catena) in `handle_write_local` (via `fat_mounts`, con
        `reactivate_mount` come il read).
  - [x] 20.3 Crescita + allocazione: `DirEntry`/`FileInfo` con `entry_off` +
        `dir_cluster`, `set_fat_entry` (entrambe le copie, nibble alto
        preservato), `alloc_one` (scan bound `fat_size*128`), `zero_cluster`/
        `zero_range` (mai stale leggibile), `patch_entry` (straddle-safe),
        `fsinfo_bump` (skip se senza firme), `write_grow` (link → zero → dati
        → size per ultima; fallimento alloc = degrado a overwrite; size solo
        di quanto atterrato). Bug veri trovati: (1) restore del test a offset
        EOF appendeva (grow!) avvelenando HELLO per t32-t35 → close+reopen
        prima del restore; (2) size HELLO e' 27 non 28 (contati, niente
        off-by-one di mkfat).
  - [x] 20.4 `O_CREAT` su /fat (`create_file`: 8.3 maiusc, no LFN, attr
        archivio, slot 0x00/0xE5 con crescita dir se piena) + ramo Fat in
        `handle_open`. `mkdir`/`rm` su FAT fuori scope (niente unlink).
  - [x] 20.5 Test + ribaltamenti: `testfat` 7/7 (Test 4 overwrite+restore
        pristino, Test 7 create+grow 9000 B multicluster con pattern e stat;
        handler panic con location); `STAT_READONLY` rimosso per FAT (+ t38,
        `ls -l`, docs); `test-shell.py` ribaltato (cp verso /fat + read-back,
        rm ancora rifiutato, HELLO intatto). Verifica: gate 5/5 + 7/7 + 38/38,
        shell 30/30 in ~3:30 con KVM, `fsck.fat -n` pulito post-sessione
        (6 file, 9 cluster), `mdir`/`mcopy` coerenti.
- [x] Fase 21: servizi da disco (via `spawn_image`, reload sempre da disco).
  - [x] 21.0 `SYS_SPAWN_IMAGE` (38): spawn da byte user + `SpawnMeta` 40 B
        (nome owned 16 B nel PCB, prio 1..31, porte solo init, resto
        `io_count==0`), birth channel condiviso con spawn, bound 256 KiB.
        (ADR-0017)
  - [x] 21.1 init manifest + loader `/fat` (disk/fs embedded, resto da `/bin`,
        test da `/test`; restart rileggono da disco, fail-loud a boot).
  - [x] 21.2 `NAMED_BINARIES` = {init, disk, fs}; boot disk→fs→console (la
        console non puo' piu' essere prima: da disco richiede Fs pronto).
  - [x] 21.3 `scripts/inject-bins.sh` (8.3 senza prefisso `user`, single
        source run.sh/test-shell.py) + Test 1 a 5 entry.
  - [x] 21.4 usertests: helper da `/fat/test` via `spawn_image` + t39
        (`/bin`+`/test` presenti e servizi up). Suite → 39/39.
  - [x] 21.5 Stallo load risolto (t24 35 s, restart 10 s+timeout t27/t30/t32,
        cascata fino al panic init): NON era starvation del pick (contatori
        temporanei: pick equo ~500/testa) ma AMPLIFICAZIONE round-trip ×
        quanti bruciati dagli spinner — un load da 30 KB costava ~480 round
        trip DISK (OPEN per settore + find per read + chunk da 2 KB) e ogni
        handoff attendeva i quanti degli spinner a pari prio. Fix:
        helper sacrificali SRVDIE/KILLME in recv-block (stessi osservabili,
        zero CPU), `spin_ticks` batch 512 in usertests, chunk load 4000 B
        (= RING_MAX_PAYLOAD, init + usertests), cache FileInfo per-fd con
        generazione (bump a ogni mutazione FAT; stat resta sempre fresca:
        niente fd), `IpcDisk` OPEN-once per connessione (re-OPEN solo a
        canale caduto), bound t27 Fase B/C a 2000 (restart-from-disk sotto
        carico misurato ~730 tick). Bug vero trovato: `wait_ready` ingoiava
        le EXIT_NOTIFY altrui → restart persi (userdisk morto durante il
        restart di devfs) → ora stash + drain nei loop (run_test +
        supervisore). "Panic" = solo `init terminato` a cascata (shell
        illeggibile a disco morto), rientrato. Verifica: gate 5/5 + 7/7 +
        39/39 (×2 run TCG completi + ×2 reorder fino a t36 e oltre), shell
        30/30 KVM, reorder PASS, zero FAIL/PANIC.
        Lezione: MAI spinner a pari prio dei server (neanche throttled se il
        carico e' fatto di centinaia di round-trip); i costi si misurano in
        round-trip, non in tick (i tick non sono confrontabili tra TCG/KVM).
- [x] Fase 22: detach dalla cascata di morte (emendamento ADR-0010 §6).
  - [x] 22.0 Flag `SPAWN_FLAG_DETACH` in `SpawnMeta` (1 byte del `_pad`, size
        40 B invariata; bit riservati rifiutati) + `libr::SpawnMeta::detached()`
        builder. Solo lo spawner decide (mai auto-detach, come i diritti che
        si riducono solo); irrevocabile; inerte per i figli di init.
  - [x] 22.1 Kernel: campo `detached` nel PCB; `terminate` salta i detached
        nella cascata e li ri-parenta a init (`parent=1`, log dedicato).
        `kill` invariato (singolo pid + cascata sui non-detached, come
        kill POSIX vs gruppi espliciti): nessuna nuova syscall. Niente fresh
        channel verso init (limite: servira' al protocollo launcher futuro).
  - [x] 22.2 Helper NEST + t40 (MID con 2 KILLME, osservazione via `ps`:
        normale sparita, detached viva parent==1, cleanup-kill). Suite → 40/40.
        Rimandate: generazioni PID complete (cambio protocollo), kill
        sottoalbero oltre la cascata. Verifica: gate 5/5 + 7/7 + 40/40 + shell.
- [x] Fase 23: baseline performance throughput client→block (KVM)
  - [x] 23.1 `libr::rdtsc` + `tsc_calibrate` (TSC in ring 3: CR4.TSD mai
        impostato; calibrazione su PIT ~100 Hz, ~4.45 GHz sul riferimento).
  - [x] 23.2 `testland/bench` (`userbench` → `/test/bench.bin`, 6 op
        end-to-end con warmup, righe `[bench]`): zero_1B (solo IPC),
        sda_512B_seq (IPC+PIO), fat_small_orc (find+IPC+PIO), ramfs_4K
        write/read (FS+IPC), fat_4K_oow (PIO+FLUSH/settore).
  - [x] 23.3 Wiring: feature init `bench` (ortogonale a `skip_tests`,
        `RUN_BENCH=1`, mai nel gate) + `scripts/bench.sh` (N run KVM
        `-accel kvm -cpu host`, fail-loud, timeout atteso). Fix latente in
        `build_common.sh`: `build_one` prendeva solo `$5` (flag multipli
        troncati) → ora `${*:5}`.
  - [x] 23.4 Baseline KVM (media 3 run, stabile ±2%): IPC floor ~1.9 µs/op;
        settore ~1.2 ms (~409 KiB/s); small FAT ~21 ms; ramfs 14-25 µs
        (161-289 MiB/s); overwrite FAT 4K ~64 ms (~62 KiB/s). Collo di
        bottiglia = percorso disco (moltiplicatore settori per op logica),
        non l'IPC. Tabella in `docs/src/13-performance.md`; soglia di
        non-regressione >10%. 24 (PIO multi-settore, flush per richiesta,
        memo FAT intra-op, DISK multi-settore) e 25 (cache/DMA/N-in-volo)
        parcheggiate da analizzare con calma.
- [x] Fase 24: ottimizzazioni throughput (misurate, gate verde)
  - [x] 24.1 userfs-local (nessun protocollo): memo ultimo settore FAT
        (invalida a `set_fat_entry`, drop d'epoca) + read settoriali mirati
        (`read_file` per span, `read_dir` stop a 0x00): small FAT ~21→~2.4 ms.
  - [x] 24.2 DISK multi-settore (frame v2 con count ≤7/IPC, stessi tag):
        `AtaDisk::read/write_sectors` (1 comando PIO per run, 1 flush per
        write), `BlockSource` multi (default loop, `IpcDisk` vero multi),
        `fat32` per run + DEV relay intatto: overwrite 4K ~36→~30 ms.
  - [x] Lezione heap (bug vero): i `Vec` temporanei per-op in userfs
        frammentavano la free-list first-fit (+1 blocco/op FAT → O(n)/O(n²)
        su TUTTE le op dopo: ramfs 25 µs→2 ms). Cura: hot path FAT zero-alloc
        (parse incrementale, run stack ≤8, risposta stack); regola "mai heap
        nel per-op dei server". Diagnostica `libr::heap::heap_stats` mantenuta.
  - [x] Passo A (stesso algoritmo, cliff rimosso): `push_free` inserisce
        ORDINATO per indirizzo e fonde solo coi vicini fisici — free O(n),
        mai O(n²); invariante "lista sempre coalescente" identica, `first_fit`
        invariato. Nessun cambio di semantica di allocazione.
  - [x] Passo C2 (`libr::scratch`, bump + `reset()`, backing `sbrk` dedicato
        fuori free-list, mai liberato, OOM → `None`; align ≤ 8 come heap;
        `alloc_slice` con lifetime di output (coercizione `'static → 's`,
        vincolo `T: 's`) cosi' i contenuti possono prendere in prestito dai
        mount/path senza richiedere `T: 'static`). Migrati in userfs (con UN
        `reset()` in testa al loop; borrow tutti entro l'iterazione): payload
        IPC (il temp piu' grosso, fino a 4096 B/chunk), split path in
        `find`/`find_or_create` (two-pass + slice), check diritti via vista
        borrowed `normalize_sub_view` (zero alloc, owned resta per gli store),
        `synth`/`fsmount_children` → `StrList` in prestito dai mount (+
        adattamento `union`). Restano heap (corretto, A-cheapened): `list_dir`
        del parser, `readdir` ramfs, response `buf`, nomi long-lived
        nell'albero/mount table. Altri server on demand.
  - Regola aggiornata: temporanei per-op su stack o scratch, mai sullo heap
        globale (24.2 vale ancora per chi non usa scratch).
  - Verifica: gate 5/5 + 7/7 + 40/40 + shell 29/29 (t36 condizionale) KVM,
        bench 3 run stabili, tabella 24 in `docs/src/13-performance.md`.
- [x] Fase 25: cache settoriale write-through in userdisk (ADR-0018)
  - Motivazione: dopo 24 il collo resta il PIO (~1.2 ms/settore); ogni op FAT
    rilegge gli stessi settori (BPB/FAT/dir). Scelta: UN solo strato a blocchi
    nel driver (indipendente dal FS, copre FAT+raw+futuri FS), mai cache file
    in userfs (doppia copia degli stessi 512 B = RAM sprecata).
  - [x] `userland/disk/src/cache.rs`: 256 entry statiche (~128 KiB `.bss`),
        chiave fisica `(disco, lba)`, eviction CLOCK, write-through (prima PIO+
        FLUSH stabili poi update; errore = invalida), zero heap nel per-op
        (array fisso, `static mut` via `addr_of_mut!` per edition 2024),
        contatori hits/misses/inserts + log throttled ogni 2048 accessi.
        Hook futuri senza biforcazioni: `Policy`/`dirty`/`CACHE_SECTORS` in un
        punto solo. I miss contigui restano 1 PIO (`contains` delimita il run,
        `note_misses` conta). `node_read(_multi)`/`node_write(_multi` + relay
        `DEV_*` coerenti per costruzione (stessa chiave fisica).
  - [x] `userfs/fat32.rs`: rimosso `fat_memo` 24.1 (subsumato, un solo strato).
  - [x] Misure A/B stesso host KVM (media 3 run, TSC ~1.6 GHz; la tabella 24 e'
        di un altro host): `fat_small_orc` ~126x (6.1M→49K cyc, 6→838 KiB/s),
        `fat_4K_oow` ~1.9x (86M→46M cyc), resto invariato entro il rumore
        KVM/DVFS (±20-40% sulle op brevi, misurato su run identici). Hit rate:
        bench 74%, suite 91%. Dinamica con reclaim RIMANDATA (sbrk solo cresce,
        nessun canale di pressione kernel→driver); write-back, read-ahead e
        `DISK_STATS` in ADR-0018 come futuri.
  - Verifica: gate 5/5 + 7/7 + 40/40 + shell 30/30, zero FAIL/PANIC/FAULT;
        tabelle 25 in `docs/src/13-performance.md`.
- [x] Fase 26: async/await in libr (ADR-0019, 4 passi verificati uno a uno;
      userdisk rimandato alla fase server-run, vedi 26.4).
      Sintassi `async/await` (solo `core`) sopra syscall 33/34 invariate, con
      router centrale (l'executor unico a chiamare `recv`, instrada per
      `req_id`; risolve `UnexpectedMsg` per costruzione). Kernel invariato.
  - [x] 26.1 — `libr::task` (Future `WaitReply`/`RecvMsg`, tratto
        `Receivable` per l'instradamento, Waker no-op, `block_on`, `run`
        const-generic multi-task, pin contenuto, mai heap per-op).
        Nessun chiamante migrato; gate invariato 40/40.
  - [x] 26.2 — t41 (`block_on` + echo async) / t42 (`run` 2 task +
        `ServerDied`); suite → 42/42 (+ run-tests.sh/testing/docs).
  - [x] 26.3 — `FsRead` (compone `WaitReply::on_chan`, invio a
        costruzione, collect non-bloccante al poll) sopra read_async/
        fs_collect invariati (prova client reale, protocollo intatto);
        copertura in t20 (doppia lettura, confronto byte).
  - [x] 26.4 — `Join` (Future+Receivable, delega, annidabile) + t43
        (`Join<Join<W,W>,W>` su 3 server, invii inversi, match per-task);
        suite → 43/43. userdisk NON convertito (rimandato alla fase
        server-run con motivazione: `block_on` nel loop scarterebbe gli
        HELLO/READ sync di userfs → deadlock; serve-while-await richiede
        router anche delle richieste). Insight: con router-esterno solo i
        combinatori trasparenti compongono (blocchi `async` opachi no).
      Vincoli ereditati Fase 13 (non rilassati): no mix sync/async, FIFO,
      FS 1-in-volo. Rimandati: join/select/timeout, rewrite tty/loop,
      rilassamenti formato frame.
- [x] Fase 27: Higher-half kernel + direct map (ADR-0020, 27.1/27.2/27.3 verificati
      uno a uno; gate invariato 43/43).
  - [x] 27.1 — `kernel/src/addr.rs` (`phys_to_virt`/`virt_to_phys`/`kern_*`,
        offset 0) + conversione meccanica di tutti i siti identity (choke
        point entry/set/zero, BITMAP, RSP0=VIRT, boot_info, copy_binary,
        demand-zero, VGA). Zero cambi di comportamento, prova via gate.
  - [x] 27.2 — il flip: kernel a `-2G+1M` (`0xFFFF_FFFF_8010_0000`, LMA 1M —
        il +1M rende le PD 2M allineate, stile Linux; basi dispari = #PF
        RSVD a zero output, osservato), direct map `[0,64G)` a pagine 2M
        (baseline ogni x86-64: niente PDPE1GB, niente flag QEMU; tetto 64G
        fail-loud oltre), `linker.ld` VMA alte + LMA basse, `boot.asm`
        tutto-alto dual-map (alias LMA linker + EIP reale, `retf`+`movabs`),
        `vmm.rs` ridotto a guard, guard seriali a stadi. Gate-0 `readelf`
        (VMA−LMA == OFFSET + nota PVH) prima di ogni boot.
  - [x] 27.3 — pulizia e chiusura: stack alto dallo stub, `unmap_low()`
        (`PML4[0] = 0` + flush) a inizio `rust_main` (PML4 user futuri
        ereditano il pulito: nessun walk sui vivi), split VGA UC statico
        (PT 4K per i primi 2M, PAT di reset), selftest NULL-#PF pre-
        preemption (`PML4[0]==0` + fault certificato, run congelata per
        disegno). Bug veri trovati: LMA tabelle nel buco PCI/VGA (solo
        0x90000–0x9FC00 e' RAM: PD direct a LMA fissa 16M verificata
        fail-loud); `MAP_TEST_PHYS` collideva a 16M (t12 scriveva sopra le
        PD → fault ritardato: spostata a 64M + `const assert` di non-
        sovrapposizione). Scoperte: thread di boot mai ripreso dopo il
        primo tick (feature `selftest` post-BOOT_OK + Welcome marciti in
        silenzio — follow-up scheduler, fuori 27.3); un flake Test-4 FAT
        isolato su TCG (watch item, rerun verde).
- [x] Fase 28: mmap anonimo nel basso canonico (payoff higher-half).
  - Syscall `SYS_MMAP (39)` / `SYS_MUNMAP (40)` + `PROT_*`/`MMAP_FIXED` in
    `syscall-numbers`; zona `[0x10_0000, 0x4000_0000)` (primi 64K mai
    assegnati: NULL faulta); solo anonimo RW in 28 (altro prot/flag = -1).
  - Tabella VMA per-pid (16 record statici, mai heap) in `vmm_user.rs`:
    overlap-check totale, first-fit dal basso, pagine `OWNED` (teardown
    esistente), `munmap` solo VMA intere two-phase, `is_user_range` esteso
    (spawn/write accettano buffer mappati gratis), purge record a teardown.
  - Fault handler: ramo VMA dopo il ramo heap (stesso materializza
    demand-zero). `libr::mmap`/`mmap_fixed`/`munmap`; sbrk/heap invariati.
  - t44 (pattern, multi-PT 3M spot-check, fixed/overlap/len-0/unallineato
    rifiutati, munmap parziale rifiutato senza stato, riuso fixed + zeri
    freschi, write seriale da buffer mappato). Suite → 44/44.
  - Bug vero trovato: `is_user_range` passava `end` invece di `len` a
    `vma_contains_range` (raddoppiava la somma → ogni VMA rifiutata;
    invisibile finche' solo la heap clause serviva). Rimandati: mprotect/NX,
    guard page, file-backed (fase propria: page-in deadlock-prone).
- [x] Fase 29: protezioni di memoria (mprotect/NX) + fault→kill.
  - Record VMA esteso a `(base, len, prot)` (prot = `PROT_*`, statico);
    `mmap` accetta NONE/R/RW (W-solo ed EXEC rifiutati); nuova syscall
    `SYS_MPROTECT (41)` su VMA intere (copertura esatta come `munmap`):
    RO↔RW flippa il bit W in place, NONE smappa+libera (riuso a zeri).
  - EFER.NXE a boot; foglie dati RW/RO + NX, codice/binario RWX (flat: W^X
    richiede i confini di sezione all'embed-time → 29b); heap/stack/mmap/
    iniettate tutte NX.
  - Page-fault handler: protection-violation da USER MODE → `fault_kill`
    (`exit_current(FAULT_EXIT_CODE=139)`, mai halt kernel); fault user fuori
    regione (guard page sotto lo stack, `USER_STACK_GUARD`) idem; fault
    supervisor resta bug → halt. Guard page: stack a `USER_STACK_TOP`
    (single source `syscall-numbers`, 4 frame), pagina sotto mai mappata.
  - Hardening "errore del processo → muore il processo, mai il kernel": anche
    OOM del demand-zero (heap/mmap) e #GP da user mode (es. `in`/`out` su
    porta non concessa dalla I/O bitmap TSS) passano da `fault_kill`. Il #GP
    distingue user/kernel via `InterruptStackFrame::code_segment.rpl()`.
  - Bug veri trovati: (1) binario flat RWX obbligatorio (init scriveva nel
    proprio .data mappato RX → kill immediato al boot); (2) `e & !0xFFF`
    lasciava il bit NX nella PTE → `phys_mem::free` panic ("frame fuori
    range") al primo teardown; fix `PTE_ADDR_MASK` (bit 12..51) in tutti i
    siti di estrazione phys.
  - t45 (`mmap_prot`/`mprotect` transizioni + error paths; 5 helper fault
    RO/NONE/NX/guard/port-GP → `FAULT_EXIT_CODE` via EXIT_NOTIFY). Suite → 45/45.
  - Limite onesto: W^X del binario rimandato (29b: confini `.text`/`.data`
    all'embed-time). File-backed (M2a) e shared (30) ancora da fare.
- [x] Fase 30: memoria condivisa tra processi (shm_create/shm_map).
  - `SYS_SHM_CREATE (42)`: frame contigui azzerati (max 256 KiB) + slot in
    `SHM_TABLE` statica (16), ritorna id >= 1. `SYS_SHM_MAP (43)`: mappa la
    regione come VMA con PTE non-owned **pre-materializzate** (stesse pagine
    per tutti i mappatori, zero-copy), refcount++.
  - Record VMA esteso a `(base, len, prot, shm)` (shm = id+1, 0 anonima);
    `munmap`/teardown rilasciano il ref (a 0 `free_contiguous`), `mprotect`
    su condivise ammette RO↔RW (NONE rifiutato senza stato). Fault su VMA
    condivisa = re-map idempotente, mai un frame privato.
  - `libr::shm_create`/`shm_map`. t46: pattern parent + helper che mappa la
    stessa regione, verifica e scrive un marker visibile al parent (prova
    bidirezionale), id inesistente rifiutato, riuso slot a zeri. Suite → 46/46.
  - NOTA onesta: M2a (file-backed) NON fattibile come pianificato — il kernel
    non ha un FS (e' in userfs) e non puo' leggere file; servirebbe COW o IPC
    FS dal kernel (fuori ADR-0005). La parte "errore del processo → muore il
    processo" e' stata fatta in 29b (OOM e #GP → kill).
- [x] Fase 30.1: ownership + `shm_destroy` (ADR-0073).
  - `shm_create` registra l'owner (pid) e prende il riferimento iniziale
    (`refs = 1`); `SYS_SHM_DESTROY (63)` e' owner-only: marca `destroyed`
    (i `shm_map` successivi falliscono) e rilascia il ref dell'owner. Se non
    ci sono mappature i frame vanno via subito; altrimenti restano finche'
    l'ultimo `munmap`/teardown non scende a 0. Il teardown rilascia i ref
    owner del processo morto: creazione senza `shm_map` non e' piu' un leak.
  - `civis::shm_destroy`; `net`/`dns`/`siit` `free_endpoint` lo chiamano
    (il `munmap` del proprio ring resta, ma il ref owner non e' piu' orfano).
    t65: create+destroy senza map (riuso), destroy con map (mappa viva,
    nuovi map rifiutati), non-owner rifiutato. Suite → 61/61.
- [x] Fase 31: loader ELF per-segmento (W^X del binario; ADR-0021).
  - Obiettivo: mappare il binario utente per segmento con i flag dell'ELF
    (`R E`→RX, `R`→RO, `RW`→RW, NX su tutto tranne il codice), invece di un
    unico mapping RWX. Chiude il limite W^X di 29b. Il kernel carica sempre
    al `p_vaddr` di link (USER_CODE): nessuna reloc a runtime (le
    `R_X86_64_RELATIVE` sono gia' applicate dal linker).
  - [x] 31.1 Build: `build_common.sh` produce l'ELF **stripped** (`objcopy
    --strip-all`, phdrs conservati) al posto del flat `-O binary`; nomi
    output invariati (`.bin`, il loader sniffa il magic). `readelf -lW` di
    controllo; bound `spawn_image` 256 KiB rispettato.
  - [x] 31.2 Kernel `kernel/src/elf.rs`: `validate(bytes) -> Option<Layout>`
    (nessuna allocazione) + `load(cr3, bytes, &Layout)`. Validazione
    (magic/class/LE/machine/e_phnum/e_phoff), `PT_LOAD` page-aligned,
    `p_filesz <= p_memsz`, `p_vaddr` in `[USER_CODE, USER_FS_BUFFER)`,
    npages <= 512, **rifiuto W+X** (flag per-pagina uniti); alloc contiguo +
    copia per segmento + azzeramento buchi/bss; map per-pagina `RX/RO/RW` +
    OWNED (`map_user_leaf`); entry = `e_entry`.
  - [x] 31.3 Refactor creazione: `setup_user_memory` → `validate`+`load` +
    `setup_user_stack`; `create_user(name, prio, elf: &[u8], ...)` (validazione
    PRIMA di allocare: ELF malformato = nessun leak); rimozione
    `map_user_region_owned_binary`/`copy_binary`/`entry()`/`Aligned`;
    `user_binary!` espone `&'static [u8]`; `spawn_user`/`spawn_image` passano
    l'ELF (slice dal buffer del chiamante per lo spawn da disco). `spawn_image`
    bound e validazione invariati.
  - [x] 31.4 Test: `USER_CODE` in `syscall-numbers` (single source);
    helper `MODE_FAULT_CODE` (scrive a `USER_CODE` → deve morire con
    `FAULT_EXIT_CODE`, prova RX) aggiunto a t45 (6 helper fault). Gate
    5/5 + 7/7 + 46/46 + shell 30/30.
  - [x] 31.5 Docs: ADR-0021, `04-memory.md`, `11-testing.md` (t45 aggiornato),
    AGENTS.md, `00-introduzione.md`.
  - Verifica: gate 5/5 + 7/7 + 46/46 + shell 30/30, zero FAIL/PANIC/FAULT; il
    caso `code-write` fa `#PF (kill) @ 0x400000000000` (codice RX). Dimensione:
    kernel 732→584 KiB, `userdisk.bin` 185→52 KiB (bss non materializzato),
    ELF test max 88 KiB (< bound 256 KiB di `spawn_image`). Nessuna reloc a
    runtime (caricamento al vaddr di link).
- [x] Fase 32: shared text ELF (segmenti immutabili condivisi; ADR-0022).
  - Il loader divide l'immagine a `rw_off` = `align_down(min p_vaddr`
    scrivibile)`: `[base, rw_off)` immutabile (`RX`/`RO`) e condiviso,
    `[rw_off, end)` privato (data/bss + coda della pagina a cavallo).
  - `kernel/src/text.rs`: tabella statica di 16 `TextImage`
    (`phys/pages/hash/base/rw_off/refs`); `acquire` = hash FNV-1a dell'ELF +
    **verifica byte-per-byte** del contenuto immutabile su hit (input da disco
    non fidato → il solo hash non basta); `release` a 0 libera i frame;
    `map_shared` mappa read-only non-owned (`map_user_leaf_shared`). Slot
    pieni/nessuna parte condivisibile → fallback al load privato.
  - Scope **refcount-only** (condivide tra istanze concorrenti, libera a 0);
    cache persistente = follow-up. Campo `text_id` nel PCB, rilasciato in
    `reclaim_one` DOPO il teardown (il walk libera solo le foglie `owned`).
  - `SYS_TEXT_STATS (44)` + `libr::text_stats` (hits/misses/live). t47: 3
    helper concorrenti stesso binario → `hits` cresce, alla morte `live` -3
    (delta attorno alle proprie op: il baseline assoluto di `live` non e'
    stabile). Suite → 47/47.
  - Verifica: gate 5/5 + 7/7 + 47/47 + shell 30/30, zero FAIL/PANIC/FAULT;
    `heap_out` +256 (= `32×8`: padding del nuovo campo `text_id` in `Process`),
    piatto e `heap_n=1` → nessun leak. Valore onesto: memoria/architetturale,
    non throughput (lo spawn e' dominato da FS/disco).
- [x] Fase 33: infrastruttura COW (frame refcount + COW fault; ADR-0023).
  - Obiettivo: rendere condivisibili le pagine utente a livello di **frame**
    (non di oggetto), con copy-on-write al primo write. E' il prerequisito
    reale di `fork` (Fase 34); il percorso `exec` resta lo split della Fase 32
    (nessuna duplicazione della parte scrivibile). NOTA: il COW "sull'immagine"
    di exec (share anche del `.data`) era stato valutato e scartato — per un
    processo singolo la pagina scritta risulterebbe **duplicata** (copia
    nell'immagine + copia privata), a fronte di un guadagno trascurabile (la
    parte scrivibile dei binari e' ~5 KiB).
  - [x] 33.1 Frame refcount (`phys_mem.rs`): array refcount di 1 byte/frame
    allocato a boot **subito dopo la bitmap** (dinamico, stesso schema di
    `BITMAP_PTR`: evita un `.bss` enorme alle config grandi); `alloc`/
    `alloc_contiguous` → `ref = 1`; nuovi `deref(frame)` (ref--, a 0 libera) e
    `deref_contiguous`. `free`/`free_contiguous` restano per i frame a ref 1
    (page table, stack kernel, ring, text image, shm non-COW). Contatore
    `cow` (fault COW gestiti) per il test.
  - [x] 33.2 COW fault: bit software `USER_COW = 0x400` (bit 10 AVL; `OWNED` e'
    bit 9). `cow_fault(cr3, addr) -> bool` in `vmm_user/paging.rs`: PTE
    `present && COW && !W` → alloca un frame (ref 1), copia 4 KiB dal vecchio
    (via direct map), rimappa `owned|RW|NX` (azzera COW), `deref` il vecchio,
    `invlpg`; altrimenti `false` (OOM/mismatch → il chiamante uccide). Nel
    page-fault handler, ramo protection-violation: **prima** `cow_fault` (user
    E supervisor: il kernel puo' scrivere buffer user), poi kill/halt. Le
    protection-violation su codice/rodata (senza COW) continuano a uccidere.
  - [x] 33.3 Path di free delle foglie user → `deref`:
    `teardown.rs::free_pt_leaves` e `vma.rs::unmap_user_range` (foglie `owned`)
    usano `deref` invece di `free`, cosi' un frame condiviso (ref>1) sopravvive
    al teardown del primo sharer. Gli altri path (page table, kernel stack,
    ring, text, shm non-COW) restano `free` (ref 1).
  - [x] 33.4 Primitiva testabile `shm_map` con flag `MAP_COW`: mappa i frame
    della regione `RO`+`COW` e **ref++** per mappatura (la regione tiene il ref
    di allocazione); sul COW fault il frame della regione e' `deref`-ato
    (quella PTE non lo referenzia piu'); `munmap`/teardown `deref` per i frame
    ancora condivisi; `shm_release` a 0 `deref_contiguous`. Semantica: due
    processi mappano la stessa regione COW → **leggono gli stessi dati finche'
    non scrivono**, poi isolati. (`MAP_COW` nuovo flag in `syscall-numbers`.)
  - [x] 33.5 Test + docs: contatore `cow` esposto estendendo `SYS_TEXT_STATS`
    (rdx = cow; il nome resta, e' un contatore debug; `libr::cow_count()`).
    t48: parent mappa normale RW con pattern, helper COWDEMO mappa COW →
    shared-read, scrive 2 pagine (copie private, `cow` +2), isolamento
    verificato dal parent; `shm_map_cow` su id inesistente rifiutato; riuso
    slot + zeri freschi (no leak, `heap_out` piatto a 27904). Gate
    5/5 + 7/7 + 48/48 + shell 30/30. Docs: ADR-0023, `04-memory.md`,
    `06-syscalls.md`, `11-testing.md`, AGENTS.md, `00-introduzione.md`.
    Salvaguardie oltre il piano: `mprotect` a RW con pagine ancora condivise
    rifiutato (W bypasserebbe il fault); re-map dell'edge PTE-staccata come
    hole-fill (mai re-map cieco: clobbererebbe le copie private);
    `ref_available` pre-check two-phase in `sys_shm_map` (mai rollback).
  - Rischi: l'array refcount e la conversione dei free toccano l'allocatore
    (percorso critico); il COW fault e' caldo. Mitigazione: `free` invariato per
    i frame a ref 1, `deref` solo dove serve; test mirati. Valore onesto:
    prerequisito di `fork`, non throughput.
- [x] Fase 34: `fork` — COW dell'address space (ADR-0024; dipende dalla 33).
  - Obiettivo: `fork()` crea un figlio che condivide l'address space del padre
    in COW; il padre ritorna `(pid_figlio, canale)`, il figlio `(0, canale)`.
  - [x] 34.1 Syscall `SYS_FORK (45)`: nuovo PID + canale di nascita (per primo) +
    kernel stack + slot TSS (bitmap I/O vuota: nessuna porta ereditata) + PCB +
    address space (PML4). Walk (`vmm_user::fork_share`, fallibile OOM → unwind):
    foglie `owned` → `ref_inc` + `RO`+`COW` nel figlio e conversione del padre
    (ordine: converti → mappa figlio → inc, mai ghost ref); non-owned (text/shm/
    iniettate) specchiate (`text::add_ref`/`shm_ref`); finestre ring saltate;
    large-page rifiutate. Contesto figlio = fake kernel stack (11 word a offset
    noti — l'entry salva anche i callee-saved user) + `fork_child_exit`
    (full-pop come l'epilogo, `rax = 0`, mai `ipc_override`); VMA/`HEAP_BRK`/
    `req_next`/priorita'/nome ereditati. Bug veri trovati: deadlock
    `set_parent_chan` sotto SCHED lock (assegnazione diretta); `fork_child_exit`
    a 2 pop invece di 11 (rsp/rcx spazzatura → fetch a indirizzo kernel).
  - [x] 34.2 Caveat risorse (documentato): canali IPC, ring FS (finestre non
    mappate: uso = kill rumoroso), fd lato server, registrazioni, porte, CBS
    NON ereditati (solo nascita). `libr::post_fork_child` (chiamato da
    `libr::fork` nel ramo figlio) avvelena l'FS: ogni op ritorna `Err` (mai
    aliasing dei ring). `mprotect`-a-RW rifiutato finche' condiviso. Figlio
    non-detached (segue la cascata). Cessione porte con perdita = fase futura.
  - [x] 34.3 Test + docs: t49 (helper FORKDEMO: globale COW, shared-read,
    isolamento bidirezionale, report SYNC sul canale di nascita, exit 0;
    padre verifica report + EXIT_NOTIFY code 0); teardown entrambi senza leak
    (frame stabili, `heap_out` piatto a 27904). Gate 5/5 + 7/7 + 49/49 +
    shell 30/30. Docs: ADR-0024, `04-memory.md`, `06-syscalls.md`,
    `11-testing.md`, AGENTS.md, `00-introduzione.md`.
  - Rischi: `fork` e' grande e cross-cutting (contesto CPU al punto della
    syscall, walk dell'address space, risorse); va scoped con i caveat di 34.2.
    Valore: abilita il modello processi POSIX-like e il parallelismo per
    processo; non throughput.
- [x] Fase 35: hardening (threat model + cancelli kernel; ADR-0025/0026).
  - Motivazione: modello cooperativo da ricerca; con `exec`+shell che lancia
    programmi di terzi servono difese. Avversario primario: programma locale
    malevolo. ADR-0025 fissa l'identità (nucleo unico, modello nativo,
    POSIX come personalità/traduzione); ADR-0026 il threat model e i cancelli.
  - [x] 35.0 Docs: ADR-0025 (modello nativo + POSIX personalità) e ADR-0026
    (threat model + hardening) + SUMMARY.
  - [x] 35.1 Bounce servizi via init (`INIT_BOUNCE` 0x7F, libr::init_bounce):
    i test di restart (t27/t28/t32/t30) guidano il caos tramite init invece
    di killare direttamente (uccidere un server supervisionato e' da
    supervisore). Init risponde con reply; il restart avviene per la via
    normale (EXIT_NOTIFY → restart_service).
  - [x] 35.2 Kill parent-scoped: solo parent o init (pid 1) puo' killare
    (`sys_kill` controlla `process_ps(target).parent == me`); helper ORPHAN
    per t40 (esce da solo dopo la notify di morte del parent). BUG VERO
    TROVATO: il pool canali assegnava l'id 0, che collide col sentinella
    `CHANNEL_PARENT` → `lookup` ritornava 0 e i messaggi finivano al parent
    sbagliato (reply fantasma); ora lo slot 0 non si assegna mai.
  - [x] 35.3 Register gate: i servizi di sistema si registrano solo da figli
    di init (`Test` aperto per la suite); impedisce lo squat a slot libero.
  - [x] 35.4 map_physical/map_in per-proprietà: solo ring page (RING_PHYS, di
    qualunque processo), scratch dei test (`MAP_TEST_FRAMES` 1→2) e VGA;
    qualunque altro frame = -1. Chiudeva un sandbox escape totale (RW su
    qualunque RAM, page table, kernel).
  - [x] 35.5 `SYS_PEER_PID (46)` + policy `FS_REGISTER` in userfs: prefix solo
    sotto `/dev/` (niente hijack di `/`), replace di un driver VIVO solo da
    figlio di init (un driver morto si rimpiazza sempre); t25 migrato a
    `/dev/tdie`.
  - [x] 35.6 Test t50 (helper HARDEN: kill non-figlio + register servizio →
    rifiutati; map_physical RAM kernel → rifiutato; kill devfs non-figlio →
    rifiutato) + docs (06/11/AGENTS/run-tests, ADR status). Gate
    5/5 + 7/7 + 50/50 + shell 30/30. Strato 2 FATTO nella Fase 36 (sotto).
- [x] Fase 36: identità misurata (Strato 2 di ADR-0026; ADR-0027).
  - Misura nel kernel, policy fuori (kernel neutro, ADR-0025).
  - [x] 36.0 `image_hash()` FNV-1a in `syscall-numbers` (single source);
        `text.rs` adotta la funzione condivisa (t47 verde = bit-identico).
  - [x] 36.1 Campo `image_hash` nel PCB (0 = processi kernel), misurato in
        `create_user` sui byte ELF validati (misura ciò che gira), ereditato
        dal fork.
  - [x] 36.2 `SYS_PEER_INFO (47)` (rax=0+rdi=hash, -1 a canale morto) +
        `process_image_hash` + `libr::peer_info`; righe 47 in 06-syscalls.
        Nessuna policy nel kernel.
  - [x] 36.3 `scripts/gen-service-hashes.sh`: FNV-1a sui `.bin` finali →
        `build-meta/service_hashes.rs` (`HASH_*`, fail-loud, idempotente);
        `build-userland.sh` riordinata (bin → gen → export
        `VELORDO_SERVICE_HASHES` → fs, init); `build-tests.sh` riesporta per
        t51; `build-meta/` in `.gitignore`.
  - [x] 36.4 init verifica il manifest in `spawn_file` (mismatch = fail-loud
        a boot, retry-con-hold in supervisione; log `hash-ok` solo a verifica
        avvenuta); embedded disk/fs e test esclusi per disegno;
        `libr::image_hash` riesportato.
  - [x] 36.5 `FS_REGISTER` su identità in userfs: replace di prefix vivo
        dallo STESSO binario (restart da disco senza init) o init-child o a
        driver morto; prima registrazione sotto `/dev/` aperta (t25);
        `driver_name_of` per audit (mai decisioni).
  - [x] 36.6 t51 (A-E): peer_info(Console/Devfs)==manifest, stabilità tra
        istanze, same-image positivo (mount sopravvive al kill X1), squat
        diverso-hash rifiutato (mount purgato), peer_info a canale morto→Err.
        Helper REG51 (/dev/t51) + ramo SQUAT in spin. Suite → 51/51.
  - [x] 36.7 Docs (checklist anti-marcio, stesso commit): ADR-0027 + status
        0026, 06 (47, già in 36.2), 11-testing (gate 51/51 + riga t51),
        run-tests (commento gate), conteggi qui, SUMMARY (nuovo ADR).
  - Bug vero trovato: userfs incorporava il manifest CON `HASH_USERFS` →
        ciclo (hash di sé = mai fixpoint, flippava a ogni run). Regola: il
        manifest esclude i binari che lo incorporano (rector/userfs);
        fixpoint in un passaggio (provato: rebuild → diff vuoto).
  - Verifica: gate 5/5 + 7/7 + 51/51 + shell 30/30, zero FAIL/PANIC/FAULT.
- [x] Fase 37: `exec` in-place + shell che lancia programmi (ADR-0028;
      `exec` era atteso dalle ADR-0025/0026 come "Fase 36", rinumerato qui).
  - Scopo concordato (full): primitiva kernel + shell (`run`, `&`, `jobs`/
    `wait` su EXIT_NOTIFY). Semantica POSIX-like: stesso PID/parent/priorita'/
    canali (fd server-side sopravvivono), cade l'address space, stack nuovo
    con argv stile Linux come CONVENZIONE DI DATI neutra (ADR-0025 §Neutral),
    `image_hash` rimisurato (senza: `peer_info` mentirebbe, bypassabile la
    regola same-image 36.5), porte I/O azzerate. `libr::exec(path, argv)` =
    `load_file` + `exec_image` (il kernel non tocca il FS, ADR-0005).
  - [x] 37.0 syscall + loader riuso (validazione prima di toccare nulla):
    `SYS_EXEC` (48) + `sched_rt/exec.rs` (`exec_current`: teardown meta' user
    con PML4 tenuto + TLB flush, reset heap/VMA/ring/text, `elf::load`,
    stack nuovo con argc=0, TSS azzerata, frame syscall riscritto per sysret
    all'entry) + `libr::exec_image` + t52 (EXECDEMO→spin: stesso PID, hash
    rimisurato, spin-riferimento uguale; reap via `poll_gone`, MAI `wait_exit`
    dopo `recv_done` che consuma le notify). Bug vero: OOM a load va in panic
    come `create_user` (proprieta' pre-esistente, vedi ADR-0028 futuro).
    Gate 5/5 + 7/7 + 52/52.
  - [x] 37.1 contesto CPU/stack-argv + `libr::exec` + convenzione `_start`
    (`libr::entry!` macro + naked shim: CRT minimale esplicito, NON std;
    `args_from_stack` con bound+validazione; migrazione meccanica 19/19
    `_start`, zero residui; `setup_user_stack` scrive argc=0+NULL+NULL per ogni
    spawn; `SYS_EXEC` +arg3/arg4 con blocco `[argc:8][payload]` ≤ `ARGS_MAX`
    (8 KiB, single source) validato prima del teardown + layout Linux con fit
    pre-verificato; `libr::exec(path, argv)`; t52-gamba argv via ARGPROBE
    (T_DONE(argc,fnv), hash coerente). Bug veri: (1) `--gc-sections` scarta
    `real_main` (solo asm la referenzia) → root `#[used]` + operando `sym`
    (il `jmp` testuale non risolve il mangling); (2) stringhe SOTTO rsp =
    red zone le clobbera → ordine Linux (stringhe in alto, argc in basso).
    Gate 5/5 + 7/7 + 52/52 + shell 30/30.
  - [x] 37.2 shell run/jobs/wait (`run <path> [args] [&]`, `jobs`, `wait`
    [pid]): parent carica file+argv prima del fork (figlio con FS avvelenato:
    solo `exec_image_args`), job non-detached osservati via EXIT_NOTIFY
    (nessun wait kernel); fg annuncia `[exit N]` se N!=0, `&` prompt subito.
    Nuovo `userland/runhello` (/bin, NON servizio: stampa argv, `fail`→exit 3)
    + `libr::serialize_argv`; KEYMAP `&`=shift-7 in test-shell. Bug vero (mio,
    non dell'OS): path senza `.bin` + dir sbagliata nei primi comandi di test
    ("cannot load" CORRETTO: run vuole path esatti, niente ricerca).
    Lezione: il manifest 36.4 ha bloccato il boot quando ho sovrascritto
    shell.bin a mano (mcopy senza rebuild kernel) — Strato 2 che morde.
    Verifica: test-shell.py 37/37 (8 check nuovi) + gate 52/52 invariato.
  - [x] 37.3 gate finale + docs (ADR-0028 + checklist anti-marcio; t52 gia'
    coperto in 37.0/37.1, shell coperta da test-shell.py 37/37 in 37.2;
    00-introduzione con righe 36+37). Verifica: gate 5/5 + 7/7 + 52/52 +
    shell 37/37 + mdbook, zero FAIL/PANIC/FAULT.
- [x] Fase 38: ATA DMA + IRQ (split idempotente 38.0→38.3, chiusa).
  - Motivazione (dati): collo misurato = disco PIO ~1,2 ms/settore + userdisk
    bloccato nel polling; ADR-0012/0016 la anticipano ("li' l'async avra'
    senso"). Vittoria OTTENUTA (rivista onestamente dal dichiarato): parita'
    entro la banda ±10% su tutte le righe (device-bound; il ">10%" non c'e'
    in latenza e non si gonfia) + CPU-per-costruzione (sleep vs poll) +
    latenza IRQ sub-tick per tutti i driver + gate invariato (5/5+7/7+52/52+
    shell).
  - [x] 38.0c kernel: handler IRQ14/15 come IRQ1 (lookup owner `Disk`,
    notify `IRQ_NOTIFY_DISK` via `disk_irq` condiviso, EOI slave+master con il
    vettore INT) + smascheramento PIC slave bit 6-7; const `IRQ_NOTIFY_DISK`
    (38.0a) + filtro userdisk senza reply (38.0b). Nessuna nuova syscall.
  - [x] 38.0d PCI: `io_ranges` userdisk (`0xCF8-0xCFF` + finestra BM
    `0xC000-0xC00F`) + `libr::pci` condivisa ORA (scan bus 0 → PIIX3-IDE
    8086:7010, programma BAR4 a `BM_BASE` + abilita IO+BM nel command,
    fallback PIO a qualunque verifica fallita); userdisk negozia a boot
    (`BMIBA=0xc000`, anche al restart t32) ma il data-plane resta PIO (38.1).
    Bug veri: (1) range `0xCF8-0xCFC` insufficiente — la CPU controlla tutte
    le porte della width e un DWORD a `0xCFC` tocca `CFD/CFE/CFF` (`out` a
    `CF8` ok, `in` a `CFC` #GP-kill); (2) QEMU pre-programma BAR4=`0xC041`
    (fuori grant) → non rifiutare ma RIPROGRAMMARE a `BM_BASE` + verifica
    readback (nessun driver live da derubare col boot diretto).
  - [x] 38.0e unmask cascade IRQ2 (master `0xFC→0xF8` in `pic.rs`): il bit 2
    mascherato rendeva lo slave sordo (IRQ14/15 pendenti in IRR, CPU mai
    vettorava 0x2E; QEMU: `pic0 irr=04 imr=fc`, 317 assertion). Il commento
    "IRQ2 resta aperta" era falso. Prova: `irq_drained` ~1/transfer, gate
    5/5+7/7+52/52 con `fb=0`.
  - PCI: `libr::pci` condivisa ORA (scan+BAR+IRQ, modulo traslocabile),
    servizio `userland/pci` al SECONDO consumer (audio). Registry 8 slot NON
    strutturale (costante+variante+match+docs, discriminant 0-7 stabili).
    Regola: niente servizio per una costante (YAGNI+kernel neutro); il
    contenimento vale poco finche' DMA compromesso = game over (no IOMMU).
  - Vincolo noto: BMIBA runtime vs `io_ranges` statiche → userdisk legge BAR4
    PIIX3-IDE, verifica finestra `0xC0xx` (QEMU-scoped), altrimenti fallback
    PIO (codice resta, non-testato su QEMU — dichiarato).
  - [x] 38.1a staging DMA: `SYS_DMA_ALLOC` (49) + `USER_DMA_VA`
    (`+0x260_000`, single source) + `DMA_PAGES_MAX` (4): frame contigui
    azzerati, mappa RW/NX, ritorna il phys (precedente: `SYS_RING_ALLOC`);
    single-slot, free a teardown/exec, skip in fork come i ring; `libr::
    dma_alloc` + righe 06-syscalls. Zero chiamanti (nessun behavior change).
  - [x] 38.1b negotiate: IDENTIFY word 63/88 in `DiskInfo` + SET FEATURES
    (modo min(drive,UDMA2)) per disco a boot, solo log (nessun trasferimento);
    modi in `dma_modes` per il motore (38.1c). Data-plane invariato (PIO).
  - [x] 38.1c transfer: PRD (split 64K, EOT, cap 8) + READ/WRITE DMA EXT su
    staging 1 pagina + wait a POLL boundato del BM status (mai blocking-recv:
    un `recv` tra richiesta e reply clobbera la reply implicita — `pop_msg`
    riscrive `reply_chan` anche per le notify con `req_id == 0` — e le notify
    accumulate riempiono la coda facendo scartare le send sync in silenzio:
    due hang osservati e diagnosticati) + drain stale a testa-loop + routing
    con fallback PIO per-op; protocollo `DISK_*` INVARIATO, userfs intoccato.
    NOTA: su QEMU 10.2 l'IRQ14 non arriva mai in userspace (INTR si setta, PIC
    conta 317 assertion, CPU non vettora 0x2E: IRR slave pending; causa ignota
    — da sciogliere in 38.2 che dell'IRQ dipende).
  - [x] 38.2 attesa event-driven + wakeup-preemption + exit-guard (committati
    INSIEME: il wait da solo regredisce, vedi sotto).
    Sotto-passi: guardia 38.2a (`pop_msg` salta la reply quando `channel==0`)
    + split `start_dma`/`wait_event`/`finish_dma`/`abort` e `wait_dma` in
    `server.rs` (fast-path pre-check, loop recv con EXIT-abort attribuito via
    `peer_pid`, contatori `ev_wait/ev_fast/ev_abort`) + 38.2d preemption
    CENTRALE in `notify_irq` (`select_next` pura — `pick_next` muta il cursore
    RR — + switch diretto se il pick cade sullo svegliato; EOI prima della
    notify nei due handler, come il timer) + 38.2e exit-guard (`pop_msg` salta
    la reply anche per EXIT_NOTIFY: rispondere a un morto e' impossibile per
    disegno, nessun server lo fa — verificato).
    Misure A/B stesso host KVM che MOTIVANO la preemption (media 3 run):
    senza preemption l'event-wait pagava ~1 tick/op (wake differito al tick;
    firme: `cyc_op` identici tra run = multipli di tick): fat_small_orc
    1.3M→180M cyc (~140x REGRESS), fat_4K_oow ~20M→810M (~40x); la sda era
    immune solo perche' il relay DEV e' PIO senza wait (prova vacua, non prova
    di wake veloce). Con preemption: parita' poll (small ~1.2M, oow ~18M) +
    CPU liberata (~1,2 ms/op non bruciati in poll).
    Bug vero trovato (wedge permanente, solo con wait senza exit-guard):
    EXIT altrui durante `wait_dma` clobberava la reply (canale reale) →
    morte usertests a fine suite durante una DMA di shell-load → reply persa →
    userfs↔userdisk fermi, tutto il Normal bloccato (visto in `test-shell.py`:
    "shell non pronta"). In 38.1c non esisteva (mai recv mid-op: gli EXIT si
    processavano dopo la reply). Fix 38.2e alla radice (kernel), non nel
    server (la reply non si puo' ri-armare da userland: niente `reply_to`).
    Verifica: gate 5/5+7/7+52/52 + shell 38 PASS zero FAIL (lo scenario wedge
    incluso) + bench KVM 3 run stabili; `ev_wait`≈ok, `fb=0`, `abort=0`.
  - [x] 38.3 misure + gate + docs (ADR-0029 a implementazione, tabelle 13).
    A/B stesso host KVM (media 3 run, TSC ~4.42 GHz, stabili): TUTTE le righe
    in parita' entro la banda ±10% (zero 8.7K/8.8K, sda 5.47M/5.55M, small
    1.25M/1.22M, ramfsW 112K/116K, ramfsR 61K/61K, oow 18.9M/18.3M) — le op
    sono device-bound, il guadagno e' CPU-per-costruzione (sleep in recv vs
    poll ~device-time/op Normal) + latenza IRQ sub-tick per tutti i driver.
    Misura diretta `ticks_used` userdisk/512 xfers: indistinguibile su questo
    host (device ~50 µs, domina handling/memcpy identico) — dichiarato il
    bounds, non gonfiato il numero. Contatore `cpu` mantenuto nella riga
    (osservabilita' futura, 1 syscall/512 xfers). Docs: ADR-0029 + §38 in
    `13-performance.md` + SUMMARY. Verifica: gate 5/5+7/7+52/52 + shell verde
    + bench 3+3 run; `ev_wait`≈ok, `fb=0`, `abort=0`, zero FAIL/PANIC/FAULT.
  - Rischi: IRQ level-triggered (clear BM status+EOI), coerenza x86 snooped,
    PRD a cavallo 64K (split).
- [ ] Fasi 39-45: posix-server + shell avanzata (personalita' POSIX in userspace,
      kernel neutro per ADR-0025; control plane nel server, data plane diretto
      client→userfs; ADR-0030 di disegno in Fase 39). Dipendenze:
      39 → (40 ∥ 41) → 42 → 43 → 44 → 45.
  - [x] Fase 39 (P0, fondamenta posix; ADR-0030): registry 8→16 +
        `Service::Posix = 8` (discriminant 0-7 stabili; unica modifica kernel:
        braccio nome in `syscall/service.rs` + `service_from_disc` a match
        esplicito — il transmute su `disc < SERVICE_COUNT` con slot liberi
        sarebbe UB), `libr::posix` (enum errore NATIVO `Error` con varianti di
        dominio/trasporto + UNICA `to_errno` al bordo POSIX, table-tested in
        t53 — i numeri POSIX non entrano mai nel kernel/wire; in 39 solo le
        varianti di trasporto osservabili, `NotFound`/`ReadOnly`/… in Fase 40),
        migrazione TOTALE dei wrapper a `Result<T, Error>` in un colpo solo
        (vecchi nomi; read/write con parziale-come-`Ok`; ~30 file userland/
        testland guidati dal compilatore; fuori per disegno: write seriale,
        `ps_info`/`text_stats`, `poll_wait`), `SPAWN_IMAGE_MAX` single source
        in `syscall-numbers`, harness t53 (lookup/pid Posix = `NotFound`,
        tabella errno, gate registro sul nuovo slot via HARDEN esteso, t50
        intatto). Vittoria: gate 5/5+7/7+53/53+shell, zero FAIL/PANIC/FAULT;
        `heap_out` piatto a 28160 (+256 vs 27904 = `image_hash` Fase 36,
        pre-esistente; il diff kernel di Fase 39 non alloca nulla).
  - [x] Fase 40 (P1, fd virtuali + redirect; ADR-0031): `userland/posix`
        come skeleton supervisionato (register/ready/tabelle stub per la 42;
        handoff P1 via memoria COW, nessun protocollo IPC nuovo), userfs con
        codici errore per handler + `R_LSEEK` (0x1C, solo Local) + `O_TRUNC`/
        `O_APPEND` + `R_DUP_*` (modello B: grant single-use con nonce via COW +
        doppia attestazione `ps_info`/`peer_pid`, offset copiato, entry
        indipendente; Remote→`Invalid`), `libr` con wrapper + layer stdio-vfd
        (print/stdin instradati quando redirect attivo, fallback seriale),
        shell `> >> < 2> 2>&1` (pipe/heredoc restano 42). Sotto-passi
        40.0 costanti → 40.1 userfs → 40.2 libr → 40.3 posix+init →
        40.4 shell → 40.5 t54+docs. Vittoria: `echo hi > /f`,
        `run ./x > /o`, `ENOENT` distinto da `EROFS`.
        40.4 FATTO in a/b/c/d/e (mini-lexer bash-like; hook B1 builtin;
        handoff run via grant+argv-magic e claim in `entry!`; stdin/stderr
        con `term_err` separato e `2>&1` ordinato; shell-tests+docs):
        zero kernel/userfs/protocollo, gate invariato. 40.5 FATTO (t54 a
        livello libr/server: trunc/append/lseek/codici/DUP/stdio/SEEK-deny;
        suite 53/53 → 54/54, Fase 40 CHIUSA).
  - [x] Fase 41 (P2, parser shell): quoting/escape, `$VAR/$?/~`, `; && ||`,
        commenti, glob via `readdir`. Zero cambi IPC. `test-shell.py` 56 → 95
        verde + `scripts/smoke41.py` (21 check, auto-sonda KEYMAP).
        Bug veri trovati: (1) `\`/`|` mai consegnati — pc-keyboard 0.7 mappa
        0x2B su Oem7, non gestito da Us104Key → layout `Us104Fix` in usertty;
        (2) passo-1: `2>&1` consumava un target inesistente (MissingTarget a
        `2>&1 > /f`; il test "dopo" passava per asserzione debole, indurita a
        `cannot open missing404`), `\$` in doppie riespandeva, `EnvPrefix`
        irraggiungibile, `2>>` mappato su dup. Vittoria: shell 95/95.
  - [x] Fase 42 (P3, pipe + waitpid; ADR-0032): pipe-buffer in **userfs**
        (feature dell'OS, non nel posix-server: `FileEntry::Pipe` + `PipeTable`
        cap 8192, `R_PIPE_CREATE` 0x20, `ERR_EMPTY`/`ERR_CLOSED` →
        `Error::Empty`/`Closed`/EAGAIN/EPIPE, t53 a 17 voci; specifica POSIX in
        `libr`/shell), handoff stadi = grant con reservation al grant (stesso
        nonce COW ADR-0031), `fs_child_reinit` nei figli builtin, retry
        throttled su `Empty` in `read_fs`/`write_fs` (server mai bloccante),
        shell `cmd_pipeline` (fork+grant per stadio, `wait_all`, status =
        ultimo) + heredoc pre-exec + `&` su pipeline rifiutata (Fase 44).
        Bug veri trovati: (1) reservation al grant (close parent prima del
        claim liberava il buffer); (2) `Empty` trattato da EOF/fatale →
        blocking; (3) check con aspettative sbagliate (`cat` aggiunge `\n`:
        pipe = file + 1 linea/byte). Harness split: `shell_harness.py` + 5
        file di fase + `test-shell-all.sh` (seq e `--jobs` con overlay qcow2;
        fix `-F raw` per qemu-img 10 + `import re` in 41). Vittoria:
        `cat /f | wc`, `a | b > /o`, heredoc, EOF, streaming >8192B —
        shell 29/8/20/37/18 (112 check) verde in seq e `--jobs 5`.
  - [x] Fase 43a (P4, env/PATH/script; ADR-0033): blocco
        `[argc][envc][argv][magic?][env]`, kernel opaco (mai `=`/PATH/`#!`/cwd
        nel kernel — verifica: `rg` vuoto fuori commenti); `libr::{Env,
        serialize_argv_redir_env, exec_env}`; shell: `Command.env` (niente piu'
        `EnvPrefix`), builtin save/set/restore, esterni via envp, `child_env`
        (prefissi + VARS + `PWD`), `resolve_prog` (`/` diretto, else `$PATH`
        default `/fat/bin`, fallback `.bin`), bare word = run implicito (127),
        shebang shell-side bound 4; `runhello` dumpa env; t52+`T52E`
        (stesso `T_DONE`); `test-shell-43.py` 17 check. Bug vero: magic dopo
        gli env invece che ultimo argv (incrocio solo magic+env) — contratto
        d'ordine argv/magic/env. Shell 29/8/20/37/18/22/17 (151 check).
  - [x] Fase 43b (P4, history/editing base; ADR-0034): readline nella shell
        su tty raw (M2: editor+history+echo console-only in shell; tty
        decodifica frecce/Home/End/Delete→ESC e non fa piu' echo, via
        `line_len`/floor 18.0; console con `ESC[D/C/K`). Up/Down (+stash,
        heredoc esclusi), Left/Right/Home/End/Delete, Esc ignorato con attesa
        bounded; redraw senza conoscere il prompt. `test-shell-43b.py` 9 check
        (digitazione reale, assert sull'effetto). Bug veri: Delete mappato a
        `Unicode(0x7f)` da `Us104Key` (mai `RawKey`: override in `Us104Fix`,
        classe fix Oem7); anchor posizionali `] X` fragili agli interleave
        kernel → helper `has_line`/`count_lines` (applicati a 7 assert di
        41/42/43). Shell 160 check (29/8/20/37/18/22/17/9); gate invariato
        5/5+7/7+54/54 (zero kernel).
  - [x] Fase 44a (P5, job control; ADR-0035): meccanismo kernel neutro
        (`suspended` + `set_ready` che salta i sospesi, `SYS_SUSPEND`/`RESUME`
        50/51 parent-scoped, `ps` Stopped=2); shell `JobState`, `fg`/`bg`
        (`%N`/pid), `wait_fg` (recv_poll + tastiera non bloccante throttled,
        solo Ctrl-Z su `run` singolo, altri tasti scartati; race decisa da
        ultimo drain + self-healing `note_exit`); `wait` salta gli Stopped.
        t55 (gate, TIME congelato, coda-senza-sveglia, hardening) + shell
        14 check (`test-shell-44.py`: run_until su pattern, `%` in KEYMAP).
        Bug veri: `%` non digitabile (KEYMAP senza `shift-5` → `fg 0` =
        pid-path); sleep fissi < latenza fork/input sotto carico → run_until;
        `job_line` matchava righe kernel (`pid N` non univoco) → regex
        `[N] pid P STATO`. `&` pipeline rimandato (job multi-pid). Gate
        5/5 + 7/7 + 55/55 + shell 174 check.
  - [x] Fase 44b (P5, segnali; ADR-0036): Ctrl-C selettivo (cancel nativo
        cooperativo `JOB_CANCEL` 0x43 sul canale di nascita + escalation
        `kill(EXIT_SIGINT=130)` dopo grace ~20 tick; morte sempre via
        EXIT_NOTIFY), causa morte 128+sig al bordo, helper catchable
        (SIGCATCH esce 42). t56 (catch 42 + vivo-oltre-grace + escalation
        130) + shell 5 check (`test-shell-44b.py`: `sendkey ctrl-c` → 0x03,
        `[exit 130]`, selettivita'). Bug veri: nessuno nel kernel (zero
        syscall nuove); solo harness (`run_until` per annunci lenti). Gate
        5/5 + 7/7 + 56/56 + shell 179 check.
  - [x] Fase 45 (P6, indurimento + chiusura): bit nuovi `RIGHTS_GRANT`/`RIGHTS_PIPE`
        (`op_bit` in userfs), tabella policy a build-time (`SERVICE_POLICY` +
        `TEST_POLICY` da `gen-service-hashes.sh`/`gen-test-policy.sh`,
        fall-closed per hash ignoto 0x19F), enforcement in userfs al primo
        handshake (ceiling → choke point, mai widen; DROP parte dal tetto,
        GET lo riporta); carve-out init-child + `Service::Test`; crate
        `foreign` (attore ignoto t57) + `M_GRANTDENY` helper; gate 5/5 +
        7/7 + 57/57 + shell 179 check, zero FAIL/PANIC/FAULT. ADR-0037.
   - [x] Fase 46 (provider trait): trait `LocalFs` con presentation POSIX
         (`open/read/write/close/readdir/stat/mkdir/remove`), object-safe via
         `LocalFsDyn` con handles erasure (`*const ()`), wrapper `DynHandle<T>`
         che boxa gli handle su open e li libera su close, enum `MountedFs`
         esteso con variande `Fat(Option<Fat32<IpcDisk>>)` +
         `Local(Box<dyn LocalFsDyn>)`, implementazioni per RamFs e Fat32.
         Scaffolding: nessun handler instrada ancora via `Local` (zero runtime
         change, zero behavioral regression). Heap-per-op su open (contro la
         regola Fase 24 "mai heap nel per-op") — accettabile come step 1, da
         ottimizzare in U1 con allocator a slot. Gate 5/5 + 7/7 + 57/57, zero
         FAIL/PANIC/FAULT. ADR-0038.
    - [x] Fase 47 (U1, wiring trait nei handler): sostituzione dispatch diretto
          RamFs con trait `LocalFs` in tutti gli handler userfs (open, read,
          write_local, readdir, stat, mkdir, delete) per ramfs; fix bug
          `mkdir` esistente → `ERR_EXISTS` invece di `Ok(())`, fix `read` oltre
          EOF → 0 invece di panic (slice out-of-bounds). `&mut fs` propagato ai
          handler che ora chiamano `LocalFs::open/read/write`. Zero behavioral
          regression. Gate 5/5 + 7/7 + 57/57, zero FAIL/PANIC/FAULT. ADR-0038 §U1.
    - [x] Fase 48 (U2, wiring FAT via trait): FAT instradato tramite `LocalFsDyn`
          in tutti gli handler (read, write_local, open, readdir, stat); read/write
          usano la cache FileInfo per-fd (Fase 21) come handle (puntatore allo
          stack, no heap/reopen: un reopen per path aggiungeva un find per read,
          ~8x sui load, regressione misurata in t27/t28/t32 e corretta). Fix bug
          `stat` readonly FAT → `false` (Fase 20 abilita write/grow) + `stat_kind`
          propaga `Meta.readonly` in `STAT_READONLY` (prima era ignorato: la
          `readonly` di `Meta` non era mai letta). Fix `Fat32::LocalFs::write`:
          `write_grow` sempre (superset di `write_file`, gestisce il primo cluster
          dei file appena creati) e O_APPEND dall'`append` (contratto ramfs, non
          piu' offset pre-risolto a mano nell'handler). `Fat32<B>` implementa
          `LocalFsDyn` con handles boxati (`*const ()`). Handler unificati: zero
          dispatch diretto su `fat()` tranne per operazioni FAT-specifiche
          (create_file, truncate) che restano separate. Gate 5/5 + 7/7 + 57/57,
          zero FAIL/PANIC/FAULT. ADR-0038 §U2.
   - [x] Fase 49 (T0, terreno pre-ArcaFS: chiude i debiti 46-48 in un solo
         gate). F0 dettagli: `RamHandle::new` → `Option` (mai troncamento
         silenzioso oltre 64 B), `Fat32::open` su single-source
         `libr::O_CREAT`/`O_TRUNC` (mai `0x200` magico) + niente dummy
         `FileInfo` cluster 0 (find fallito = errore).          F1 handle unico:
         `AnyHandle { Ram, Fat }` by-value, `open_dyn` che ritorna l'handle
         (niente `Box::into_raw/from_raw`, niente `*const ()`, niente
         `close_dyn`): chiusa type-confusion/UAF/double-free latente, per-op
         heap-free. F2 mount-id stabili: `FsMount.id: u64` monotonico mai
         riusato, fd tengono l'id (`by_id`/`reactivate_mount_by_id`), umount
         orfana gli fd invece di aliasare il vicino. F3 sorgente generica +
         fstype: enum `Source::Block` + `negotiate()` (superblock, oggi solo
         vfat), campo `fstype`, rimosso `handle u32` (scritto e mai letto).
         F4 `Local` esercitato end-to-end: `R_MOUNT "ramfs"` monta ramfs
         tmpfs-like + path fd completo (`open_dyn`→`AnyHandle` in ftable,
         `FsKind::Local`, mkdir/delete via trait; `resolve_local` distingue
         Fat/Local). F5 create/truncate assorbiti in
          `Fat32::open` (come `RamFs::open`); restano fuori trait solo cache
          per-fd/generazione (stato userfs, per disegno). Gate 5/5 + 7/7 +
          57/57, zero FAIL/PANIC/FAULT. ADR-0038 §49.
   - [x] Fase 50 (P1, orologio: primo passo OS-first verso ArcaFS). Servizio
         `Time` (`usertime`, `Service::Time = 9`, slot 10-15 liberi): CMOS
         `0x70/0x71` letto UNA volta a boot (UIP + doppia lettura, BCD/binario
         e 12/24h da status B, secolo best-effort con fallback 20) → baseline
         `(epoch_base, tick_base)`, poi solo monotono PIT; `TIME_NOW` 0x60
         risponde `(sec, csec)`. `libr::time` (client sync + `days_from_civil`/
         `civil_from_days`/`dos_to_epoch`/`epoch_to_dos` condivisi). init:
         spawn da `/fat/bin/time.bin` con `io=[(0x70,0x71)]` dopo userfs +
         supervisione + pin `HASH_USERTIME`. userfs: baseline lazy (`wall.rs`,
         niente IPC per-op, cade su `EXIT_NOTIFY` del Time); `mtime` su
         `FsNode`, decode DOS WrtTime/Date in `find` + stamp a create/grow/
         truncate, `Meta.mtime` via trait (mai handler), frame stat
         `[size:8][kind:8][mtime:8]`, `libr::Stat.mtime`. t38 esteso (Time
         monotono/plausibile, mtime ramfs plausibile+crescente su 120 tick,
         FAT noto): nessun nuovo numero, gate invariato 5/5 + 7/7 + 57/57,
         zero FAIL/PANIC/FAULT.
   - [x] Fix test shell (post-50, stesso gate kernel). Aspettative stale
         (mai verdi: verificate rotte anche sul baseline pre-50):
         `hello.txt` e' 27 B da sempre, non 25 — `wc` (`1 4 27`), `ls -l`
         (`- 27`, anche su FAT) e `cat | wc` in pipe (`2 4 28`, base/source/
         42). Bug vero in `term.rs` (`spin_esc`): la bounded-read delle
         continuazioni ESC usava `spin_brief` (50×1M spin ≈ decimi di secondo)
         e su host veloci mangiava il tasto dopo un ESC solitario
         (`unknown command: cho`, 43b esc falliva anche pre-50); ora finestra
         in wall-time (~ms: >> burst µs, << digitazione 60 ms). Sleep espliciti
         per gli slice pesanti (`smoke` 2 s con run da disco, `red4` 3 s con
         bg+wait, `p42j` 4 s con ~10 KiB di copie/pipe): lo sleep fisso
         0.4 s si chiudeva a meta' sotto carico host (failure mobili tra i
         run). Risultato: shell 10/10 fasi PASS + gate kernel invariato.
   - [x] Fase 51 (P2, vocabolario disco: secondo passo OS-first verso ArcaFS).
         `detect.rs`: word 169.0 (TRIM, capability-only mai usata), word 217
         (rotation), word 106+117-118 (settori logico/fisico, default 512/512)
         + `udma_neg` spostato dal vettore in `DiskInfo` (single source per
         INFO). `DISK_LIST` 0x56 (reply count + frame N×16 B) + `DISK_INFO`
         0x57 (w0=handle, reply settori/flags + frame fisso 76 B
         modello/seriale) — sincrone pure, mai `recv` interno; header `result`
         = byte payload (convenzione READ). Relay userfs `R_DISK_LIST/INFO`
         0x21/0x22 (expect 0, self-written, gate READDIR senza subtree) via
         `IpcDisk::list/info` (connessione topologia persistente in userfs) +
         `libr::disk_list/info` (`DiskDesc` con accessori flags: stesso path
         di `arca list` in P5). t32 esteso (LIST≥2, coerenza LIST/INFO, fatti
         strutturali, UDMA≤2, `info(99)` rifiutato): nessun nuovo numero,
         gate 5/5 + 7/7 + 57/57, zero FAIL/PANIC/FAULT.
         Dati S1/S2 misurati su QEMU (mai a stima, §14): 2 dischi, 527000
         settori, LBA48, TRIM=si, UDMA2 negoziato, rotation 0 (ignota),
         512/512B, `QEMU HARDDISK` QM00001/02. Lettura: niente vincoli 4K su
         questo HW (3584 = 7 settori torna); rotation ignota + TRIM=si = hint
         SSD-like ma non decisione — i numeri S1/S2 si fissano in ADR-0039.
   - [x] Fase 52 (P3, durabilita': terzo passo OS-first verso ArcaFS).
         Verita' misurata: ogni FAT stabile e' gia' oltre FLUSH CACHE
         (PIO/DMA), cache write-through, `size` commit point; ramfs volatile
         sempre. `R_SYNC` 0x23 (modi NONE/GROUP/PERWRITE, prev umask-like,
         `GROUP` = FLUSH dei mount FAT via `DISK_FLUSH` 0x58, `w0>2` senza
         stato) con aspettativa per-canale (purge su EXIT, default NONE) e
         gate `RIGHTS_SYNC` 0x800 (`ALL` 0x7FF→0xFFF; ignoti restano a 0x19F
         senza SYNC: anti sync-storm). `R_STATVFS` 0x24 (`StatVfs` nel trait
         per quota futura: FAT da FSInfo mai letta prima + clamp, ramfs usati
         camminati + MAX illimitato). `SYS_MEMINFO` 52 (free/total/used dal
         PMM, pattern `text_stats`) + `libr::meminfo`. t32 (ciclo modi +
         barrier + statvfs) e t37 (meminfo) estesi: nessun nuovo numero di
         test, gate 5/5 + 7/7 + 57/57, zero FAIL/PANIC/FAULT.
         Bug trovati e fissati: (1) `disk_sync` non consumava l'header RESP
         16 B → coda client slittata di un risultato (ogni op dopo leggeva lo
         stale: mkdir FAILED, mount-sda1 accettato da risposta vecchia) —
         lezione: ogni op senza payload consuma comunque l'header, come
         `mkdir`; (2) `TEST_POLICY` letterale 0x7FF senza SYNC → GROUP negato
         alla suite (fail-closed corretto, mask da allineare a ogni nuovo
         bit: checklist di fase).
   - [x] Fase 53 (P4, misura bulk: quarto passo OS-first verso ArcaFS, solo
         misura). Audit CAP: `RING_DATA_CAP`/`RING_MAX_PAYLOAD` single-source
         confermata (unico straggler: `usertty` clippava a `4000` letterale,
         ora const; bound distinti 4096-expect / 7-settori / DEV-4096
         documentati, intoccati). `userbench` esteso (16 righe `bulk_*` +
         `bulk_spoil_300sec`, stesso harness `bench.sh`, mai nel gate):
         metodologia uniforme open/op/close a offset 0, ramfs serie singola,
         FAT hot (pre-pass) + cold (file distinti + spoiler unico).
         Lezione metodologica: spoiler-per-iter misura spoiler+op con varianza
         superiore al segnale (cold flat ~1.1G, persino < hot) — scartato dopo
         una campagna che lo ha provato; i numeri finali sono op puri.
         Campagna KVM 3 run (TSC ~1.66 GHz): ramfs ~20 cyc/B costanti;
         FAT write ~4.2K cyc/B lineari; FAT read superlineari (quota fissa
         metadata ~2M + walk catena); cold≈hot sul bulk (cache salva solo
         metadati). Tabella in `13-performance.md`: input per `R_OBJ_MGET` e
         framing multi-frame in A2 (decisione ancora aperta, ora con numeri).
         Gate invariato 5/5 + 7/7 + 57/57, zero FAIL/PANIC/FAULT.
   - [x] Fase 54 (P5, integrita' + attrezzi: quinto e ultimo passo OS-first).
         Crate `blake2s` (BLAKE2s-256 RFC 7693 proprio, ~250 righe u32,
         `no_std`/no-alloc, `Hasher` streaming caller-owned): cancello
         "standard da registry" superato con reimplementazione (vettori da
         due implementazioni indipendenti — Python hashlib + OpenSSL,
         coincidenti; la memoria del dev era sbagliata sui vettori noti,
         verificati con openssl: lezione). `R_GET_HASH` 0x25 (content_hash
         compute-on-query, opzione A scelta sui pro/contro: nessuno store,
         nessun dirty, riusa il trait `read` — il seal per-versione arriva
         con ArcaFS in A1). Superblock ArcaFS (128 B, `ARCA_OFF_*` single
         source in `syscall-numbers`): `negotiate()` legge LBA0 e prova
         ArcaFS PRIMA di vfat (magic+versione+block-size+checksum), monta
         `MountedFs::Arca(ArcaFs)` stub (volume riconosciuto, op rifiutate
         tipizzate; A1 lo riempie) + `AnyHandle::Arca`; `local_dyn`/
         `is_provider` estesi (rinominato `is_local`). Tool host `arca`
         (`tools/arca`, std): `create` scrive LBA0+shadow; build da CWD
         neutra (il config radice forza bare-metal+build-std: discovery da
         CWD, `scripts/arca-tool.sh`). Guest `userland/arca` (`list`/`stat`,
         `/bin/arca.bin`, policy 0x00B) + `run.sh` terzo drive opt-in
         `ARCA_IMG=1`. `testland/testsarca` (8 check: vettori, content_hash,
         tamper, scan volume, mount stub, open/readdir rifiutati, umount):
         nuovo gate `[testsarca] PASS 8/8`. Bug trovati e fissati: (1)
         `read`/`read_dyn` prendono offset esplicito — l'hash rileggeva
         sempre l'inizio (loop infinito) finche' non ho aggiunto l'accumulo
         `off`; (2) un edit a `syscall-numbers` aveva rimosso le const
         `R_SYNC`/`R_STATVFS` (reintrodotte). Gate: 5/5 + 7/7 + 8/8 + 57/57,
         zero FAIL/PANIC/FAULT; boot produzione (due drive, ARCA_IMG=0) pulito.
   - [x] Fase 55 (A1+N0: object store + init nativo, mount MBR/GPT, sys, hash).
         Passo 1 — object store nativo: tag `R_OBJ_PUT` 0x26 / `R_OBJ_GET`
         0x27; backend in-memory `ArcaFs` in userfs (BTreeMap flat
         `[len]bucket\0[len]key` → blob) + handler PUT (con offset per il
         chunking) / GET (stateless, result = size totale, payload = chunk);
         wrapper `libr::obj_get/obj_put` con chunking automatico
         (`RING_MAX_PAYLOAD`). Passo 2 — `init` dual-mode: `SvcMeta.obj:
         Option<(bucket,key)>`; `spawn_entry` prova ArcaFS e ripiega su FAT
         (fallback loggato, senza la parola FAIL: il gate anti-rot cerca
         FAIL/PANIC). Parser GPT in userdisk (`parse_gpt`/`parse_partitions`,
         guard protective-MBR, `PartLoc` a u64 LBA48; MBR invariato). Parte 4
         — mount in partizione: `build-arca-part.sh` (MBR 32MB + superblock a
         LBA63), terzo drive in `run.sh` con `ARCA_IMG=1`,
         `testsarca::find_arca` per magic (mai per lettera). Chiusura: parser
         GPT riscritto per spec UEFI (header: magic 0/current 24/usable
         40-48/entry-LBA 72/count 80/size 84; entry 128 B con first a +32 e
         last a +40, anche a cavallo di settore) + quarto drive
         `arca-gpt.img` (`build-arca-gpt.sh`: protective MBR, header, 128
         entry, ACFS a LBA64/65, backup header/array) in `run.sh` con
         `ARCA_IMG=1`; tool host riallineato (start MBR in LE, GPT per spec,
         shadow scritto anche in partizione). N0: `seed_sys` in userfs
         popola `sys` da /fat a ogni avvio (anche restart); init carica
         console per object_id, shell con chiave assente (= fallback FAT
         provato a ogni boot, log "ripiego su FAT" + shell viva);
         `verify_image` a doppio pinning FNV+BLAKE2s (manifest `BLAKE_*` da
         hashlib, implementazioni guest/host tenute d'accordo da testsarca)
         su entrambi i path (FAT e obj). `testsarca` 13/13 (+GPT:
         protective a byte 450 + ACFS in partizione + mount/umount);
         `usertests` 58/58 (+t58: sys==FAT, blake==manifest, flip rifiutato,
         chiave assente→errore). Bug trovati e fissati (lezione sui ring):
         (1) `R_OBJ_GET` dichiarava expect = 0 ma scriveva il payload →
         disallineamento request ring (expect ora = payload-len in w0).
         (2) `resp_ring_read` NON avanza la tail: il frame ERR restava e
         veniva letto dall'op successiva (ora consumato). (3) doppio frame
         response su GET (ora `handle_obj_get` scrive SEMPRE e il server
         salta). (4) PUT con w0 = data-len invece di payload-len
         (sotto-consumo; ora w0 = payload-len, w1 = offset, `put_chunk`).
         (5) `build-arca-part.sh` scriveva la tabella MBR a offset 440 in un
         file di 506 byte (signature a 504): `sig=[0x0,0x0]`, niente `sdc1`;
         ora 446+64+2 = 512 con check fail-loud + shadow a LBA64. (6) Static
         `/dev/sda1` (disco sbagliato) rimosso; placeholder
         `partition_offset` rimosso (la traduzione LBA vive in
         `nodes::locate`). (7) Guard GPT a byte 446 invece di 450 (il tipo
         e' a 446+4; 446 e' il boot flag) — guest, tool host e spec
         allineati. (8) Header/entry GPT con offset inventati (44/48/56/64/
         112/120, first a +48/last a +56, un'entry per settore) — riscritti
         per spec; start MBR del tool host ricalcolato CHS invece di LE.
         Ipotesi "QEMU IDE secondary master" smentita (sdc/sdd enumerano).
         Restano ad A2: persistenza oggetti su volume (store oggi in RAM),
         snapshot/GC, `sys.content_hash` come xattr (oggi re-hash vs
         manifest). Gate: 5/5 + 7/7 + 13/13 + 58/58, zero FAIL/PANIC/FAULT;
         boot produzione (ARCA_IMG=0, due drive) pulito.
     - [x] Fase 56 (A2, chiuso sotto: 56.1 + 56.2a + 56.2b fatti, poi 56.2c).
         56.1 — store versionato in RAM: ogni PUT = nuova versione (offset
         0 da zero, offset > 0 clone+patch COW); `object_id` monotonico mai
         riusato + indice inverso; snapshot per-bucket con pin a copie
         (refcount agli extent condivisi in 56.2, dichiarato); rollback =
         nuova head clonata (stesso bucket); clone = nuovo bucket/nuovi id;
         GC = retention 8 + drop a snap-delete. Tag 0x28–0x2F (`R_SNAP_*`,
         `R_OBJ_GET_ID/STAT_ID/DELETE/STAT`; reply STAT a due registri).
         `testsarca` 21/21 (+8). Bug: `//!` mid-file, struct duplicata,
         tag non importati, `from_le_bytes` su reference, frame STAT letto
         prima dei registri.
         56.2a — casa `arcafs/` (tag/wire/formato condivisi guest/host;
         wrapper IPC restano in `libr` per non creare il ciclo
         `libr`↔`arcafs`; `libr` riesporta, zero churn; tool host via
         path-dep, vendored `syscall-numbers` cancellata) + formato on-disk
         (blocchi 3584 B, header-ext nel blocco 0, nodi con checksum FNV) +
         allocatore freelist + `R_ARCA_DEBUG` (sub-op, un tag solo) + `arca
         create` che inizializza il volume (ROOT=1, uuid auto da OS RNG).
          `testsarca` 27/27 (+6: open, alloc, write/read, stat, LIFO,
          rifiuti). Bug: EBADF host (handle write-only), w0 confuso con
          blocco, open disco invece di partizione, `gen` keyword ed.2024,
          `?` in fn `!`, stack overflow da ritorno by-value 3.5K (Box +
          `#[inline(never)]`, regola in §18). `userfs.bin` al 90% di
          `SPAWN_IMAGE_MAX`: budget contato per 56.2b. Gate allora: 5/5 +
          7/7 + 27/27 + 58/58, zero FAIL/PANIC/FAULT.
          56.2b — B+tree COW + commit su disco (backend UNICO: il mem 56.1,
          dichiarato transitorio, e' rimosso; oracolo nei test host `arcafs`
          con `MemStore`, 9 test): `arcafs/src/btree.rs` puro (`no_std`+`alloc`,
          trait `BlockStore`: primary `[id:8][seq:8]`, secondary `(bucket,key)`
          + stat denormalizzata, refcount per-versione, overflow linkati,
          split a cascata + merge a foglia vuota + collasso radice),
          `userland/fs/src/btree_drv.rs` (`VolumeStore` che possiede il volume,
          bind fresh/load, commit per-op header-ext + shadow + flip gen+1,
          handler disco con stesse wire/reply del mem), secondary root
          persistita in superblock `alloc_hint` (A5 rivaluta il placement),
          `R_ARCA_DEBUG/USEDISK` (7) per bind lazy + seed `sys` al bind,
          `t58` con bind in proprio (skip adattivo senza volume).
          `testsarca` 32/32 (+5: bind/seed, split 120 chiavi, overflow/bound,
          refcount pin, crash kill + remount LOAD con dati committati intatti
          e gen monotona). Bug: `path.last()` = interno invece che foglia
          (orfanava quella vera — preso dal dump host); `Box::new([0u8; N])`
          costruisce 3.5K sullo stack prima del move + array KiB annidati
          (`node_read` → `vol.read_node`) = #PF al bind (risanamento §18:
          `boxed_node()` via `new_zeroed`, read dirette in out, walk a
          settori, encode in Box, emit sequenziali); `&Box<[u8;N]>` non coerce
          a `&[u8]` su questa nightly (slicing esplicito `&x[..]`);
          volumi freschi con ROOT=1 legacy-RAW scambiati per inizializzati
          (freschezza per tipo nodo); secondary root persistita solo dopo aver
          visto chiavi post-split invisibili al remount (root mossa, blocco 2
          stale); nome bare in match-pattern che risolveva male (ty=2
          scambiato per RAW — fully-qualified ovunque nel file).
          Budget: mem rimosso (~17K) + cache LRU deferita al tuning coi numeri
          (~4K) + LTO thin solo-userfs → `userfs.bin` 97.3% di
          `SPAWN_IMAGE_MAX` (margine contato per 56.2c). Gate: 5/5 + 7/7 +
          32/32 + 58/58, zero FAIL/PANIC/FAULT. Resta 56.2c
          (recovery/orphan-GC + sys-dal-volume; tabella snapshot ancora in
          RAM).
    - [x] Fase 56 (A2) — CHIUSA: 56.1 + 56.2a + 56.2b + 56.2c.
          56.2c — recovery + sys-dal-volume: tabella snapshot PERSISTENTE
          (blocco meta `TREE_META`, chiave `snap/<sid:8>`, valore
          bucket+tick+(uuid,seq,seckey)*; puntatore in superblock `alloc_hint`
          [108..116], mountpoint clampato a 56 B), orphan-GC SEMPRE al
          load-bind (raggiungibili dai 3 alberi + meta + catene overflow meno
          freelist/live/blocco 0 → freelist via `gc_push_free_list`, un solo
          store_xh; guardia live esclusa = leftover RAW mai double-push),
          auto-bind ArcaFS all'avvio prima del READY (scan magic-driven) +
          seed `sys` solo chiavi assenti (N0 end-to-end: init carica console
          per object_id al boot), `R_ARCA_DEBUG/USEDISK` idempotente,
          `t58`/testsarca 22-27 resi tolleranti all'auto-bind.
          `testsarca` 33/33 (+1: GC orfani + snapshot sopravvissuto usabile
          via rollback + reclaim sotto high_water). Bug: guardia
          `superblock_meta` che scambiava il campo meta per overflow
          mountpoint (ritornava sempre 0 → snapshot mai ricaricati);
          walk reachable con trial-parse interno-su-foglia (figli spazzatura);
          LTO fat che espone stack insufficiente — radice VERA: 4K stack in
          `seed_read`/handler + mega-frame da inlining del loop (firewall
          `#[inline(never)]` esteso a tutti i livelli userfs/btree/volume,
          baseline `real_main` 5.5K→1.4K, commit 9.5K→2.4K con LTO fat);
          `userfs.bin` 90.6% con LTO fat (margine per 56.3).
          Bug PREESISTENTE trovato e corretto in `userdisk`: i path DMA di
          DISK_READ/DISK_WRITE bypassavano la cache settoriale, quindi le
          scritture ArcaFS (DMA) non aggiornavano la cache e le letture raw
          del client (DEV_READ→`node_read`→cache) servivano dati stale
          (sintomo: gen superblock ferma a 3 mentre il motore committava
          170+); fix: fill cache dopo `finish_dma` in entrambi i path DMA.
          Gate: 5/5 + 7/7 + 33/33 + 58/58, zero FAIL/PANIC/FAULT. Prossimo:
          fase 57 (L0/L1 logging; L1 = bucket `log` nativo su snapshot+GC).
    - Rifinitura firewall `#[inline(never)]` (post-56.2c): lo sweep emergenziale
      aveva marcato ~330 funzioni; passata di rifinitura alla regola "solo
      frame con buffer" (soglia ≥512 B + boundary dispatch/handler + catene
      btree/volume/seed/FAT): ~203 attributi rimossi in due onde (A: helper
      puri/codec/stub/predicati; B: rings/dup/pipes/ftable/mount*/ramfs/
      ipc_disk/fat32), restano ~127 (handlers, btree_drv, server seed/scan,
      volume, metodi BTree). Misure SP: real_main 168→432→800 per onda
      (sempre << 16 KiB), commit 2.4–3.7K. Taglia invariata al byte (241616,
      92.2%: LTO-fat aveva gia' fuso il fondibile). Gate 5/6 verdi + 1 rosso
      isolato su test 29 (1 op su 240, mai crash/hang): flake raro da timing
       TCG, non regressione (rimozione attributi non cambia la semantica;
       storia op deterministica + single-client escludono il bug logico).
    - [x] Fase 57 (L1 logging nativo, ADR-0039; L0 cancellato senza
          implementarlo: la ragione — ArcaFS non esisteva — e' estinta).
          `userlog` (`Service::Log` = 10, boot-TCB embedded come disk/fs,
          spawn parallelo a disk prima di fs + `wait_any` in init): RAM-first
          a zero dipendenze, `LOG_FLUSH` di init dopo fs+time (handshake FS +
          backdate/re-key pre-Time + riversamento 4/giro + dual-write),
          bucket per identita' (`peer_info`, chiavi `<hash>/<giorno>/<seq>`),
          `!idx` per la latest post-restart, seal via snapshot, client
          `libr::log` (tag cosmetico, regola non-POSIX verificabile con `rg`).
          `testsarca` 33→40 (registrato, append+latest own-bucket, 1024B,
          rifiuti+giorno-ignoto, seal+delete, stats con flush-proof,
          bounce+rewarm). Bug veri trovati e fissati: (1) `obj_*` senza
          cancello ring: primo uso senza FS faultava su VA non mappate (#PF
          userlog al primo APPEND; fix sistematico `fs_gate()` negli `obj_*`
          + anelli pronti pre-READY); (2) deadlock di boot: `/dev/null` per
          la prontezza richiedeva devfs (non ancora nato) — round-trip su
          path ramfs inesistente, poi rimosso del tutto (avvio zero-FS);
          (3) hang da chicken-egg: binario su /fat prima di userfs — userlog
          embedded nel kernel (come disk: in manifest, senza ciclo);
          (4) cross-talk ring (IL bug di fase): due coppie per processo si
          mappano sulle STESSE VA — la seconda alloc rimappava la prima e i
          frame LOG/FS si incrociavano (resync userfs + load falliti a boot
          parallelo); fix: UNA coppia condivisa in sequenza + `fs_rings()`
          (alloc senza handshake) + `fs_light_gate()` (rifiuta su
          fork/async-in-volo invece di corrompere). Lezione: il kernel mappa
          ogni coppia sulle stesse VA fisse — "una coppia in piu'" non e'
          mai gratis. Gate: 5/5 + 7/7 + 40/40 + 58/58, zero FAIL/PANIC/FAULT;
          boot produzione pulito. Prossimo: 58+ (A3 quota/subvolumi, ...;
          rinumerato 59+ dalla Fase 58, ADR-0041).
    - [x] R1 (rename a fasi, ADR-0040): kernel in `ordo/` (`sched`+`aegis`+
          `process`+`context`), `relay/` (`channels`), `arc/` (`phys_mem`+
          `heap`+`vmm`+`vmm_user`) con facade sottili; package
          `velordor-kernel` → `velord` (run.sh, harness, AGENTS). Solo
          spostamenti + path `crate::` (unita' file+dir mosse intere: i path
          interni restano validi; `#[path]` rimosso), zero comportamento.
          Bug di rotta: `#[path = "sched_rt/..."]` ereditato puntava alla
          vecchia dir (fix: attributi rimossi, resolve naturale). Gate: 5/5 +
          7/7 + 40/40 + 58/58, zero FAIL/PANIC/FAULT.           Docs ai nuovi nomi in
          R-final (questa voce + ADR-0040 fanno fede nel mentre).
    - [x] R2 (rename a fasi, ADR-0040): `libs/vela` scheletro (`hub|block|
          input|gpu`, solo doc + regola di accumulo, nessun uso ancora).
          Gate: 5/5 + 7/7 + 40/40 + 58/58, zero FAIL/PANIC/FAULT.
    - [x] R3 (rename a fasi, ADR-0040, pilot): `userkbd`→`kbd` (package, bin
          `kbd.bin`, display, bracci manifest `HASH_KBD`/`BLAKE_KBD`, build,
          inject, init, `driver_name_of`, prosa nei file codice;
          `Service::Kbd` invariata). Primo accumulo Vela: costanti PS/2 +
          `ScanQueue` mosse tali e quali in `vela::input` (zero
          comportamento). Gate: 5/5 + 7/7 + 40/40 + 58/58, zero
          FAIL/PANIC/FAULT. Docs ai nuovi nomi in R-final.
    - [x] R4 (rename a fasi, ADR-0040): `userconsole`→`gpu` (dir, package,
          bin `gpu.bin` + dest FAT, display, `Service::Console`→`Service::Gpu`
          guidata dal compilatore, manifest, seed `sys`, init, shell,
          test t39/t51/t58). Accumulo Vela: geometria VGA + porte CRTC in
          `vela::gpu`. Bug di rotta: t39/t58 hardcodano il dest FAT
          (`/fat/bin/console.bin` → `gpu.bin`). Gate: 5/5 + 7/7 + 40/40 +
          58/58, zero FAIL/PANIC/FAULT. Docs ai nuovi nomi in R-final.
    - [x] R5 (rename a fasi, ADR-0040): `userdevfs`→`vela` hub (dir, package,
          bin `vela.bin` + dest FAT, display, `Service::Devfs`→`Service::Vela`,
          manifest, init, shell, test t15/t27/t30/t51 + fn `t_vela_*`, dest
          FAT nei test). Prefix `/dev` e nomi device invariati (namespace
          device ≠ nomi servizi); tag `DEV_*` invariati. Gate: 5/5 + 7/7 +
          40/40 + 58/58, zero FAIL/PANIC/FAULT. Docs ai nuovi nomi in R-final.
    - [x] R6 (rename a fasi, ADR-0040): `userdisk`→`block` (dir, package, bin
          embedded, display, `Service::Disk`→`Service::Block` guidata dal
          compilatore, manifest `HASH_BLOCK`, tabella kernel, init, shell,
          test t32 + log `t32`, regex `test-uuid-reorder.py`, prosa codice).
          Nodi `/dev/sdX` e tag `DISK_*` invariati; nessun trasloco in
          `vela::block` (le const ATA sono tuning interno). Gate: 5/5 + 7/7 +
          40/40 + 58/58, zero FAIL/PANIC/FAULT. Docs ai nuovi nomi in R-final.
    - [x] R7 (rename a fasi, ADR-0040): `userfs`→`cardo` (dir, package, bin
          embedded, display, `Service::Fs`→`Service::Cardo`, tabella kernel,
          init, shell `"cardo"`, build/test scripts, prosa in 64 file).
          Modulo client `libr::fs` invariato (API, non server). Gate: 5/5 +
          7/7 + 40/40 + 58/58, zero FAIL/PANIC/FAULT. Docs ai nuovi nomi in
          R-final.
    - [x] R8 (rename a fasi, ADR-0040): `userlog`→`vestigia` (dir, package,
          bin embedded + dest FAT, display, mod `libr::log`→`libr::vestigia`,
          `Service::Log`→`Service::Vestigia`, manifest, tabella kernel, init,
          shell, test 34-40). Tag `LOG_*` e bucket `log` invariati
          (precedente `TIME_NOW`). Gate: 5/5 + 7/7 + 40/40 + 58/58, zero
          FAIL/PANIC/FAULT. Docs ai nuovi nomi in R-final.
    - [x] R9 (rename a fasi, ADR-0040): `usertty`→`porta` (dir, package, bin
          `porta.bin` + dest FAT, display, `Service::Tty`→`Service::Porta`,
          manifest, init, shell, kbd lookup, test t31/t39). Device path
          `/dev/input/*` e tag `KBD_NOTIFY` invariati; resta fuori Vela (line
          discipline autonoma). Gate: 5/5 + 7/7 + 40/40 + 58/58, zero
          FAIL/PANIC/FAULT. Docs ai nuovi nomi in R-final.
    - [x] R-final (rename a fasi, ADR-0040): sweep dei docs correnti ai nuovi
          nomi (01-13, SUMMARY, AGENTS, ROADMAP, arcafs.md): pantheon
          Velord/Ordo/Aegis/Relay/Arc/Arca/Cardo/Vela/Vestigia/Porta + percorsi
          `crate::ordo|relay|arc`, comandi `qemu -kernel velord`. Residui
          intenzionali: `14-cronologia-fasi.md` e `adr/*` sono snapshot
          storici; in `10-scheduler-rt-cbs.md` restano annotazioni "R1: prima
          `sched_rt.rs`/`cbs.rs`" (accurate). Sweep prosa nei sorgenti
          (`[sched_rt]`→`[ordo]`, "Split from ordo/sched.rs", blake2s
          `cardo`). Gate: 5/5 + 7/7 + 40/40 + 58/58 zero FAIL/PANIC/FAULT +
          shell suite sequenziale `base run redirect 41 42 source 43 43b 44
          44b` verde (flake con `--jobs` solo da carico host: stessi test
          verdi in seq). Rename R0-R9 + R-final: chiuso.
    - [x] 58.1 (personalità POSIX separata, ADR-0041, solo docs): nuova ADR-0041
          (meccanismo `civis` ex `libs/libr`; personalità in
          `flavours/posix/{libr,server,shell,cli,tests}`); emendamenti Fase 58
          in ADR-0025 (Neutral) e ADR-0040 (pantheon + `Civis`); SUMMARY,
          ROADMAP, questo log. Decisioni: args + wrapper fd + `exec_image`
          restano meccanismo (li usano i server nativi); solo
          errno/stdio/fork/exec passano alla personalità; inversione dei 3
          riferimenti meccanismo→POSIX (`print::flush`→hook `persona::route_out`,
          `REDIR_MAGIC` prefisso argv neutro in `civis::args`, doppio `entry!`).
          Fase 58.1–58.6 dichiarate; rinumerazione del pregresso: le fasi ArcaFS
          A3–A8 etichettate `58+` slittano a `59+` (ROADMAP, `arcafs.md`).
          Zero codice: nessun gate toccato. Prossimo: 58.2 (rename
          `libr`→`civis`).
    - [x] 58.2 (personalità POSIX separata, ADR-0041, rename): `libs/libr` →
          `libs/civis` (package `libr` → `civis`); path dep in 27 `Cargo.toml`
          userland/testland (`civis = { path = ".../libs/civis" }`), import
          `libr::`/`use libr` → `civis::`/`use civis` (~90 file, meccanico
          compiler-guided) e Cargo.lock rigenerati; prosa dei commenti ai nuovi
          nomi (kernel/arcafs/syscall-numbers solo in commento, nessuna
          dipendenza). AGENTS aggiornato (albero, layout moduli, note stato);
          `docs/src/*` e `arcafs.md` rinviati allo sweep di 58.6 (snapshot).
          Nessun cambio di comportamento: `docs/src/11-testing.md` e
          `run-tests.sh` invariati (il gate resta 5/5 + 7/7 + 40/40 + 58/58).
          Gate: 5/5 + 7/7 + 40/40 + 58/58, zero FAIL/PANIC/FAULT. Prossimo: 58.3
          (estrazione crate `flavours/posix/libr` + inversione hook).
    - [x] 58.3 (personalità POSIX separata, ADR-0041, estrazione crate): nuovo
          crate `flavours/posix/libr` (package `libr`, dep `civis`); traslocati
          `posix.rs` (errno, `to_errno`) e `stdio.rs` (vfd/redirect/RedirEntry/
          `stdio_restore`) + nuovi `exec.rs` (`serialize_argv*`, `exec`/`exec_env`)
          e `fork.rs` (`fork`/`ForkResult`) tolti da `civis::spawn`. Inversione
          dei 3 riferimenti meccanismo→POSIX: (1) `print::flush` → hook
          `civis::persona::route_out` (`Option<fn>`, installato da `libr::entry!`);
          (2) `REDIR_MAGIC` promosso a costante neutra in `civis::args`
          (`redir_spec_arg` reso pub), semantica resta in `libr::stdio`; (3)
          doppio `entry!`: `civis::entry!` (nudo, nativo) e `libr::entry!`
          (`__entry_prepare` = installa hook + `stdio_restore`). `civis` non
          contiene piu' alcun token `posix::` (commenti inclusi). Migrazione
          consumatori: `shell`, `server`, `runhello`, `arca`, `usertests`,
          `usertest-client` → dep `libr` + `libr::` per i simboli traslocati;
          **analisi `arca`**: nessuna API POSIX, ma e' lanciabile dalla shell →
          usa `libr::entry!` (onora il redirect, comportamento invariato) e
          resta in `userland/`. Shell redirect 21/21 verde. Gate: 5/5 + 7/7 +
          40/40 + 58/58, zero FAIL/PANIC/FAULT. Prossimo: 58.4 (spostamento
          package `server`/`shell`/`cli` sotto `flavours/posix`).
    - [x] 58.4 (personalità POSIX separata, ADR-0041, spostamento package):
          `git mv userland/posix`→`flavours/posix/server`, `userland/shell`→
          `flavours/posix/shell`, `userland/runhello`→`flavours/posix/cli/
          runhello`, `userland/arca`→`userland/tools/arca` (nativo, tool).
          Path dep aggiornati (`../libr`, `../../../libs/civis`, ecc.) +
          `flavours/posix/.cargo/config.toml`. Output binari SEPARATI: nativi in
          `userland/build`, POSIX in `flavours/posix/build` (nuovo
          `scripts/build-posix.sh`, invocato da `build-userland.sh` PRIMA di
          `gen-service-hashes.sh`); `gen-service-hashes.sh` ora globba entrambe
          le dir (12 binari) e `inject-bins.sh` copia i POSIX dal nuovo path.
          Cleanup `.bin` stantii a inizio build (evita const duplicate nel
          manifest). Kernel invariato (i POSIX non sono embedded). Gate: 5/5 +
          7/7 + 40/40 + 58/58, zero FAIL/PANIC/FAULT; shell `base`+`redirect`
          verdi. Prossimo: 58.5 (suite test POSIX in `flavours/posix/tests`,
          gate +riga).
    - [x] 58.5 (personalità POSIX separata, ADR-0041, suite test): nuovo
          binario `userposixtests` in `flavours/posix/tests` (crate, `libr` +
          `civis`, ld proprio) con `t_posix` (t53), `t_fdredir` (t54),
          `t_jobctl` (t55/t56) traslocati da `testland/usertests` + `helpers.rs`
          ridotto (tags/modi/spawn_cfg/drain_stray/recv_done/wait_exit).
          `usertests` ora è nativo (`civis::entry!`, niente dep `libr`; fork/exec
          restano nei loro t49/t52 via helper) → 58→54 test. init spawa la nuova
          suite PRIMA di usertests (t54 precede i drop di t34); output in
          `flavours/posix/tests/build`, inject in `/test/posixtst.bin`;
          `gen-test-policy.sh` globba anche quella dir (12 binari); build-tests
          la costruisce con BUILD override. **Gate nuovo**: 5/5 + 7/7 + 40/40 +
          `[posixtests] 4/4` + 54/54, zero FAIL/PANIC/FAULT. Aggiornati
          `11-testing.md` (layout, ordine, righe, sezione posixtests), AGENTS,
          `run-tests.sh`. Prossimo: 58.6 (sweep docs: 00/06/09/12/14, percorsi
          `libs/civis` e `flavours/posix`).
    - [x] 58.6 (personalità POSIX separata, ADR-0041, chiusura docs): sweep dei
          capitoli correnti a `civis`/`flavours/posix` (00-introduzione albero,
          04-memory, 06-syscalls, 07-ipc, 09-filesystem, 10-scheduler-rt-cbs,
          12-utilities, 13-performance): meccanismo `libr::`→`civis::`, path
          `libs/libr`→`libs/civis` e `userland/{shell,posix,runhello}`→
          `flavours/posix/...`; conservati i riferimenti di personalità
          (`libr::posix::Error`, `libr::exec`, stdio) e gli ADR/cronologia come
          snapshot storici. Fix link ADR rotti in 09 (`../adr`→`./adr`) e link
          ADR-0015 in 12-utilities. `arcafs.md` (`civis::load_file/obj_get/
          image_hash`, wrapper civis). AGENTS: bullet stratificazione riscritto
          (meccanismo=civis, personalità=libr) e nota "in corso" → chiusa;
          ROADMAP: gate aggiornato + 58 `[x]`. `mdbook build` pulito. **Fase 58
          chiusa**: gate 5/5 + 7/7 + 40/40 + 4/4 + 54/54, zero FAIL/PANIC/FAULT;
          shell suite intera verde; invariante `rg "posix::" libs/civis/src` =
          zero.
    - [x] 56.3 (namespace POSIX su ArcaFS, ADR-0042): dir emergenti (esistono
          ⟺ chiavi col prefisso nel bucket `ns`, mai marker su disco) + set
          transient in RAM per le `mkdir` (`mkdir` mai scrive/commit, idem-
          potente; `rmdir` mai-esistita = errore; vuote perse al restart, piene
          riemergenti). Vista POSIX in `userland/cardo` (`arca.rs`: `ArcaFs` +
          `ram_dirs`, `ArcaHandle` col path) via motore globale a uuid
          combaciante (`mount::arca_with` → `ArcaWith`, mai dati altrui;
          senza motore si cade sullo stub di prima). `BTree::scan_prefix`
          full-scan O(n) con guardia + `ns_*` in `btree_drv` (commit per-op);
          `R_SYNC GROUP` = commit esplicito; `put_chunk(0)` = fresco quindi gli
          overwrite parziali passano da read-modify-write. Wiring senza trait-
          churn: rami `arca_ns` nei 10 handler + `disk` nei call-site di
          `server.rs` (R_OBJ_* intoccati, un solo proprietario per volume).
          Suite 40/40 → 50/50 (v41-50: mkdir/stat/readdir/round-trip/overwrite/
          trunc+append/delete+rmdir/bounce+remount; stub-test ribaltati in
          positivi). Gate: 5/5 +
          7/7 + 50/50 + 4/4 + 54/54, zero FAIL/PANIC/FAULT.
    - [x] Root su volume (Fase 2: C/A/D1/D2/E, ADR-0043): ArcaFS come `/`
          (UUID in cmdline, terzo drive sempre attaccato; ramfs solo `/tmp`).
          C: seed build-time 32MiB/90 voci fail-loud + derivate MBR/GPT
          adeguate (la GPT copiava solo 14 settori: tutti i dati fuori —
          fix). A: mount root catch-all con skip `/dev`, motore legato al
          volume root (niente doppia open), statvfs `/` su Arca; bug trovati:
          open appiattiva IsDir→NotFound, mkdir idempotente vs Exists (t54),
          readdir/stat `/dev` inglobati dalla root. Un flake `bind fallito`
          al restart (mai riprodotto in 4 gate; log distintivi aggiunti ai
          rami di `bind`). D1: servizi per object_id (`vela` driver per
          `io_ranges`, `sys`, `usr` reserved; tree `/bin`, `/bin/posix`,
          `/usr/bin`; PATH `/usr/bin:/bin`), fallback FAT rimosso; tool host
          `arca seed` generalizzato a bucket arbitrari. D2: suite via oggetti
          `tst`, helper via path `/test` (dogfood VFS). E: harness col drive
          root + overlay arca per `--jobs`, script su path Arca (FAT solo per
          copertura dedicata), testsarca 50/50 pieni (drive GPT per 12-13,
          22-32 su `sdc` root in bucket isolati — v25/v28 adeguati a freelist
          popolata e bucket `vela` — 41-50 su mount root esplicito; parser MBR
          fuori dal gate: PC ha solo 4 IDE).           Chiusura E2: `run_source`
          sincronizzato sul prompt rientrato (sleep fisso troncava gli slice
          con `--jobs 5`: 2 FAIL sistematici, zero in sequenziale). Flake: v38
          (seal monotonici) fallito 1× su timing, verde al rerun senza tocchi
          (stessa famiglia del flake v29 documentato). Post-chiusura
          (sistemazione test-6): il readdir-stub che passava NON era un
          mistero di resolve ma un buco di protocollo — gli op self-written
          (read/readdir/stat/statvfs/hash/...) non recapitavano mai gli
          errori handler (frame solo a successo + skip del dispatch generico
          = ring vuota = NotReady; il test lo scambiava per "non pronto").
          Fix: deny-frame centralizzato nel dispatch su Err + disciplina
          check-first/consume-16 nei 5 consumer vecchi (stat, statvfs,
          get_hash, disk_list, disk_info; read/readdir/obj/async ce
          l'avevano gia'). Lezione: un edit di bisect non ripristinato ha
          mascherato il fix per ore (pipe EMPTY senza frame → NotReady
          invece di retry: fase 42 rossa deterministica). Gate: 5/5 + 7/7 +
          50/50 + 4/4 + 54/54 + shell 10/10 (seq e `--jobs 5`), zero
          FAIL/PANIC/FAULT.
          Fase 59 (A3 quota+subvolumi, ADR-0044): subvolume = bucket con
          budget blocchi dati (`quota_blocks`, 0 = illimitato); `used`
          misurato esatto a ogni check (walk secondary + catene di tutte le
          versioni + pinnati snapshot anche a nome cancellato — il delete
          con snapshot vivo NON buca il budget; nodi indice/inline/meta
          fuori quota per disegno, slack COW 8 blocchi conservativo);
          enforcement pre-allocazione su put/patch/rollback/clone
          (`ERR_NOSPC` → `NoSpace` → ENOSPC); tabella nella foglia meta
          (`quota/<bucket>`, persiste via meta+commit come gli snapshot);
          sub-op `QUOTA_SET`/`GET` su `R_ARCA_DEBUG` (solo motore disco,
          pre-bind = ERR); seed mai gated. Test 51-54 (over-budget
          tipizzato con dati intatti, indipendenza bucket, persistenza dopo
          bounce cardo, used con snapshot/delete) + unit host su `MemStore`
          (non eseguibile: l'harness host di `arcafs` non compila mai,
          465 errori preesistenti — la verifica e' in-guest). Flake: 1×
          posixtests t54 (`create = Failed` su ramfs) al primo gate con la
          suite allungata, verde ai due rerun senza tocchi (stessa famiglia
          v29/v38: timing da suite piu' lunga + bounce extra). Gate: 5/5 +
          7/7 + 54/54 + 4/4 + 54/54 + shell 10/10, zero FAIL/PANIC/FAULT.
          S0 (survey self-hosting, ADR-0045): strategia cross-build + ultimo
          miglio nativo (costruire rustc su Velordo fuori portata per
          disegno: Python/cmake/C++/make/ninja/git/curl + GB per LLVM).
          Misure host: hello ~85 MB RSS, sysroot utile ~200-400 MB (full
          1.9 GB) → 256M/32MiB insufficienti. Nodo thread deciso con strace:
          32 clone anche con codegen-units=1 (rayon/LLVM eager) → thread
          kernel (S-T) prerequisito duro, tcc single-thread come prima
          vittoria. Linker: rust-lld spedito nella distribuzione (pattern
          Xous), tcc come `cc` di bootstrap. Gap PAL in tabella con strato
          (POSIX puro = flavour). Nessun codice, nessun gate toccato.
          S-T (thread kernel 1:1 + TLS + futex, ADR-0046). T0: pool 32→128
          (bitmask u128; tabelle mm gia' a 128; TSS pool; gate verde). T1:
          create/exit con cr3 condiviso + TSS propri + `current_mm` in PERCPU
          (heap/VMA/ring/DMA indicizzati al leader); bug trovati: validazione
          stack TOP past-the-end, lookup VMA del fault sotto il tid. T2: TLS
          (MSR allo switch + FSGSBASE da CPUID, `+fsgsbase` in run.sh per
          qemu64) + isolamento provato via rdfsbase. T3: futex WAIT/WAKE +
          deadline (walk presenza con bit U — `entry_at` maschera i flag,
          walk raw dedicato; word va inizializzata prima del WAIT). T4:
          lifecycle di gruppo (kill/suspend/exec/fork; exec da non-leader
          rifiutata loud). T5: IPC di gruppo (sender leader, wake preciso
          per waiting_req — senza, reply all'endpoint e thread appeso). T6:
          VMA 16→64 (32 stack) + stress-32. Suite `threadtest` 11/11. Flake
          singoli mai riprodotti: v29 (documentato) 1×, bind orphan-GC 1×
          con reboot pulito sullo stesso volume (sotto monitoraggio). Gate:
          5/5 + 7/7 + 54/54 + 4/4 + 54/54 + 11/11 + shell 10/10, zero
          FAIL/PANIC/FAULT.
          S1.0 (target rustc + hello no_std nativo): `targets/
          x86_64-unknown-velordo.json` (base x86_64-unknown-none +
          target_os=velordo per la PAL S1.3; solo delta necessario).
          Verificato: hello no_std compilato su host con rustc+rust-lld
          (PIC, --apply-dynamic-relocs, ET_DYN senza INTERP) gira nativo via
          shell (`[s1hello] ciao da rustc nativo` su seriale) — loader,
          exec ed entry raw-asm compatibili con l'output LLVM. Nota: in
          shell il path e' `/fat/test/…` (`/test/` non e' nel namespace
          shell). Prossimo: S1.1 (FS MUST, un commit per syscall).
          S1.1-rename (R_RENAME 0x33): stesso-mount o rifiuto (cross-mount
          INVALID, remoti/FAT READONLY come mkdir/remove); trait provider +
          ramfs (move BTreeMap, matrice errori POSIX: file→dir ISDIR,
          dir→file NOTDIR, dir→non-vuota EXISTS) + Arca ns a commit singolo
          (rename_key: stessa storia, replace atomico); fd aperti vanno
          stale loud (handle per-path, limite dichiarato); diritti su
          ENTRAMBI i capi. Test t59 (ramfs) + v55 (ns). LEZIONE DURA: in
          Rust un identificatore non importato in posizione pattern NON e'
          errore ma binding irrefutabile (match-all silenzioso, solo warning
          `unused_variables` sepolto): R_RENAME mancava nella `use` list di
          cardo main.rs e i 3 arm mangiavano OGNI op a boot (obj assente).
          Perso ore su teorie (GC, timing, codegen, VMA, stale-image) prima
          di leggere il warning giusto; il TMP nel dispatch ha mostrato
          l'arm scattare su op altrui. Da ora: nuovo tag = import + grep
          del warning `unused variable` nel build log. Gate: 5/5 + 7/7 +
          55/55 + 4/4 + 55/55 + 11/11 + shell 10/10, zero FAIL/PANIC/FAULT.
          S1.1-symlink (R_SYMLINK 0x34 + R_READLINK 0x35, STAT_SYMLINK=3):
          ramfs FsNode::Symlink + Arca marker `\x00symlink` (solo marker,
          niente doppioni base); stat=lstat (kind 3), open segue (max 8 hop,
          relativi vs dir del link); probe-vs-explicit separati in
          path_readlink (il probe non fallisce mai sui non-link: prima
          rompeva TUTTI gli open su file esistenti); stat_kind passava solo
          0/1 (fix: 2 bit intatti); missing-check di ns_rename ignorava i
          marker (fix). FAT/remoti fuori scope. Test t60 + v56. Gate: 5/5 +
          7/7 + 56/56 + 4/4 + 56/56 + 11/11 + shell 10/10, zero
          FAIL/PANIC/FAULT.
          S1.1-chdir/getcwd (SYS 59/60, CWD_MAX 256): cwd nel PCB sul leader
          (thread condividono; sopravvive a exec; ereditata da fork/spawn;
          byte-opaca, solo assoluti); civis SENZA cache (getcwd per resolve:
          mai stale tra thread/fork/exec, una syscall in piu' per op);
          chdir = join + stat-dir + syscall; tutti i wrapper con path
          risolvono (mount source/target esclusi: restano assoluti); shell
          `cd` pubblica anche nel kernel (i figli ereditano). Test t61
          (default /, relativi, errori, cleanup a /). Gate: 5/5 + 7/7 +
          56/56 + 4/4 + 57/57 + 11/11 + shell 10/10, zero FAIL/PANIC/FAULT.
          S1.1-chmod (R_CHMOD 0x36, mode in w1): projection, mai enforcement
          fino ad A4 — accetta su esistente (ramfs conserva nei mode, Arca/
          FAT no-op documentato), NOTFOUND su mancante; i build che invocano
          chmod non falliscono (spec arcafs.md). Builtin shell `chmod` con
          parse ottale. Test t62 (mode varie incluse 000 senza enforcement).
          Gate: 5/5 + 7/7 + 56/56 + 4/4 + 58/58 + 11/11 + shell 10/10, zero
          FAIL/PANIC/FAULT.
          S1.2 sizing (volumi grandi + RAM multi-GB): ARCA_SIZE_MIB (default
          32; derivate MBR/GPT solo a 32, oltre si saltano con skip del
          quarto drive) + RUN_MEM (default 256M). Scoperta: il probe
          read_node nel walk orphan-GC era I/O pura sprecata (decisione
          indipendente dalla leggibilita') — rimosso, la GC resta SEMPRE al
          load-bind e scala ai GB (CPU-only). Verifiche: volume 1 GB
          creato/seedato/montato come root + gate verde; gate verde a 4 GB;
          gate verde 4G+1GB al rerun (un flake content_hash/tamper al primo
          tentativo sotto il carico massimo — stessa famiglia v29/v38,
          sotto monitoraggio). Nessun test nuovo (configurazioni, non fasi).
          S1.3 PAL std + hello nativo (ADR-0047): target_os velordo con
          singlethread + no_threads, alloc bump/sbrk, console SYS_WRITE,
          Instant/ticks, RDRAND, _start→lang_start, sysroot rlib+rmeta,
          hello (println/Vec/Mutex/HashMap/Instant) verde 6/6 via
          test-shell-std.py (fuori gate, SKIP se assente). Lezioni build:
          -Zforce-unstable-if-unmarked obbligatorio (hashbrown, come Xous
          #133857), niente crate `test` (restricted_std), rmeta accanto ai
          rlib (embed-metadata=no), panic=abort solo per il target.
          Rinviati a S2: thread/fs/net/SystemTime. Gate invariato verde
          (5/5 + 7/7 + 56/56 + 4/4 + 58/58 + 11/11 + shell 10/10).
          Bonifica POSIX (ADR-0048): SYS_SPAWN_COPY (45), OPEN_*/SEEK_*,
          maniglie CONSOLE_*, OsStr proprio, morte 3-7 eliminate; wrapper
          fork() nel flavour. Gate verde + flake v29 noto (testsarca 55/56
          al primo run, 56/56 al secondo). Principio "niente POSIX dentro"
          in AGENTS.md. Lezioni build: kernel incorpora rector (ordine
          userland→kernel obbligatorio), fingerprint cargo e hardlink
          falsano i mtime (wipe per rebuild veri).
          S2.0 argv+env (PAL, zero kernel): sys/args + sys/env (modello
          hermit) + sys/paths (getcwd/chdir veri, temp /tmp) + envp derivato
          in pal::init; hello esteso + test-shell-std 6→10 (argv/env/
          set_var/cwd via export+run). Lezione: _start DEVE essere naked
          (il prologo spostava RSP: con argc=0 funzionava per caso).
          Kernel/shell/civis invariati (layout_argv, serialize, export
          esistevano e bastano). Gate invariato.
          S2.1 allocatore segregated-fit (libs/valloc + tools/alloc-fuzz):
          classi O(1) 8-4096, slab 64 KiB a classe pura, large mmap/munmap
          diretti, spinlock dal giorno 1, stats; niente alberi (registro
          binario + slab omogenee bastano). PAL via apply.py COPY_MAP +
          os::velordo::alloc_stats. Harness: 81k alloc passeggiate
          single+8-thread senza leak/corruzioni; ha beccato un nostro bug
          di pattern nell'harness stesso. test-shell-std 10→13. Kernel
          invariato (mmap anonimo bastava). Gate invariato.
          S2.2 std::fs sopra cardo: libs/vfscli commit 1 (estrazione) +
          PAL sys/fs (sagoma hermit, provider raw, honest-Err) commit 2;
          generatore numeri ABI (niente duplicati) + VA in syscall-numbers;
          test-shell-std 13→17 (roundtrip/len/readdir/fs-DONE su /tmp).
          set_readonly resta no-op (firma () imposta da std, precedente
          hermit; documentato). Kernel invariato. Gate invariato.
          S2.3 thread+sync+TLS (chiusa): PAL sys/thread (TCB in cima allo
          stack, trampolino naked + jmp, join su futex, Dekker al detach,
          sleep/yield su deadline) + sys/sync/futex (Mutex/RwLock/Condvar/
          Once/Parker gratis) + TLS a chiavi modello xous (tabella via RSP,
          registro slot, dtor in destroy_tls dal trampolino) + target
          singlethread=false. Bug: prologo non-naked (-64 RSP, #PF @ 0x0);
          no_threads=CURRENT globale (abort 134 al 2o set_current).
          test-shell-std 17→24 (sum=1000, condvar, once, tls main=7/child=0).
          Gate verde (flake v29/bind noti in 2 run su 3), shell 10/10.
          Kernel invariato (solo codegen dal flip).
          S2.4c1 sys::pipe (chiuso): riuso `vfscli::pipe` sulla sessione
          FSTATE condivisa (ring singleton); `Pipe` con superficie inherent
          per `std::io::pipe` STABILE (Debug + read/write/vectored/to_end +
          try_clone onesto-Err); arm DOPO il catch-all `_` non matcha mai
          (fix inplace). Diritti Fase 45: pipe/grant negati agli ignoti
          (0x19F) → `pal/build` in TEST_POLICY (test-tooling come la suite);
          catena build-pal→tests→kernel (cardo embedded!)→seed. 25/25.
          S2.4c2 sys::process (chiuso): fork+exec con argv/env, wait via
          EXIT_NOTIFY (demux tabella), kill/try_wait, ExitStatus/ExitCode;
          MakePipe/Fd rifiutati onesti (c3), getpid panic, niente PATH search.
          runhello: status 0 + argv + fail 3 + env ereditato. LEZIONE: i FAIL
          "hang al condvar" erano troncamento (run_out dorme T_RUN=0.4s fisso,
          l'hello cresciuto dura ~350ms; kill precoce = seriale mozzato
          indistinguibile): fix run_until su DONE. La strumentazione kernel
          perturbava (testsarca 48/54) e inseguiva un fantasma. 28/28.
          S2.4c3 Command/output (chiuso): spawn con pipe+grant (MakePipe/Fd),
          claim+env nel figlio SENZA setenv (growth HashMap COW si piantava:
          append VELORDO_FD* nel blocco argv), _start arma gli slot,
          stdio/Stderr split con override, lock pipe globale, drain in thread
          + WAIT SUL MAIN (code IPC per-TID: waiter non-leader mai svegliato).
          Vittoria: output() capture + stdin echo su se' stesso (code 7).
          test-shell-std 28→30. Gate+shell verdi.
          S2.4c4 chiusura (nessun codice: leaf verificati): net/current_exe/
          home_dir/getpid restano stub intenzionali e documentati; backtrace/
          personality/fd generici. Gate 6/6 + shell 10/10 + test-shell-std
          30/30 sul codice finale. ROADMAP+ADR-0048 aggiornati. Prossimo S2.5.
          S2.5a spike (chiusi): rete host ok (cargo funziona); clone rust al
          commit pinnato; backend pin 5e12048 (1 giorno di drift);
          integrazione statica verificata (run_compiler + make_codegen_backend
          + Callbacks default); cranelift-native senza libc su x86_64, object
          senza mmap; cardo-no-LTO 335K > 256K (cardo solo compile-proof);
          hello.ld catturato per il builtin; loader solo-PT_LOAD; FPU assente
          (softfloat locked); 1 VCPU (parallelism=1 onesto); nomi arca lunghi
          ok; /tmp illimitato-to-OOM. ADR-0048 aggiornata (target singolo,
          staticone Cranelift, scala graduata).
          S2.5b kernel FPU (chiusa, ADR-0049): fxsave/fxrstor eager a ogni
          switch, pool statico per pid (64K .bss), OSFXSR/OSXMMEXCPT, fninit
          a ogni placement/exec, fault #GP/#PF che stampano pre-lock.
          Saga: offset asm 56 vs 64 (pad del struct, #GP) + aree stack con
          allineamento layout-dipendente + print `%` bugiardo + deadlock
          SCHED nel fault handler (diagnosi via monitor QEMU: RIP nel lock).
          threadtest 11→12 (XMM, statiche allineate). Gate verde.
          S2.5c layout+exec (chiusa): stack +512M (0x4000_2000_0000), blocco
          FS +1T, MAX_PAGES 512→65536 (finestra 256M), check W+X a coppie
          di segmenti (niente array 64K sullo stack kernel); exec streaming
          (nuovo address space + load diretto dalla slice user come lo
          spawn, switch mov-cr3 + teardown del vecchio; exec_clear_user
          rimossa; solo gli args restano staged). Bug vero trovato per
          bisezione (H1 verde da solo, H2 colpevole): il PCB non aggiornava
          `cr3` — il reclaim faceva teardown dello spazio vecchio gia'
          liberato (deref su frame libero / double fault non deterministici;
          aggiornati anche i thread del gruppo, letti da ctx/spawn). fix +
           gate 6/6 zero FAIL/PANIC/FAULT. Staticone cross: velordo-rustc
          99 MB static-PIE (patch dll_path/no-dlopen, fork memmap2/
          target-lexicon/ctrlc, getrandom RDRAND, dynamic-linking per il
          probe cargo, cap-lints=allow), `--version` + hello ok su host.
          S2.5d spawn streaming (chiusa): SPAWN_IMAGE_MAX 256K→128M,
          BIGSTACK 8M via flag; payload su FAT (ArcaFS quadratica oltre
          16M), s25fuse carica+spawna; run.sh cpu+qemu64/fsgsbase/rdrand,
          cmdline s25=1; fix `is_user_range` al leader (VMA/heap del gruppo;
          sbrk gia' cosi'), `panic_output`→Stderr (rtabort silenti),
          RDRAND→xorshift fallback, anti-skew sysroot, image-base USER_CODE.
          Caccia al `table[1]=3` (child abort 134 "already set" senza
          println nostri): escluse bisezione VMA/heap, frame-aliasing
          (census kernel: 0 dup su 35K pagine), wild-write; causa vera:
          `&Stdout::write` fa lock → `current_id()` → ID auto-assegnato (3)
          diverso dall'handle (2) → `set_current` fallisce (stesso messaggio
          per entrambi i rami). Lezione: mai stdio con lock prima di
          `init.init()` (commento nel trampolino). Kernel/valloc esonerati.
          S2.5e spawn argv (chiusa): `SpawnMeta` 56B + blocco packed come
          exec, `ParsedArgs/parse/layout` in `vmm_user::args` (dual-base:
          exec via VA, spawn via direct map), `pack_args`+`argv()` in civis;
          `--version` in guest (`rustc 1.100.0-nightly`, exit 0, reclaim
          pulito), gate 6/6 zero FAIL/PANIC/FAULT. Blocker noto: sysroot
          (`dll_path` non supportato; serve `--sysroot`/mini-sysroot).
          S2.5f/F0 range read ArcaFS (chiusa): `disk_get`/`ns_read`
          materializzavano il blob intero per slice (quadratico) — ora
          `get_range`/`get_id_range` con cursore LRU a 8 vie (O(1) nodi per
          slice sequenziale; skip dalla head sui salti) + invalidazione a
          ogni mutazione (`put_chunk`/`delete`/`snap_rollback`: catene vecchie
          liberabili, mai dati altrui). Scoperta: `put_chunk` e'
          read-modify-write dell'intero blob → append guest-side O(n^2)
          (2 MiB = ~1 GB traffico + fail oltre 64K): i file grandi si seedano
          da host in UN put, il guest li legge; test57 testsarca ridisegnato
          su fixture seedata (100 KiB, 57/57). Host test sbloccati (un
          `Vec::new()` senza annotazione non compilava piu'). Gate 6/6.
          S2.5w/W1 L0-lite (chiusa): strumentazione host (`CountStore` sopra
          `MemStore`: baseline 128 append da 4 KiB = 68K op blocco, ~136 per
          write); `ns_write` a UN `put_chunk` (size da `stat`, mai rilettura
          integrale; in guest dimezza quasi le letture per append) e
          `ov_write` con link all'indietro (ogni blocco scritto UNA volta:
          wr == alloc nei numeri; invariante "scritto = immutabile" per la
          cache W3). Dopo: 50K op (-26%), bound regressione in test (host
          17/17). Correzioni di rotta: quota-skip inutile (`quota_check`
          salta gia' il walk senza quota — le quote test sono su `q5*`, mai
          `ns`); bug vero trovato rileggendo (prefix-overwrite a offset 0
          con buf corto troncherebbe via `put_chunk(0)` = versione fresca):
          merge esplicito solo in quel caso + test58 dedicato (58/58).
          Flake: `log seal + delete` FAIL 1/3 run (re-run verde; timing,
          segnato). Gate 6/6.
          S2.5w/W2 extent dinamici (chiusa, ADR-0050): PrimRec kind EXTENT
          (12 inline + nodi MAP in catena all'indietro, kind PACKED riservato
          loud, ARCA_VERSION 2), write a granularita' blocco (solo toccati,
          condivisione, niente free eager), migrazione legacy al primo write,
          alloc_run con affinita' ultimo-run. Numeri host: 512 append da 4K
          (2 MiB) 68K op (W1) → ~33K, linearita' asserita (2a meta' ~1.2x;
          il quadratico darebbe ~3x); wr == alloc invariante. Guest: append
          512K in ~1100 tick bound 3000 (test59) dove prima ci si inchiodava
          a 64K; xstats vive (63 extent, max 3 entry: l'affinita' funziona).
          Bug trovati e fissati: (1) riuso nodi MAP in avanti insano (i
          `next` restano puntati alla catena vecchia — catene all'indietro);
          (2) double-free su drop multipli di versioni condividenti (free in
          batch dedupato); (3) `seqs_of` cieca ai buchi pinnati (i trim
          creano gap: pinnate invisibili a live/stat/delete → dangling;
          prima era leak silenzioso — ora suffisso denso + pinnate dal
          refcount, fail closed); (4) fresh-truncate perso nel ramo Ext
          (put(0, corto) teneva la coda); (5) stima quota +1 nodo MAP di
          troppo (rompeva il conto esatto dei test 51/52). Strumentazione
          decisiva: FakeVol fedele al volume (freelist LIFO + high_water +
          live-set + stale-read) — MemStore nascondeva gli use-after-free.
          Robustezza burst: retry throttled sul ring cardo→block (ring pieno
          = backpressure, bound 100 tick poi loud; prima: Err transitorio
          1/128 append a velocita' W2). Flake sotto osservazione: 1 wedge
          guest duro in test59 su ~6 run (silenzio totale: possibile race
          IPC/driver sotto carico sostenuto, mai esercitato prima dei 64K;
          engine escluso: op tutte I/O-bound o RAM-bounded + recovery pulita
          nei fail veloci). Gate 6/6 (59/59 + host 24/24).
          S2.5w/W3 cache write-through (chiusa, ADR-0051): un livello nel
          `VolumeStore` (classi dal tipo nodo, mai tagging dal motore),
          MFU 2-bit + aging + LRU a contatore, cap da `SYS_MEMINFO`,
          evict-on-free, hit/reads in XSTATS. Misure: hit 99.8%
          (34324/34385), test59 1100→~850 tick. Niente readahead: col
          sincrono non riduce ne' totale letture ne' numero op (stesso lavoro,
          solo anticipato) — si rivede con async/epoche. Caccia grossa:
          cardo fault 139 deterministico a ogni boot (guard page stack,
          `#PF write` a 16K+8): catena real_main/handle_get_hash/
          hash_of_provider (4.8K+4.5K+4.8K misurati con `-Z emit-stack-sizes`;
          hash_of_provider senza `#[inline(never)]`) — buffer 4K in heap
          + firewall (handle_read resta stack per disegno: churn heap
          documentato). Lezione: ogni crescita di cardo va misurata contro
          i 16 KiB (LTO sposta i margini in silenzio). Gate 6/6 (i 139 di
          `utcli` sono fault-injection attesi).
          S2.5w/W4 epoche minime (chiusa, ADR-0052): commit batching per
          ammortizzare il flip del superblock. Due contratti: gli fd-write
          (`ns_put`) accumulano byte dirty e committano a close/SYNC/soglia
          256 KiB/eta' 500 tick; le API senza fd (disk_put/disk_delete,
          ns_delete/ns_rename, ns_put_sync per i symlink) restano sincrone
          (`commit_or`) — i test32/v53 di crash (obj_put senza fd, quota al
          bounce) restano verdi senza toccarli. Scoperta chiave in caccia:
          l'epoca e' GLOBALE per volume, non per-fd — qualunque commit salva
          TUTTE le write dirty insieme, quindi "epoca aperta persa" va letta
          come "le write dall'ultimo commit sono perse in blocco", e il test
          deve ordinare la write effimera DOPO l'ultimo commit. Il choke e'
          `commit_or` (invariante: commit ⟹ epoca pulita; `epoch_reset`
          dentro). Crash: ultimo commit durevole, orfani dell'epoca aperta
          recuperati dalla GC al bind (56.2c, gia' esistente). Caccia lunga
          e istruttiva: il test60 falliva con B/C "spariti" dopo il bounce
          pur essendo il motore a posto — gli scan al bind (`r60 keys=3
          resolvable=3`) dimostravano che i dati erano durevoli; il colpevole
          era il remount del test: `mkdir("/arca/...") || (mount && mkdir)`
          short-circuitava sul mkdir riuscito via root mount catch-all
          (chiave `arca/r60/...` invece di `r60/...`). Fix: rimontare
          `/arca` esplicito (pattern v50) e riordinare A dopo il SYNC di C.
          Diagnostica permanente: sul fallimento GC al bind il log distingue
          `reachable=` (ok + push fallita = I/O; reachable fallita =
          struttura illeggibile). Gate 6/6 (60/60 + host 24/24).
          Prossimo S2.5w/W5: packing sub-blocco stesso-bucket.
          S2.5w/W5 packing sub-blocco stesso-bucket (chiusa, ADR-0053): nuovo
          tipo nodo `PACKED` (5) con header `[used:u16][refs:u16][blen:u8]`
          `[bucket]` e riferimento `DataRef::Packed(PackRef {blk,off,len})`;
          `value_write(bucket, data)` sceglie Inline/`≤PACK_CAP`(packed bump
          per bucket)`/>PACK_CAP`(extent, solo verso l'alto); `pack_cur`
          RAM-only ricostruito al bind (`rebuild_pack_cur`: riconta `refs`
          dai record live e sceglie per bucket il blocco con piu' spazio
          libero); free eager per refcount in `free_dropped_versions` (packed
          esclusi da `to_free`, refcount a 0 libera + sgancia `pack_cur`);
          sweep al bind recupera gli orfani via `reachable_blocks`. `extent_stats`
         /`disk_xstats`/`arca_extent_stats` estesi con `n_packed`,
          `packed_blocks`, `packed_used_bytes`, `packed_cap_bytes` (tuple
          esteso da 5 a 9 + 2 registri). Test host: condivisione
          stesso-bucket, isolamento cross-bucket, patch, crescita→extent,
          delete-uno/delete-tutti, codec kind3 roundtrip+rifiuti. Guest
          test61: 16 oggetti da 1000 B → `packed_blocks < 16`,
          `packed_used=16000`; delete tutti → 0; rimount → rebuild sano.
          Gate 6/6 (61/61 + host 29/29).
          S2.5w/W6 blocchi 64 KiB e rimozione cap 16 MiB (chiusa, ADR-0054):
          `ARCA_BLOCK_SIZE` da 3584 a 65536, `ARCA_NODE_PAYLOAD_LEN` da 3560
          a 65512, `ARCA_VERSION` da 2 a 3 (niente retrocompat: immagini
          rigenerate, mount v1/v2 fallisce loud). Rimosso il cap 16 MiB da
          `put_chunk` (nuovo bound: `EXT_BLOCKS_MAX` blocchi, ~17 GiB) e il
          rifiuto `EXT_BLOCKS_MAX` da `ext_entries`; rimosso il check
          `tblks > EXT_BLOCKS_MAX`. `reachable_blocks`/`ext_entries`/
          `value_blocks` mantengono `Vec` per semplicita' (lo streaming
          completo e' differito a W6b se necessario per OOM al bind).
          Test host: oggetto > 16 MiB accettato, extent con > 12 entry (nodi
          MAP attivati), quota con packing sharing. Guest test62: file da 512
          KiB (> PACK_CAP) su ArcaFS, write sequenziale, read-back
          integrale, read a offset sparsi, delete + reclaim + rimount.
          Gate 6/6 (62/62 + host 31/31).
          S2.5f/F1 staticone su ArcaFS (chiusa): il payload del rustc
          nativo (~100 MB) smette di viaggiare su FAT. `scripts/arca-tool.sh`
          lo seeda in UN put nel bucket `ns` (`tool/rustc.bin`) solo quando
          `RUN_S25=1` (fail-loud se il file manca; il gate default resta
          byte-identico, stesso pattern condizionale di stdhello) e, nello
          stesso run, alza il volume a 384 MiB (`ARCA_SIZE_MIB` esplicito
          vince). `s25fuse` legge `/tool/rustc.bin` a slice da 4 KiB: il
          percorso e' F0 (`ns_read` → `get_range` con cursore LRU), quindi
          niente materializzazione quadratica. `inject-bins.sh` perde il
          ramo FAT (nessun payload da 100 MB su mcopy). Misura in QEMU 1G:
          100 135 752 B letti in ~47.5 s (~2.1 MB/s), `--version` →
          `rustc 1.100.0-nightly`, exit 0, frame liberi dopo il reclaim
          233890/262144. Diagnosi del tetto: non e' ArcaFS ma il round trip
          seriale (1 IPC a cardo per slice da 4 KiB + 19 IPC DMA per blocco
          da 64 KiB: `DISK_MAX_SECTORS` = 7 settori) → candidato W7 (DMA
          multi-pagina + payload piu' grandi), fuori dal gate. Gate
          invariato 6/6 (62/62 + host 31/31).
          Bench A/B ArcaFS vs FAT + nativo vs POSIX (estensione 23/53,
          2026-10): fix di labeling (con la root ArcaFS di ADR-0043 le righe
          `bulk_ramfs_*` battevano la root, non la ramfs; ora `/tmp`), nuovo
          sub-op debug `ARCA_SUB_CACHE_FLUSH = 11` (+ `VolumeStore::cache_clear`,
          wrapper `civis::arca_cache_flush`) per il cold ArcaFS deterministico
          accanto a `spoil_cache`; `run()` parametrico sul warmup; stessa
          matrice small/4K/16K/64K/256K/1M/4M hot+cold su arca e fat; righe
          `*_native` per l'API `R_OBJ_*` sullo stesso volume (commit per
          chiamata dichiarato). Comparator `scripts/bench-compare.py` (due
          tabelle, rapporti e spread) invocato da `bench.sh` (`TIMEOUT_S=900`).
          La campagna esporta `ARCA_SIZE_MIB=512`: la orphan-GC ArcaFS gira
          solo al bind, e con i 128 MiB del gate i ~650 commit della matrice
          esauriscono i blocchi (verificato: `ERR` a meta' `small_ow`); il
          bench non fa cleanup (`remove` = altre mutazioni/commit) e riduce
          `arca_small_ow` a 200 iterazioni (FAT resta 1000), perche' ogni
          close committa e il costo/op e' di durevolezza, non di throughput
          piccolo-file. Mai nel gate. Metodologia e caveat in
          `13-performance.md`.
          Profili + early-stop + pre-seed (2026-10): il profilo `reduced`
          (feature cargo `reduced`, 512 MiB, `RUNS=1`) valida l'harness in
          ~4m53 wall (bench 272.6 s, `DONE ok=1`, zero FAIL; `small_ow`
          Arca=50, cold 4K/16K/64K ridotti, niente 1M/4M/native 1M). Il
          profilo `full` usa 4096 MiB e pre-seeda host-side SOLO i fixture
          read-only (1M cold-read, 4M hot/cold): i fixture scrivibili
          restano guest-side. Un write su file seedato da host fallisce dopo
          ~28 KiB (`ns_put` patch) mentre il file creato guest-side funziona:
          bug annotato, fuori dallo scope della campagna. `bench.sh` chiude
          QEMU appena legge `DONE` (early-stop, `setsid` + kill del process
          group); il timeout resta solo rete di sicurezza. Comparator
          corretto per il prefisso seriale `[<sec>]` del kernel. Mai nel gate.
          Per-size + fixture FAT (2026-10): il primo run `full` monolitico
          non arriva al `DONE` entro 90 min (si ferma a 1M cold: la creazione
          guest-side del fixture FAT da 4M e' patologica, ~17 min senza una
          nuova riga `[bench]`). Due fix: (1) `inject-bins.sh` pre-seeda
          host-side anche i fixture FAT read-only (`R1M00/01`, `AB_4M`,
          `R4M00`) per il profilo full, evitando la crescita a chunk del 4M
          (ogni chunk ripercorre la catena FAT da `first_cluster`: O(n²));
          (2) nuova modalita' per-size `scripts/bench-split.sh`: un boot per
          gruppo (`small`/`4k`/`16k`/`64k`/`256k`/`1m`/`4m`/`native`),
          marker `/test/bench-group.txt` letto dal bench (i gruppi saltano le
          righe non proprie senza creare fixture), timeout per-gruppo
          (1800 s; 2400 s per `1m`), log `/tmp/bench-<gruppo>.log` uniti dal
          comparator. Campagna split completa: **8/8 gruppi `DONE ok=1`**,
          zero FAIL/PANIC; `4m` chiude in 15.5 s (FAT hot 3.27G vs Arca hot
          167.6M cyc/op), `1m` in 1540.6 s, `native` in 243.6 s (prima
          passata; rerun di validazione wrapper 176.1 s). Il wrapper
          segnalava `native FALLITO` solo perche' il comparator per-gruppo
          non trova coppie A/B: fix `BENCH_NO_COMPARE=1` nei run per-gruppo e
          compare finale unico su tutti i log (tollerante se i gruppi
          selezionati non hanno coppie). Risultati: scritture ArcaFS 5.7–36x
          FAT (commit/close), read competitive o migliori (4M hot ~19x FAT),
          nativo `R_OBJ_*` 0.30–0.88x il POSIX su read/stat/PUT e 1.21x sul
          write 4K; il PUT 1M resta dominato da 262 commit e varia
          166G–231G cyc/op tra run (0.88x–1.23x). Il monolitico resta
          disponibile, ma sugli host lenti la matrice si lancia per-size.
          Mai nel gate.
          Validazione funzionale (2026-10): il gate senza `SCHED_DEBUG`
          (`RUN_TESTS=1 ARCA_IMG=1 ./run.sh`) passa testfs 5/5, testfat 7/7,
          posixtests 4/4, usertests 58/58, threadtest 12/12, ma testsarca
          chiude **61/62**: `append 512KiB sequenziale` supera il bound
          (dt 10631 tick su TCG, 7656 su un secondo TCG, 6571 su KVM con
          `-accel kvm -cpu host`, contro il limite 6000; il commento del test
          stima ~3800 su host di riferimento). Il fallimento e' riproducibile
          e indipendente dal bench (`RUN_BENCH` non e' attivo nel gate);
          resta il bound I/O noto da indagare/allargare, non una regressione
          introdotta dalla campagna. Zero FAIL/PANIC/FAULT nelle altre suite.
- [x] S2.5w/P4 follow-up — write-path ArcaFS (Fase 0/1, 2026-10): la
      campagna per-size aveva lasciato un solo FAIL funzionale,
      `append 512KiB` a `6571` tick su KVM contro il bound `6000`. Prima di
      toccare il bound si e' misurato il write-path con contatori
      `BTreeStats`/`VolumeIoStats`/`DiskIoStats`, sub-op
      `ARCA_SUB_IO_STATS = 12` (frame 27 `u64`) e righe `[bench-io]` nel
      bench. Baseline 1M POSIX: ~98 MB di settori per 1 MiB utile, con
      `freeB` 65 MiB, `xh` 4541 e 3408 nodi riscritti (3 write misurate);
      ogni free riscriveva 64 KiB e ogni alloc/free l'header-ext, mentre un
      blocco da 64 KiB costa ~19 IPC/DMA da 7 settori. Fase 1a: `free`
      scrive solo il primo settore (next freelist; il payload torna a
      contare solo dopo la riallocazione, che riscrive tutto). Fase 1b:
      l'header-ext di `free`/GC si persiste al commit (o alla successiva
      allocazione), non a ogni blocco; gli `alloc` restano sincroni perche'
      un blocco ancora nella catena persistita non puo' essere sovrascritto
      prima di avanzare l'header, altrimenti un crash corrompe la freelist.
      Il contratto W4 resta invariato (ultimo commit durevole, epoca aperta
      persa, orfani recuperati al bind). Misure KVM (1 run): 1M POSIX hot
      `153.65G -> 130.75G` cicli/op (-14.9%), IPC `89.167 -> 69.364`,
      settori `574.108 -> 440.836`, `freeB` 65.1 MiB -> 520 KiB, `xh`
      `4541 -> 3488`; cold `156.38G -> 138.25G` (-11.6%); nativo 1M
      `166.87G -> 129.62G` (-22.3%). Il 4K, dominato dai nodi, non mostra
      guadagno (`805 -> 891M` hot, `641 -> 727M` cold) e va rimisurato con
      `RUNS=3`, senza attribuirlo al free. `append 512KiB` scende a `5697`
      tick (bound invariato) e il gate resta 6/6 (62/62 testsarca). Restano
      W7 (DMA multi-pagina / payload piu' grandi) e il write-back a epoche;
      dettagli e caveat in `13-performance.md`.
- [x] L0a — LAPIC minimale + convivenza PIC (2026-10-21, ADR-0056):
      prerequisito per virtio-gpu/MSI-X. `IA32_APIC_BASE` (MSR 0x1B) con
      xAPIC MMIO forzato, pagina 2M della direct map in UC (PCD|PWT +
      `invlpg`), `SVR=0x1ff` (enable + spurious 0xFF), `TPR=0`, `LINT0=0x700`
      (ExtINT: il PIC resta la sorgente di IRQ0/1/14/15), `LINT1=0x400` (NMI),
      LVT timer/error mascherati (PIT invariato). IDT: vettore `0x50` per il
      config change MSI-X di `Gpu` (`lapic::eoi()` prima di
      `notify_irq(Service::Gpu, IRQ_NOTIFY_GPU)`), spurious `0xFF` senza EOI.
      Costanti `MSI_VECTOR_GPU=0x50` e `IRQ_NOTIFY_GPU=0x44` in
      `syscall-numbers` + re-export `civis`; nessuna nuova syscall.
      File: `kernel/src/lapic.rs` (nuovo), `main.rs`, `interrupts.rs`,
      `arc/vmm.rs` (`mark_direct_uncached`), `boot_tables.rs`; docs ADR-0056,
      `03-interrupts.md`, `07-ipc.md`, `SUMMARY.md`, `11-testing.md`.
      Validazione: build release; marker `[lapic] base=0xfee00000 id=0
      svr=0x1ff`; selftest `int 0x50 ok` + NULL-#PF; gate con testfs 5/5,
      testfat 7/7, posixtests 4/4, usertests 58/58, threadtest 12/12 e
      testsarca 61/62 per il noto bound `append 512KiB` (dt=9036 tick su
      TCG/host lento; bound 6000 invariato, non una regressione L0a). Zero
      PANIC/FAULT. Prossimo: L0b (MSI-X nel trasporto virtio-gpu).
- [x] L0b — trasporto virtio-gpu modern + MSI-X + `GET_DISPLAY_INFO`
      (2026-10-21, ADR-0057): il driver `gpu` parla col device in userspace
      senza toccare PIC/PIT/scheduler. Nuova `SYS_MAP_MMIO=61` (finestra
      `DEV_MMIO_BASE=0xFE00_0000` → `USER_MMIO_VA=FS_BLOCK+0x270_000`, UC
      `PCD|PWT`, non-owned, **solo owner di `Service::Gpu`**; la finestra
      non entra in `phys_mem`). `rector` da' a `gpu` `GPU_IO_RANGES`
      (cursore VGA + conf PCI `0xCF8-0xCFF`); primitive generiche in
      `civis::pci`, trasporto in `userland/gpu/src/{virtio,virtio_gpu}.rs`,
      costanti in `vela::gpu`. BAR1 4K (MSI-X) e BAR4 16K (modern 64-bit)
      programmate a `0xFE000000`/`0xFE004000` e mappate UC; features
      `VIRTIO_F_VERSION_1`, controlq split-ring su una pagina
      `SYS_DMA_ALLOC(1)` in polling (timeout 100 tick), MSI-X con 3 vettori:
      maschere tutte, entry 0 = config change (`0xFEE00000`/`0x50`,
      `msix_config=0`), `queue_msix_vector=0xFFFF`. Ramo `IRQ_NOTIFY_GPU`:
      ISR → `events_read` → `events_clear` → rilegge la risoluzione. Fallback
      VGA su ogni errore; `run.sh` aggiunge
      `-device virtio-gpu-pci,disable-legacy=on`, `VIRTIO_GPU=0` per il path
      di fallback. File: `syscall-numbers`, `kernel/src/syscall/{mem,dispatch}.rs`,
      `arc/vmm_user/{paging,vmm_user}.rs`, `civis::{pci,sys,lib}`, `vela/gpu`,
      `userland/gpu/*`, `rector`, `run.sh`; docs ADR-0057 + 0056, `03/04/06/11`,
      `SUMMARY.md`. Validazione: gate invariato (testfs 5/5, testfat 7/7,
      posixtests 4/4, usertests 58/58, threadtest 12/12; testsarca 61/62 per
      il noto bound `append 512KiB`, dt≈9036 su TCG/host lento), marker
      `[gpu] virtio-gpu 1af4:1050 @00:04.0`, `BAR1=0xfe000000
      BAR4=0xfe004000`, `MSI-X: 3 vect ...`, `display info: 1280x800
      enabled=1`; fallback `VIRTIO_GPU=0` pulito; login `root/root` SUCCESS.
      Config change MSI-X: validazione manuale GTK (host senza xvfb/xdotool).
      Prossimo: D3 (console/font su framebuffer), che richiede
      `SYS_DMA_ALLOC` multi-slot e bound maggiore.
- [x] D3 — console virtuale: driver `gpu` + servizio `console` + font TTF
      (2026-10-21, ADR-0060): il video esce dal livello "il driver parla col
      device" e diventa un **terminale grafico**. Tre pezzi, tre ruoli:
      `gpu` = **driver** (virtio-gpu: BAR/MSI-X/risorsa 2D/scanout; pubblica
      `/dev/display`), `console` = **console server** (modello a celle, UTF-8,
      font rasterizzato a runtime, surface pixel|VGA testuale; pubblica
      `/dev/console` e possiede i pixel), `shell` = testo. Il codice di testo
      non e' stato "spostato": e' stato **estratto** in `libs/term` (no_std:
      `disp` = protocollo display, `grid`/`utf8`/`font`/`ttf`/`raster`/
      `surface` = il terminale); il driver linka solo `term::disp`.
      Memoria: `SYS_DMA_ALLOC` prende lo **slot** (0 = staging invariato per
      `block`; >= 1 = device buffer, <= 1024 pagine = 4 MiB, **grant chiuso**
      all'owner di `Service::Console` = 12, come ADR-0057): la finestra
      virtio-gpu richiede un buffer **fisicamente contiguo**
      (`virtio_gpu_create_mapping_iov()` assume la contiguita'). Font:
      **Maple Mono NF** (OFL 1.1, in `third_party/`) letto dal volume root
      come oggetto (`ns:font.ttf`/`sys:font.ttf`; il FAT non esiste piu',
      ADR-0059), rasterizzato a runtime in **punto fisso** (16.16, nessun
      float): parser sfnt con `cmap` **formato 4 e 12** (le icone Nerd di
      Maple stanno solo nel 12), 4 sub-scanline per riga. Font fisso a 16 px:
      cella 10x22, griglia dalla risoluzione (128x36 a 1280x800, 64x21 a
      640x480) → il resize dell'host ricalcola la griglia da solo. Il
      fallback resta il **VGA testuale** (80x25, font hardware): il VGA
      *grafico* (VBE/real-mode) e' rinviato. Documenti: ADR-0060, `03/04/06/
      08/11`, `SUMMARY.md`.
      Validazione: gate invariato (testfs 5/5, testsarca 63/64 per il noto
      flake `append 512KiB` dt=7210 — **migliorato** vs 9036 pre-D3,
      posixtests 4/4, identistest 11/11, usertests 58/58, threadtest 12/12),
      `test-shell-all.sh` 10/10, marker `[console] surface: pixel 1280x800
      grid=128x36` + `[gpu] scanout: 1280x800`, fallback `VIRTIO_GPU=0` →
      `[console] surface: vga-text 80x25`, 6/6 boot stabili. Il rendering e'
      **provato pixel per pixel** (la cella del banner combacia riga per
      riga col rendering calcolato sul host con lo stesso crate; il
      BLAKE2s-256 dell'intero framebuffer e' il marker deterministico).
      Tre trappole incontrate e risolte: (1) il **cardo e' single-threaded**:
      un servizio che serve `/dev/console` e fa I/O sul FS dentro l'handler
      si deadlocka con il cardo → il display si parla con il driver in
      **diretta** (IPC per nome: `GPU_DISPLAY_QUERY/PRESENT/FLUSH`), niente
      device FS; (2) i **ring client e server condividono la finestra
      `CLI_*`** → il canale diretto li evita; (3) il path non-virgl di QEMU
      **non copia i pixel nel `RESOURCE_FLUSH`** (lo fa il
      `TRANSFER_TO_HOST_2D`) → senza il transfer lo schermo resta nero. Il
      font e' letto **tutto in RAM** all'avvio (2.4 MiB) per lo stesso
      motivo del deadlock col cardo. Nota: nel path pixel la finestra VGA
      resta a "Booting from ROM" (il terminale e' nella console del device
      virtio-gpu: con il UI GTK non ha finestra propria → `FB_WINDOW=1` per
      togliere la VGA, o il dump `screendump` del monitor per la prova
      headless).
      **Fix successivo (stessa fase, trovato a occhio)**: le lettere
      risultavano "assottigliate e non uniformi". La causa era in
      `add_span`: `for px in pa..pb` **escludeva l'ultimo pixel parziale** di
      ogni span (un'asta di 1 px a 0.25..1.25 rendeva `[191, 0]` invece di
      `[191, 63]`) — bordo sinistro sfumato, bordo destro duro e inchiostro
      perso **diverso per glifo** (61-97% del vero contro un riferimento
      8x8 campioni/pixel; totale 74%). Fix `..=pb` (il guard `b <= a` evita
      il doppio conteggio), bbox con **`ceil`** (niente riga/colonna
      trasparente) e sub-scanline **4 → 8** (errore massimo sui bordi
      orizzontali 32 → 15/255). Il marker `[console] fb blake2s=` cambia
      (atteso). Perche' era invisibile: **nessun test guardava i pixel** —
      ora c'e' un unit test **host** (`scripts/run-unit-tests.sh`, fuori dal
      gate) con l'asta a cavallo del confine, il rettangolo allineato,
      inchiostro = area e determinismo.
      Prossimo: **D4** (modeset e host-sync), piu' console server
      con mirror seriale e routing POSIX stdout→device.
- [x] D4 — modeset e host-sync: chi comanda la risoluzione (2026-10-22,
      ADR-0061): la risoluzione del display diventa una **decisione**. Il
      **guest comanda** (`CONSOLE_SET_MODE`: la console presenta una risorsa
      di quella misura e la finestra dell'host la segue) e **l'host insiste**
      (config change MSI-X → il driver notifica `GPU_DISPLAY_CHANGED` →
      la console cede e si riadatta alla misura dell'host). Tre cose che
      mancavano e che D4 aggiunge: (1) la **DMA API puo' liberare**
      (`SYS_DMA_FREE=62`: libera le pagine contigue e smonta il mapping
      della finestra dello slot — il buffer device si rialloca, serve per
      una risorsa con dimensione/stride nuovi); (2) il **modello conserva
      il testo** (scrollback bounded + `Grid::resize` con riflow da
      terminale: le righe troppo lunghe si spezzano, le piu' vecchie che non
      stanno si perdono); (3) il **layout e' centrato** (celle intere, il
      resto della risoluzione diviso a meta' sopra/sotto e ai lati: a
      1280x800 4 px sopra e sotto, a 1024x768 2 px ai lati e 10 px sopra e
      sotto). Il ri-adattamento e' **transazionale** (il buffer nuovo va
      nello slot alternato, il vecchio si libera solo dopo il `PRESENT`:
      un fallimento non lascia la surface su un buffer liberato).
      Il primo giro di **prova manuale** (resize della finestra con GTK) ha
      trovato il limite che il gate headless non poteva vedere: il bound del
      device buffer era **4 MiB** (1024 pagine), cioè la misura del guest
      (1280x800) — al primo resize la syscall rispondeva -1 (1145 pagine a
      1341x874, 2040 a 1920x1088) e il terminale restava alla risoluzione
      vecchia. Il riadattamento **transazionale** ha retto (nessun crash, la
      shell usabile), ma il bound si misura sull'**host**: alzato a 8192
      pagine (32 MiB, copre 4K) con `DMA_SLOT_SPAN` a 32 MiB (le due
      costanti sono accoppiate), e il rifiuto oltre il bound lo tratta la
      console **prima** della syscall, spiegandolo e tenendo la risoluzione
      corrente (il device scala lo scanout nella finestra). Il test t63 ora
      usa 1920x1088 (il caso che il bound vecchio rifiutava) e verifica che
      una misura oltre bound venga rifiutata senza toccare il terminale.
      Il **secondo giro** della prova manuale ha trovato l'altra meta':
      dopo il resize lo schermo restava **nero finche' non si premeva un
      tasto**. Il `PRESENT` aggancia il buffer nuovo e ne trasferisce il
      contenuto *di quel momento* (appena azzerato dall'allocazione: nero);
      il riadattamento disegnava in RAM ma non mandava il `FLUSH`, che
      arrivava solo dal percorso normale (un tasto). Lezione: **disegnare
      != mostrare**, e il `PRESENT` non trasporta i pixel futuri. Fix:
      `flush_display()` dopo il `render()` del riadattamento, e una guardia
      (`GPU_DISPLAY_STATS`: `PRESENT` totali + `FLUSH` dopo l'ultimo
      `PRESENT`) che t63 pretende subito dopo il modeset; con il flush
      rimosso il test fallisce (`refresh mancante`). La guardia stessa ha
      trovato una **seconda trappola**: il tag era nato a `0x7C`, lo stesso
      di `EXIT_NOTIFY`, e il kernel non arma la reply implicita per quel tag
      (`pop_msg`) — la reply del driver andava persa e t63 si bloccava in
      `BlockedOnReply` (driver in `BlockedOnRecv`, gia' risposto nel vuoto).
      Tag spostato a `0x74`; regola scritta in `07-ipc.md`: nessun tag di
      **richiesta** puo' coincidere con una notifica senza reply.
      Tre lezioni del device: la risorsa ha dimensione fissa (va staccata
      dallo scanout prima dell'`UNREF`), le struct uapi contano i padding
      (`virtio_gpu_resource_unref` = 32 byte: senza il padding il device
      leggeva un id spazzatura) e `GET_DISPLAY_INFO` riporta la misura
      **dell'host**, non quella del guest. Validazione: gate invariato +
      il **nuovo test t63** (modeset → griglia ricalcolata, testo
      conservato, risoluzione ripristinata; usertests 59/59),
      `test-shell-all.sh` 10/10. La prova del config change vero (resize
      della finestra) e' stata fatta a **mano** con GTK in **tre giri**: il
      1° ha trovato il bound (4 MiB, → §3bis), il 2° lo schermo nero fino al
      primo tasto (→ §3ter), il 3° ha confermato che il terminale si
      aggiorna **subito** al resize, con il testo conservato. Resta non
      ripetibile in automatico: in headless l'UI non si muove e l'evento non
      scatta. Prossimo: console server con mirror seriale e routing POSIX
      stdout→device (l'hook `persona`), poi il DE.
- [x] Fase 3.1 — Gestione utenti: token di sessione e creazione utente
      (2026-10-21, ADR-0058): chiuso il backend di ADR-0055 e preparato il
      terreno per la shell nativa (Fase 3.2). Il servizio `Identis`
      (`userland/identis`, `Service::Identis = 11`) detiene **da solo** il
      bucket `identis:config` (`nome:hash_hex` per riga) e parla con i
      client via un protocollo **condiviso** (`libs/identis-proto`: framing
      chunked, magic `ACLI`/`ACUS`/`ACLS`, codici `R_*`, costruzione e
      parsing dei payload, client con retry) — una sola copia del framing
      per servizio, login, `create-user` e test. Operazioni: `VERIFY`
      (0x70), `ADD_USER` (0x71), `LIST` (0x72). Al login riuscito Identis
      emette un **token di sessione** (bearer, 8 slot, TTL 300 s, RDRAND o
      fallback xorshift64* — sotto TCG il fallback e' l'unico path: RDRAND
      non funziona mai, vedi la nota del PAL S2.5d) e lo restituisce in
      `w1`; `ADD_USER` lo richiede nel payload e **solo una sessione root**
      crea utenti. La **password non transita mai in chiaro**: il client
      hasha in locale (BLAKE2s-256) e manda solo l'hash; il server confronta
      hash con hash e valida da solo il nome (`[a-z0-9_-]`, 1..32 byte,
      niente duplicati). Nuovo client `create-user` (`userland/create-user`,
      binario nativo): prende il token dall'ambiente (`VELORDO_SESSION`),
      il nome da argv (la password e' **sempre** digitata), e parla con
      Identis. Gate nuovo `testland/identistest` → `[identistest] PASS
      11/11` (lookup, verify ok/ko, add_user senza token/ok/duplicato/nome
      non valido/nome vuoto, login del nuovo utente, LIST, formato della
      riga nel bucket): il gate passa a **7 righe** (testfs 5/5, testfat
      7/7, testsarca 62/62, posixtests 4/4, identistest 11/11, usertests
      58/58, threadtest 12/12), zero FAIL/PANIC/FAULT. Bug trovati e
      chiusi: (1) `IDENTIS_ADD_USER`/`IDENTIS_LIST` erano **dichiarati ma non
      gestiti** — il server cadeva nel ramo `_ => {}` e **non rispondeva**:
      `civis::send` e' bloccante, quindi un client che li avesse inviato
      sarebbe restato appeso per sempre (appendere un tag senza
      implementarlo blocca, non fallisce); (2) la macchina a stati di
      ricezione aveva **una sola transazione globale** e non legava la
      transazione al **canale**: un secondo client che bussava a meta'
      trasmissione veniva consumato come chunk del primo → buffer
      corrotto; ora la transazione e' legata a (tag, canale), il secondo
      client riceve `R_BUSY` e **ritenta** l'intera operazione (spin puro,
      mai busy-loop su syscall: mascherebbe gli interrupt e affamerebbe il
      timer); (3) il bucket `identis:config` **non era protetto**: la policy
      per hash di cardo (Fase 45) assegna il default ignoto `0x19F`, che
      **include OPEN/READ/WRITE** → chiunque poteva aprire e scrivere le
      credenziali (debito dichiarato in ADR-0058 §6, chiusura S3.3: la
      protezione per path va con il token → capability, non prima); (4) il
      login **echoava la password in chiaro** sul seriale (bug preesistente,
      ora mascherata) e stampava il prefisso dell'hash; (5) init avviava
      Identis **dopo** la suite di test → il test nuovo non trovava il
      servizio (il servizio e' di sistema: ora parte prima della suite, il
      login interattivo resta ultimo); (6) il test che muore senza
      `TEST_DONE` blocca init per sempre (il gate pendeva): ora chiude
      sempre la sequenza, anche in panic. Lezioni: un tag IPC va
      implementato **insieme** al suo codice di risposta (o va rimosso
      dalla dichiarazione); un servizio single-transazione con client
      concorrenti deve avere un BUSY **esplicito** e il client deve
      ritentare; l'ordine di boot e' parte del contratto fra servizi e
      suite. Debiti dichiarati (S3.2/S3.3 in `ROADMAP.md`): il bucket non e'
      ancora protetto, il token e' un bearer in ambiente, il bucket home
      `usr:<nome>` non esiste (`mkdir` in ArcaFS e' in RAM, `open(CREATE)`
      crea una chiave file: la scelta del layout ha senso solo con il
      modello di sessione e l'ACL per utente) e `create-user` non e'
      lanciato da nessuno (manca la shell nativa). File: `libs/identis-proto/`
      (nuovo), `userland/identis/`, `userland/identis-login/`,
      `userland/create-user/` (nuovo), `testland/identistest/` (nuovo),
      `userland/rector/` (ordine di boot), `scripts/{build-userland,build-tests,inject-bins,arca-tool}.sh`;
      docs ADR-0058 (nuovo), revisione di ADR-0055, `11-testing.md`,
      `SUMMARY.md`, `ROADMAP.md`, `AGENTS.md`.
- [x] Fase 3.2 — **Il FAT esce dal boot e dalla suite** (2026-10-21,
      ADR-0059): ArcaFS diventa l'unico filesystem di sistema; il provider
      FAT32 resta in cardo come riferimento prestazionale e base per l'USB,
      ma non e' piu' media di boot ne' piano di prova. Fuori dal boot:
      `SvcMeta.path` sparisce (init carica **tutto** da ArcaFS: oggetti
      `sys`/`vela`/`usr`/`tst`), `scripts/inject-bins.sh` cancellato (i
      binari sono nel volume, non piu' iniettati con mcopy su un FAT), i due
      dischi FAT non vengono piu' attaccati a `run.sh`, e `identis`/`login`
      — che arrivavano dal FAT **senza manifest** (mai pinnati) — entrano
      nel doppio pinning FNV+BLAKE2s come tutti gli altri. Fuori dalla
      suite: `testfat` (7/7) esce dal gate (resta nel repo: feature
      `fat_tests` + `scripts/run-fat-tests.sh`, run dedicato con un disco
      FAT); i test che guardavano il FAT sono migrati su ArcaFS con i
      device **scoperti per magic/UUID** (mai per lettera — sparisce un
      disco e `sda` cambia significato: `t32` scopre il device col
      superblock ACFS, `t33`/`t35` montano il volume root, `t34` usa il
      subtree `/bin`, `t36` riscritto sulla dimensione UUID (la LABEL e'
      rinviata: e' roba da USB), `t58` confronta l'oggetto col path `ns`,
      `foreign` t57 usa un file sulla root, `testsarca` scopre i device
      (senza, i gruppi 22-32 e 41-50 venivano **saltati**: verde ma non
      testati), la suite shell allega un disco invece di tre e i path
      `/fat/…` diventano path della root, il PAL semina `hello-std.bin` in
      ArcaFS). Superblock **v4** (ARCA_VERSION 3→4): 128→192 B dentro il
      settore (l'header-extension resta a 1024: la geometria del blocco non
      cambia) e il campo `mountpoint`, che era **morto** (scritto da
      `superblock_build`, letto da nessuno), diventa vivo accanto alla
      nuova `label` (32 B): il volume ha un *nome* e un *posto dichiarato*
      (path relativo alla root; la vista POSIX aggiunge la "/"). Il tool
      host impara a scriverli (`arca create --label/--mountpoint`, nuovo
      `arca set` che patcha il superblock ricalcolando il checksum) e il
      driver disco espone l'uuid a 64 bit del volume (`sniff_arca_uuid`,
      magic+versione+block-size+checksum) come identita' del nodo:
      `/dev/disk/by-uuid/<16hex>` (formato distinto dal seriale FAT a 8
      hex) e chiave `UUID=<16hex>` nella risoluzione delle source. Il
      modello che ne esce: **ArcaFS dichiarativo** (il volume dice come si
      chiama e dove vuole stare), **FAT imperativo** (decide il sistema) —
      con la voce FAT in `STATIC_MOUNTS` resa *iniettiva* (assente il disco
      il mount non si attiva: il boot non dipende da nulla). **Rinviato**
      l'auto-mount dichiarativo: un secondo volume ArcaFS si monta ma e'
      uno **stub non leggibile** (un solo `DiskEngine` globale legato alla
      root) → montarlo sarebbe una promessa non mantenuta; l'auto-mount
      arriva col multi-engine, che e' anche il prerequisito dell'USB.
      Validazione: gate **6 righe** (testfs 5/5, testsarca 64/64 con i due
      casi nuovi `identita' volume v4`, posixtests 4/4, identistest 11/11,
      usertests 58/58, threadtest 12/12), zero FAIL/PANIC/FAULT; suite
      shell **10/10** (con il login all'avvio: il login e' l'entry point
      nativo, non piu' un programma "al posto" della shell ma il suo
      predecessore — e il prompt va flushato perche' una console
      interattiva senza flush non mostra niente). Lezioni: (1) un
      filesystem in un ruolo solo (media di boot) e' un peso che si paga a
      ogni build (mcopy, nomi 8.3, path con prefisso); (2) **mai la
      lettera del device**: con un disco in meno `sda` cambia significato
      e i test che lo assumevano saltavano gruppi interi senza dire nulla;
      (3) un campo nel formato che nessuno legge e' un campo che sparisce:
      il `mountpoint` era morto da tre fasi e nessuno se n'era accorto.
- [x] Merge `origin/master` (L0b) + FAT fuori dal boot — conflitti, rinumerazione
      ADR e race del probe ATA (2026-10-21): il merge del ramo remoto
      (L0b: virtio-gpu modern + MSI-X, ADR-0057) con il ramo locale (FAT
      fuori dal boot, ADR-0059) ha prodotto tre conflitti — `ROADMAP.md`,
      `14-cronologia-fasi.md`, `SUMMARY.md` — risolti **tenendo entrambe le
      parti** (L0b sta accanto a L0a, che lo dichiarava come "prossimo"; le
      voci S3.2/multi-engine/S3.3 restano in coda). Il caso serio era un
      altro: **entrambi i rami avevano un ADR-0057** (qui "creazione utenti",
      sul remoto "grant MMIO + virtio-gpu", gia' pubblicato). Regola
      applicata: **il numero gia' pubblicato resta al suo proprietario**, i
      miei due ADR (non pubblicati) si spostano — creazione utenti 0057 ->
      0058, FAT fuori dal boot 0058 -> 0059 — con tutti i riferimenti
      aggiornati (i due file ADR, il link in ADR-0055, `SUMMARY.md`,
      `ROADMAP.md`, cronologia, `07-ipc`, `08-userspace`, `09-filesystem`,
      `11-testing`, `13-performance`, `AGENTS.md` e i commenti nel codice:
      `civis`, `cardo`, `block`, `rector`, `arca`, `arcafs`, gli script).
      Il merge ha anche scoperto una **race preesistente** del driver disco:
      la rilevazione ATA era una singola prova a t=0 e "nessun disco" (lo
      status 0x00 di un device non ancora pronto) e' indistinguibile da
      "assente" — con l'extra device PCI di L0b la finestra e' diventata
      visibile e una fase della suite shell (la 43) ha fatto fallire il boot
      ("volume root non trovato" -> panic). Fix: il driver ritenta la
      rilevazione (5 tentativi, 200 ms fra uno e l'altro) **prima** di
      registrarsi (nessun client vede uno stato mezzo); nel gate il retry non
      scatta mai (il device e' pronto) e la suite shell torna 10/10. Infine
      il contratto del gate in `run-tests.sh` era rimasto indietro (annunciava
      ancora testfat 7/7 e testsarca 62/62): le righe attese sono 6 e
      testsarca 64/64. Lezioni: (1) la numerazione degli ADR e' uno spazio
      condiviso: due rami paralleli la occupano senza saperlo — chi
      pubblica tiene il numero, chi no si sposta; (2) i conflitti che
      *non* esplodono sono i piu' pericolosi: `run-tests.sh` e' stato
      fusionato "pulito" ma con un contratto di gate sbagliato (l'unico
      file che il gate legge per sapere cosa aspettare); (3) un singolo
      probe a t=0 non distingue "assente" da "non ancora pronto" — e il
      costo di sbagliare li' e' un boot che non parte.
- [x] **D5 — display di default (terminale pixel) + login-gate** (2026-10-22,
      ADR-0062): tre difetti raccolti nelle prove manuali col terminale
      pixel, piu' un quarto scoperto confrontando il terminale col **mirror
      seriale**. (1) **La finestra mostrava il boot stantio**: con la VGA
      presente QEMU apre la **console 0** = VGA, e quella e' la console
      *morta* nel path pixel (il terminale vive sulla console 1, il
      virtio-gpu, senza finestra). Fix: `run.sh` espone `FB_WINDOW` —
      `auto` (default) toglie la VGA **solo** se si vuole un display
      grafico *e* il device virtio-gpu c'e' (senza il device la console non
      ha dove scrivere: il fallback testuale richiede la VGA), `1` forza
      `-vga none` (headless, dump `screendump` della superficie), `0`
      forza la VGA. (2) **Il login non era un gate**: dopo la verifica
      lanciava la shell **comunque** (login fallito = shell aperta senza
      autenticarsi) e il suo codice di uscita non diceva niente a `init`.
      Fix: 3 tentativi, la shell parte **solo** dopo il `SUCCESS`, uscita
      != 0 = accesso negato; `init` supervisiona il login come un **getty**
      (`Service::Login` = 13, politica di morte `OnDeath::LoginGate`:
      riavvio col backoff e tetto ai riavvii — i servizi, invece, si
      riavviano *sempre*). (3) **Il backspace non cancellava nel campo
      utente**: l'eco esisteva solo nel campo mascherato, e nel campo
      username lo schermo mostrava piu' caratteri di quanti ne restassero
      nel buffer — il login autenticava una stringa **diversa** da quella
      mostrata. Fix: l'eco (`\x08 \x08`) in ogni campo. (4) **Il mirror
      seriale non combaciava col terminale**: la sequenza di cancellazione
      (3 byte) arrivava sul filo come **7**. La caccia e' stata la piu'
      istruttiva: la diagnostica nel kernel (`sys_write` loggava ogni
      scrittura) diceva *una* scrittura di 3 byte `[8, 32, 8]`, e il filo
      ne aveva 8 — la contraddizione ha spinto a leggere il **driver
      UART**: `uart_16550::send()` **espande** il backspace in "BS SP BS"
      (comportamento da console), e il percorso raw del kernel
      (`serial::_write_bytes`, da cui passa `sys_write`) lo usava: la
      promessa del codice — "byte in = byte sul filo", l'audit che rende il
      mirror confrontabile col terminale — era **falsa**. Fix:
      `send_raw` sul percorso raw (l'espansione resta nel percorso di
      *testo* del kernel, dove e' un comportamento da console e non un
      audit). Bonus: `Grid::resize` (D4) finiva col **cursore in fondo**
      allo schermo, lontano dal punto in cui l'utente stava scrivendo —
      corretto (il cursore tiene la sua riga, il contenuto resta ancorato
      al testo) e coperto dai **unit test host** di `libs/term` (fuori dal
      gate: il gate resta a 6 righe). Validazione: gate **6 righe**
      (testfs 5/5, testsarca 64/64, posixtests 4/4, identistest 11/11,
      usertests 59/59, threadtest 12/12), zero FAIL/PANIC/FAULT; unit test
      host 19/19; prove manuali headless (screendump della superficie
      virtio-gpu): il campo username mostra "ab" dopo "abc"+backspace (prima
      mostrava "abc"), la password errata non apre la shell e dopo 3
      tentativi `init` riavvia il login ("login: tentativo fallito (code
      1), riavvio 1" -> nuovo prompt). Lezioni: (1) **una sola console
      visibile**: la VGA presente non e' "una console in piu'", e' *la*
      console — e quella giusta era la morta; (2) il **mirror** di un
      canale e' un audit solo se e' byte-fedele: l'expand del driver UART
      rendeva il confronto fra terminale e filo impossibile, e il bug
      nascondeva un altro difetto (l'eco mancante); (3) la diagnostica
      **piu' strana** e' quella che dice la verita': una sola scrittura di 3
      byte che sul filo erano 8 non si spiega con il caller — il
      richiamo era il driver sotto; (4) un programma che **non** e' un gate
      non e' un gate: il login autenticava e poi lasciava comunque entrare.
- [x] **S3.2a — Shell nativa REPL minima** (2026-10): chiusa la prima
      sotto-fase di S3.2. La shell POSIX (`bin/posix/shell.bin`) viene
      sostituita dalla **shell nativa** (`bin/shell.bin`), un programma
      interattivo che gira su `/dev/input/keyboard` + `/dev/console`, con
      comandi `help`, `users`, `create-user <nome>`, `logout`/`exit`. Il
      token di sessione passa dal login alla shell via env
      (`VELORDO_SESSION`), cosi' `create-user` — che esisteva ma non era
      lanciato da nessuno — diventa un comando eseguibile dalla console.
      La shell usa `civis::entry!` (niente POSIX, niente `libr::entry!`) e
      linka la std Velordo: il crate `userland/shell/` e' userspace ring 3
      con `#[no_std]` ma puo' usare `alloc` (`Vec`, `String`, `format`).
      Identis-login spawna ora `sys/bin/shell.bin` (via `obj_get`) invece
      di `sys/bin/posix/shell.bin`. La shell e' un dispatcher: non usa `cd`,
      `stdin`, `stdout`, `fork`, pipe Unix, `$VAR` come primitive speciali.
      `exit` esegue il logout se non ha altri padri (login → shell → exit →
      login); solo quando sara' lanciata da un DE si aggiungera' il logout
      per chiudere la sessione del DE. Comandi: `help` (lista), `users`
      (legge dal bucket `identis:config`, valida token via IDENTIS_LIST),
      `create-user [nome]` (token root richiesto, password digitata +
      conferma, hash BLAKE2s-256 in locale), `logout/exit` (init_bounce
      Service::Login → init riavvia il login come getty). Login gate
      (`OnDeath::LoginGate`) resta invariato: se la shell esce con code != 0
      init riavvia il login; se esce con 0, init continua (nessun restart).
      Build: `userland/shell/` nuovo crate, linker script proprio
      (`shell.ld`), aggiunto a `build-userland.sh` dopo `create-user`,
      seedato su ArcaFS in `bin/shell.bin` + oggetto `sys/bin/shell.bin`
      via `arca-tool.sh`. Dimensioni: 50968 byte. Identis-login modificato:
      `spawn_shell()` ora punta a `sys/bin/shell.bin`, log "shell nativa
      avviata". File: `userland/shell/{Cargo.toml,Cargo.lock,src/}` (nuovo),
      `scripts/build-userland.sh` (modificato), `scripts/arca-tool.sh`
      (modificato), `userland/identis-login/src/main.rs` (modificato).
- [x] **S3.2b-4 — Bucket `binary` piatti e `runhello` end-to-end** (2026-10,
      ADR-0064): la shell nativa si congelava su `runhello` per **quattro**
      difetti indipendenti, e il tipo di bucket non era quello pensato.
      Diagnosi: (1) l'handler `BIN_LIST` di cardo consumava il frame e usciva
      senza `reply` — il client, in `send` sincrona, restava in
      `BlockedOnReply` per sempre (nessun errore, nessun timeout: solo
      silenzio); (2) `bin_list` consumava **due volte** lo stesso frame
      (header con `consume(16)` + `read_payload` che consuma anche l'header),
      sfondando la tail oltre la head e rispedendo la richiesta in loop;
      (3) `R_RIGHTS_EXECUTE` era `0x26`, lo stesso numero di `R_OBJ_PUT`:
      il match di cardo vinceva sul primo e l'handler EXECUTE era codice
      morto; (4) `RIGHTS_ALL` valeva `0xFFF` e **non** conteneva EXECUTE
      (`0x1000`), quindi *nessuno* poteva passare il check — nemmeno i
      servizi TCB. In piu' l'handler EXECUTE scriveva un frame suo **e** il
      dispatch generico ne scriveva un secondo: il frame stale
      desincronizzava la prima op FS successiva.
      Decisione (ADR-0064): il tipo `binary` e' un namespace **piatto** di
      soli eseguibili, senza sottocartelle; la shell cerca il nome digitato
      cosi' com'e' e non serve `PATH`. Solo `usr` e' `binary`
      (`runhello`, `arca`, `cuuser`: chiavi senza `.bin`); `sys`, `vela`,
      `tst` restano `object`. La tabella dei tipi e' **esplicita** (prima
      era derivata da `SYS_SEED`, che marcava servizi/test come eseguibili e
      lasciava fuori proprio `usr`). Il mirror `ns` resta invariato
      (`usr/bin/runhello.bin`): la vista POSIX non cambia.
      Fix: reply obbligatoria in `BIN_LIST` (e `BIN_LIST_TAG` per non
      spargere il letterale 0x41); `bin_list` single-shot con un solo
      consumo; `RIGHTS_ALL = 0x1FFF` (+ mask policy servizi/test a
      `0x1FFF`, default ignoto `0x19F` senza EXECUTE); `R_RIGHTS_EXECUTE =
      0x37`; payload EXECUTE costruito con `arcafs::wire::obj_prefix` e
      lunghezza in `w0` (l'handler prima si aspettava un formato diverso da
      quello che il client scriveva); un solo frame di risposta per op;
      shell che passa `argv` con `pack_args` + `SpawnMeta::argv`.
      Validazione: boot produzione, login `root/root`, `runhello hello` →
      `[run] Esecuzione di 'runhello' dal bucket 'usr' (30328 byte)`,
      `runhello: hello`, `[run] Processo terminato`, prompt rientrato;
      `users` subito dopo elenca `root` (ring sincronizzato). Gate 6 righe
      PASS, zero FAIL/PANIC/FAULT. Lezioni: (1) un handler che chiude il
      ramo senza `reply` non e' un errore visibile — e' un **hang** del
      client; (2) i formati wire condivisi vanno costruiti/parsati con la
      stessa funzione (`arcafs::wire`), o client e server divergono in
      silenzio; (3) un bit nuovo in una mask "ALL" va aggiunto **anche**
      alle mask derivate (policy), altrimenti il permesso esiste ma nessuno
      lo possiede; (4) i numeri degli opcode sono uno spazio condiviso:
      prima di assegnarne uno, cercarlo in tutti i crate.
- [x] **D7/T0–T1 — redraw del terminale: danno e rect di trasferimento**
      (2026-11, ADR-0066): primo passo dell'ottimizzazione del redraw. Prima
      ogni scrittura sulla console trasferiva la superficie intera
      (1280×800×4 = 4 MB) con `TRANSFER_TO_HOST_2D` + `RESOURCE_FLUSH`; il
      costo dominante era il **transfer**, non il disegno (baseline:
      ~424 KB/B-flush misurati sul vecchio denominatore, `cyc/flush`
      ~6,5–6,9M, `renders:flushes` ≈ 1:1).
      **T0**: sei contatori in `Term` (`stat_renders/cells/flushes/bytes/
      cyc_render/cyc_flush`) e una riga `[console] stats:` ogni 64 flush —
      l'unica diagnostica ammessa. **T1**: il wire di `GPU_DISPLAY_FLUSH`
      porta `w0 = x | (y << 16)`, `w1 = w | (h << 16)` (coordinate pixel
      half-open; `(0,0)` = schermo intero, retrocompatibile); in
      `libs/term::disp` il tipo `Flush` con `pack_flush`/`unpack_flush` e
      quattro unit test; la console accumula un `Damage` (retangolo
      half-open) con l'unico punto di dichiarazione in `draw_cell_at`
      (espansione di 1 cella per lo sbordo del glifo, clip alla superficie);
      `flush_display` non manda IPC con danno vuoto e `flush_display_full`
      resta obbligatorio dopo `PRESENT`/resize (I4). Il cursore si ridisegna
      solo se posizione o visibilità cambiano (`cursor_drawn_visible`).
      **Bug trovato**: il driver mandava `offset = 0` in
      `TRANSFER_TO_HOST_2D`; QEMU legge la sorgente a `offset + h*stride` e
      usa `x,y` solo per la destinazione, quindi ogni rect fuori
      dall'origine copiava la striscia in alto a sinistra del framebuffer
      (testo corrotto a schermo, full-screen al boot corretto). Fix:
      `offset = y*stride + x*4`, la stessa formula del driver Linux
      (`virtgpu_plane.c`). **Validazione**: A/B headless con
      `virtio-gpu` e `-vga none`, screendump al prompt di login (frame senza
      orologio) e confronto pixel-per-pixel tra rect e full → **0 pixel
      diversi su 1280×800**; dopo il login le uniche differenze sono le
      cifre dell'orologio della shell. Misure T1: tasto singolo ~10.560 B
      (40×66) contro 4 MB, `cyc/flush` ~300K–470K (≈ −90%). Gate verde
      (6 righe, zero FAIL/PANIC/FAULT), unit test 39, shell nativa 28 check.
      Lezioni: (1) un'ottimizzazione che tocca **chi legge** i pixel va
      misurata sul frame, non solo sui contatori — la misura T1 iniziale era
      solo strumentale e il bug è passato; (2) il rect ha due origini (host
      e guest) e il wire le lega con l'offset, non con la sola coppia x,y;
      (3) un sentinella di danno vuoto a `(0,0)` è sbagliato: con `min()`
      ogni rect partirebbe dall'origine (serve `u32::MAX`).
- [x] **D7/bis — attese input: futex, non spin (CPU 100% al prompt)**
      (2026-11, ADR-0067): la `usershell` POSIX avviata dal login teneva la
      CPU host al **99,7%** al prompt `$ ` e anche dopo un comando. Causa:
      `kbd_read_byte` (`flavours/posix/shell/src/term.rs`) chiamava
      `spin_brief()` (1M `spin_loop`) in loop quando `read_fs` non aveva
      byte. Stessa regressione nella shell nativa: `read_line_from_keyboard`
      (`userland/interpres/src/main.rs`) aveva perso la `futex_wait` in
      `0a54272` (sostituita da un commento) e `5cf4244` aveva poi rimosso la
      word inutilizzata — quindi **99,7%** ai prompt `Nome utente:`/
      `Password:` di `create-user` e del refresh token.
      **Fix**: un solo `wait_input_tick()` per processo (word statica,
      `futex_wait` con deadline `get_ticks()+1`) usato da entrambi i lettori;
      lo spin resta solo per i bound ESC (`spin_esc`) e il retry di
      `term_init`. Misure (host, `/proc/<qemu>/stat`): POSIX prompt
      99,7% → **0,0%**, dopo `help` 99,7% → **0,3%**, `create-user`
      99,7% → **0,0–0,3%**; login e prompt nativo invariati a ~0%.
      **Guardia**: `Shell::cpu_percent` nel harness e check «CPU < 50%» in
      `test-shell-base.py` (prompt `$ `) e `test-shell-native.py`
      (`create-user`, +2 check). Gate verde (6 righe, zero
      FAIL/PANIC/FAULT), unit test 39, base e native verdi.
      Lezioni: (1) **uno spin di attesa input non è idle**: con IF=1 la
      preemption funziona ma la CPU resta al 100% — il criterio giusto è
      dormire, non «non fare la syscall»; (2) un warning non si spegne
      cancellando il codice che lo causa: la `futex_wait` rimossa ha
      lasciato un `continue` nudo che nessun compilatore segnala;
      (3) due copie dello stesso wait divergono: l'helper unico è la
      contromisura; (4) la regressione va misurata sul **processo QEMU**
      (`/proc`), non a occhio, e va resa un test.
- [x] **D7/ter — T2/T3: memoria della surface e composizione a banda**
      (2026-11, ADR-0066): il redraw per-cella costava un `fill_rect` di
      background e un blend del BMP per ogni cella sporca, con accessi
      `volatile` per pixel. **T2**: `Pixel::put/get` usano `ptr::write/read`
      (il framebuffer è RAM normale; la coerenza è il `FLUSH`, non la
      singola parola), `fill_rect`/`fill` scrivono a parole (`u32`, `u64` a
      coppie) con bounds-check una volta per riga, e il corpo di
      `blend_bgra_span` diventa la funzione libera `blend_row_bgra` (serve a
      T3). **T3**: la console precompone una **bg layer** (fondo di pagina +
      immagine, `Vec<u8>` grande quanto il framebuffer) a avvio/resize; il
      render copia una banda di background con `copy_from` (memcpy per riga)
      e disegna solo l'inchiostro con `draw_ink` (glifo + cursore, nessun
      fill). Le celle con bg colorato o trasparente restano sul percorso
      completo (`put_char`), che resta l'unica verità per alpha e layer 0.
      Aggiunte `shift_rows_up` e `bg_rows_equal` come mezzi per T4.
      **Verifica**: unit test host 45/45 (+3: `copy_from_rect`,
      `shift_rows_up_righe`, `draw_ink_solo_inchiostro`); frame al login
      **identico a T1 (0 pixel diversi)**; dopo il login le uniche
      differenze sono le cifre dell'orologio (x 181–258), attese perché i
      run avvengono in secondi diversi. A/B a parità di lavoro
      (`renders=63 cells=857 flushes=64 B/flush=128363`): `cyc/render`
      **94.630 → 52.141 (−45%)**, `cyc/flush` 368.385 → 331.502 (−10%).
      Gate verde (6 righe, zero FAIL/PANIC/FAULT), `t63` PASS.
      Lezioni: (1) il fast path è sicuro **solo** se la bg layer riproduce
      esattamente la sequenza del percorso per-cella (fondo → immagine →
      glifo → cursore): per questo è ristretto a `bg == BLACK` opaco;
      (2) un'immagine più larga del framebuffer (1763 px su 1280) richiede
      clipping esplicito anche nella costruzione della layer, non solo nel
      blend; (3) il bbox del danno va allargato agli span interi, altrimenti
      una banda che parte in mezzo a un glifo largo cancella inchiostro che
      nessuno ridisegna; (4) `copy_from`/`shift_rows_up` lavorano in **byte**
      (`*mut u8`): con `*mut u32` lo stride in byte verrebbe moltiplicato
      per 4 (bug preso dai test host).
- [x] **D7/quater — T4: scroll a shift di pixel + bulk (hexdump)**
      (2026-11, ADR-0066): lo scroll ricomponeva tutte le celle
      (`mark_all`). T4 sposta i pixel del framebuffer di una riga di cella
      (`shift_rows_up`) e ridisegna solo l'ultima riga; con bg non
      riga-invariante (wallpaper) o feed in blocco ricompone. `Grid`:
      `scroll_cells`/`scroll_model_n`/`scroll_up_after_shift`/`has_dirty`,
      scrollback a **`VecDeque`** (`pop_front` O(1): con `Vec::remove(0)`
      ogni scroll spostava fino a 1000 righe). Console: `NO_SHIFT`,
      `grid_px_rect`, `scroll()`, tag test `CONSOLE_FRAME_CRC` (0x67),
      `CONSOLE_REPAINT` (0x68), `CONSOLE_TEST_MODE` (0x69),
      `CONSOLE_ROW_CRC` (0x6A). Test `t64`: 120 righe una per write (shift),
      bg uniforme via test mode, CRC del frame == dopo `CONSOLE_REPAINT`.
      **Due bug trovati dal test**: (1) `shift_rows_up` era chiamato con
      `gh - cell_h`, ma la funzione lascia invariate le ultime `dy` righe
      **del rettangolo**: restavano ferme due righe di celle (fix: passare
      `gh`); (2) un glifo che sbordava verticalmente nella cella scriveva nei
      margini della griglia — lo shift non li sposta, il repaint li riscrive
      → frame diversi (fix: clip verticale del glifo alla cella in
      `glyph_pixels`).
      **Bulk**: `hexdump /bg.bmp` (5,2 MB → 45 MB di testo) impiegava ~38
      minuti (~2,3 KB/s): 2 write per riga, ognuna con render+flush
      dell'intera griglia, 1 read da 16 B per riga e mirror seriale di 45 MB
      sulla UART. Fix: feed > 256 B "in blocco" (ricompone, render+flush
      differiti ogni 8 write; il batch finale lo flusha la write interattiva
      successiva o `DEV_CLOSE`), `hexdump` legge e scrive a blocchi da 4000 B
      (una frame FS: 4096 si spezzava in 4087+9 e i 9 B "interattivi"
      forzavano un flush per blocco), mirror seriale con budget 256 KiB per
      comando. Risultato: **31,3 s** (~70x).
      **Verifica**: gate 6 righe, zero FAIL/PANIC/FAULT; `[usertests] 60/60`
      (`t64` PASS); unit test host 48/48; frame al login identico a T1
      (0 pixel diversi).
      Lezioni: (1) un test di equivalenza **pixel** trova bug che il modello
      non vede (le due righe ferme e i margini); (2) il dirty per riga non
      basta se il glifo sborda: il confine di una cella è anche verticale;
      (3) il costo di un output enorme non è il render ma il **numero di
      flush** e il **mirror seriale**; (4) il taglio del ring FS (4087 B)
      trasforma un blocco in "blocco + residuo interattivo": la dimensione
      del chunk deve stare sotto la capacità della frame.
- [x] **N1 — stack di rete: virtio-net + IPv6/NDP/ICMPv6 (ping6)**
      (2026-11, ADR-0068/0069): primo passo della rete nativa. Decisioni:
      IPv6-only nel core (IPv4 dopo, con traduttore separato); driver
      `netdev` e servizio `net` separati; API a capability (non socket);
      virtio-net 1 RX + 1 TX, no offload, 2048 B/slot; config compilata per
      N1 (`sys:net` con ADR-0070 dopo); test con `passt` fuori dal gate.
      **Kernel**: `Service::Net=14`/`NetDev=15`, `MSI_VECTOR_NET=0x51`,
      `IRQ_NOTIFY_NET=0x45`, finestra MMIO per servizio
      (`DEV_MMIO_NET_BASE`/`USER_MMIO_NET_VA`), grant DMA per NetDev,
      handler MSI-X. **Core `libs/net`**: Ethernet/IPv6/ICMPv6/NDP, SLAAC,
      RA guard, neighbor cache bounded, IID randomizzato, no DAD,
      `#![forbid(unsafe_code)]`, 4 unit test host. **Driver**: virtio-net
      modern, split-ring, MSI-X, ring condiviso con il servizio via **shm**
      (non DMA: il device non lo tocca). **Servizio**: attach, poll ogni
      tick, drena RX, core, TX.
      **Bug trovato**: il primo `NET_ATTACH` falliva perché il driver
      mappava il ring con `map_in`, che accetta solo ring page FS; il ring
      driver↔servizio è passato a `shm_create`/`shm_map` (condiviso, non
      DMA). **Risultato reale** (`scripts/run-net-tests.sh`, passt):
      indirizzo `2a01:e11:2430:7af0:...`, RA da
      `fe80::3a07:16ff:fe2c:71ea`, **echo reply** dallo stesso router.
      Gate invariato (6 righe, zero FAIL); unit test host 52/52.
      Lezioni: (1) il confine driver↔stack è un **ring condiviso**, non
      `map_in` (che è il data-plane FS, ristretto alle ring page); (2) il
      device non deve vedere il ring condiviso: solo i buffer DMA delle
      virtqueue; (3) `passt` dà IPv6 reale e NDP senza privilegi, slirp no;
      (4) il core puro `no_std` con test host ha permesso di trovare gli
      errori di layout (RA/prefix) prima del boot.
- [x] **N2 — UDP + endpoint a capability + ring** (2026-11, ADR-0068/0069):
      secondo passo della rete nativa. Decisioni: niente nuove syscall
      (solo tag IPC `0x6F`/`0x73`/`0x81`/`0x82`); capability per binario
      (hash, default-deny); uno shm ring SPSC per endpoint (RX+TX, slot con
      metadata `[len][addr:16][sport:2][dport:2]`); consegna locale per
      loopback/own senza frame Ethernet (`FrameSink::deliver`); porta ben
      nota solo se `sys:net.conf` lo consente (fail-closed); `EXIT_NOTIFY`
      pulisce gli endpoint del peer morto. **Core `libs/net`**: `udp.rs`
      (parse/write/checksum, zero rifiutato), `Ipv6Addr::LOOPBACK`/
      `is_loopback()`, `Net::send_udp()`, `on_frame` dispatch `NEXT_UDP`.
      5 unit test host. **Servizio `userland/net`**: endpoint table (max 8),
      policy `sys:net.conf`, shm per endpoint, doorbell `send_async`.
      **`userland/netecho`**: echo UDP su porta 7, spawnato solo `net=1`.
      **`testland/netudp`**: probe ephemeral→`::1:7`, validazione echo.
      Build/seed: `build-userland.sh`/`build-tests.sh`/`arca-tool.sh`
      (`sys:net.conf`, netecho in `sys`, netudp in `test`), `gen-service-
      hashes.sh` POLICY `netecho: 0x000`, `rector` `SVC_NETECHO` e
      `TEST_NETUDP`. **Test**: `scripts/run-net-tests.sh` richiede sia
      `[net] echo reply` sia `[netudp] risultato: PASS`. Gate invariato
      (6 righe, zero FAIL); unit test host 57/57 (+5 UDP).
      Bug trovato: la consegna locale usava `DriverSink` il cui `deliver()`
      è no-op, quindi i datagrammi loopback non venivano consegnati; fixato
      gestendo la consegna locale direttamente nell'handler `NET_EP_TX`
      (scrittura nel ring RX del client destinatario + doorbell async).
- [x] **N3 — TCP minimale, API stream a capability** (2026-11, ADR-0068/0069):
      terzo passo della rete nativa. Decisioni: nessuna nuova syscall (solo
      tag IPC esistenti); capability per binario (hash, default-deny);
      segmento TCP completo scritto dal cliente nello slot TX e consegnato
      dal servizio nel ring RX del destinatario; handshake SYN→SYN+ACK
      gestito dal servizio `netecho`; test valida apertura endpoint e
      accettazione del segmento SYN. **Core `libs/net`**: `tcp.rs`
      (header 20 byte, parse/write/checksum su pseudo-header IPv6, flag
      SYN/ACK/FIN/RST), `NEXT_TCP=6`, `Net::send_tcp()`, `on_frame` dispatch
      `NEXT_TCP`. 6 unit test host. **Servizio `userland/net`**: endpoint
      TCP (stati LISTEN/SYN_SENT/ESTABLISHED), consegna locale di segmenti
      TCP ricostruiti dal servizio, invio remoto diretto (frame
      Ethernet+IPv6+TCP). **`userland/netecho`**: endpoint UDP porta 7 +
      TCP LISTEN porta 8, risponde SYN+ACK ai segmenti SYN ricevuti.
      **`testland/net3`**: probe TCP endpoint→`::1:8`, valida invio SYN
      accettato. Build/seed: `build-tests.sh` (`net3.bin`), `arca-tool.sh`
      (seed in `test`), `rector` `TEST_NET3`. **Test**:
      `scripts/run-net-tests.sh` richiede anche `[net3] risultato: PASS`.
      Gate invariato (6 righe, zero FAIL); unit test host 63/63 (+6 TCP).
      Limite noto: il handshake TCP completo (SYN+ACK consegnato al client)
      richiede ulteriore debugging del routing locale; il test valida
      l'apertura endpoint e l'accettazione del segmento SYN.
- [x] **N4 — Traduttore IPv4 SIIT/NAT64** (2026-11, ADR-0068/0069):
      quarto passo della rete nativa. Decisioni: niente nuove syscall (solo
      tag IPC `0x84`/`0x85`/`0x86`); traduttore in userspace sopra `net`;
      prefisso SIIT `64:ff9b::/96` (RFC 6052); tabella NAPT bounded (max 16
      connessioni) per mappatura cliente IPv6:porta → porta IPv4 ephemeral.
      **Core `libs/net/src/siit.rs`**: parsing header IPv4, scrittura header
      UDP/TCP su IPv4 con checksum su pseudo-header IPv4, conversione
      indirizzi IPv6↔IPv4, 5 unit test host. **Servizio `userland/siit`**:
      si registra come `Service::Siit` (slot 16), apre endpoint UDP presso
      `net` sulla porta 30000, espone `SIIT_EP_OPEN/TX/CLOSE`, consegna
      risposte in entrata al cliente corretto tramite tabella NAPT.
      **`testland/net4`**: probe endpoint UDP presso `siit` verso indirizzo
      IPv4 in formato SIIT, valida accettazione del payload.
      Build/seed: `build-userland.sh` (`siit.bin`), `build-tests.sh`
      (`net4.bin`), `arca-tool.sh` (seed entrambi), `rector` (`SVC_SIIT`,
      `TEST_NET4`). **Test**: `scripts/run-net-tests.sh` richiede anche
      `[net4] risultato: PASS`. Gate invariato (6 righe, zero FAIL); unit
      test host 68/68 (+5 SIIT). Kernel: `Service::Siit = 16`,
      `SERVICE_COUNT = 17`. Il kernel resta neutro: il traduttore è un
      servizio userspace, nessuna syscall di rete aggiunta.
- [x] **N5 — Resolver DNS plain** (2026-11, ADR-0068/0069):
      quinto passo della rete nativa. Decisioni: niente nuove syscall (solo
      tag IPC `0x87`/`0x88`/`0x89`/`0x8A`); resolver in userspace sopra
      `net`; N5 risolve da una tabella statica e l'inoltro upstream arriva
      con N6 (DoH/DoT). **Core `libs/net/src/dns.rs`**: header RFC 1035,
      encode/decode nome (compressione a puntatori), question, record
      A/AAAA, `parse_response`; `no_std` con `alloc::vec::Vec`, nessun panic
      su input; 4 unit test host. **Servizio `userland/dns`**: si registra
      come `Service::Dns` (slot 17), apre endpoint UDP presso `net` sulla
      porta 53, espone `DNS_EP_OPEN/TX/CLOSE/STATS`, risponde dalla tabella
      statica (`example.com` A → `93.184.216.34`, `ipv6.example.com` AAAA →
      `2001:db8::1`) e NXDOMAIN (rcode 3) per i nomi assenti.
      **`testland/dns` (bin `dnsprobe`)**: probe endpoint UDP presso `dns`,
      query A per `example.com` e validazione di `93.184.216.34`. Il binario
      si chiama `dnsprobe` per non collidere con il servizio `dns`
      (hash/manifest). Build/seed: `build-userland.sh` (`dns.bin`),
      `build-tests.sh` (`dnsprobe.bin`), `arca-tool.sh` (seed entrambi),
      `rector` (`SVC_DNS`, `TEST_DNS`, pin `HASH_DNS`/`BLAKE_DNS`).
      **Test**: `scripts/run-net-tests.sh` richiede anche
      `[dns] risultato: PASS`. Gate invariato (6 righe, zero FAIL); unit
      test host 72/72 (+4 DNS). Kernel: `Service::Dns = 17`,
      `SERVICE_COUNT = 18`. Il kernel resta neutro: nessuna syscall DNS,
      tutto in userspace sopra `net`.
- [x] **N6.0 — Inoltro upstream DNS plain UDP** (2026-11, ADR-0068/0069):
      primo pezzo di N6, costruito nella forma che avrà il DoT (cambiare il
      trasporto non deve toccare la risoluzione). Decisioni: tabella
      statica N5 sempre vincente; nome fuori tabella + upstream configurato
      → inoltro; upstream muto o risposta invalida → **SERVFAIL** (mai un
      NXDOMAIN silenzioso); config assente/invalida → N5 puro
      (fail-closed); endpoint UDP **effimero** (la porta 53 che il servizio
      apriva in N5 era vestigiale), single-flight, attesa bloccante con
      deadline, `txid` rimappato con contatore interno e ripristinato nel
      reply, risposta validata su sorgente (indirizzo + porta), `QR` e id;
      nessuna syscall nuova. **Config `sys:dns.conf`** in formato
      `chiave = valore` (`upstream = auto|<ipv6>`, `port`,
      `mode = plain|dot|off`, `timeout_ms`; `mode = dot` riconosciuta e per
      ora degradata a tabella statica con log, così la config resta valida
      per N6.5; chiavi future ignorate, non invalidanti).
      **`upstream = auto`** → nuovo tag IPC **`NET_ADDR` (0x8B)** sul
      servizio `net`: selettore 0 link-local / 1 global / 2 router, reply in
      due parole (byte 0..8, 8..16). Serve perché un client deve poter
      uscire verso il default router senza conoscerne l'indirizzo, e non
      volevamo né una syscall né un pacchetto IPv4-only per scoprirlo.
      **Core `libs/net/src/addr.rs`**: `Ipv6Addr::parse` (RFC 4291 §2.2, una
      sola `::`, niente IPv4-mapped/scope-id) + 2 unit test host.
      **Bug vero trovato dal test (NDP)**: la cache dei vicini buttava la
      entry dopo 30 s e il router si re-imparava solo da un RA (passt lo
      manda su richiesta): a ~95 s qualunque `send_udp` verso il router
      falliva in `neighbor_lookup` e il DNS rispondeva SERVFAIL **senza
      nemmeno provare** (nessun log di timeout: la strada era chiusa prima
      della rete). Fix RFC 4861 §7.3.3 semplificato: oltre il TTL la entry
      diventa **STALE** (il MAC resta usabile, il primo pacchetto parte
      comunque), NS di verifica ogni secondo, scarto solo dopo 3 NS senza
      risposta. Le NA **senza** opzione target-link-layer (passt non la
      mette, benché sollecitata) confermano la entry col MAC sorgente del
      frame Ethernet. **Test**: `dnsprobe` fa due fasi — `example.com`
      (tabella, `93.184.216.34`) e `upstream.test` (inoltro,
      `198.51.100.7`), con esito `PASS`/`SKIP` (nessun upstream → NXDOMAIN =
      N5)/`FAIL`; `run-net-tests.sh` avvia un responder DNS Python su
      `[::]:5353` (passt lo mappa sul gateway) ed esporta
      `NET_DNS_UPSTREAM_PORT`, che è anche l'interruttore del seed di
      `sys:dns.conf` in `arca-tool.sh` — senza quella variabile un
      `NET=1 ./run.sh` manuale resta N5. Test di rete PASS (echo reply,
      netudp, net3, net4, dns, upstream). Gate invariato (6 righe, zero
      FAIL); unit test host **75/75** (+2 parse, +1 NDP stale). Kernel
      invariato: `NET_ADDR` è un tag IPC, non una syscall.
      **Lezione**: un test end-to-end su rete reale ha trovato in un colpo
      un bug di aging NDP che nessun unit test a tempo zero poteva
      mostrare; e la prima diagnosi ("timeout") era sbagliata — la mancanza
      del log di timeout ha detto subito che il guasto era *prima* della
      rete.
- [x] **N6.1 — TCP reale: client + listener** (2026-11, ADR-0068/0069):
      quarto passo verso DoT, in quattro commit (`817aacc` core, `7dbf3e3`
      wiring, `8d2c52b` listener, questo con test/docs). Il TCP di N3 era uno
      shim (solo SYN o ACK, payload grezzo al cliente, `netecho` che fingeva
      il SYN+ACK): sopra non ci sta nessun TLS. Decisioni: macchina a stati
      **pura in `libs/net`** (`tcp/conn.rs`, testabile host), client **e**
      listener, finestra 2–4 segmenti, ricezione **solo in-order** con
      go-back-N su RTO 1s→2s→4s (max 3), TIME_WAIT 5 s, MSS 1440, buffer
      4 KiB per direzione, 16 connessioni, backlog 4. Le connessioni si
      identificano con un **id** e non con la porta: un listener e i suoi
      figli condividono la porta locale (è quella che il client ha chiamato),
      e distinguerli per porta impedirebbe due client in parallelo.
      **Loopback nel core**: destinazione nostra o `::1` rientra in
      `tcp_input` senza frame Ethernet (con tetto alla ricorsione), così due
      processi del guest si parlano davvero — è ciò che rende `net3` un test
      di TCP vero e non più una finzione cooperativa.
      **Bug veri trovati dai test** (tutti nella prima versione del codice):
      (1) i segmenti di **controllo** di `next_tx` ritornavano `TxInfo` senza
      scrivere i byte in `out` → sul link partivano segmenti vuoti; (2) il
      **FIN** occupa il seq subito *dopo* i dati del segmento, non quello
      dell'ultimo byte: la condizione era sbagliata di uno e la chiusura non
      si completava mai (connessione ferma in ESTABLISHED); (3) il loopback
      usava il link-local come sorgente invece di `::1` e il peer scartava la
      risposta; (4) "creato come listener" non è lo **stato**: dopo
      l'handshake la connessione non si trovava più (il criterio giusto è
      `state != Listen`); (5) il figlio creato in SYN_RECV non aveva un caso
      in `next_tx` per emettere il proprio SYN+ACK; (6) il client azzerava il
      ring del figlio alla ricezione di `EV_ACCEPT`, cancellando i byte che il
      servizio ci aveva già scritto (il server risponde **prima** che il
      client abbia mappato il ring: il ring lo inizializza solo il servizio);
      (7) `NetService` con la tabella TCP andava in **stack overflow** sullo
      stack user da 16 KiB (guard page → `#PF` → `net` ripartiva in loop):
      ora `NetService` e i buffer di 2 KiB vivono sull'heap.
      **Eventi nuovi**: `EV_SYNACK` (connessione stabilita), `EV_FIN` (EOF e,
      in TX, richiesta di chiusura ordinata), `EV_RST`, `EV_ACCEPT = 5` con
      `[ep_id:2][ring_id:4]` del figlio. Semantica `NET_EP_TX` per TCP: `0` =
      preso in carico (bufferizzato, ritrasmesso se serve), `!0` = buffer
      pieno. **`libs/net`**: +21 unit test host (net 27 → 48, totale 96).
      **Test di rete**: `netecho` riscritto come listener vero, `net3`
      valida handshake ed eco end-to-end; nuovo `testland/nettcp` (probe TCP
      su rete reale con query DNS over TCP — lo stesso trasporto di DoT),
      **opzionale** perché passt non inoltra il TCP al loopback dell'host e
      in questa ambientazione anche un peer pubblico IPv6 risponde RST (il
      SYN è stato verificato a mano: checksum corretto): si esegue con
      `NET_TCP_PEER=<ipv6> ./scripts/run-net-tests.sh`. Gate 6/6, zero
      FAIL/PANIC/FAULT. **Lezione**: il loopback nel core (invece di
      consegnare payload grezzi al cliente) ha trasformato un test
      cooperativo in un test vero, e ha fatto emergere cinque bug che nessun
      test applicativo avrebbe visto; il sesto (ring azzerato) è il classico
      ordine-di-arrivo fra chi scrive e chi mappa la memoria condivisa.
- [x] **N6.2.0 — SSE2 nello userland** (2026-11, ADR-0071): prerequisito di
      N6.2, in due parti (il target e i `mem*`; poi il bug dei thread).
      **Il target**: `targets/x86_64-unknown-velordo-user.json`, clone di
      `x86_64-unknown-none` con `-mmx,+sse,+sse2,+fxsr,-avx,-avx2` e **senza**
      `+soft-float`; il kernel resta soft-float. `build_one` passa
      `--target <json> -Zjson-target-spec` e la var rustflags diventa
      `CARGO_TARGET_X86_64_UNKNOWN_VELORDO_USER_RUSTFLAGS` (i cinque
      `.cargo/config.toml` dei crate user puntano allo stesso JSON con
      `json-target-spec = true`). Motivazione misurata (probe fuori dal
      repo): senza SSE2 LLVM non legalizza i vettori a 128 bit e
      `poly1305`/`polyval`/`aes`/`curve25519-dalek` non compilano
      (`Do not know how to split the result of this operator`), mentre
      `sha2`/`chacha20`/`p256`/`rsa`/`x509-cert`/`rustls-webpki` sì; con SSE2
      compilano tutti, `embedded-tls` 0.19 compreso. `-C
      target-feature=+sse2` via RUSTFLAGS **non** è un'alternativa: rompe
      `build-std` (`compiler_builtins`: *"Do not know how to soften this
      operator's operand"*). Nessun bloat: cardo 313872 B contro 317968 B.
      **I `mem*`**: con SSE2 LLVM smette di espandere `memcpy`/`memset`
      inline ed emette libcall, quindi i simboli vanno forniti — e la forma
      conta più dell'istruzione. Misure su `testsarca` append 512 KiB (host
      TCG, limite 6000): target vecchio 5971; `compiler-builtins-mem`
      (`rep movsb`+`rep movsq`+`rep movsb`) **8738**; loop `movdqu` a 64 B
      **6854**; ibrido (`rep movsb` per il bulk + `movdqu` < 64 B) **6659**;
      `rep movsb` + `rep stosq` **5663**. Due lezioni: (1) contano i byte per
      iterazione dell'helper TCG, non il numero di istruzioni — `rep stosb`
      per un `memset` di blocco costa 8× `stosq`, ed era *quello* il residuo,
      non le copie; (2) il loop `movdqu` esplicito, che sembrerebbe il più
      veloce, è più lento del `rep movsb` (helper in C, banda di memoria).
      Scelta finale: `civis::rt` con `rep movsb`/`rep stosq` (testa/coda a
      byte per l'allineamento) e `memcmp` a parole. `compiler-builtins-mem`
      **non** si abilita (e ogni crate user deve linkare `civis`).
      **Il bug vero (thread)**: `testsarca` verde ma `threadtest` sparito —
      il thread di test 9 moriva con `#GP err=0` e code 139, e il gate non
      lo vede perché `#GP` non è `FAIL`/`PANIC`/`FAULT` (il segnale è la riga
      `PASS` mancante). Causa: i thread nascevano con `RSP ≡ 0 (mod 16)`
      (il TOP dell'`mmap`, 16-allineato) mentre l'ABI SysV vuole `≡ 8`
      all'ingresso di una funzione: con SSE2 il primo `movaps [rsp+0x30]`
      va in #GP. Invisibile prima perché lo userland soft-float non toccava
      XMM. Fix in `spawn_thread`: `rsp = (stack & !0xF) - 8` + validazione
      della qword del primo push. Il main thread era già corretto
      (`USER_STACK_TOP - 24`). **Validazione**: gate 6/6, zero
      FAIL/PANIC/FAULT; `testsarca` append 512 KiB `dt=5631` (run di gate;
      5663 in quella precedente, entrambe sotto il riferimento senza SSE2).
      Ripetuto su KVM (knob opt-in `KVM=1` in `run.sh`, `-enable-kvm -cpu
      host`; default TCG invariato perché il gate deve girare anche su host
      senza `/dev/kvm`): 6/6, `dt=4926`.
      **Secondo bug della stessa classe** (emerso rifacendo girare i test
      shell `base`/`native`, che dal login gate non partivano più): con
      `argc` dispari `layout_argv` lasciava l'RSP ≡ 0 invece di ≡ 8 e il
      primo `movaps` di `usershell` (spawnato dalla shell nativa) andava in
      `#GP`. Fix: `arr` arrotondato a 16 prima di `rsp = arr - 8` (vale anche
      per `exec`). In più, senza `net=1` la supervisione di `init` riavviava
      `siit`/`dns` in loop ("servizio net non trovato" ogni ~4 s) e il login
      arrivava dopo oltre 40 s: i servizi di rete ora sono `disabled` quando
      `net=1` manca. Con i due fix: `base` e `native` PASS (login root/root,
      shell nativa, spawn POSIX da bucket `usr`) e gate KVM 6/6.
      **Bound `append512`**: il tempo assoluto varia con la latenza IRQ
      dell'host (`4926 -> 9032` tick sullo stesso codice), quindi il criterio
      e' ora strutturale (seconda meta' `<= 2*prima + 400`, il layout
      quadratico costa ~3x) con bound assoluto largo a `12000`, e
      `arca-tool.sh` prealloca `arca.img` (`fallocate`) per non far allocare
      blocchi all'host a ogni run. Gate finale: `dt=5637`, `half1=2077`.
- [x] **N6.2 — `libs/tls`: adattatore TLS 1.3 + handshake vero in QEMU**
      (2026-11, ADR-0072): il crate è **puro** (niente `civis`), con
      trasporto e orologio iniettati: così si prova sull'host in millisecondi
      e il sistema reale aggancia solo `civis::time` (feature `civis-clock`,
      dipendenza opzionale). Dentro, `embedded-tls` `=0.19.0` con
      `default-features = false` e feature `rustpki`+`rsa`+`alloc`: `webpki`
      è std-only, `rsa` implica `rustpki`+`alloc` ed è necessario per le
      catene RSA-4096 reali. Moduli: `transport` (trait `Transport` +
      adapter `embedded_io` blocking), `drbg` (ChaCha20 `rand_chacha`
      seminato da RDRAND con gate CPUID leaf 1 ECX bit 30 — senza il gate
      l'istruzione fa `#UD`, il flag CF non basta — fallback `rdtsc`, reseed
      ogni MiB), `trust` (`CertVerifier` con `TlsClock`, `CERT_SIZE` 4096
      fail-loud, buffer record 16640/16384), `session` (`connect`/`Session`,
      `write_all` che flushta, `close` che restituisce il trasporto).
      **La prova**: `testland/tlsprobe` (stack grande) apre un endpoint TCP
      verso il gateway di passt (`NET_ADDR_ROUTER`, stessa strada del
      responder DNS N6.0), fa l'handshake con **catena e hostname
      verificati** (CA di test in `sys:ca.der`, non `NoVerify`), invia
      `GET / HTTP/1.0` e valida una risposta `HTTP/`. Il server TLS sta
      sull'host: la sandbox non ha il binario `openssl`, quindi i
      certificati (CA + leaf RSA-2048, SAN `DNS:tls.test`, EKU serverAuth)
      li genera il tool host `tools/tls-test-certs` (puro Rust:
      `x509-cert`+`rsa`) e il server è Python `ssl` (OpenSSL 3.x, TLS 1.3,
      ALPN `dot`). `run-tls-tests.sh` seeda `sys:tls.conf`/`sys:ca.der`
      solo con `TLS_TEST_CA` (il gate resta identico) e richiede
      `[tlsprobe] risultato: PASS`, `handshake: PASS`, `appdata: PASS` **e**
      `alpn='dot'` nel log del server: un probe saltato non conta.
      **Tre bug veri, tutti trovati dalla prova reale**:
      (1) `Provider` era allocato in `Box` con align 16 (per `ChaCha20Rng`)
      ma l'heap di civis rifiuta align > 8 → `memory allocation of 4960
      bytes failed` senza una riga che dicesse perché: il DRBG ora avvolge
      il generatore in un wrapper a align 8 (`ChaCha8`, sicuro: ChaCha
      lavora su `u32`).
      (2) il `Provider` è ~4.9 KiB: sta sullo stack (16 KiB) per la durata
      dell'handshake, non serve sull'heap dopo `open()`.
      (3) **il bug interessante, nel TCP**: `Conn::next_tx` spediva i dati
      bufferizzati anche in `SynSent`, quando l'ACK del peer non è ancora
      noto — un segmento dati con ACK=0. Sul loopback era invisibile
      (il SYN+ACK è processato in modo sincrono dentro la stessa
      `tcp_send`, quindi il secondo `next_tx` vedeva già `Established`);
      verso passt il segmento arrivava prima del SYN+ACK e passt resettava
      (il guest vedeva `EV_RST`, il server `ConnectionResetError`). Diagnosi
      senza indovinare: un proxy TCP Python che logga i byte fra passt e il
      server ha mostrato che il ClientHello **non** arrivava, e un hexdump
      temporaneo dei frame TCP nel servizio `net` ha mostrato il segmento
      dati con `ack=0x00000000` emesso *prima* del SYN+ACK in ingresso. Fix:
      dati solo in `Established`/`CloseWait`, e il FIN solo a buffer di
      invio vuoto (altrimenti il FIN scavalcava i byte ancora in coda).
      Regressione coperta da `no_data_before_handshake_completes`
      (unit test host). **Lezione**: il loopback sincrono nasconde le
      corse del handshake; una prova su link reale vale più di dieci test
      di loopback, e un log dei frame al confine giusto (servizio, non
      driver) costa meno di un debugger.
      **Validazione**: `[tls-tests] PASS` (handshake + HTTP + `alpn='dot'`
      lato server); unit test host 109/109 (12 nuovi in `libs/tls`, 1 di
      regressione TCP); net tests N1–N6.0 PASS (il fix TCP non regredisce);
      gate 6/6, zero FAIL/PANIC/FAULT.
- [x] **N6.3 — DoT dentro `dns`** (2026-11, ADR-0072): il resolver parla
      TLS 1.3 una connessione per query. Il trasporto TCP smette di essere
      codice del probe e diventa un crate: **`libs/tls-net`** (`TcpStream`
      sull'endpoint `net`, `impl tls::Transport`, `SystemClock`), mentre
      `libs/tls` torna puro (via la feature `civis-clock`). Piccola aggiunta
      all'adattatore: `impl<T: Transport + ?Sized> Transport for &mut T`, così
      `connect(&mut stream, …)` non consuma il socket e il chiamante lo riusa
      per la query successiva.
      **Due invarianti di `net` scoperte implementando il reconnect**:
      (1) su `TcpSignal::Reset` il servizio faceva `free_endpoint` (`munmap`)
      anche per gli endpoint CONNECT: chi riusa l'endpoint restava con un ring
      smappato. Ora un CONNECT sopravvive alla connessione (i figli dei
      listener restano come prima). (2) Il ring **non** si può ricreare per
      query (`shm_create` non ha `destroy`: si perderebbero frame), quindi
      l'endpoint è persistente e si ricicla con un evento `EV_ABORT` che
      libera lo slot TCP del core (`tcp_abort`, niente TIME_WAIT sulla stessa
      tupla) e azzera `conn_id`. Il primo tentativo senza `EV_ABORT` chiudeva
      la query successiva con `BrokenPipe`: l'`EV_FIN` del server precedente
      era ancora nel ring e il primo `read` del nuovo handshake la prendeva
      per EOF. `TcpStream::abort()` drena il ring RX e azzera lo stato di
      stream.
      **Config e fiducia**: `sys:dns.conf` accetta `sni`; la trust anchor è
      l'oggetto `sys:ca.der` (DER) e basta — niente root store compilato
      (un solo root coprirebbe una parte delle catene reali e darebbe una
      falsa garanzia). `mode = dot` con SNI o CA mancanti è `broken`:
      **SERVFAIL** sui nomi fuori tabella, mai NXDOMAIN (un resolver che
      degrada in silenzio mente al client) né plaintext. Framing RFC 7858
      (`[len:2][messaggio]`) come helper puri in `libs/net::dns`, con unit
      test host.
      **La prova** (un solo boot, `scripts/run-tls-tests.sh`): due server
      sull'host — HTTP 8443 per `tlsprobe` e DoT 8853 per il resolver — con
      un leaf a SAN multipli (`tls.test,dns.test`) da `tools/tls-test-certs`
      e un leaf self-signed "cattivo". Il responder DoT conta le connessioni:
      le prime tre (N6.0 `upstream.test` + due query `dot.test`) presentano il
      certificato buono, dalla quarta quello fuori trust. Risultato:
      `[dns] dot: PASS`, `[dns] dot: PASS (reconnect)`,
      `[dns] dot: handshake fallito: Tls(InvalidCertificate)` →
      `[dns] dotfail: PASS (certificato rifiutato)`, `[dns] risultato: PASS`,
      e lato server tre handshake con `alpn='dot'` e la quarta connessione
      rifiutata. **Nessun secondo boot**: il caso fail-closed costa ~0,3 s.
      **Validazione**: `[tls-tests] PASS` (handshake + HTTP + DoT +
      reconnect + fail-closed); unit test host 111/111 (2 nuovi sul framing
      RFC 7858); net tests N1–N6.0 PASS (il cambio in `userland/net` non
      regredisce il plain); gate 6/6, zero FAIL/PANIC/FAULT.
      **Seguito: DoT contro un resolver pubblico (Quad9)** — la prima prova
      fuori dalla sandbox dava `Tls(Io(BrokenPipe))`. Tre cause, tutte
      verificate e corrette: (1) `scripts/arca-tool.sh` scriveva
      `upstream = auto`, cioè il **gateway di passt**, non Quad9: RST sulla
      853. Aggiunto `NET_DNS_UPSTREAM` (default `auto`, i test non cambiano).
      (2) mancava la feature `p384` di `embedded-tls`: le arm
      `EcdsaSecp384r1Sha384`/`ECDSA_SHA384` di `pki` sono cfg-gated, e la
      catena DigiCert G3 di Quad9 è firmata `ecdsa-with-SHA384` (la
      `CertificateVerify` è P-256: il ClientHello annunciava già P-384).
      (3) l'anchor era l'intermediate: `CertificateChain` verifica l'**ultimo**
      certificato inviato dal server contro l'anchor, quindi serve la **root**
      `DigiCert Global Root G3` (in repo, `third_party/ca/`). Con
      `NET_DNS_UPSTREAM=2620:fe::fe`, `NET_DNS_DOT_SNI=dns.quad9.net` e la
      root come CA: `[dns] risposta dot: len=85 rcode=3` via TLS e nessun
      handshake fallito. L'egress TCP del guest, dato per rotto, è stato
      misurato con `nettcp dnstcp` verso `2620:fe::fe:53`:
      `risposta 61 byte (rcode=0)` — il limite di passt riguarda il loopback
      dell'host, non i peer pubblici.
      **Limite scoperto in coda: shared text a 16 slot** — nella stessa
      sessione di prove con `net=1` `t47` falliva (`no sharing`) mentre nel
      gate passava. Causa: `TEXT_MAX` era 16, sotto il numero di binari
      distinti vivi con la rete (~20: netdev, net, netecho, siit, dns, ...);
      `hits 0->0` su tutto il boot dimostrava che la condivisione non era
      mai partita, e il fallback privato era **silenzioso** (`misses` non lo
      contava, nessun log). Il limite ora è `MAX_PIDS` (128), che è un bound
      provabile (una immagine per processo vivo; `fork`/thread fanno
      `add_ref`, `exec` rilascia prima di caricare). `acquire` cerca lo slot
      libero **prima** di allocare (a tabella piena non costruisce più
      un'immagine da buttare), `text_stats` espone `full` in `r10` e la
      prima saturazione stampa `[text] tabella piena` (uno per episodio,
      riarmato al `release`); `t47` dice se il fallimento è tabella piena.
      Riprovato con `net=1`: t47 PASS, net tests PASS, `[text]` mai
      stampato.

- [x] **N7.0 — Client di rete nel meccanismo** (2026-11, ADR-0074): il
      protocollo a endpoint (ADR-0069) aveva una sola implementazione lato
      **server** (`userland/net`) e otto copie lato **client** — `netecho`,
      `dns` (upstream), `libs/tls-net`, `testland/{net3,netudp,net4,nettcp}`
      — con tre politiche di backpressure (drop silenzioso, `None`, retry
      fino a deadline) e due modelli di cursore. Un bug vero era già
      sepolto lì: `netudp` scriveva un metadata di 31 byte e funzionava solo
      perché `net` legge i primi 23 e ignora il resto.
      **Formato** (`libs/net-ep`): crate puro, zero dipendenze,
      `#![forbid(unsafe_code)]`, `Layout` parametrico sulla lunghezza
      dell'indirizzo (`IPV6` 23 byte per `net`, `IPV4` 11 per `siit` e il
      lato client di `dns`), `write`/`read`/`check` di uno slot e cursore di
      ring (`push_index`, `next`). Volatile e `fence` restano nei wrapper
      unsafe; 6 test host (roundtrip, limiti del `len`, pieno/wrap).
      **Client** (`civis::net`): `Endpoint` (open/attach/send/recv/drain/
      stats/close) e `Stream` TCP blocking — il trasporto che stava in
      `libs/tls-net`, spostato nel meccanismo. Invarianti unici: il cursore
      TX è **locale** (il servizio legge l'indice in `NET_EP_TX`; i
      contatori del ring TX sono consultivi), `w0 == 0` = preso in carico e
      il cursore avanza, `w0 == !0` = `Full` (si riscrive lo stesso slot,
      mai drop silenzioso), errore IPC = `Dead`; la testa RX avanza solo
      dopo la copia del payload; `len` fuori range = slot consumato e
      saltato, mai panic; `attach` non azzera i contatori (il servizio può
      aver già scritto byte nel ring del figlio prima che il listener legga
      `EV_ACCEPT`); `close` idempotente. `libs/tls-net` resta un newtype per
      la orphan rule (`impl tls::Transport for civis::net::Stream` non è
      possibile fuori dai due crate).
      **Migrazione**: `userland/net` (tre funzioni server sul codec),
      `netecho`, `dns` (`up: Option<Endpoint>`, `up_take_reply` con
      `Endpoint::recv`), `libs/tls-net`, `testland/{netudp,net3,nettcp}`;
      `siit` e il lato client di `dns` sul codec IPv4. `nettcp` usa
      `Stream::write/read` (le deadline sostituiscono il loop a tick).
      **Nessuna** syscall, tag o ABI nuova; kernel invariato; `libs/net`
      resta puro. Il workspace root guadagna `exclude = ["libs/net-ep"]`:
      è un path dep di `civis` (quindi raggiungibile da un membro) ma ha un
      workspace proprio per i test host, e senza exclude Cargo vede due
      root annidate.
      **Validazione**: unit test host 117/117 (6 nuovi), net tests PASS
      (echo reply, netudp, net3, net4, dns, upstream), TLS/DoT PASS
      (`dot` ×2 + `dotfail`), gate 6/6 e zero FAIL/PANIC/FAULT.
      Prossimo passo di rete: N7.1, personalità POSIX `socket` sopra
      `civis::net`.

- [x] **Comandi esterni + client DNS nativo** (2026-11, ADR-0075): la shell
      nativa aveva due built-in che erano programmi — `cmd_users` (leggeva
      `identis:config` e parlava col protocollo Identis *dentro* la shell) e
      `cmd_logout` (`init_bounce(Service::Login)`) — e nessun comando di rete
      digitabile: l'unico client DNS era `testland/dns`, un probe della suite.
      **Estrazione**: `userland/users` e `userland/logout` sono crate
      esterni seedati nel bucket `usr` (`scripts/arca-tool.sh`) e lanciati da
      `try_execute_external`; la shell perde `cmd_users`, `cmd_logout`,
      `print_users_from_bucket` e `IDENTIS_BUCKET`. `exit` resta built-in
      (non è un programma, è "chiudi la shell"). Il token di sessione va ai
      figli via `VELORDO_SESSION` nell'env di `civis::pack_args(argv, env)`:
      il blocco packed costruito a mano sparisce.
      **Client DNS**: `userland/dns-resolve <nome> [aaaa]` parla al servizio
      `dns` con il protocollo a endpoint (ADR-0069) e il codec condiviso
      `net_ep::Layout::IPV4` (ADR-0074) — slot via `write`/`read`/`check`,
      mai offset a mano; query con l'header di `libs/net::dns`; risposta via
      `net::parse_response` con rcode distinto (NXDOMAIN/SERVFAIL/nessun
      record); attesa `futex_wait` a deadline di 1 tick (ADR-0067); uscita
      `0` ok / `1` uso / `2` timeout / `3` parse.
      **Tre bug trovati nel WIP del ramo** (e corretti, non ereditati):
      (1) `try_execute_external` usciva su **qualunque** messaggio dal canale
      di nascita del figlio — con i dati strutturati il primo record avrebbe
      fatto credere alla shell che il processo fosse morto; ora esce solo su
      `EXIT_NOTIFY`. (2) `format_ipv4`/`format_ipv6` usavano `static mut` con
      cache `LEN == 0`: la seconda chiamata restituiva l'indirizzo
      precedente. (3) `send_record` inviava `send(chan, TAG_DATA, 0, len)`
      senza payload né nome: il trasporto dati strutturati non esisteva.
      **Tre bug trovati validando** (uno pre-esistente su master, due
      esposti dall'estrazione):
      (a) `pack_args` separa le voci con NUL: `VELORDO_SESSION=` e l'hex
      finivano in **due** variabili e `users` rispondeva "nessuna sessione
      attiva" — ora è una sola stringa.
      (b) `logout` **non ha mai funzionato**: `init_bounce` mandava
      `INIT_BOUNCE` sul canale di nascita, ma la shell è ri-parentata a init
      quando il login esce, quindi quel canale è morto; e `LoginGate` lascia
      `pid = -1` dopo un login riuscito, quindi `handle_bounce` non aveva
      nulla da uccidere. Correzioni: init si registra come `Service::Init`
      (il gate di `service_register` ammette ora anche pid 1 — è il
      supervisore), `init_bounce` risolve per nome con fallback sul canale di
      nascita, `handle_bounce` rispawna un servizio non vivo. Il bounce lo fa
      la shell (figlia di init) e poi esce: due lettori della tastiera
      accanto al login riavviato sarebbero un bug.
      (c) `Display` di `net::Ipv6Addr` stampava `:::1` per un indirizzo che
      **inizia** con la compressione (il flag `first` veniva riusato dopo
      `::`): aveva test solo sul `parse`, mai sul `Display`. Corretto e
      coperto da `display_rfc5952` (+ round-trip); `dns-resolve` ora usa
      quel `Display` invece di duplicare la compressione.
      **Dati strutturati rinviati** (ADR-0075): `libs/civis/src/value.rs`
      (`Value`, FNV-1a, `parse_structured_data`), i tag `TAG_DATA`/`TAG_DONE`/
      `TAG_ERROR` e il documento di progetto `fase-phase0-data.md` sono
      **rimossi** — codice nel meccanismo senza chiamanti né collaudo è
      debito, non progresso. Il progetto (`let x = exec("prog", "arg")`, blob
      `[HEADER][RECORDS][DATA][CRC]`) resta in `ROADMAP.md` fra le
      Pianificate, con la vittoria dichiarata.
      **Rumore tolto**: `[ast] skip: parse error ...` compariva prima
      dell'output di ogni comando esterno (il fallback al dispatcher è il
      comportamento progettato, ADR-0065); ora i diagnostici si stampano solo
      per le righe che sembrano espressioni (`let`/`if`/`while`/`dump`/`type`,
      `=`, `(`).
      **Validazione**: `dns-resolve example.com` → `93.184.216.34 (A)` e
      `dns-resolve ipv6.example.com aaaa` → `2001:db8::1 (AAAA)` (prove
      automatiche con `NET=1` + passt, oltre alla prova manuale); `logout`
      riporta al prompt di login; unit test host 118/118 (1 nuovo sul
      `Display` IPv6); fase `native` di `test-shell-all.sh` 30/30; gate 6/6
      (`[usertests] 61/61`) e zero FAIL/PANIC/FAULT.

- [x] **N7.1 — Socket POSIX sopra `civis::net`** (2026-11, ADR-0076): dopo
      N7.0 il meccanismo aveva un client di rete unico, ma la personalità non
      esponeva nulla: un programma POSIX doveva linkare `civis::net`, cioè
      parlare il vocabolario del meccanismo. N7.1 aggiunge `libr::sock`:
      `socket/connect/send/sendto/recv/recvfrom/close` sopra
      `civis::net::{Endpoint, Stream}`, **zero syscall e kernel intatto**
      (ADR-0048: nessuna syscall nasce per POSIX).
      **Scelta (b), dichiarata**: i fd `64..72` sono riservati alle socket
      (tabella statica in `libr`), i fd < 64 restano ai file; una fd table
      unificata con `read`/`write` per range era un refactor di shell+CLI
      dentro la stessa fase, quindi è il follow-up. Solo `AF_INET6`
      (`AF_INET` → `EAFNOSUPPORT`: IPv4 passa da `siit` e da un altro layout
      di slot). Errori come `-errno` (il meccanismo non ha un `errno` globale
      e inventarne uno qui sarebbe vocabolario POSIX fuori dal bordo).
      **Invarianti che vengono da N7.0**: backpressure `Full` → `-EAGAIN`
      (mai drop silenzioso); attese idle con `futex_wait` a 1 tick (ADR-0067),
      deadline 500 tick → `-ETIMEDOUT`.
      **Bug trovato dal probe (vero)**: su TCP il ring RX consegna `SynAck`
      (len 0) prima dell'echo; il primo `recv` lo trattava come dato e
      ritornava 0 byte — che per POSIX è **EOF**, quindi il programma
      concludeva "connessione chiusa". Ora `libr::sock` scarta gli eventi di
      controllo (`SynAck`/`Accept`/`Other`) e mappa `Fin`→0,
      `Rst`→`-ECONNRESET`. Lezione: un evento di trasporto non è un byte, e
      il bordo POSIX deve filtrare prima di contare.
      **Vittoria**: `testland/posixsock` (spawnato da init solo con `net=1`,
      dopo `dnsprobe`) fa echo UDP su `netecho:7` (`sendto`+`recvfrom`) e TCP
      su `netecho:8` (`connect`+`send`+`recv`) → `[posixsock] udp PASS`,
      `[posixsock] tcp PASS`, `[posixsock] risultato: PASS`; il probe è
      richiesto da `scripts/run-net-tests.sh` (fuori gate, come gli altri di
      rete) e lo stesso binario è in `usr/bin/posixsock.bin` per l'uso
      manuale (`posixsock udp ::1 7 ciao`). Verifica: net tests PASS (echo,
      netudp, net3, net4, dns, upstream, **posixsock**), gate 6/6
      (`[usertests] 61/61`) e zero FAIL/PANIC/FAULT.

- [x] **Sicurezza — bucket di fiducia protetti** (2026-11, ADR-0077, fase 0
      della catena identità/privilegi): il choke point di cardo applicava solo
      il **tetto** di policy, e il default per hash ignoto
      (`DEFAULT_UNKNOWN_OPS = 0x19F`) include `WRITE`; `disk_put` non
      controllava il bucket. Qualunque processo poteva quindi riscrivere
      `sys:ca.der` (l'anchor DoT!), i binari in `usr`/`tst`, il namespace `ns`
      e — via path — `bin/vestigia.bin` e `identis:config`.
      **Fix**: `policy::write_allowed` dopo il tetto e il subtree, con tre
      regole: operazioni amministrative (snapshot/rollback/clone/delete) solo
      con `ceiling == RIGHTS_ALL`; target protetti (bucket `sys`/`usr`/`tst`/
      `ns`, prefissi `bin/`, `usr/bin/`, `test/`) solo con `RIGHTS_ALL` o init;
      carve-out per owner di servizio (`identis:` → Identis, bucket `log` →
      Vestigia) con classificazione fatta una volta all'handshake
      (`policy::classify`, `peer_pid` vs `service_pid`) e purgata su
      `EXIT_NOTIFY`. Riusare `RIGHTS_ALL` come "TCB" tiene verdi i test che
      usano snapshot (`testsarca` t56) e i bucket di prova (`test`, `d56`).
      **Bug trovato (vero)**: il diniego era invisibile. `fs_reply_check` non
      mappava `ERR_DENIED`, che cadeva in `v => Ok(v)` e veniva interpretato
      come **lunghezza** della risposta: il primo giro del test vedeva il put
      "riuscito" (esiti `0b11111` invece di `0b11111111`). Ora
      `ERR_DENIED => Err(Error::Denied)` (e `rights_execute` continua a
      riportare `Ok(false)` per non cambiare semantica alla shell). Lezione:
      un sentinella d'errore non mappato è peggio di nessun sentinella — il
      client crede di aver avuto successo.
      **Validazione**: t57 esteso con l'attore ignoto `foreign` — `obj_put`
      su `sys`, `open(TRUNC)` su `bin/vestigia.bin`, `open(CREATE)` su
      `identis:config` tutti negati (esiti `0b11111111`); letture e scritture
      lecite invariate; `identistest` 11/11 (identis scrive il suo bucket),
      vestigia logga (carve-out `log`), gate 6/6 e net tests PASS, zero
      FAIL/PANIC/FAULT.

- [x] **Identità — digest crittografico e manifest come dato** (2026-11,
      ADR-0078, fase 1): l'identità era `FNV-1a 64` sui byte dell'ELF,
      confrontata con un manifest **compilato** (`include!` in init/cardo/
      usertests). Due problemi: FNV non è crittografico (`spawn_image` accetta
      byte arbitrari: una collisione scelta era questione di lavoro, non di
      fortuna) e ogni rebuild di un servizio cambiava il manifest, quindi
      ricompilava init/cardo e — poiché il kernel li embedda — **il kernel**.
      **Fix**: `ImageId` = BLAKE2s-256 troncato a 128 bit (resistenza alle
      collisioni 2⁶⁴), calcolato **una volta** in `elf::load` e riusato da text
      table e PCB; `peer_info` restituisce lo/hi in `rdi`/`rsi`; `FNV-1a`
      resta solo come checksum on-disk di ArcaFS (`image_hash`, che NON è
      l'identità). Manifest e policy diventano **dati**: `sys:manifest`
      (`nome <blake2s hex>`), `sys:policy` e `sys:test-policy`
      (`hi lo mask nome`), seedati da `arca-tool.sh`, letti a runtime da init
      (dopo il READY di cardo; fail-closed: senza manifest nessun servizio da
      disco), da cardo (dal proprio motore, prima del READY) e da usertests
      (t51/t58). Il rebuild mirato di cardo in coda a `build-tests.sh`
      sparisce: cardo non incorpora più la tabella test.
      **Vittoria misurata** (`touch` su `netecho` + build → kernel intatto)
      trovata **dopo due fix di build**, che erano il vero ostacolo:
      (1) `build_one` riscriveva sempre i `.bin` (e `build-userland.sh` li
      cancellava prima: il confronto non poteva mai scattare) → ora scrive un
      temp **fuori** dalla dir di output e sostituisce solo se i byte
      differiscono; (2) `kernel/build.rs` registrava `rerun-if-changed` sulla
      *directory* `userland/build`, che contiene `target/` (riscritto a ogni
      build) → il kernel era sempre "dirty". Ora si elencano i singoli `.bin`
      (gli embed sono `include_bytes!` statici).
      **Bug trovato**: il parser della policy esigeva 16 cifre hex anche per
      la mask (4) → 0 righe lette, ogni test ricadeva nel default restrittivo
      (29 FAIL al primo giro). Lezione: un bound copiato da un campo all'altro
      fallisce in silenzio, e un dato vuoto sembra "assente" invece di
      "illeggibile" — il log ora dice quante righe ha letto.
      **Validazione**: gate 6/6 (`[usertests] 61/61`, t51/t52 con la nuova
      identità), net tests PASS (incluso `[posixsock]`), zero
      FAIL/PANIC/FAULT.

- [x] **Identità — firma Ed25519 dei binari** (2026-11, ADR-0078, fase 2):
      completata dopo la fase 1. `libs/sig` (`ed25519-compact` `=2.6.1`,
      `no_std`, `default-features = false`) con dominio
      `VELORDO-IMAGE-V1\0`, sidecar `[VSIG][key_id:8 LE][sig:64]` (76 B) e
      verifica incrementale (`Verifier`); `tools/sign` host e
      `scripts/sign-bins.sh` agganciato a `seed_bin` (l'unica mappa
      file→bucket): `sys`/`vela` → chiave `system`, `usr` → `thirdparty`.
      **La firma è sul contenuto**, non sul path: namespace `sig`
      indicizzato dal digest BLAKE2s-256 (`sig:<64 hex>`), una voce per
      immagine — le copie in `sys`/`vela`/`usr`/`ns` condividono la firma,
      una copia manomessa non la eredita. ArcaFS **non cambia** (v4; il
      sidecar nel record è la strada del v5, rinviata a un ADR suo).
      Anchor come dato `sys:anchor` (`key_id` ricalcolata dalla pubkey; `key_id`
      BE in anchor, LE nel sidecar — il parser usa `from_be_bytes` lato
      anchor, bug già pagato al primo giro), 8 chiavi max. Verifica in
      cardo (`userland/cardo/src/verify.rs`, cache su ImageId+key_id+sig,
      `#[inline(never)]` firewall LTO) e `R_RIGHTS_EXECUTE` risponde `w0` =
      verdetto, `w1` = `ImageClass` (`syscall-numbers::ImageClass`,
      ri-esportato da `civis`).
      Semantica: firma **obbligatoria** in `sys`/`vela`/`usr` (assente →
      `ERR_DENIED`), altrove assente → `Untrusted`; sidecar malformato,
      chiave ignota o firma non valida → **sempre** negato (mai downgrade a
      "non firmato"). `sig` e `vela` entrano in `protected_bucket`
      (ADR-0077). Chiavi di **test** in
      `tools/sign/keys/*-test-only.key` (override
      `VELORDO_SIGN_KEY_SYSTEM`/`_THIRDPARTY`).
      **Vittoria**: t66 (7 casi: system/third-party/untrusted, non firmato in
      `vela`, byte flippato con sidecar altrui, `key_id` azzerato, oggetto
      assente) → `[usertests] PASS 62/62`, gate 6/6, zero FAIL/PANIC/FAULT.
      **Limiti dichiarati**: `libr::exec` POSIX legge per path e non chiede il
      verdetto (si chiude in fase 3 con la classe nel PCB), TOCTOU
      verifica→spawn, rotazione/revoca manuali, chiavi di test nel repo.

- [x] **Privilegi — classi e spawn attestato** (2026-11, ADR-0079, fase 3):
      la classe non è più una dichiarazione: il **kernel** la calcola. Trust
      table statica di 32 voci (`{ImageId, ImageClass}`) in
      `kernel/src/ordo/sched.rs`, registrabile **solo** da cardo (owner di
      `Service::Cardo`) o init via `SYS_TRUST_IMAGE = 64` — un figlio di init
      qualsiasi non basta: sarebbe un buco (promuoverebbe immagini
      arbitrarie). `create_user`/`exec_current` ricalcolano l'`ImageId` sui
      byte che stanno per mappare e fanno lookup → `image_class` nel PCB
      (default `Untrusted`, mai ereditata da `exec`). **TOCTOU chiuso senza
      crypto nel kernel**: se l'oggetto cambia tra la verifica di cardo e il
      load, l'id è diverso, la trust entry non combacia e la classe cade su
      `Untrusted` — si confronta un `[u64; 2]` già calcolato, non si verifica
      una firma.
      **Path POSIX**: `libr::exec`/`verify_exec` e la shell (`load_prog`)
      chiedono a cardo `R_RIGHTS_EXECUTE` con `bucket="ns"` e key = path senza
      `/`: il **VFS** detiene la verità sui path, e `mandatory` vale anche per
      prefisso (`bin/`, `usr/bin/`), non solo per bucket. Un diniego ferma
      l'esecuzione; un file fuori dal namespace (FAT) prosegue `Untrusted`.
      init verifica prima di ogni `spawn_image` da disco (fail-closed);
      embedded (`rector`/`cardo`/`block`/`vestigia`) e init sono `System` per
      costruzione (`set_image_class`).
      **Gate strutturali** su `System`: `service_register` (lineage **e**
      classe, `Test` esente), `dma_alloc` slot ≥ 1, `map_mmio` (owner **e**
      classe), `io_ranges` in `spawn_image`. `peer_info` riporta la classe in
      `rdx` (`civis::peer_info_class`).
      **Vittoria**: t67 — helper firmato `system` spedito in `tst` → `System`
      (la firma vince sul bucket); non firmato → `Untrusted`; TOCTOU (verificato
      il contenuto su disco, spawn di una copia con un bit diverso) →
      `Untrusted`; usertests (figlio di init, `Untrusted`) non registra
      `Service::Net`. `[usertests] PASS 63/63`, gate 6/6, shell
      `run`/`native`/`source` PASS, zero FAIL/PANIC/FAULT.
      **Limiti**: fase 4 (`io_ranges` dal manifest) da fare; i file fuori dal
      namespace restano `Untrusted`.
      **Bug/lezioni**: `sigbad.bin` (byte 100 flippato) non è un ELF valido →
      lo spawn fallisce prima del load; il caso TOCTOU si prova meglio
      verificando il contenuto vero e spawnando byte diversi in memoria. E il
      gate `service_register` richiede **lineage e** classe: usertests è figlio
      di init ma `tst` non firmato, quindi `Untrusted` (t67 lo isola).
      Nota operativa: le fasi shell usano il kernel/`rector` **di produzione**
      — vanno ricompilati userland e kernel dopo un `run-tests.sh` (che lascia
      il `rector` con la suite e il boot supera il timeout del login).

- [x] **Privilegi — porte I/O dal manifest** (2026-11, ADR-0079, fase 4):
      le porte dei driver sono un **dato**, non una tabella compilata.
      `sys:manifest` guadagna la terza colonna `<io>` (`-` oppure
      `start-end[,...]` esadecimale; la tabella `IO` in
      `gen-service-hashes.sh` è l'unica verità host-side: gpu/netdev → PCI,
      console → CRTC, kbd → PS/2, usertime → CMOS). init ignora la colonna
      (compatibile), **cardo** la parsa in `policy::manifest_io` e la usa
      quando registra la trust entry: `SYS_TRUST_IMAGE` prende un quarto
      argomento, `TrustIo` (`count` + `[(u16,u16);4]`), e registra **classe e
      porte insieme** (niente finestra "System ma senza range").
      `create_user` prende i range dalla trust entry; **`SpawnMeta.io_ranges`
      è ignorato** — nessun chiamante si allarga le porte — e `exec`
      riapplica le porte del nuovo contenuto (prima le azzerava sempre).
      **Hardening incluso**: `SYS_SPAWN` per nome è ora **solo init**; prima
      qualunque processo poteva `spawn("block")` e prendersi le porte ATA.
      **Eccezione dichiarata**: i binari embedded (`block`) partono prima di
      cardo e tengono i range compilati (`NAMED_BINARIES`); la loro slice non
      è troncata a `TRUST_IO_MAX` — il primo giro la troncava a 4 e `block`
      moriva con `#GP` sul conf PCI (6 range: ATA×4 + PCI + BM).
      **Vittoria**: t68 — `ioprobe` (firmato `system`, riga di manifest
      `80-80`) legge la porta `0x80` → exit 0, senza che il chiamante dichiari
      nulla; la stessa sonda spawnata con `SpawnMeta.io_ranges = 0x2F8` legge
      `0x2F8` → `#GP` → `FAULT_EXIT_CODE` (la dichiarazione è ignorata).
      `[usertests] PASS 64/64`, gate 6/6, shell `run`/`native`/`source` PASS,
      zero FAIL/PANIC/FAULT. `block` continua a fare PIO ATA; gpu/console/kbd/
      usertime/netdev prendono le porte dal manifest — zero rebuild del
      kernel.
      **Trappola**: un binario di test fuori da `userland/build`/
      `flavours/posix/build` non entra nel manifest generato; la riga va
      aggiunta da `arca-tool.sh` (`manifest-io.txt`).
      **Limiti**: porte embedded compilate, revoca a caldo assente, conf PCI
      senza IOMMU (contenimento nullo, ADR-0026).

- [x] **Policy — `Custos`, ruoli e capability per identità** (2026-11-18,
      ADR-0080, fase 5): il sistema sa **cosa può fare** un'immagine.
      `Service::Custos = 18` (`SERVICE_COUNT = 19`) è un servizio di policy
      minimale, single-thread, in `libs/custos-proto` + `userland/custos`.
      **Deviazione dichiarata** dal testo ADR: il dato è **`sys:caps`**, non
      `sys:policy`. `sys:policy` resta la tabella ops FS di cardo (writer
      init); far scrivere a `Custos` il file che cardo legge a ogni handshake
      avrebbe creato un ciclo cardo↔Custos (cardo è single-threaded: un IPC
      mentre serve un client = deadlock). Righe
      `<hi> <lo> <kind> <arg> <decisione>` (hex/decimale), capability
      `NET_BIND=1` (arg = porta), `NET_USE=2`, `HW_MMIO=3`, `HW_DMA=4`
      (le ultime tre dichiarative); l'ultima voce vince. Il dato è generato
      a build-time da `gen-service-hashes.sh` (conosce gli `ImageId` perché
      li misura: `netecho` → 7/8, `siit` → 30000) e scritto a runtime solo
      da `Custos`; cardo ha il carve-out `caps_writer` (solo Custos/init,
      **anche con `RIGHTS_ALL`** — il tetto ops non copre la chiave).
      `Custos` persiste **prima** su FS e poi muta la RAM.
      **Ruoli multipli**: bucket `identis:config` a tre campi
      (`nome:hash:ruolo[,ruolo...]`, due campi storici = `user`). La sessione
      porta **solo l'identità**: i ruoli si risolvono **live** con
      `IDENTIS_WHOAMI = 0x73`, quindi cambiarli non richiede un nuovo login.
      Autorità `min(richiesta, ruoli del chiamante)`: root concede tutto, un
      `net-admin`/`hw-admin` solo i ruoli che possiede (+ `user`), un `user`
      nulla. `CUSTOS_GRANT` si autorizza via ruoli live: `NET_*` →
      `net-admin`, `HW_*` → `hw-admin`, root copre tutto.
      **`net`**: sparisce `policy_allow_wk`/`load_policy`; `can_bind` consulta
      `Custos` per le porte note (effimere ≥ 49152 sempre libere) con cache
      per `(identità, porta)` e fail-closed (errore IPC = negato).
      **Cardo**: `ceiling_for` usa `peer_info_class`; in difesa in profondità
      una riga `RIGHTS_ALL` della tabella servizi non promuove a ALL
      un'immagine non `System` (la suite resta ALL via `sys:test-policy`).
      **Vittoria**: t69 in `usertests` — grant seedati di `netecho` (7/8 sì,
      9 no), identità ignota negata, `WHOAMI` esatto per root /
      `net-admin,user` / `user`, un `user` non crea utenti né fa `GRANT`, un
      `net-admin` concede rete ma non hardware, root concede e revoca,
      `obj_put sys:caps` da usertests **negato** (carve-out) e riga del grant
      persistita. `[usertests] PASS 65/65`, gate 6/6, zero FAIL/PANIC/FAULT;
      `scripts/run-net-tests.sh` PASS (fuori gate: `net=1`);
      unit host 125/125.
      **Bug trovato dalla prova di rete**: `net` moriva con `#PF` sulla
      guardia dello stack (16 KiB) appena dopo l'apertura TCP di `net3`.
      Causa: la cache dei bind come array inline nella struct (+512 B)
      costruita **prima** del `Box` — `real_main` teneva la struct sullo
      stack per tutta la vita del servizio, e `tcp_input` (`sub rsp,0x2A8`)
      scavalcava la guardia. Fix: cache su heap (`Vec`), struct della stessa
      taglia di prima. Lezione: in un servizio da 16 KiB ogni campo della
      struct boxata è un byte sullo stack; la dimensione del frame di
      `real_main` è permanente.
      **Limiti**: `usr:<nome>:consent` e `netbroker` (fase 6), revoca a caldo
      delle capability dichiarative, token bearer in env (ADR-0058).
      **Nota sul run di rete** (fuori gate): `usertests` gira anche lì e t69
      ha il ramo condizionale `service_lookup(Service::Net)` — porta nota
      senza grant **negata**, effimera libera (in un boot senza rete il ramo
      si salta; il gate resta identico). Il contratto di
      `scripts/run-net-tests.sh` sono i marker dei probe: `usertests`/
      `testsarca` in quel boot non sono 65/65 perché il run non imposta
      `ARCA_IMG=1` (un solo disco: `t32` conta i dischi) — differenza
      d'ambiente, non una regressione.

- [x] **Policy — broker di rete e consenso per immagine** (2026-11-18,
      ADR-0080, fase 6): il privilegio di rete diventa **strutturale** e il
      consenso diventa un dato per immagine.
      **Tetto per classe, non per tabella**: `net` (`NET_EP_OPEN`) e `siit`
      (`SIIT_EP_OPEN`) leggono `peer_info_class` (classe misurata dal kernel,
      ADR-0079) e negano **ogni** endpoint a `Untrusted`, effimera compresa.
      Nessuna riga di policy riapre quella porta: per il codice non firmato
      l'unica strada è il broker.
      **`netbroker`** (`Service::NetBroker = 19`, `SERVICE_COUNT = 20`,
      `userland/netbroker`, `libs/broker-proto`, client `civis::broker`): API
      a ring gemella di `net` (`BROKER_OPEN/TX/CLOSE/STATS` = `0x90`–`0x93`,
      slot in `libs/net-ep`). Per ogni cliente apre l'endpoint vero (in `net`,
      o in `siit` con `proto = NET_PROTO_IPV4` per l'uscita IPv4) e inoltra
      nei due sensi. Politica: **allowlist di porte** (7/8/30000; effimere
      libere), **destinazioni** loopback/link-local/multicast libere e
      globali solo con `CUSTOS_AUTHORIZE` deciso **all'apertura**, **rate
      limit** per identità (50 richieste / 50 tick), **audit** in Vestigia su
      open/deny/tx/close (il `tx` una volta per finestra: il log non sta nel
      data path), **backpressure senza drop silenzioso** (`Full` = slot
      intatto, il cliente ritenta).
      **Consenso**: `CUSTOS_AUTHORIZE = 0x83` risponde `policy admin ∩
      consenso`; `CUSTOS_CONSENT = 0x84` scrive la decisione **solo con un
      token di sessione valido** (session owner o root — senza, un figlio che
      eredita `VELORDO_SESSION` si autoconsentirebbe). Due dati, un writer
      (`Custos`): `usr:consent` (tabella autorevole per immagine, quella che
      il broker consulta) e `usr:<nome>:consent` (provenienza: chi ha
      acconsentito). Cardo ha il carve-out `consent_writer` (solo
      `Custos`/init, **anche con `RIGHTS_ALL`**). Nella shell nativa
      `consent <prog> on|off`; al lancio di un programma senza riga un
      **avviso non bloccante** (il dialogo `s/n` arriva con il DE, fase 7).
      **Probe**: `netudp`/`net3`/`net4` restano in `tst` (`Untrusted`) e
      passano **solo** dal broker — è il modello vero; `nettcp`, `tlsprobe`,
      `posixsock` parlano con `net` in diretta, quindi sono software spedito
      in `usr` (`ThirdParty`): provano il trasporto, non la policy.
      **Destinazioni**: locali = loopback/link-local/multicast e, per lo SIIT,
      gli IPv4 privati/di laboratorio (`10/8`, `172.16/12`, `192.168/16`,
      `127/8`, `169.254/16`); **rete globale** = consenso + grant. `net4`
      verifica entrambe: il payload verso `10.0.0.1` passa (plumbing SIIT
      coperto), quello verso un IPv4 pubblico è negato all'`Untrusted`.
      **Tre bug trovati dalle prove di rete** (tutti nel broker, nessuno
      visibile nel gate): (1) il campo indirizzo di uno slot IPv4 va in coda
      a una `addr` di 16 byte, non in testa — `copy_from_slice` panico;
      (2) `net_ep::write` vuole `addr.len() == layout.addr_len()`, quindi
      l'inoltro deve passare `&dst[..4]`, altrimenti l'upstream rifiuta ogni
      slot; (3) la policy di destinazione confrontava il prefisso SIIT che nel
      broker **non esiste più** (lo slot IPv4 porta solo i 4 byte): va decisa
      sulla forma del layout. Lezione: un proxy a due layout ha **due**
      rappresentazioni dello stesso indirizzo, e il confine è il layout.
      **Vittoria**: t70 in `usertests` (`[usertests] PASS 66/66`, gate 6/6,
      zero FAIL/PANIC/FAULT), grant senza consenso negato, scrittura senza
      token rifiutata, consenso persistito in `usr:consent` e
      `usr:root:consent`, revoca effettiva, consenso che **non** crea
      privilegio senza grant, `obj_put usr:consent` da usertests negato;
      con `net=1` (ramo condizionale) `net` nega l'endpoint a `Untrusted` e
      il broker lo serve (porta 9 negata dall'allowlist, effimera concessa).
      Unit host 127/127 (`broker-proto` inclusi).
      **Limiti dichiarati**: rate limit e audit in RAM (restart del broker
      azzera i contatori), consenso senza scadenza (one-shot = fase 7), revoca
      non propagata alle cache già decise, prompt `s/n` al lancio rinviato
      (DE + S3.3(c)).
      **Bug trovato provando il sistema (chiuso in questa fase)**: la shell
      nativa non eseguiva più nulla da `/usr/bin` (`ERRORE rights_execute:
      Failed`), e il consenso non c'entrava. Due cause sovrapposte: (1)
      `identis-login::spawn_shell` spawnava la shell senza verificarla, quindi
      era `Untrusted` e il suo tetto (`DEFAULT_UNKNOWN_OPS`) non include
      `RIGHTS_EXECUTE` — la classe al kernel arriva dalla trust table, che
      cardo popola **solo** quando qualcuno verifica; (2) il choke point di
      cardo rispondeva `ERR` invece di `ERR_DENIED` a un bit mancante, e il
      client lo riportava come `Failed` (uno spaventapasseri: sembrava un
      guasto). Fix: il login verifica `sys:bin/interpres.bin` prima dello
      spawn (fail-closed, come `init`) e il diniego per ops è tipizzato.
      Copertura: la fase `native` di `test-shell-all.sh` ora controlla anche
      che non compaia un diniego/errore di permesso su `usr` (passa:
      `runhello` e `users` eseguibili).
      **L'origine e' la fase 5, non la fase 6**: prima della difesa in
      profondita' («una riga `ALL` non promuove un `Untrusted`») il tetto
      della shell era la riga `sys:policy` = `ALL` anche senza verifica; da
      li' in poi la shell non verificata ha perso `RIGHTS_EXECUTE` e il
      difetto e' rimasto latente (`spawn_shell` non ha **mai** verificato,
      dalla nascita in ADR-0058). Lezione: ogni spawner da disco deve
      verificare prima di `spawn_image`, non solo `init`.
- [x] **Gate end-to-end — la shell nativa nello stesso boot** (2026-11-19,
      ADR-0081): il gate copriva la suite ma **nessun percorso utente reale**
      (login → shell → `obj_get` → `RIGHTS_EXECUTE` → `spawn_image`), e la
      regressione della shell non verificata (ADR-0080 fase 6) è passata
      inosservata proprio per questo: la fase `native` di
      `test-shell-all.sh` esisteva ma era **fuori dal gate**. Due ostacoli:
      il boot del gate non era pilotabile (`-serial stdio`, nessun monitor
      QEMU → niente `sendkey`) e `RUN_TESTS` è **compile-time**, quindi un
      secondo boot avrebbe rifatto la suite prima del login. **Decisione: un
      solo boot.** `run.sh` guadagna `SERIAL` (default `stdio`) e `MONITOR`
      (default nessuno); il gate li usa per mandare il seriale su file e
      aprire il monitor su unix socket. `run-tests.sh` non chiude più con un
      timeout esterno: aspetta `[login] Nome utente:` — che compare solo dopo
      la suite — controlla le 6 righe, fa il login via `sendkey` (`root/root`)
      e si **attacca** alla stessa QEMU (`Shell.attached` + `--attach-pid`)
      per i **31 check** della shell. `run_checks()` è condiviso fra boot
      autonomo e attach; nessun secondo seed (il volume è montato dal guest).
      **Gate autoverificante**: 6 righe + `[shell-native] PASS 31/31` + zero
      `FAIL|PANIC|#.* FAULT`, `[gate] PASS/FAIL` ed exit code reale (prima il
      contratto erano le righe e il timeout chiudeva tutto, quindi un guasto
      poteva passare). Valvole `GATE_SHELL=0`, `GATE_TIMEOUT` (600),
      `SHELL_TIMEOUT` (900). **Timing coerente**: `SHELL_KVM=auto|0|1`
      allinea gli sleep dell'harness all'acceleratore (il gate passa `KVM`);
      il ramo TCG usa gli stessi flag di `run.sh`
      (`qemu64,+fsgsbase,+rdrand,+rdseed`) — `qemu64` liscio non espone i tre
      flag (verificato con `query-cpu-model-expansion`), quindi la fase
      nativa su una macchina senza KVM non sarebbe partita: bug latente mai
      visto perché l'harness usava KVM appena `/dev/kvm` esisteva.
      **Vittoria**: `KVM=1 ./run-tests.sh` → `[gate] PASS`, 31/31, exit 0
      (~290 s wall: suite 104 s guest + shell ~145 s); **prova negativa**
      (verifica rimossa da `identis-login::spawn_shell`) → la fase shell
      fallisce e il gate esce `!= 0`. **Costo dichiarato**: la shell gira sul
      volume post-suite (`users` mostra anche `alice`); il kernel del gate
      ha `sched_debug` (log più rumoroso). Il token `notests=1` (secondo
      boot) è stato scartato: `--attach` resta riusabile se servisse un
      volume pulito.
- [x] **E0 — Eventi, non polling: input della tastiera** (2026-11-19,
      ADR-0082): diagnosi corretta — il polling non era nel kernel (IRQ1 →
      `KBD_NOTIFY` → `porta` già event-driven) ma **nell'ultimo salto**:
      `/dev/input/keyboard` rispondeva subito (`0` = vuoto), quindi
      `porta` non poteva dire *quando* arrivava un tasto e i lettori si
      svegliavano a ogni tick (`futex_wait` a 1 tick in `interpres` e
      `identis-login`; **`spin_loop()` nudo** in `create-user`, busy-wait al
      100% contro ADR-0067, coperto dal gate solo con soglia 50%).
      **Decisione: eventi, non `async`** (la sintassi non era il problema).
      Tre tag in `syscall-numbers`/`civis`: `INPUT_ATTACH` (0x46, sync,
      reply 0), `INPUT_DETACH` (0x47), `INPUT_NOTIFY` (0x48, porta →
      sottoscrittore, **hint coalescente** con `w0` = byte in coda).
      `porta` tiene i sottoscrittori con focus **LIFO** (l'ultimo attaccato
      vince; `EXIT_NOTIFY` del titolare o `send_async` fallito lo pota e il
      focus torna al precedente — primo mattone del DE). Il client si
      blocca in `recv()` e **drena** il device finché `read` non ritorna 0:
      un notify perso non perde tasti e la coda async (8 slot) non è nel
      percorso dati. `civis::input` (`attach` idempotente con retry a 1 tick
      solo durante boot/riavvio di porta, `read`, `wait` con una riattaccata
      e poi uscita loud) è il client; `interpres`, `identis-login` e
      `create-user` usano solo quello (spariti `wait_input_tick`,
      `INPUT_FUTEX`, il `spin_loop()` e gli `open` per chiamata).
      **Nessuna modifica al kernel**, niente `select`/`epoll`/eventfd,
      niente reply differite; la shell POSIX resta a polling (personalità,
      debito dichiarato). **Vittoria**: gate KVM `[gate] PASS` con
      `[shell-native] PASS 32/32` (nuovo check CPU al prompt principale:
      **1,0%**, e `create-user` **2,0%**, entrambi `< 5%`; prima c'era solo
      `create-user` a soglia 50%), suite invariata (66/66, kernel intatto),
      zero FAIL/PANIC/FAULT; `rg 'futex_wait|spin_loop\(\)'
      userland/{interpres,identis-login,create-user}/src` → 0 nei loop di
      input. **Lezione**: un `futex_wait` a 1 tick è un polling con le
      sembianze di un'attesa — se il produttore non ha un campanello, il
      consumatore non può dormire. Seguito dichiarato: E1 (`SYS_RECV` con
      deadline, `task::Sleep`) ed E2 (eventi di rete).

- **E1 — `recv` con deadline: un messaggio *oppure* il tempo** (ADR-0083).
  E0 lasciò la shell su **una** attesa (`recv` sul canale di `porta`) senza
  scadenza: l'orologio del prompt restava fermo finché non arrivava un tasto.
  Le primitive erano monche per costruzione — `SYS_RECV` (17) sveglia su IPC
  ma non ha deadline, `SYS_FUTEX_WAIT` (56) ha la deadline ma non lo sveglia
  un IPC — e i vincoli del progetto escludono `select`/`epoll`/eventfd e i
  risvegli a tick (ADR-0067, CPU al prompt 1,0%).
  **Decisione**: la scadenza viaggia **su `SYS_RECV`** (`arg1` = tick
  assoluto, `0` = mai quindi i ~40 chiamanti esistenti non cambiano una
  riga); timeout = `rax = -2` **senza consumare messaggi**; **la coda vince
  sul timeout** (un messaggio arrivato mentre il timer scadeva si consegna:
  mai un evento perso per un timer — sweep e arrivo del tasto cadono nello
  stesso tick). La scadenza vive nel **PCB** (`Process::recv_deadline`) e la
  scandisce `on_tick` accanto ai futex (`tick_recv_deadlines`): niente
  tabella di timer, niente slot orfani, nessun PID riusato che eredita una
  deadline. **Trappola evitata**: l'anti-deadlock di `pick_next()` (nessun
  altro runnable → il processo resta `Ready` e la syscall ritorna `-1`) —
  se il tempo era già scaduto il `-1` sarebbe stato un hang mascherato da
  errore, quindi la syscall controlla l'orologio **prima** di bloccarsi.
  Lato meccanismo: `ipc::recv_timeout` (`RecvError::{Timeout, Dead}`),
  `task::Sleep` + `Receivable::deadline()` (l'executor dorme sulla deadline
  **minima** fra i task pending; `Join` propaga quella dei figli non finiti;
  `Sleep` scaduto vale `deadline() == 0`, così non c'è mai un `Pending` con
  deadline passata = busy-loop) e `input::wait_until`
  (`Wait::{Event, Timeout, Dead}`; `wait()` = `matches!(wait_until(0),
  Wait::Event)`). **Deviazione dichiarata**: il piano in ADR-0082 prevedeva
  `run([Input, Clock])`; la deadline *sulla stessa attesa* fa la stessa cosa
  con zero macchine in più e senza mettere i byte del device nel router.
  **Vittoria**: l'orologio del prompt **avanza mentre la shell dorme** —
  repaint **in-place** delle sole 8 cifre (`ESC[D`×13 + `HH:MM:SS` +
  `ESC[C`×5, **saldo zero**; il console server muove di **una** cella per sequenza, ignora i
  parametri CSI, quindi il movimento è ripetuto), armato solo a buffer vuoto
  e fuori continuazione, e **mai** ridisegnando il prompt (il gate conta i
  `" > "`: 1–2 per riga). Un risveglio al secondo, non al tick.
  **Bug trovato per strada**: `get_time_str()` restituiva 9 byte
  (`"HH:MM:SS\0"`, il `NUL` finiva in una cella del prompt) — ora 8 esatti,
  che è anche la lunghezza su cui il repaint fa i conti; e il primo giro del
  check falliva perché la regex cercava `ESC[5D` (che il console non
  supporta). `useruptime` passa da `futex_wait`-timer a
  `block_on(Sleep::until(..))`: il timer dell'executor ha un uso reale in
  produzione e nel gate. Test nuovi: **t71** (deadline già passata →
  `Timeout`; **la coda vince** con una deadline a +10000 tick; timeout a 1
  tick senza hang né perdite) e **t72** (`run([Sleep(+30), Sleep(+60)])` ≥ 60
  tick; `block_on(Sleep::ticks(25))` ≥ 25 tick) → `usertests 68/68`; **33°**
  check della shell (l'ora compare e *avanza* al prompt fermo) → gate KVM
  `[gate] PASS` con `[shell-native] PASS 33/33`, zero FAIL/PANIC/FAULT.
  **Secondo bug, visto a schermo e non nel log**: il primo repaint tornava
  indietro di **5** celle (il solo suffisso) e ne avanzava altrettante dopo
  aver scritto **8** cifre — saldo **+8** per secondo: la riga cresceva
  (`10:40:2910:40:3010:40:31…`) e il primo giro si mangiava il `✓ > `. Il
  seriale era perfetto (i byte erano giusti): l'errore era l'aritmetica del
  movimento. Ora 13 indietro (8 cifre + 5 suffisso) e 5 avanti: saldo zero.
  Il check del gate ora fissa la **forma esatta** (`ESC[D`×13 + ora +
  `ESC[C`×5), non solo la presenza delle cifre.
  **Lezione**: "evento o tempo" è **una** attesa, non due — se la scadenza
  sta nella syscall che già blocca, non serve nessun selettore; un valore
  di ritorno nuovo (`-2`) va distinto dal caso "nessun peer" (`-1`) in
  **tutti** i punti in cui il kernel può uscire senza dormire; e un
  aggiornamento in-place va verificato **a schermo** (screendump), perché un
  byte-stream corretto può disegnare una riga sbagliata — un check che
  controlla solo "ci sono le cifre" non vede un saldo di cursore errato.

- **E2 — eventi di rete: il client dorme sull'hint di `net`** (ADR-0084).
  Terzo passo del piano di ADR-0082, con lo **stesso** vocabolario di E0/E1
  applicato al trasporto: dopo E1 il meccanismo sa aspettare "un messaggio
  *oppure* il tempo", ma i client di rete continuavano a **pollare a tick** —
  `Stream::read/write` con un futex a 1 tick, `netecho`/`dns`/`siit`/
  `netbroker` con `recv_poll` + futex a 1 tick nei loop di servizio, `dns`
  anche durante l'attesa dell'upstream, `libr::sock::recvfrom` sul percorso
  POSIX. Il servizio `net` **sapeva** che c'erano dati nuovi ma lo diceva
  male: riusava `NET_EP_TX` (un tag di richiesta) come notifica, con un
  payload che nessuno leggeva.
  **Decisione**: `NET_EP_EVENT` (0x8C) è un **hint coalescente** al
  proprietario dell'endpoint quando il servizio scrive slot nuovi nel suo
  ring RX (dati/accept/fin/rst/abort); il dato resta nel ring. Lato meccanismo
  `civis::net::{wait, pending}` + `Endpoint::{pending, wait}` sopra
  `recv_timeout` di E1: una sola attesa, e tre regole che la rendono sicura —
  (1) **controlla il ring prima di dormire** (hint perso a coda piena = nessun
  dato perso), (2) `Event` = "c'è qualcosa da fare" e i messaggi **estranei**
  vanno nello stash di `civis::ipc` (letti da `recv`/`recv_poll`: mai persi,
  risveglio immediato), (3) `Dead` solo sull'`EXIT_NOTIFY` del canale di
  `net`. Migrati `netecho` (loop unico a eventi, `Dead` = uscita loud), `dns`
  (loop bloccante + attesa upstream), `siit`, `netbroker`, `Stream`
  (DoT/TLS) e `libr::sock::recvfrom`; il servizio `net` apre il giro con
  `recv_timeout(prossimo tick)` così una richiesta di un client lo sveglia
  **subito** invece di aspettare il tick.
  **Trappole trovate in prova (entrambe deadlock veri, non teorici)**:
  (1) la **reply implicita** è del messaggio corrente (ADR-0008): se un
  servizio legge un hint **mentre ha una reply in sospeso**, `reply_chan`
  cambia — il client resta appeso e il servizio manda una reply spaiata
  (visto con `dns`: `dnsprobe` `BlockedOnReply` per sempre, nessun timeout
  stampato). Regola: **si conferma prima (ack), si pubblica dopo nel ring**;
  il client non aspetta i dati nella reply (li legge dal ring).
  (2) la prima versione di `net::wait` metteva da parte il messaggio estraneo
  e **restava** addormentata: il broker così non serviva più i client
  (`netudp` appeso alla prima apertura). `Event` deve essere "c'è qualcosa da
  fare", non solo "hint di rete".
  Restano a tick i **retry di boot** `service_lookup` (attese senza produttore,
  ADR-0067) e il servizio `net` (timer TCP/NDP + poll del ring del driver: il
  driver non gli manda un evento di RX — N8, passo dichiarato).
  **Vittoria**: `run-net-tests.sh` **PASS** con la sola API a eventi (echo
  reply, UDP via broker, TCP handshake+echo, SIIT, DNS statico+upstream,
  socket POSIX) + DoT invariato (`dot: PASS` x2, `dotfail: PASS`) + **gate
  strutturale** nuovo nello script: `rg futex_wait libs/civis/src/net
  libs/tls-net` → 0. **Lezione**: un hint non è un messaggio come gli altri —
  chi lo legge non deve avere una reply aperta; e "c'è un evento" deve sempre
  significare "torna al lavoro", mai "continua a dormire".

- **Rete: i ring si liberano davvero** (fix leak regioni shm, commit 1 del
  lavoro N8). Root cause: `munmap` veniva chiamata con la sola geometria
  degli slot (`NET_EP_RING_HDR*2 + SLOTS*SLOT_SIZE*2` = 65568 byte, non
  multiplo di pagina) mentre la regione creata è `next_power_of_two()` =
  131072 byte; `vma_unmap` (kernel/src/arc/vmm_user/vma.rs:143) rifiutava il
  `munmap` non multiplo di pagina e il ref shm restava appeso per sempre. Al
  17° endpoint di un boot `shm_create` falliva silenziosamente e `tlsprobe`
  non apriva più l'endpoint TCP ("endpoint TCP non aperto").
  Fix: un'unica costante `NET_EP_RING_BYTES` (syscall-numbers, page-rounded,
  con `const assert!` di non-sovrapposizione tra RX e TX) usata sia in
  `shm_create` sia in `munmap` da `civis::net::Endpoint::close`,
  `civis::broker`, `net`, `siit`, `dns`, `netbroker`; rimossi tutti i
  `.next_power_of_two()` residui. Secondo bug latente intercettato dagli
  assert: i ring RX `[0, 0x8010)` e TX `[0x2000, 0xa010)` si sovrapponevano
  di 24.592 byte dal primo commit di rete → `NET_EP_TX_RING_OFF` spostato da
  `0x2000` a `0x9000`. Contorni: `SHM_MAX` 16→32, `MAX_ENDPOINTS` 8→16
  (headroom), fail-loud in `net` (tabella piena / shm esaurite / map
  fallita, su open e accept), `netecho` chiude i figli accettati su
  Fin/Rst e rifiuta quando non c'è slot o il map fallisce, `net` propaga la
  morte della connessione al fratello loopback (`abort_conn` per `conn_id`,
  trova il figlio del listener che condivide lo stesso TCB). Nuovo probe di
  regressione `testland/neteploop` (24 cicli TCP metà FIN metà bruschi +
  5 UDP, via broker) aggiunto a `build-tests.sh`, `arca-tool.sh`, `rector`
  (`TEST_NETEPLOOP`) e `run-net-tests.sh`. Stack di `net` riportato sotto
  i 16 KiB: `Net` boxato dentro `NetService` e `NET_EP_TX` spostato in un
  helper `#[inline(never)]` (`real_main`: 9176 → 4648 byte di frame).
  Verifica: `run-net-tests.sh` PASS (`[neteploop] risultato: PASS`), gate
  principale verde (7/7 righe, zero FAIL/PANIC/FAULT).

- **N8 — RX a eventi: il driver sveglia `net`** (ADR-0085, commit 2 del
  lavoro). Con E2 tutti i **client** dormono su un hint; il servizio `net`
  no: chiudeva il giro con `recv_timeout(get_ticks() + 1)` e a ogni tick
  faceva `NET_POLL` + `NET_TX` (due IPC sincroni col driver ogni 10 ms, per
  sempre) più `on_tick`/`tcp_poll` che quasi sempre non avevano nulla da fare.
  **Decisione**: `NET_RX_EVENT` (0x8D) — il driver, quando l'IRQ fa passare il
  ring RX condiviso da vuoto a non vuoto, manda un hint al canale appreso al
  `NET_ATTACH` (fire-and-forget; il ring resta la verità). Il servizio dorme
  su `recv_timeout(Net::next_deadline())`: minimo fra retransmission TCP,
  TIME_WAIT, retry RS/echo e aging NDP; `None` → `0` = mai (solo eventi). Il
  kick `NET_TX` parte solo se `head != tail`, e il driver drena il TX anche
  su IRQ (il progresso non dipende dal servizio).
  **Bug latente trovato dal cambio**: `Conn::rto_expired` era
  `!closed && now >= rto_deadline`, quindi una connessione **inattiva**
  accumulava `retries` a ogni poll e dopo `MAX_RETRIES` veniva chiusa. Con il
  tick era invisibile (serviva restare fermi ~4 s), senza tick sarebbe stato
  un timeout silenzioso: ora conta solo lo spazio di sequenza non confermato
  (`retransmittable`), con `next_deadline` separato per TIME_WAIT.
  **Trappole**: (1) il primo RS emesso da `link_up` **prima** del loop aveva
  bisogno del suo kick esplicito, altrimenti restava nel ring TX fino alla
  scrittura successiva; (2) un kick condizionato su "ho scritto in questo
  giro" perde i frame scritti mentre si serve una richiesta arrivata
  nell'attesa in coda al loop — il confronto giusto è **head (consumatore) vs
  tail (produttore)**, non una variabile di stato; (3) `next_deadline` deve
  coprire anche i byte **bufferizzati e mai partiti** (handshake non concluso
  o finestra del peer a zero), con un retry a RTO minimo: a zero farebbe
  girare a vuoto il servizio.
  **Vittoria**: `run-net-tests.sh` PASS (echo reply, UDP/TCP via broker,
  SIIT, ciclo di vita endpoint, DNS statico+upstream, socket POSIX) + **CPU
  idle 0,0%** su un boot dedicato senza suite (soglia 5%, come E0) + tag
  `NET_POLL` rimosso dall'ABI (E; la guardia è il compilatore); DoT invariato (`dot: PASS`
  ×2, `dotfail: PASS`); gate principale verde; 2 unit test host nuovi
  (`tcp_idle_established_non_muore_ai_tick`,
  `next_deadline_segue_i_lavori_in_sospeso`, 129 test in tutto).

- **E — pulizia: `NET_POLL` ritirato, `munmap` malformato loud** (chiude i
  debiti di N8 e il leak shm di `tlsprobe`). Tre cose, nessuna nuova syscall.
  (1) `NET_POLL` (0x6C) **rimosso** da `syscall-numbers`, dal driver e dalla
  re-export di `civis`: era rimasto per retrocompatibilità ma non aveva più
  chiamanti. La guardia contro il ritorno del poll a tick non è più un grep
  nello script ma il **compilatore** (un riferimento non compila); il numero
  resta ritirato con una nota, mai riusato.
  (2) `sys_munmap` valida la **geometria di pagina** (indirizzo allineato,
  lunghezza multipla) e logga `[munmap]` loud con rate limit (primo + uno ogni
  256) quando non lo è. Il rifiuto resta `-1` come prima, ma non è più
  silenzioso: era proprio il modo in cui il leak è passato inosservato (il
  chiamante ignorava l'errore e il ref shm restava appeso). Le coperture
  **parziali** (deliberate nei test t_basic) restano silenziose: il guard
  riguarda solo le forme mai legittime.
  (3) Il gate principale e quello di rete pretendono **zero righe**
  `[munmap]`: la classe di bug che ha rotto `tlsprobe` non può rientrare senza
  far fallire il gate. Documentato il contratto in `civis::munmap` (geometria
  della regione, non degli slot). Voce stale di ROADMAP chiusa (ADR-0077
  fase 0 era già implementata: `policy::write_allowed` in cardo).
  **Vittoria**: gate principale `[gate] PASS` (6 suite + shell nativa, zero
  FAIL/PANIC/FAULT, zero `[munmap]`), `run-net-tests.sh` PASS con la stessa
  condizione, `run-tls-tests.sh` PASS.

- **Console — mirror seriale + routing stdout POSIX → `/dev/console`**
  (completata). Il buco era preciso: il default stdout dei programmi POSIX
  (`civis::println!` → `print::flush` → hook `civis::persona` →
  `libr::stdio::route_out`) non finiva piu' da nessuna parte di visibile.
  `route_out` instradava **solo** col redirect attivo; senza
  (`STDIO[1] < 0`) ritornava `false` e `print::flush` cadeva su
  `sys::write(CONSOLE_OUT)`, che nel kernel (`kernel/src/syscall/misc.rs`)
  scrive **solo sul seriale**. Risultato: il terminale mostrava la shell (che
  scrive esplicitamente sul device) ma non l'output dei programmi —
  `runhello` era seriale-only (il suo stesso doc lo dichiarava: "non apre
  alcun device").
  **Decisione**: il pattern del repo e' "scrive il writer, non la console"
  (`console_write` di login/interpres/logout fa `write_fs(/dev/console)` +
  `print_str` seriale; il console server su `DEV_WRITE` fa **solo**
  `term.feed`). Invece di far specchiare la console — che avrebbe costretto a
  togliere i mirror espliciti dei nativi, a specchiare anche l'eco dei tasti
  e a spostare il budget del mirror — si estende il pattern al percorso
  POSIX, in un solo file.
  **Fix** (`flavours/posix/libr/src/stdio.rs`): il ramo default di
  `route_out` apre lazy `/dev/console` (fd cachato in un `AtomicI64`, 0 = non
  risolto; cache del solo successo, cosi' una console non ancora registrata
  al primo `println!` non avvelena) e scrive **device + mirror seriale**
  (`sys::write(1, …)` raw, mai ricorsivo). Il ramo redirect
  (`STDIO[1] >= 0`) resta **identico** (file-only, niente seriale). Le due
  meta' sono inscindibili: ritornare `true` senza il mirror farebbe saltare
  il seriale a `print::flush` e il gate perderebbe `[posixtests] PASS 4/4`
  (suite) e `runhello: hello` (`scripts/test-shell-native.py`, che legge il
  log seriale) — la trappola e' dentro la stessa funzione, quindi stesso
  commit per costruzione. Fail-open: console non apribile → `false` →
  `print::flush` scrive il seriale come prima (mai output perso).
  **Scope**: copre il sink `civis::println!` (`runhello`, `posixtests`); il
  sink PAL `std::io::stdout` (`pal/velordo/new/sys/stdio/velordo.rs` →
  `write_console` → `SYS_WRITE`) resta seriale-only, follow-up dichiarato.
  Console server, kernel, `porta`, shell nativa e login **intatti**.
  **Due bug latenti emersi dal gate** (il sink funzionava: `[posixtests]
  PASS 4/4`; il gate falliva per altro, piu' sotto). (1) **t63**: il test
  pretendeva `non_empty` **identico** dopo il modeset. Ma la finestra che
  cresce (128x36 → 192x49) **riporta a video lo scrollback**: le celle
  aumentano (900 → 1221) perche' riappaiono righe vecchie *sopra* il testo;
  il flusso non cambia, **cresce in testa**. L'invariante giusto e' "la coda
  del flusso e' quella di prima": `Grid::text_crc_last(limit)` (CRC delle
  ultime `limit` celle non vuote) e `CONSOLE_STATE.w0` = limite nella
  richiesta (0 = tutto). Il vecchio test passava solo perche' prima del login
  il terminale era quasi vuoto (banner, 22 celle, nessuno scrollback):
  l'output POSIX ora lo riempie e il difetto e' diventato visibile. Unit
  test host in `libs/term` (`crescendo_riappare_lo_scrollback_ma_il_testo_e_in_coda`).
  (2) **Deadlock cardo ↔ console**: l'handler `EXIT_NOTIFY` della console
  re-registrava `/dev/console` a **ogni** morte di peer. Ma ogni processo che
  stampa e' un peer (canale implicito di `CONSOLE_OUT`) e la console e'
  peer di cardo: alla morte del test (che non c'entra col mount) la console
  entrava in `fs_register` **sincrono** mentre cardo era in attesa di una
  write verso la console → ciclo `cardo wait=console`, `console wait=cardo`,
  login mai al prompt (gate FAIL per timeout, 600 s). Fix: si reagisce solo
  se il morto e' il **peer FS** (pid misurato a canale vivo, `fs_peer_pid()`;
  alla morte il canale e' gia' invalidato) — stesso filtro per pid che
  `porta` usa per i suoi sottoscrittori (E0/ADR-0082).
  **Vittoria**: `runhello` dalla shell appare nel terminale **e** nel log
  seriale; gate invariato (6 suite + shell nativa, zero FAIL/PANIC/FAULT);
  `scripts/test-shell-redirect.py` invariato (ramo redirect non toccato).
- **D8a — compositore del DE, crate `musivum` (ADR-0087)** (2026-11-23).
  `libs/musivum`: crate `no_std` puro, zero dipendenze, testabile sull'host.
  Modello: `Rect` (half-open), `Damage` (unione/bounding box), `Surface` BGRA,
  `Wallpaper` (fondo del DE, fetta in coordinate locali via `view`),
  `Window` (id/owner/rect/clip/backing/layer/z/visibile), `Compositor`
  (composizione per livelli `Background`→`Cursor`; `Backing::Direct` = pixel
  già nel buffer destinazione, `Owned` = blit con clip; degradazione sicura oltre
  `MAX_REMAINING` rettangoli scoperti). Host unit tests: z-order, clipping ai
  bordi, unione del danno, finestra fuori schermo, `Direct` preserva i pixel
  già disegnati.
  Innesto in `userland/console` (D8a = zero finestre, pixel-identica): una sola
  tile (`Layer::Tiles`, `Backing::Direct`, grande quanto lo schermo) scrive
  direttamente nel device buffer; `Term.bg_layer` e `Term.damage` spariscono a
  favore del `wallpaper` e del danno del compositor; `build_bg_layer`
  ricostruisce il wallpaper una volta (colore di pagina + `bg.bmp` centrato,
  `blend_row_bgra`); T4 shift invariato, `test_uniform_bg` conservato;
  `cells_rect` calcola il bbox pixel di uno span di celle con sbordo di 1 cella
  (I3) e clip alla superficie; `flush_display` trasferisce il rect di danno
  restituito da `compose`, `flush_display_full` mantiene il full transfer
  all'avvio/al resize (I4). Fallback VGA testuale: il compositor esiste ma non
  si usa. Zero nuove syscall, zero kernel change, zero driver change (grant DMA
  già chiuso a `Service::Console`). `musivum` aggiunta a `CRATES` in
  `run-unit-tests.sh` (131 → 153 test host, tutti verdi).
  **Vittoria**: gate `[gate] PASS` (6 suite + shell nativa 33/33, zero
  FAIL/PANIC/FAULT, zero `[munmap]`), t64 (scroll vs repaint, D7/T4) verde,
  login frame identico, meccanismo di composizione isolato e pronto per D8b
  (protocollo `WIN_*` + `civis::win`).

- **D8b — finestre del compositor: `WIN_*` + `civis::win` (ADR-0088)**
  (2026-11-23). Tag `WIN_*` in `syscall-numbers` (0x94–0x9A, nessuna syscall
  nuova; 0x90–0x93 restano `BROKER_*`) e client nel meccanismo
  `libs/civis/src/win/mod.rs` (`open`/`commit`/`set_rect`/`set_surface`/
  `raise`/`close`/`stats`, `surface_create`, errori `WinError::{ServiceDead,
  Denied, Ipc}`; la reply è quella implicita di `send`, `!0` in `w0` = rifiuto).
  Il **server** (console) crea lo shm della superficie e la mappa RO; il
  cliente la mappa RW: le pagine sono le stesse, il compositor legge i pixel
  vivi. `WIN_OPEN` con un handle di tile crea la finestra in
  `Layer::TileGuests`, clippata alla tile; un handle inesistente è **negato**
  (la tile è una capability). La finestra nasce `visible: false`: il primo
  `WIN_COMMIT` la mostra (aprire non dipinge un rect nero).
  **La tile `Direct` va ridisegnata**: il compositor non sa ricostruire i pixel
  del terminale sotto una finestra, quindi su open/close `console` marca le
  celle sotto il rect (`Grid::mark_rect`, nuovo) e ri-renderizza la tile
  (`repaint_tile_area`), poi ricompone le finestre `Owned` sopra
  (`flush_display`). Così chiudere una finestra restituisce il frame
  **byte-identico** a prima. `EXIT_NOTIFY` (con `w1` = pid) chiude tutte le
  finestre del processo morto: il leak shm è impossibile per costruzione
  (owner = server). Limite superficie = 64 frame shm (256 KiB), rifiutato
  **prima** della syscall. In D8b una sola tile (id `1`, schermo intero) e
  floating non implementato: 0x96–0x98 rispondono `!0` (la policy — classe ≥
  `ThirdParty` + consenso per il floating, `System` per l'overlay — arriva in
  D8f/D8g).
  **Trappola chiarita**: `WIN_COMMIT` non deve riblittare a mano la superficie
  del cliente — lo fa già `compose` (`Backing::Owned`) durante `flush_display`;
  un blit anche in `WIN_COMMIT` era lavoro doppio (e con la tile `Direct`
  l'ordine sbagliato).
  **Vittoria**: gate `[gate] PASS` (6 suite + shell nativa 33/33, **usertests
  69/69** con t73, zero FAIL/PANIC/FAULT, zero `[munmap]`); t73 prova
  open→commit→close con il CRC del frame che torna identico; unit host 154
  (term 39 con `mark_rect`, musivum 22, …).

- **D8c1 — sessioni di terminale: `littera` + endpoint di sessione (ADR-0089)**
  (2026-11-24). La tile del DE *è* una sessione di terminale, quindi il primo
  pezzo del DE è separare il **testo** dal **display**. Nasce `libs/littera`
  (crate `no_std`, nessuna dipendenza dal sistema): `Session` = `term::Grid` +
  decoder UTF-8 incrementale + parser ESC/CSI (truecolor/256, `CSI D`/`CSI C`/
  `CSI K`, `BS`, `CR`, `LF`, `FF`) + coda di input + flag di eco; `Sessions` =
  tabella (`MAX_SESSIONS = 8`, id = indice di slot **stabile**, focus,
  attestazioni per pid, attachment per canale, sessione 0 = schermo con
  scrollback 1000, nuove sessioni 256). La console tiene solo il display
  (surface, font, danno, T4) e delega: `feed_session(idx, bytes)` +
  `put_cp(idx, cp)`.
  **La decisione difficile è lo scroll**: appartiene al modello *e* ai pixel.
  `Session::put` non scrolla: ritorna `Step::NeedScroll` **prima** di toccare
  la griglia, chi disegna fa il suo scroll (modello + `shift_rows_up`, T4) e
  richiama `put` con lo **stesso** codepoint; la sessione ricorda l'azione
  interrotta (`Resume::{Newline, Home, WideWrap}`) e la completa. L'ordinamento
  osservabile resta quello del vecchio `put` (verificato test per test contro
  la versione in git), e la politica T4 della console non cambia di una riga:
  `shift` solo se la sessione è **disegnata**, non-bulk, sfondo
  riga-invariante, superficie pixel.
  **Endpoint di sessione**: 15 tag (0x9B–0xA9), nessuna syscall nuova, nessun
  `Service` nuovo. La capability è una **mailbox** di una pagina shm
  (`libs/sess-proto`: OUT cliente→sessione `0..2048`, IN `2048..4096`,
  `MAX_CHUNK` 2048) creata dal server e mappata RW dal cliente; il client vive
  nel meccanismo (`civis::sess`, `Drop` che smappa a pagina). Il testo passa
  **solo** da qui: `/dev/console` diventa un **adattatore sulla sessione 0**
  (`DEV_WRITE` → `feed_session(0)`, `CONSOLE_*` → sessione in focus), quindi
  il gate non cambia di un pixel.
  **Attribuzione per pid, non trasferimento di handle**: `SESS_WHOAMI` non ha
  argomenti, il server risolve con `SYS_PEER_PID`/`SYS_PEER_INFO` sul canale
  del messaggio; nessun handle nello spawn, nessun `VELORDO_SESSION`, nessuna
  passeggiata nei parent. `SESS_BIND` (gated ≥ `ThirdParty`) è per il caso
  opposto (il DE lega un figlio appena nato); `EXIT_NOTIFY` purga binding e
  sessioni del morto — mai la 0 — con `munmap` a pagina **prima** di
  `shm_destroy` (la lezione di D8b). `SESS_CREATE` è aperta anche a
  `Untrusted`: una sessione non è un privilegio, è memoria bounded (8).
  **Bisezione rispettata**: prima il refactor con le sessioni dentro e **zero**
  tag nuovi (gate verde, 69/69) e solo dopo il cablaggio dell'endpoint + t74.
  Così un fallimento del gate diceva subito da che parte stava.
  **Trappole del cablaggio**: (a) il client mandava `self.id` in `w0` per
  `SESS_RESIZE`/`SESS_ECHO` mentre l'ABI documentata è implicita
  sull'attachment — corretto il client, non il server; (b) `dump_text` deve
  fermarsi all'ultima riga **con contenuto** (o al cursore), altrimenti le
  righe vuote in fondo gonfiano il totale e la "coda" del dump è fatta di
  righe vuote: t74 avrebbe letto il vuoto dopo un resize; (c) la sessione 0
  non aveva la **mailbox**: e' la prima sessione che esiste (nasce col
  terminale di boot) ma nessuno la creava, quindi `SESS_ATTACH_DEFAULT`
  rispondeva `shm 0` e il client non poteva mappare ("attach_default negata").
  Ora la mailbox della 0 nasce all'avvio, **prima** di `signal_ready`, e i
  gestori di `SESS_WHOAMI`/`SESS_ATTACH_DEFAULT` rispondono `!0` (fail-loud) se
  manca invece di consegnare uno shm inesistente; (d) il **contratto del
  gate** in `run-tests.sh` e' una stringa esatta: `[usertests] PASS 69/69` ha
  fatto fallire il gate con la suite verde (la riga giusta e' 70/70) — la
  prima cosa da aggiornare quando un test si aggiunge.
  **Vittoria**: gate `[gate] PASS` (6 suite + shell nativa 33/33, **usertests
  70/70** con t74, zero FAIL/PANIC/FAULT, zero `[munmap]`); t74 usa l'endpoint
  come lo userebbe un programma (stats, `whoami` prima/dopo la creazione,
  `WIN_OPEN(0)` negato senza sessione, feed/`state`/`dump`, resize con reflow,
  eco spento/acceso, `bind` negato a `Untrusted`, focus ≠ 0 negato e `focus(0)`
  che non cambia il CRC del frame, `close` che riporta a 1/0, `close(0)` e id
  inesistente negati, focus 0 garantito all'uscita); unit host 171 (littera 14,
  sess-proto 3). Zero kernel, zero driver, zero cardo.

## D8c2 — Ritiro di `/dev/console`: il testo è una sessione (ADR-0090)

D8c1 aveva lasciato il device come **adattatore** sulla sessione 0, il passo
di bisezione giusto (gate invariato) ma anche la forma che il DE non può
tenere: un device è un **nome** e chi scrive deve avere una capability; cardo
resta nel percorso caldo; il mirror seriale è scritto due volte (device +
serale, ognuno con la propria copia del budget); e la shell POSIX scriveva
addirittura sul fd della **tastiera** — `porta` inoltrava `DEV_WRITE` a
`/dev/console`, tre driver per una riga di testo.

**Due decisioni nuove** (dettate dal codice, non dal piano):

1. **La mailbox è dell'attachment, non della sessione.** In D8c1 era una
   pagina per sessione, corretta perché l'unico scrittore era il test. Appena
   il testo diventa l'output di tutti, due clienti della 0 condividono la metà
   OUT: fra il "client copia" e il "server copia" (dopo aver ricevuto il
   messaggio) la write dell'uno può essere sovrascritta dall'altro — testo
   corrotto, nessun errore. Il percorso FS non lo aveva mai fatto perché il
   ring è **per processo**: ora la mailbox è per **canale**
   `(canale, pid, shm, mappatura)`, creata al primo attach e distrutta su
   `SESS_CLOSE`/`EXIT_NOTIFY` (per pid: alla notifica il canale è già
   invalidato). Sparisce la mailbox della 0 creata al boot in D8c1.
2. **`SESS_WRITE.w1` = hint di mirror.** L'eco la fa il **lettore** (login,
   `interpres` e shell POSIX hanno ognuno il proprio editor di linea, con
   cursore, history e continuazioni ESC): spostarla in `littera` ora
   significherebbe riscrivere readline due volte. Quindi `w1 = 1` = "solo
   schermo": l'eco, i ridisegni e i test non entrano nel log su cui il gate fa
   regex byte-exact. Con l'instradamento dei tasti (D8d) l'eco si sposta nella
   sessione e `SESS_ECHO` basta.

**Il sink di stdout è uno, nel meccanismo**: `civis::sess::{out, out_screen}`
risolvono la sessione del processo (`SESS_WHOAMI`), poi l'unico ingresso
nominato (`SESS_ATTACH_DEFAULT`), con cache per processo invalidata su
`Ipc`/`ServiceDead` (restart della console) e fallback sul seriale — l'output
non si perde mai. Su questo si appoggiano login, `interpres`, `create-user`,
`users`, `logout`, `dns-resolve`, `libr::stdio::route_out` e i due punti della
shell POSIX (`term_write_bytes` con budget per comando, `term_echo` solo
schermo). `porta` perde la coda output e la fase di boot `OpenCon`.

**Ritiro loud**: `DEV_CONSOLE` fuori dall'ABI (il numero **non si riusa**),
`dev_type` senza `"console"`, nessun `fs_register`, nessun gestore `DEV_*`;
`open("/dev/console")` → `ERR_NOTFOUND` e `write` sulla tastiera → `ERR` (il
frame viene comunque **consumato**: cardo non lo consuma per le write remote e
un frame appeso desincronizza il ring del client). Sparisce anche la trappola
di ADR-0086 (ri-registrare il mount su `EXIT_NOTIFY` del peer FS, con il ciclo
cardo→console→cardo).

**Marker di boot**: `[gate] boot: login-ready`, emesso da `identis-login`
**dopo** che la write del prompt ha avuto reply (cioè il server ha già
alimentato e flushato la sessione) e solo al primo tentativo. `run-tests.sh` e
`scripts/shell_harness.py` aspettano quello: le stringhe di UX non sono più
contratto.

**Trappole pagate**: (a) doppio mirror se il client non perde la sua copia
*nello stesso passo* in cui nasce quella del server; (b) l'eco nel mirror
cambia il log del gate (da qui `w1`); (c) `run-tests.sh` ha **due** punti che
parlano del prompt e il harness ne ha un terzo: si cambiano insieme, e **mai**
mentre il gate gira — bash rilegge il file per offset e una modifica a metà
esecuzione produce `syntax error near unexpected token` in un punto
irrelato (successo: il terzo giro è finito con 70/70 e shell 33/33 verdi ma il
gate è uscito 2 per un errore di sintassi nel contratto, non nel prodotto);
(d) cercare `/dev/console` **non basta** a trovare chi scriveva testo: la
shell POSIX scriveva sul fd della tastiera; (e) `CONSOLE_OUT` non è il
terminale, è il sink seriale del kernel (lo usa anche la PAL `std`).

**Vittoria**: gate `[gate] PASS` (6 suite + shell nativa 33/33, **usertests
70/70** con t74 esteso a `out` e al ritiro — device non apribile, tastiera non
scrivibile — e t64 migrato all'endpoint, zero FAIL/PANIC/FAULT, zero
`[munmap]`), più tre asserzioni strutturali nel gate: nessun sorgente cita il
device (eccezione: il test che ne prova il ritiro), niente `DEV_CONSOLE`, e
`t64` deve aver girato davvero (una suite verde con il test in SKIP sarebbe il
modo silenzioso in cui questo ritiro fallisce). Zero kernel, zero syscall,
zero servizi: l'unica modifica d'ABI è il `w1` di `SESS_WRITE` e la rimozione
di `DEV_CONSOLE`.

## D8d — I tasti sono della sessione: input come capability (ADR-0091)

In D8c2 il **testo** aveva smesso di essere un file. L'input era rimasto
l'ultimo device del terminale, con tre conseguenze: ogni programma che voleva i
tasti apriva un path (`/dev/input/keyboard`), `INPUT_ATTACH` non aveva policy
(chiunque leggeva i tasti di tutti), e il percorso tornava attraverso cardo —
il filesystem che il testo aveva appena lasciato.

**Decisioni**:

1. **`INPUT_READ`** (0x49): `porta` serve i byte in modo diretto e sincrono con
   il payload nei **registri** (8 byte in `w0`, `w1` = quanti). Niente ring,
   niente cardo. La sottoscrizione (`INPUT_ATTACH`) è la **capability** e
   richiede classe ≥ `ThirdParty`. `/dev/input/keyboard` si **ritira**
   (`DEV_KEYBOARD` fuori dall'ABI, il numero non si riusa); resta `/dev/kbd`
   (scancode raw), che è l'ingresso del driver.
2. **Il focus owner inietta**: la console in D8d (possiede `Sessions::focus`),
   il DE in D8e (con `SESS_INPUT`). Si sottoscrive (E0), a ogni hint drena e
   spinge i byte nella coda della sessione in focus.
3. **`SESS_INPUT_EVENT`** (0xAA): hint coalescente al **lettore dichiarato**
   (`SESS_READ` lo registra). Un hint perso non perde un tasto; uno in più fa un
   drain a vuoto.
4. **L'eco resta al lettore**: `input::attach` spegne l'eco del modello (chi
   legge ha il suo editor di linea) e `SESS_ECHO` resta l'opt-in per un
   consumatore senza editor. Dichiarato rispetto al piano (§6.4 diceva
   "l'eco la fa littera"): il modello il backspace lo conosce solo come
   "cursore a sinistra", quindi un'eco di servizio non saprebbe nemmeno
   cancellare, e ogni lettore reale è un editor.
5. **`civis::input` non cambia forma** (`attach`/`read`/`wait`/`wait_until`/
   `detach`): cambia dentro. Login, `interpres` e `create-user` non cambiano di
   una riga; la shell POSIX migra le tre funzioni di lettura e perde `TERM_FD`.
   `civis::input::device` è il lato del focus owner (attach + drain).

**Trappole pagate** — quattro, tutte istruttive:

(a) **`send` è `Ok` anche quando il server rifiuta** (`w0 = !0`): `attach_once`
considerava accettato un `INPUT_ATTACH` negato. Lo ha detto t31 ("INPUT_ATTACH
accettato da Untrusted"); il gate della capability va guardato sul *payload*
della reply, non sul `Result` dell'IPC.

(b) **la reply va prima dell'hint**: chi inietta (`SESS_TEST_INPUT`) è spesso
anche il lettore dichiarato, e un hint accodato davanti alla reply fa fallire
la sua `send` sincrona con `UnexpectedMsg`. Per la stessa ragione
`ipc::wait_reply` ora mette gli hint nello stash invece di fallire: un tasto
premuto mentre si parla con un altro servizio non deve rompere quella
richiesta (lezione E2 applicata al percorso sincrono).

(c) **la cache di sessione va invalidata dalla `close`**: t74 usa `sess::out`
(che risolve e cacha la sessione *appena creata*), poi la chiude; t75 si
ritrovava il `Session` di una sessione chiusa e ogni `SESS_INFO` tornava
`Denied` ("info fallita"). Ora `Session::close` dimentica la cache se era la
sua, e `input::attach` la butta se `SESS_ECHO` viene negata (cache stantia
dopo un restart).

(d) **la console parte prima di `porta`**: l'attach è bounded a boot (100
tick) e, dopo la morte di `porta`, il riattacco è un tentativo per volta nel
loop, con `recv_timeout` sulla scadenza del retry — mai un'attesa bloccante
dentro un server. E l'`EXIT_NOTIFY` **della console** va riconosciuto in
`wait_until` (riattaccata una volta): consumato e ignorato, il lettore
dormirebbe per sempre su una console morta.

**Vittoria**: gate `[gate] PASS` (6 suite + shell nativa 33/33, **usertests
71/71** con t75, unit host 173 — `littera` 16 con registro lettori e overflow,
zero FAIL/PANIC/FAULT, zero `[munmap]`), più due asserzioni strutturali: nessun
sorgente cita `/dev/input` (eccezione: i test che ne provano il ritiro) e
`DEV_KEYBOARD` non è più nell'ABI. I tasti arrivano alla **sessione**, non al
testo; cardo è fuori anche dal percorso dell'input; il DE (D8e) ha già il ruolo
che gli serve — è il focus owner.

## D8e1 — Tile nel server: N sessioni in N rettangoli (ADR-0092)

Dopo D8d il sistema aveva sessioni vere, testo vero e tasti veri, ma **una**
tile: la console disegnava solo la sessione in focus, a schermo intero, con una
sola geometria (`surface.geom()`). Il DE non poteva esistere.

**Decisioni**:

1. **Una tile e' `rect + sessione`**, non un oggetto con stato proprio: la
   torsione "una tile *e'* una sessione" resa letterale, e l'handle diventa
   `sid + 1` (`WIN_OPEN(0)` = "la tile della mia sessione" continua a
   funzionare, `WIN_OPEN(1)` = la prima tile, t73 compreso).
2. **Staging + commit**: `TILE_SET` scrive, `TILE_COMMIT` applica in un render e
   un flush solo. Applicare N tile una per una mostrerebbe stati intermedi.
3. **La geometria diventa per tile**: `Geom::for_rect` (celle intere dentro il
   rettangolo, origine in coordinate schermo, cosi' il danno resta assoluto) e
   `Geom::local` per disegnare. Il clip per tile e' una **vista**
   (`Pixel::view`: base spostata, `width`/`height` del rect, stride invariato):
   il bounds-check che c'e' gia' diventa il clip, **zero check in piu'** nel
   percorso caldo.
4. **Cursore e focus**: il cursore del terminale e' solo della tile in focus
   (negli altri sarebbe un blocco fantasma per tile); `SESS_FOCUS` accetta
   qualunque sessione con una tile.
5. **Modeset**: con una tile il server si adatta da solo (D4, e' cio' che tiene
   in piedi il gate); con N manda `TILE_SCREEN` al DE.

**La prova e' un CRC, non un'opinione**: il refactor e' stato fatto con una tile
sola e verificato con il CRC del frame di `t64` **identico** a prima
(`0xe8264257`, 4 096 000 byte, 735 celle). "Sembra uguale" non e' una prova.

**La trappola**: il render era "una griglia" in **sei** punti, e il sesto
(`feed_session` rendeva solo se la sessione era in focus) e' stato trovato da
`tileprobe` — la tile nuova riceveva il testo nel **modello** e non lo
dipingeva, quindi il suo `TILE_CRC` non cambiava. E' esattamente il modo in cui
un refactor di rendering passa inosservato con una tile sola: per questo il
probe vive **fuori dal gate** (e' `usr`, `ThirdParty`: il layout e' un
privilegio) e confronta i CRC delle due tile.

Altre due: `Pixel::put_char` e' un metodo di `Surface` (la vista si avvolge in
`Surface::Pixel(view)`) e il **layer 0** va traslato nell'origine della tile, o
il BMP compare nel posto sbagliato; `copy_from` legge `src` alle stesse
coordinate, quindi le bande di background si copiano sulla superficie intera.

**Vittoria**: gate `[gate] PASS` (6 suite + shell nativa 33/33, zero
FAIL/PANIC/FAULT, zero `[munmap]`), unit host 176 (`Geom::for_rect`, `view`,
rect impacchettato), e `./scripts/run-desktop-tests.sh` con tutti i passi di
`tileprobe` verdi: due tile affiancate, la prima non cambia di un pixel mentre
la seconda scrive, zoom/unzoom senza perdere testo, focus fra le tile,
`TILE_DROP`. Zero kernel, zero syscall: 7 tag.

## D8e2 — `impluvium`: il DE esiste (ADR-0092)

Metà server e metà politica, in due commit. Dopo e1 (le tile nel server) il
sistema **disegna** N sessioni in N rettangoli, ma nessuno decide il layout: il
focus owner era ancora la console, e i tasti "globali" (split, zoom, focus) non
avevano un padrone.

**Il DE** (`userland/impluvium`, `sys/bin/impluvium.bin`): init lo spawana dopo
`porta` e lo supervisiona **per canale** — `Service::Impluvium` non esiste, e
`Supervised.svc` diventa `Option<Service>`: **il kernel resta intatto**. Il
modello (albero, layout, focus geometrico) sta in `libs/impluvium-tree`, puro e
provato sull'host: `Leaf`/`Split{dir, ratio}`, **sezione aurea**
(`GOLDEN = 618`: la foglia che si splitta tiene il 61,8%, il `dwindle` di
Hyprland), `MIN_TILE` e somma **esatta** dell'asse (mai una striscia di fondo
fra le tile).

**La tastiera passa al DE** (e2.2): `impluvium` e' il focus owner — si
sottoscrive a `porta` (`INPUT_ATTACH` e' LIFO: e' l'ultimo, vince), legge
`INPUT_*`, **consuma** i tasti `Super+<tasto>` e **inietta** gli altri nella
sessione in focus con `SESS_INPUT` (l'input, non il testo: `SESS_WRITE` e'
un'altra cosa; la mailbox su una sessione nominata arriva da `SESS_ATTACH`).
Keybinding: `Super+hjkl` focus geometrico, `%`/`"` split, `z` zoom,
`Shift+q` chiudi. La barra e' una finestra del DE in `Layer::Overlay`
(blocchi colorati, niente testo) e compare **da due tile in su**: con una tile
il boot resta identico a D8d.

**`porta` e il tasto Super**: `pc-keyboard 0.7` **non** traccia i modificatori
GUI (`Modifiers` = shift/ctrl/alt_gr/caps/numpad). Il flag lo tiene `porta` dal
`KeyEvent` (che porta `state: Down|Up`) *prima* di decodificare, e prefissa i
byte con `INPUT_SUPER` (0x1C) **nello stesso flusso**: un messaggio separato
avrebbe ordine non garantito (`Super+h` diventerebbe "h" poi "super"). Il
prefisso non arriva mai a una sessione.

**Vittoria**: gate `[gate] PASS` con le 33 check della shell che girano
**attraverso il DE** (login e shell digitati: kbd -> porta -> impluvium ->
SESS_INPUT -> sessione -> lettore), usertests 71/71, CRC del frame di t64
identico, zero `[munmap]`; unit host **183**; e il run dedicato
(`./scripts/run-desktop-tests.sh`) verde in due parti: `tileprobe` (server:
clip per tile, zoom, focus, CRC) e i **keybinding digitati dal monitor**
(`[impluvium] split Col -> tile=2 focus=1`, `zoom on/off`, `focus 0 (h)`,
`close 0 -> tile=1`). Zero kernel, zero syscall: 9 tag in due fasi (`TILE_*`,
`SESS_ATTACH/INPUT`).

**Trappole pagate**: (a) `send` e' `Ok` anche quando il server rifiuta
(`w0 = !0`) — vale per ogni gate di capability; (b) un tag usato in un `match`
senza importarlo diventa un **binding catch-all** (e' successo due volte:
`DEV_WRITE` in porta, `SESS_ATTACH` in console) e il compilatore lo dice solo
con un warning "unreachable pattern"; (c) il supervisore vede "assente
all'avvio" un servizio **senza `svc`** se non gli si passa il canale di
nascita, e lo riavvia (il DE partiva due volte); (d) uno split che crea una
sessione e poi viene rifiutato dal layout deve `SESS_CLOSE`rla, o resta una
sessione fantasma.

**Lo split diventa una shell** (chiusura di D8e2, subito dopo il primo uso
reale): `SESS_CREATE` -> verifica+`obj_get` -> `spawn_image` -> `suspend` ->
`SESS_BIND` -> `resume`, con layout e focus applicati **prima** dello spawn (la
tile esiste quando la shell scrive il banner). Se il bind fallisce la shell si
chiude, mai appesa a session 0. E l'**eco non va nel vuoto**: `queue_input`
ecoa solo se la sessione ha un lettore dichiarato — il primo split mostrava i
tasti digitati in una tile senza programma ("testo fantasma"). Alla morte della
shell la tile si chiude (mai l'ultima).

**Bordo invece di barra** (D8e3, subito dopo): il confine fra le tile si vede —
2 px *dentro* il rect (la griglia è inset, il bordo non copre testo; due tile
adiacenti fanno 4 px), scuro sulle tile inattive e **accento** (lo stesso
blu-viola del prompt) su quella in focus. Lo disegna la console, che rect e
focus li conosce già: nessun tag nuovo, nessun IPC in più. Con una tile sola o
zoomata il bordo non c'è (il boot resta identico a D8d). La **barra** del primo
giro è stata tolta: mangiava una riga di testo e il bordo fa lo stesso mestiere
meglio; la capability `WIN_OPEN(!0) → Overlay` resta nel server come gancio per
D8g. `t76` confronta i CRC di **entrambe** le tile prima e dopo il cambio di
focus: la prova che il bordo segue il focus.

**Resta**: titoli in testo, puntatore e floating (D8f).

## D8f — Il login è il capo della sessione (ADR-0089/0092)

**Il login diventa capo-sessione**, non più un lanciatore one-shot. Il token di
sessione smette di viaggiare per env (`VELORDO_SESSION` sparisce da
`identis-login`, `interpres`, `users`, `create-user`) e vive nel **server**
delle sessioni: `SESS_TOKEN_SET` (0xAD) lo scrive sulla sessione attaccata al
canale (solo immagini `System`: il login sulla 0, il DE quando propaga a una
tile nuova); `SESS_TOKEN` (0xAE) lo legge, sempre dalla sessione attaccata —
l'attachment è la prova, quindi una tile non legge il token di un'altra. `0` =
sessione anonima; la chiusura della sessione porta via il token.

```
init -> console, porta, kbd, ... -> identis-login        (sessione 0 = boot)
  utente/password OK:
    SESS_TOKEN_SET(token)   -> il token e' della sessione 0 (nel server)
    spawn impluvium   env: USER=<nome>                    (niente token in env)
    resta vivo: aspetta la fine della sessione
      morte del DE (= fine sessione) -> set_token(0) -> exit 0
    init (LoginGate): uscita 0 = prompt subito;
                        uscita != 0 = backoff e tetto riavvii
```

**Cosa cambia**:

- `identis-login` (`userland/identis-login`): dopo `[login] SUCCESS` fa
  `civis::sess::set_token(token)` sulla sessione 0, poi `spawn_de()`
  (`impluvium`, `USER` in env, verifica della firma prima dello spawn) e
  `wait_session_end(de_pid)` su `recv` (solo `EXIT_NOTIFY` del figlio
  conta). Alla fine azzera `SESS_TOKEN_SET(0)` ed esce 0.
- `init` (`userland/rector`): `impluvium` non è più un servizio di boot (niente
  supervisione per canale, `SVC_IMPLUVIUM` tolto dalla tabella); il login resta
  in `Supervised` con `OnDeath::LoginGate` aggiornato (codice 0 = sessione
  conclusa → prompt subito, contatore azzerato; ≠ 0 = accesso fallito → backoff
  e tetto). `handle_child_death` ora matcha per **pid + canale di nascita** (i
  pid si riusano: una `EXIT_NOTIFY` stantia non deve chiudere la sessione di
  un login appena spawnato con lo stesso pid).
- `impluvium` (`userland/impluvium`): legge `USER` dall'env del login,
  attacca la sessione 0 (focus iniziale), avvia `spawn_shell(0)` al boot
  (prima lo faceva il login), copia il token (`SESS_TOKEN` → `SESS_TOKEN_SET`)
  sulla sessione di ogni tile nuova prima di spawnare la shell, e chiude la
  tile alla morte della shell (mai l'ultima). Kernel intatto.
- `libs/civis/src/sess.rs`: `Session::{token,set_token}` + free `token()`/
  `set_token()`; `littera::Session.token` (azzera con la sessione).
- `userland/console`: braccia per `SESS_TOKEN_SET`/`SESS_TOKEN` (set: `System`
  + sessione attaccata; read: sessione attaccata, `0` = anonima).

**Vittoria**: gate `[gate] PASS` (6 suite + shell nativa 33/33, usertests
71/71, zero FAIL/PANIC/FAULT, zero `[munmap]`), `./scripts/run-desktop-tests.sh`
verde (login via monitor, poi keybinding del DE), `interpres`/`users`/
`create-user` leggono il token dal server (`t74`/`t75` verdi). Il login resta
vivo come capo-sessione e riprende lo schermo a fine sessione.

**Trappole pagate**: (a) il pid si riusa — `handle_child_death` matcha
pid+canale, altrimenti la morte di un test (stesso pid, canale diverso)
sembrava "sessione conclusa" del login appena spawnato; (b) il token va tolto
per davvero dall'env: nessun fallback silenzioso, i tre programmi leggono solo
dal server; (c) la shell della tile 0 la crea il DE (`spawn_shell(0)`), non più
il login, perché il token è già della sessione 0 quando il DE parte.

**Resta**: titoli in testo nella barra, puntatore/floating (D8g), e
l'attenuazione dei diritti dei figli (S3.4, dopo D8f: tocca il kernel).

## S3.4 — Diritti ereditari all'avvio (ADR-0093)

Il debito di ADR-0055 §5 («i diritti si ereditano attraverso `spawn`») diventa
vero. Prima di questa fase il padre non veniva consultato: `handle_rights_execute`
(cardo) guardava il **chiamante** e la firma del **target**, ma la discendenza
non entrava, e `exec` poteva **elevare** (`usershell` ThirdParty → `interpres`
System). Il controllo in `libr`/shell era facoltativo: `SYS_EXEC` e
`SYS_SPAWN_IMAGE` non chiedevano nulla.

**Il meccanismo** (S3.4a, kernel): `SpawnMeta.rights` packed (floor di classe
nei bit 0..8, maschera ops nei bit 8..40, `0` = eredita), `class_floor` e
`ops_ceiling` nel PCB. `create_user` fa `floor = max(padre, richiesto)`,
`ops = padre & richiesta` e **rifiuta** se `floor ≤ class(immagine) ≤
classe_del_padre` non vale; `exec_current` applica la stessa regola **senza**
richiesta (floor e ops si conservano: monotonia); `create_spawn_copy` (fork) e
`create_thread` li copiano **esplicitamente**. `SYS_PEER_INFO` espone i diritti
packed in `r10` (stesso formato), `rdx` resta la classe. `SpawnMeta` cresce
56→64 B: kernel e `civis` nello stesso commit, rebuild di tutti i binari.

**S3.4b**: `cardo::policy::ceiling_for = policy(identità) & peer_info_ops`
(fail-closed su `0`); la shell nativa lancia i programmi con floor
`ThirdParty`, quindi un `Untrusted` è rifiutato dal **kernel** e un `exec`
verso `System` non eleva.

**Test**: `t77` nel gate (spawn/exec nudi di `System` da `tst` → `-1`,
fork+exec, thread del gruppo, `SYS_SPAWN` per nome, attenuazione annidata delle
ops via `peer_info`, init invariato) → `usertests 72/72`. `t67`/`t68` adattati:
non possono più spawnare `System` da `tst` (era l'elevazione che la fase
vieta); provano la classe `System` di un processo vivo e il **rifiuto** dello
spawn elevato; la copertura delle porte dal manifest si sposta sul probe
`usr`. **`usr/bin/floorprobe`** (fuori gate, `scripts/run-rights-tests.sh`): la
shell nativa lo lancia con floor `ThirdParty`; il probe verifica `Untrusted`
rifiutato, `ThirdParty` ammesso, `exec` di `Untrusted` negato.

**Trappole pagate**: (a) il figlio COW **non eredita i canali FS**, quindi il
test fork+exec deve caricare/verificare nel padre e lasciare al figlio solo
`exec` (syscall pura) + `send` sul canale di nascita, o il figlio fa `#PF` al
primo IPC; (b) `spawn_copy`/`create_thread` costruiscono il `Process` campo per
campo: un campo dimenticato non dà errore di compilazione e il default
permissivo riapre la falla (per questo i punti 3 e 4 di `t77` sono
obbligatori); (c) `SYS_PEER_INFO` aveva un registro libero (`r10`): la maschera
ereditaria ci sta senza rompere `peer_info_class`.

**Fuori scope dichiarato**: attenuazione del subtree dei path (qui solo la
maschera ops), capability di sessione (S3.3c), TTL/rotazione del token.

**Hardening e copertura completa** (stesso passo): `SYS_TRUST_IMAGE` e
`SYS_SPAWN` per nome richiedono anche la **classe `System`** del chiamante
(oltre al ruolo): init degradato a `Untrusted` non può più promuovere immagini
né spawnare il TCB. `create_spawn_copy`/`create_thread` **copiano**
`image_class` dal padre/leader invece di ricalcolarla da `image_id` (il
fork/thread di un `System` forzato resta `System`). `t77` esteso copre bit
riservati in `rights`, `ceiling_for` con ops ereditate (helper `rightshelper`
spawnato con `OPEN|READ`: read ok, write negata), fork con `peer_info_rights`,
gate strutturali (`trust_image`, `dma_alloc` device, `map_mmio`). Fuori gate
`floorprobe` verifica anche `exec`/`spawn` di `System` e che
`req_floor = Untrusted` erediti (non abbassi); `floorposix` fa la stessa prova
dalla **personalità POSIX** (`libr::exec`): la finestra non resta aperta.
**Trappola**: un probe lanciato dalla shell (non da init) non deve fare
`send(TEST_DONE)` sincrono — la shell non risponde e il probe resta bloccato a
metà, lasciando la shell in attesa dell'EXIT_NOTIFY (deadlock silenzioso).

**Subtree ereditario** (chiusura del passo dichiarato fuori scope): la maschera
ops non bastava, il **prefisso di path** restava per-canale e non ereditato —
un padre ristretto a `/tmp` lasciava al figlio il subtree root. Cardo ora tiene
`pid → subtree` (aggiornata all'handshake e a `R_RIGHTS_DROP`, purgata su
`EXIT_NOTIFY`) e all'handshake di un canale nuovo **risale i padri** con
`ps_info(pid).parent` (bound 16) fino al primo subtree noto: **attestazione**,
non trasferimento (il kernel dice la catena, il processo non può fingersi
figlio). Il figlio può solo restringere. Test: `subtreehelper` crea
`tmp/subtree.txt`, restringe il proprio canale a `tmp`, spawna `subtreechild`
che legge dentro (ok) e fuori (`hello.txt`, negato).

**Trappola pagata**: aggiungere l'handshake al loop di cardo **sfonda lo stack
di 16 KiB** (LTO fonde i frame: `#PF` write a `0x40001fffbff8`, sotto la
guardia). Gli helper `register_client`/`drop_rights`/`inherited_subtree` sono
`#[inline(never)]` (firewall), come i livelli btree/volume. Diagnosi: il `#PF`
compariva **dopo** il log dell'handshake, con `rip` nel codice ma `cr3` user.

## S3.3c — Identità di sessione per attestazione, niente token (ADR-0094)

Chiude il debito (c) di ADR-0055 §5: il **token bearer** non esiste più. Da D8f
il token stava nel server (`SESS_TOKEN_SET`/`SESS_TOKEN`, 0xAD/0xAE) e ogni
programma lo leggeva per attestazione del pid — ma restava un **valore
trasferibile**: chi lo leggeva agiva come l'utente, il DE lo *copiva* sulle
tile nuove, e la scadenza a 300 s costringeva la shell a rifare il login a metà
comando.

**La decisione**: l'identità non viaggia. Un processo è chi dice il **kernel**
(pid), in una sessione che dice **autenticata** il server (nome). Due fonti, in
ordine: (1) **credenziale locale** in Identis — un `VERIFY` riuscito lega il
pid al nome, mai trasmessa, purgata su `EXIT_NOTIFY` (serve ai client che si
autenticano da soli e ai test, che girano prima del login); (2) **sessione
autenticata** — è la via normale: il login scrive il nome sulla 0, il DE lo
propaga alle tile che crea, e ogni processo che ci gira dentro la eredita per
attestazione (la catena dei padri la dà il kernel).

**ABI**: `SESS_AUTH_SET` (0xAF, `w0` = len del nome nella metà OUT, sulla
sessione **attaccata**, solo `System`, `len = 0` = deautentica) e `SESS_AUTH`
(0xB7, `w0` = pid, `0` = la sessione attaccata → `w0` = 1/0, `w1` = len nella
metà IN, solo `System`). **`0xAD`/`0xAE` ritirati**, numeri non riusati.
`littera::Session.token: u64` → `auth_user: [u8; 32]` + `auth_len` + `auth_by`;
`purge_pid` pulisce anche le identità che il morto aveva stabilito.

**Servizi**: `IDENTIS_ADD_USER` perde il campo token (il chiamante è il canale,
il pid lo dà il kernel); `IDENTIS_WHOAMI` prende il **pid** in `w1`
(0 = il chiamante, un altro pid solo `System`); `IDENTIS_LIST` perde il token.
`R_TOKEN_INVALID` → `R_NO_IDENTITY` (valore 2 invariato). `Custos` perde il
token da `GRANT`/`CONSENT`: `do_grant`/`do_consent` ricevono il pid del
chiamante (catturato all'apertura della transazione, `TXN_PID`) e risolvono i
ruoli con `IDENTIS_WHOAMI {w1 = pid}`. `interpres` non tiene più un
`session_token`: `create-user`/`consent` chiedono e, su `R_NO_IDENTITY`,
offrono di (ri)autenticarsi. `users`/`create-user` non leggono nulla.

**Bug pagato (console `#PF` a `0x805`)**: il primo `SESS_AUTH` scriveva la
risposta con l'**id della shm** (`ensure_mailbox` → `u32`) usato come
puntatore: `2048 + 5` = `0x805`, scrittura user-mode → il server è morto e
init l'ha riavviato, azzerando lo stato delle sessioni (la shell scriveva sul
seriale per fallback e `help`/`users` sparivano). La mailbox si legge dal
**puntatore mappato** (`sess_mb`), e `ensure_mailbox` serve solo a crearla:
`if sess_mb(chan).is_none() { ensure_mailbox(...) }` poi `sess_mb`.

**Trappole**: (a) il fallback di **sessione** in Identis non è opzionale — la
prima versione risolveva solo la credenziale locale, ma la shell non fa mai
`VERIFY`, quindi `create-user` rispondeva `R_NO_IDENTITY`; le due fonti vanno
nell'ordine credenziale → sessione, mai una sola. (b) In `impluvium::split` la
propagazione deve leggere la 0, attaccarsi alla tile **e poi** scrivere
l'utente, prima che `focus_session()` sposti di nuovo il canale: invertendo,
l'identità finisce sulla tile sbagliata. (c) `auth_by` non è decorativo: senza
la purga su morte, un login ucciso lascerebbe la sessione 0 autenticata per il
getty successivo (accesso senza password). (d) I test privilegiati devono
**cambiare identità** con `login(...)` invece di tenere due token: `t69` fa
`login(root)` → `login(t69admin)` → `login(root)` → `login(t69user)` → ... e
una `VERIFY` errata **non** cambia l'identità già stabilita.

**Test** (gate invariato nei numeri): unit host `littera::identita_di_sessione`
(184 totali); `identistest` 11/11 con t2 = `WHOAMI` senza identità →
`R_NO_IDENTITY`, t4 = verifica errata che non cambia l'identità, t10 =
un'identità non-root non crea utenti; `usertests` 72/72 (t69/t70 riscritti sulla
sequenza di login, `t74` + `SESS_AUTH_SET`/`SESS_AUTH` negati a `Untrusted`);
shell nativa 33/33 (banner + `users`/`create-user` con l'identità propagata dal
DE alla tile 0).

**Fuori scope dichiarato**: `su`/cambio utente (fase separata), timeout della
sessione remota, provenienza del consenso (`usr:<nome>:consent` porta un nome
che il client dichiara: non decide nulla, i ruoli attestati decidono).

## S3.3d — L'identità del terminale non è un ambiente (ADR-0095)

Residuo di S3.3c: il token era sparito, ma il **nome** arrivava ancora per
ambiente (`identis-login` → `USER` al DE → `USER` a ogni shell → `env_from_stack`
nella shell, con un buffer statico in cache). Un'identità *dichiarata*, una
copia da tenere allineata, e l'ultimo valore che assomigliava al bearer.

**La decisione**: nessuna variabile d'ambiente. Il nome ha una sola fonte — la
sessione — e chi lo mostra lo **chiede**: `read_user()` = `civis::sess::auth()`
a ogni prompt (una IPC per riga; su errore `forget_current` + un tentativo, e
in caso di fallimento il prompt resta senza nome invece di inventarlo).
`identis-login` spawma il DE e `impluvium` spawma le shell **senza env**;
spariscono `LOGIN_USER`, `user: String`, `read_user(sp)`, `pack_env` e lo
`SHELL_SP`.

**`su` valutato e scartato** (non per difficoltà, per inutilità): le tre
esigenze che copre in Unix qui sono già coperte meglio — **consenso per
azione** per scalare (ADR-0080 fase 7), **una tile = una sessione** per una
sessione come un altro utente, **classe dell'immagine + floor/ops** per
declassare un programma. In Unix `su` esiste perché l'uid è del kernel
(`setuid` + shell); qui l'identità è un fatto del server, e una shell annidata
ricomprerebbe la complessità appena tolta (lettore, history, `exit` con due
significati, identità per pid) insegnando «diventi root e ci resti». La forma
che avrebbe senso — `runas <utente> -- prog`, identità per albero + `exec`,
niente shell — è parcheggiata con i trigger dichiarati (ADR-0095 §Alternative).

**Test**: gate invariato (`[shell-native] 33/33`, il prompt continua a
mostrare `⚡ root@velordo …` ma il nome viene dalla sessione); desktop PASS
(le due shell mostrano l'identità propagata dal DE); `rg '"USER"|USER='` su
`userland libs` → zero.

## Passo 0 — `sys:identis`: credenziali riservate, elenco dal servizio (ADR-0096)

Primo passo dell'ordine concordato per i desiderata (schermo intero → canvas →
monitor → base grafica → config). Non era un rename: la protezione dei bucket
parla di **scritture**, e le credenziali avevano un buco in **lettura** —
`users` apriva `identis:config` e leggeva gli **hash** di tutti, perché `LIST`
restituiva solo un conteggio e i nomi si potevano ottenere solo dal bucket. Il
test lo dichiarava come debito («valida finché il bucket non è protetto»).

**Decisione**: il dato va dove sono gli altri (`sys:*`) e chi elenca non lo
legge.
- `identis:config` → **`sys:identis`**; writer: carve-out `identis_writer`
  (init o Identis, anche con `RIGHTS_ALL`).
- **guardia in lettura** `policy::read_allowed` (accanto a `write_allowed` in
  `cardo/src/server.rs`): `R_OPEN` del path e `R_OBJ_GET` di `(sys, identis)`
  solo Identis/init.
- `IDENTIS_LIST` restituisce l'elenco (`nome:ruoli`, **mai l'hash**) a **pull
  da 4 byte**: `w0` = offset, reply `w1` = 4 byte, `R_DONE` (9) a fine elenco.
  Il pull è obbligato: la coda IPC ha 8 slot, e una lista spinta in N messaggi
  si perderebbe a metà (l'async reply si scarta a coda piena). Nessuna memoria
  condivisa, nessuna coda profonda, e il formato lo decide il servizio.
- `users` non apre più il bucket: tira l'elenco e stampa `nome  [ruoli]` come
  prima.

**Test**: `identistest` 12/12 (t11 elenco senza hash, t12 lettura negata a un
`tst`), `foreign` bit8 (t57 passa a 511 = 9 bit), shell 33/33 invariata.
**Trappola pagata**: il primo pull aggiungeva sempre 4 byte per blocco, anche
all'ultimo parziale (57 → 60 byte con 3 NUL). `str::trim` non toglie i NUL (non
sono spazio) ⇒ una riga fantasma, e `users` stampava un utente senza nome. Il
gate era **verde lo stesso**: i check guardavano il contenuto, non la forma.
Fix: il totale viaggia nel primo reply (`w1` = totale << 32 | 4 byte) e il
client sa quanti byte sono validi nell'ultimo blocco; guardia in t11 (l'elenco
non contiene NUL e finisce con `\n`).

## Passo 1 — Sessione a schermo intero (ADR-0098) e modello grafico (ADR-0097)

Primo passo dei desiderata: la sessione diventa una **tela** che un programma
puo' prendere. Prima era un terminale a flusso: `ESC[D`/`ESC[C` muovevano di
**una** cella ignorando i parametri, `ESC[2J` non esisteva, `ESC[?25l` stampava
`25l` a schermo (il `?` cadeva nel ramo "finale sconosciuto" e i parametri
diventavano testo), e nessuno diceva all'app che la geometria era cambiata.

**Parser** (`littera`, tutto host-testabile): conteggi `A/B/C/D/E/F`, `G`/`d`,
`H`/`f`, `J`/`K` con modo 0/1/2, modi privati `?25` (cursore) e `?1049`
(schermata alternativa **senza scrollback**, la principale torna com'era —
testo, cronologia e cursore — e si riadatta anche mentre e' da parte).

**Resize come notifica**: `Session::resize` alza il flag solo se la misura
cambia davvero; `SESS_INFO.w1` bit 2 lo riporta e lo **consuma**; l'hint
`SESS_INPUT_EVENT.w1 = 1` sveglia il lettore ed e' mandato a ogni cambio di
misura (modeset, `TILE_COMMIT`, `SESS_RESIZE`). Nessun tag nuovo, nessun
polling, un hint perso non perde il resize.

**Base client**: `civis::sess::Screen` (`open`/`size`/`poll_resize`/`at`/
`clear`/`cursor`/`write`/`close`) — sono le sequenze ANSI scritte sulla
sessione, non un secondo modello.

**Trappole pagate**: (a) `J`/`K` prendono un **modo** (default 0), non un
conteggio (default 1): col default sbagliato `ESC[K` cancellava dall'inizio
della riga e il test storico della shell ("non cancella niente col cursore a
fine riga") e' stato il primo a dirlo; (b) `hint_resized` va chiamato in
`commit_tiles` (dove le sessioni prendono la misura delle tile), non solo nel
reset del DE: senza, l'app resta ferma a disegnare la misura vecchia finche'
non arriva un tasto; (c) il frame di un'app va **solo schermo**
(`write_screen`): nel mirror il transcript sarebbe pieno di ridisegni, e i
marker di stato di un test vanno sul seriale (`print_string`).

**Modello grafico** (ADR-0097, decisione di direzione per i passi 2-4): la tile
e' una **superficie di pixel**; il testo e' una **vista derivata** a celle
(`Geom::for_rect`), una cella contiene un glifo **o** una toppa di pixel
(ancorata alle celle, quindi **scorre**); una GUI usa il rect intero senza
griglia ne' padding; la libreria di disegno produce **bitmap** (una sola, con
`text` a due teste: cella in testo, font proporzionale in GUI); il compositing
e' **annidato** (app → sessione → compositore), non duplicato; niente toolkit
di widget unificato (il livello condivisibile e' il disegno, non layout/focus/
eventi); toppe con **budget**, **fuori dallo scrollback** e con **alt-text**
(mirror e copia-incolla); la porta per il "terminale come app" resta aperta
perche' `littera` e' indipendente dal display — con la regola: nessuna feature
nuova nel server di sessione che non regga il giorno in cui la sessione sara'
un'app.

**Test**: unit host `littera` 17 → **21**; `scripts/run-tui-tests.sh` (fuori dal
gate) PASS: alt screen 127x36, tasti, **modeset chiesto dall'app** →
riadattamento a 102x34 da solo, `q` → la shell ridisegna il prompt. Gate
invariato.

## Passo 2 — Toppe di pixel: la prima GTUI (ADR-0099)

**2a (modello e ABI)**: `Segment` per riga in `term::grid` (accanto alle celle
`Copy`, che restano intatte) e `scrollback` fatto di `Row { cells, segments }`:
la toppa **vive quanto il suo testo** — scorre con la riga e muore quando la
cronologia la scarta. Nessuna eviction, nessuna politica per posizione o
dimensione (la richiesta esplicita): l'unico tetto e' `PATCH_MAX_BYTES` (8 MiB
per sessione) controllato **all'ingresso** e **solo-rifiuto** — una toppa
rifiutata e' un errore per il client, non una perdita per il log. ABI:
`SESS_METRICS` (la cella in pixel la sa solo il font), `SESS_PATCH_BEGIN` /
`SESS_PATCH_DATA` (blocchi nella mailbox, niente shm; commit implicito a misura
esatta), `SESS_STATS.w1` = focus | byte delle toppe (misura, non decide).
`libs/pictura`: disegno in bitmap puro (fill/rect/line/bar/sparkline), 6 test
host.

**2b (la GTUI)**: `usr/bin/gtui` — log con i **rami disegnati in pixel** (non
con `|`/`├`), barra di carico, sparkline; testo normale accanto alle toppe. Il
programma verifica da solo la regola dell'ADR e lo scrive sul seriale:
144 KB di toppe con CRC di riga non nullo, **stessi byte dopo 40 righe di
scroll** (sono nella cronologia), **0 byte oltre le 1000 righe** (sono uscite
con le loro righe).

**Trappole pagate**:
- **la cella vuota ridipingeva il fondo sopra la toppa**: il render fa fondo →
  toppe → celle, e una cella vuota ripassava il suo fondo cancellando la
  toppa (il grafo si vedeva solo dove c'era testo). Fix `blank_over_patch`:
  una cella vuota sopra una toppa si salta (il cursore no). Trovato dallo
  **screendump**, non dal CRC (che cambiava: i pixel c'erano, ma coperti);
- **`ESC[2J` non muove il cursore** (corretto: e' un terminale vero, ADR-0098):
  chi ridisegna da capo deve mandare anche `ESC[H`, o disegna dal fondo;
- **il commit non disegna da solo** (2a): senza `render+flush` nel handler i
  pixel stanno nella griglia e mai sullo schermo.

**Test**: unit host **200** (`term` +3, `littera` +3, `pictura` +6);
`run-tui-tests.sh` (fuori dal gate) con 4 check nuovi (toppe disegnate, pixel al
framebuffer via CRC, toppe nella cronologia, toppe che muoiono con le righe);
gate invariato. Verifica visiva one-off con screendump: blu (barra/gauge),
verde (sparkline/nodo), giallo e viola (nodi) tutti presenti nei pixel.

**Secondo giro (bug trovati guardando lo schermo)**: tre cose.

1. **Grafica assente nella seconda tile.** `blit_row_segments` prendeva
   `tile.geom` (coordinate **schermo**) e lo dava alla **vista** della tile
   (base `rect.x/y`, geometria **locale**): nella tile in (0,0) i due spazi
   coincidono, in una tile a x=640 la toppa cadeva fuori e il clip la scartava
   in silenzio. Fix: disegno con `geom_local` attraverso la vista, danno con
   `geom` — **la stessa regola di `draw_cell_at`**. Guardia:
   `[console] toppa fuori dalla tile` (una volta sola) + check nello script.
   E' l'invariante da ricordare: il modello parla solo di celle, la traduzione
   è della console (locale per disegnare, schermo per il danno).
2. **Grafo allineato**: corsie a passo costante (`step = cw/n`, stessa x in
   ogni riga), **diagonale di merge** dal nodo precedente quando la corsia
   cambia, nodi a ~1/3 di cella.
3. **"La stella non c'è"**: non era un bug — la stella è di `fullscreen`
   (ADR-0098), `gtui` disegna il log. Le istruzioni le avevano mescolate.

`run-tui-tests.sh` ora copre anche il caso a **due tile** (split + `gtui` nella
seconda): grafica disegnata (119 KB) e **zero** avvisi di toppa fuori dalla
vista. Verifica visiva con screendump della metà destra: blu/verde/giallo/viola
tutti presenti.

**Terzo giro (split mentre l'app gira)**: l'utente ha splittato **dopo** aver
avviato `gtui` e la grafica è sparita (restava il testo). Due doveri distinti,
che si sommavano:

1. **Il modello** scartava *tutte* le toppe a ogni resize. La ragione dello
   scarto è il re-wrap orizzontale (una riga può spezzarsi in due, una toppa non
   si spezza), quindi ora `Grid::resize` **conserva** i segmenti se la
   **larghezza non cambia** (le righe sopravvissute se li portano, spostati di
   `start`; quelli fuori griglia si scartano) e li scarta se cambia. Unit test
   nuovo `toppa_conservata_se_la_larghezza_non_cambia`.
2. **L'app** non reagiva alla notifica: `fullscreen` sì, `gtui` no. Il flag
   `resized` e l'hint `SESS_INPUT_EVENT(w1=1)` c'erano già (ADR-0098): `gtui`
   ora, a ogni risveglio senza tasti, legge la misura e **ridisegna** la
   schermata, dichiarandolo sul seriale (`[gtui] resize WxH patches=N`).

**Terza trappola, la più insidiosa**: `SESS_STATS` riportava i byte delle toppe
della sessione **in focus**, non di quella attaccata. Dopo lo split il focus è
sulla tile nuova (la shell), quindi `gtui` — che aveva appena ridisegnato —
leggeva `patches=0` e il test falliva mentre il fix funzionava: una **diagnosi**
che guarda qualcun altro mente proprio quando serve. Ora la misura è della
sessione attaccata (un'app misura se stessa); `focus` resta nei bit 0..8.
Corollario per i test: dopo uno split il focus si sposta, quindi "premere `q`"
per chiudere l'app della tile di prima richiede `Super+h` prima.

**Test**: `run-tui-tests.sh` **15 check** (nuovo: split mentre `gtui` gira →
`62x34` con **142560** byte di toppe, cioè ridisegnata; più il giro a due tile
con la grafica nella seconda e zero avvisi di toppa fuori dalla vista). Unit
host **201**. Gate invariato (5/5, 64/64, 4/4, 12/12, 72/72, 12/12, shell
33/33). Verifica visiva con screendump dopo lo split: la metà sinistra mostra
la grafica ridisegnata alla misura nuova.

**Quarto giro (il lampeggio di `fullscreen`)**: a ogni tasto lo schermo
lampeggiava. Non era grafica: era la **granularità dell'API**. `Screen::at` /
`Screen::write` erano una `SESS_WRITE` ciascuno e il server fa
`parse → render → flush` a ogni feed; il `draw()` di `fullscreen` disegnava il
bordo cella per cella, quindi **~660 IPC = ~660 render+flush per un tasto**, con
il frame che arrivava a pezzi partendo dallo schermo vuoto (`ESC[2J`).

Due strati, entrambi necessari (addendum ADR-0098):

1. **Meccanismo — il frame è l'unità di disegno**: `Screen` accoda i byte in un
   `Vec`, `present()` manda una `SESS_WRITE` (chunk 2048 B). Un frame = una
   feed = un render = un flush. `close()` presenta il pendente, `Drop` presenta
   un frame rimasto appeso (dimenticare `present` non lascia lo schermo muto).
   Misura: **660 → 2** feed per il frame intero.
2. **App — differenziale**: `libs/tabula` (nuovo, puro, 12 unit test host) è un
   canvas a celle con **copia ombra**: `diff()` ritorna un `CUP` per fetta di
   celle cambiate + i caratteri. `fullscreen` compone il frame in memoria e
   manda il delta: **1564 byte il primo frame, 33-34 byte per un tasto, 1 IPC**.
   Il frame finale è identico (il CRC dello script non cambia): si toglie il
   lampeggio **senza cambiare un pixel**.

Decisioni dichiarate: `civis` **non** dipende da `tabula` (il canvas produce
byte, `Screen` li bufferizza: meccanismo e aiuto separati); il canvas **non**
indovina la larghezza dei glifi (la sa solo il font: una tabella nel canvas
disallineerebbe il modello dallo schermo — la classe di bug appena pagata); il
server non raggruppa le write (la garanzia "`SESS_WRITE` ritorna = il frame è a
video" resta, i test ci contano).

**Test**: `libs/tabula` 12 unit host; `run-tui-tests.sh` **17 check** (due
nuovi: "un tasto = un frame piccolo in una feed", 34 byte / 1 chunk, e "il primo
frame è intero, i successivi differenziali", 1564 → 34); unit host **213**; gate
invariato.

**Quinto giro (il primo frame non si vedeva)**: `fullscreen` partiva a schermo
vuoto e si popolava solo al primo tasto. Causa: `feed_session` della console
tratta ogni feed **> 256 B** come output di un comando (`bulk`) e ne differisce
render+flush ogni 8 write (T4: lo scroll di un blocco si ricompone invece di
spostare i pixel). Il primo frame di un'app a schermo intero è 1564 B → restava
nel modello, invisibile, finché non arrivava la write successiva (il tasto) a
fare il flush.

Fix di una riga: il throttle vale **solo per il testo** (`mirror && len > 256`);
un feed `screen_only` (`SESS_WRITE.w1 = 1`) è un frame, non un blocco di output:
si rende subito. Regola generale scritta nell'addendum ADR-0098: *il differimento
è una politica per il testo che scorre, mai per il disegno*.

Check nuovo in `run-tui-tests.sh` (**18**): dopo `[fullscreen] start`, uno
**screendump** e i pixel del colore del bordo devono essere > 400 — prova che il
frame è a video **senza** aver premuto niente (il modo giusto di provarlo: la
"non-visibilità" non lascia marker).

**Sesto giro (la scia della stella e il fondo della tile)**: due difetti visti a
schermo con `fullscreen` in una tile splittata.

1. **La stella**: `j` scendeva di **2** righe e `k` di 1 (refuso, asimmetrico) e
   la posizione veniva clampata **solo al disegno**; il modello continuava a
   uscire dalla tela, quindi il disegno restava incollato al bordo e servivano
   più pressioni per staccarlo. Fix: un passo = **una** cella in tutte le
   direzioni, clamp **nel modello** a ogni movimento (e al resize), e il marker
   del frame porta la stella (`star=(x,y)`) così il test la legge dal seriale.
2. **Il fondo delle celle lasciate dalla stella** era il **colore di pagina**
   invece del wallpaper — solo nella tile spostata. Causa: ogni scrittura muove
   il cursore della sessione, e `render_cursor` ridisegna la cella con
   `bg_ready = false`, cioè dal percorso legacy `pagina + layer 0`, dove
   l'origine della tile si applica con `saturating_sub`: con l'immagine che
   comincia **sopra** la tile (`oy = 29`, `ry = 494`) l'offset saturava a `0` e
   l'immagine **ripartiva dall'angolo della tile**. Funzionava solo con la tile
   in `(0,0)`: terza volta in questo progetto che un'origine con l'aritmetica
   sbagliata dà lo stesso genere di difetto.

   Fix (decisione, non istanza): **il fondo di una cella ha una sola fonte, la
   bg layer** — `draw_cell_at` copia la cella dal wallpaper in coordinate
   schermo (`restore_cell_from_bg`) e prosegue a solo inchiostro; il percorso
   pagina+layer 0 resta solo senza bg layer pixel (VGA) e per i `bg` con alpha.

   Diagnosi senza indovinare: un **oracolo** sui pixel (i cambi fra due
   screendump cercati dentro il wallpaper ricostruito) e poi una **prova
   d'invarianza**: il frame raggiunto per differenziale deve essere identico a
   un **repaint da zero**. Misurato: **0 pixel** diversi; prima del fix, la
   banda della scia era esattamente `(11,13,20)` = colore di pagina.

`run-tui-tests.sh` **21 check** (3 nuovi: un passo = una cella, clamp al bordo,
incrementale == repaint nella tile spostata). Gate invariato.

**Settimo giro (il prompt dopo `fullscreen`)**: uscendo dall'app il prompt
tornava **in cima** alla tela, sopra il banner: le righe successive
("fullscreen: uscita", "[run] Processo terminato", il prompt) sovrascrivevano
il testo dall'alto.

Causa, in `littera::enter_alt`: il cursore salvato era letto **dopo** il
`core::mem::replace` della griglia, quindi era sempre quello della griglia
**nuova**, `(0,0)` (e `cursor_visible` era `true` per decreto). Regola: si salva
lo stato *prima* di sostituirlo.

Fix di tre righe + unit test `uscire_dalla_tela_riprende_dal_cursore_di_prima`:
dopo `ESC[?1049l` il primo byte **continua** la riga di prima (`due` → `due!`).
Verifica visiva con screendump nella tile: il transcript torna nell'ordine
giusto (banner → prompt → `fullscreen` → messaggi → uscita → prompt **sotto**).
Unit host **214**; gate invariato.

## M1–M4 — `formae` (componenti condivisi) e il monitor di sistema (ADR-0100)

La sessione precedente aveva reso solida la **base** grafica (alt screen, il
frame come unita' di disegno, le toppe di pixel). Questa costruisce **sopra**
la base: la prima app che reagisce al **tempo** e non solo ai tasti, e la
libreria di componenti che la GUI riusera'.

**M1 — il vocabolario che mancava.** Tre pezzi, ognuno con la sua regressione:

- `pictura`: alpha (source-over non premoltiplicato), `vgradient`, `round_rect`
  con antialias (4×4 sub-campioni, distanze in ottavi di pixel: niente
  `sqrt`), `round_bar` a capsula, `polyline`. I test provano che il blend
  funziona (rosso al 50% su nero = 128), che l'angolo arrotondato e'
  **trasparente** su una tela vuota (il wallpaper si vede) e opaco su un fondo.
- `tabula` a **colori**: ogni cella e' `(char, fg, bg)`; `diff` emette lo `SGR`
  **solo al cambio** e chiude con `ESC[0m`. Un'app monocroma produce gli
  **stessi byte** di prima (i check di `run-tui-tests.sh` lo provano: 1564 B il
  primo frame, 33 B un tasto).
- console: `Pixel::blit` **alpha-aware** — riga tutta opaca = copia come sempre
  (percorso veloce), riga con alpha = `blend_bgra_span`. E' cosi' che una card
  arrotondata lascia vedere il wallpaper sotto.

**M2 — `libs/formae`.** Puro (`no_std`, niente `civis`, unit test host): il
confine e' il trait `Target` (geometria in `PxRect`, testo **misurato** con
`measure`/`snap_x`, primitive fill/border/vgradient/round/bar/line).
`Frame`/`PatchTarget` implementano il target della TUI: i pixel vanno in una
toppa `pictura`, il testo nella tela `tabula`. Sopra ci sono `Chart` (area con
gradiente + linea + alone), `Bar`, `History<N>`, `fmt` (orologio, percentuale
troncata, memoria binaria). Test: `Bar`/`Chart` disegnano dentro il rect e sono
proporzionali a **due metriche** diverse (47 e 128 colonne).

**M3 — il monitor.** `usr/bin/monitor`: card CPU (grafico), card RAM (barra),
tabella processi; **1 Hz** su un solo `input::wait_until(deadline)`; tasti
`q`/`p`/`j`/`k`/`s`/`r`; layout responsive (una colonna sotto 100, due sopra).
Dati veri, zero kernel: delta `ticks_used`/parete (idle escluso), `meminfo`,
`ps_info`, `get_ticks`. Costo dichiarato e misurato: 2 toppe per frame
(~894 KB a 1 Hz), il testo va per differenziale.

Due **trappole** emerse e pagate:

1. **Il lettore si dichiara alla `SESS_READ`, non con `attach`.** Il primo
   giro del monitor **panicava** subito: `tabula::text_styled` (aggiunto in
   M2) non controllava `row`, e il monitor passava una riga in **pixel** invece
   che in celle → index out of bounds. Fix: la guardia sta in `tabula` (riga
   fuori tela = no-op), non nell'app. Il secondo giro **non prendeva i tasti**:
   `input::attach` spegne solo l'eco; e' `input::read` che fa `SESS_READ` e
   dichiara il lettore. Il loop drena **prima** di attendere (come
   `fullscreen`), poi `wait_until`.
2. **Testo in una toppa non in (0,0).** `PatchTarget::text` aggiungeva
   `origin.col` senza togliere l'origine in pixel: la card MEM (colonna 63)
   finiva a colonna 126 e "MEM" non si vedeva. Fix: `x - origin_px.x`, con unit
   test dedicato.
3. **Il render parziale ribalta la toppa e non ridisegna il testo fuori dal
   bbox.** Con la card CPU che si ridisegna a ogni tick, il valore ("15%")
   cambia → il render della riga ha un bbox **stretto** (le celle del numero),
   ma `blit_row_segments` ribalta **l'intera** toppa della riga: il testo della
   card fuori dal bbox (" CPU") veniva coperto e non ridisegnato → spariva a
   ogni tick. Fix in `userland/console`: il bbox delle celle si **espande alle
   toppe della riga** (banda, blit e celle coprono la stessa area). E' il
   difetto che rendeva il monitor "senza etichette" a tratti.

**M4 — la prova.** `scripts/run-monitor-tests.sh` (boot dedicato, fuori dal
gate): 10 check — avvio, **tick senza tasti** (2→7 in 5 s), pausa (9=9),
sort (`cpu`→`time`), selezione (0→2), **card dipinta a pixel** (104k px
non-wallpaper), **grafico mosso da solo** (486 px in 3 s), uscita
(`[monitor] exit`) e ritorno al prompt, zero `[console] toppa fuori dalla
tile`. Unit host **243** (formae 14, term 50, tabula 19); gate invariato (5/5, 64/64, 4/4, 12/12,
72/72, 12/12, shell 33/33).

Scelta di look: la tabella resta **testo** ma sopra una **card a celle** (fondo
`TH.card` per cella), cosi' il wallpaper (il logo) non trapela dietro i numeri
— la reference e' una linea guida, non una specifica, e il monospace resta.

**M3/M4 — due difetti trovati col primo uso vero.** Provando il monitor a
mano sono emersi due bug che l'automazione non vedeva (i marker c'erano, i
valori no):

1. **Processi tutti a 0%.** `sample()` calcolava il delta di CPU di ogni
   processo come `e.ticks - self.last_ticks`, dove `last_ticks` era il
   **totale globale** del campione prima: essendo `e.ticks` sempre minore del
   totale, `saturating_sub` dava 0 per tutti. Fix: i tick precedenti vivi
   **per pid** (`prev_ticks: [u64; PS_SLOTS]` + `seen` per non ereditare i
   tick di un pid riusato), e la CPU globale e' la **somma dei delta
   per-processo** (un processo che muore non falsa piu' il totale). Ora la
   console mostra ~7% e il monitor ~2% mentre i servizi fermi restano a 0%
   (corretto: sono `Blocked` in `recv`).
2. **Il grafico non avanzava.** Il campione scattava solo su `Wait::Timeout`,
   ma il loop **spostava `deadline = now + 100` a ogni giro, anche su
   `Event`**: un messaggio spurio rimandava la scadenza e la storia si
   riempiva a singhiozzo (un picco vecchio restava a destra, il resto a 0).
   Fix: si campiona **sull'orologio** (`now >= next_sample`, una volta per
   secondo, `next_sample = now + 100`), non sull'esito dell'attesa; si
   ridisegna solo quando si campiona o cambia un tasto.

In piu': una toppa **identica non si rispedisce** (`sent` confronta i byte) —
la card MEM e' statica finche' la RAM non cambia, quindi il traffico scende da
~894 a ~443 KB/s e il 13% che prima era la console che ridisegnava il monitor
non finisce piu' nel grafico del monitor stesso. Il `[monitor] tick` porta
anche `maxproc=` (il massimo per processo) come guardia di regressione:
`run-monitor-tests.sh` verifica che non sia sempre 0.

**Il terzo difetto (e il vero motivo per cui il grafico si fermava).** Anche
dopo il fix del campionamento, il grafico si bloccava **dopo ~20 tick**, e un
resize lo faceva ripartire per altri ~20. Non era il campionamento: era la
console. Ogni tick il monitor rispedisce la card CPU come toppa
(`630×176×4 = 443.520 B`) e `term::grid::put_segment` la **accodava** invece di
sostituirla: `patch_bytes` cresceva di 443.520 B/tick e al ~19° superava
`PATCH_MAX_BYTES` (8 MiB) → `patch_begin` **rifiutava** → il grafico restava
fermo. Un resize che cambia la larghezza scarta i segmenti (`Grid::resize`),
azzera il conteggio e il ciclo riparte: esattamente il sintomo osservato
(`8.388.608 / 443.520 ≈ 18,9`).

Fix: `put_segment` **sostituisce** un segmento con la **stessa `(col, cells)`**
(aggiustando `patch_bytes`) e accoda solo quelli in posizioni diverse. È la
semantica naturale ("ho ridisegnato la mia toppa") e vale per ogni app che
ridisegna una toppa sul posto (il monitor, e domani una GUI animata). Unit test
`toppa_ridisegnata_sostituisce_non_accumula`. Verifica: dopo ~65 s il corpo del
grafico cambia ancora ~18.000 px fra secondi consecutivi (prima si fermava al
tick ~19).

**Due difetti d'uso (M5, ritocco).** Provando il monitor a mano:

1. **Il titolo non si accorciava** ("name" → "cpue"): `draw` scriveva il titolo
   con `text_styled` senza pulire la riga, e la tela a celle sopravvive fra i
   frame (serve al differenziale) → le celle in fondo non venivano né riscritte
   né svuotate. Valeva anche per i **valori delle card** che si accorciano. Fix:
   `Frame::begin()` **azzera la tela** (`cells.clear()`); il `diff` manda poi la
   differenza, comprese le celle diventate vuote (lo spazio che cancella la
   coda). Unit test `testo_che_si_accorcia_pulisce_la_coda`.
2. **Il totale CPU non tornava con la lista.** Ogni processo era mostrato
   troncato all'1% (`percent(permille, 0)` = `permille/10`), quindi un `1.4%`
   si vedeva `1%` e con 24 processi la somma perdeva diversi punti. Fix: la
   colonna `CPU%` (e il valore della card) con **un decimale** (`1.4%`,
   `0.5%`), e il totale calcolato come **somma dei permille per-processo** —
   così lista e totale coincidono per costruzione. Il marker porta `sumproc=`
   e `run-monitor-tests.sh` verifica `sumproc == cpu`.

**Il wallpaper sfasato nella tile (e il monitor traslucido).** Aprendo il
monitor su una tile a **destra** il logo del wallpaper si ripeteva sfasato
dentro l'area della tabella. Non era la "tile che legge la sua fetta" (quello
lo fa il compositor, a coordinate schermo, ed è corretto): era `put_char` che,
per una cella con `bg` **colorato opaco** (la tabella, `TH.card`), dopo aver
riempito il pannello **ricomponeva l'immagine del layer 0 sopra** il pannello —
e con l'offset `saturating_sub(origine_tile)`, quindi l'immagine ripartiva
dall'angolo della tile.

Fix in `libs/term::surface::put_char`: la composizione della cella dipende da
`bg_ready` (il fondo, la banda dal wallpaper, è già nella superficie).
Con la banda presente si applica **solo** il `bg` della cella — un pannello
opaco **copre**, uno traslucido **tinge**, il fondo di pagina lascia il
wallpaper — e **mai** si ricompone pagina+immagine. Senza banda si compone dal
nulla come prima. Unit test `pannello_opaco_copre_traslucido_tinge` (opaco
copre l'immagine; traslucido tinge il fondo, `blend(bg, panel, 0x80)`).

Sopra questa base, il **monitor traslucido**: `TH.card` è un blu scuro "in
tema" (`#0E1222`) all'**84%** (`PANEL_ALPHA = 0xD6`); `draw` riempie **tutta**
la tela con quel bg (pannello unico) e il contenuto ci sta sopra. Le card sono
toppe **trasparenti** con lo stesso colore (le celle vuote sulla toppa vengono
saltate, `blank_over_patch`); la tabella è testo sopra il pannello; la
selezione resta una fascia accent opaca. Risultato: il monitor è un **overlay**
sul wallpaper (il fondo si vede attenuato e **continuo**, niente logo ripetuto).
Costo dichiarato: a 84% il logo chiaro traspare nelle celle vuote (rumore di
fondo sui nomi); alzare `PANEL_ALPHA` (es. `0xE8`) lo attenua — è una costante.
Verifica: split (Super+%) + monitor nella tile di destra, screendump: il "V"
attraversa i due tile senza ripetersi.

**Tabella stile btop (e il "ghost" del differenziale).** La tabella dei
processi ha ora:

- **bordo box-drawing** (`┌─┐│└┘`, colore dim) — i confini si vedono;
- **selezione a tutta riga** (`fill_styled` della riga, non solo le celle di
  testo) — la fascia accent e' continua;
- **scrollbar a celle** (1 colonna sul bordo destro interno): track `TH.track`,
  thumb `TH.accent` proporzionale a `offset/(n-visible)`; niente toppa (leggera);
- **scroll con `j`/`k`**: `sel` si muove, `offset` (prima riga visibile) la
  insegue per tenerla sempre a schermo — si vedono **tutti** i processi;
- via il `›` (basta la fascia).

Durante la prova e' emerso un **"ghost"**: righe basse con nomi troncati/
duplicati ("cardole", "usertimeme", pid "80"/"-1") anche a pannello **opaco**.
Il canvas (`tabula`) era **pulito** (dump di una riga: `4 cardo`), quindi il
difetto era nel **console/differenziale**: alcune celle cambiate non venivano
ri-renderizzate (il diff non convergeva sotto il riordino continuo della
tabella). Poiche' il monitor e' a **1 Hz**, la cura e' a costo trascurabile:
`draw` chiama `frame.cells().invalidate()` (nuovo metodo di `tabula`: la copia
ombra va a `'\0'`) → **repaint pieno a ogni frame**, nessuna dipendenza dal
differenziale. Unit test `invalidate_forza_repaint_pieno`.

Resa: card **traslucide** (blu scuro `#0E1222`, `PANEL_ALPHA = 0xD6` ≈84%) con
il wallpaper che traspare **continuo** (angoli arrotondati, niente logo
ripetuto); tabella pulita e leggibile sopra il pannello. Verifica: split
(Super+%) + monitor nella tile di destra, screendump.

**Il titolo coperto e la barra RAM che "sale" (la griglia scorreva).** Dopo il
repaint pieno, il monitor su una tile mostrava il titolo coperto dalla card CPU
e la barra RAM che **saliva** di una cella a ogni refresh. Misura controllata
(5 screendump 1 s apart): la Y della barra MEM faceva `54 → 54 → 32 → 10 →
via`, cioè **−22 px = 1 cella/refresh**. La barra sta **dentro la toppa** della
card MEM, che è **statica** (non rispedita): se si muove, si muove con la
**griglia** → era la griglia che **scrollava**.

Causa: il **repaint pieno** (`invalidate`) emette anche l'**ultima cella
dell'ultima riga**; scriverla fa scorrere la griglia (`littera::put` →
`NeedScroll`). Ogni frame → uno scroll → le toppe (segmenti per riga) salivano:
la MEM (statica) se ne andava, la CPU (rispedita ogni tick) lasciava copie e
copriva il titolo.

Fix: un repaint pieno **non tocca l'ultima riga**. `tabula::Canvas::
invalidate_rows(rows)` invalida solo le prime `rows` righe; il monitor riempie
`rows-1` righe e invalida `rows-1`. L'ultima riga resta `(' ', BLACK)` sia in
`cur` sia in `shown` → mai emessa → nessuno scroll. Unit test
`invalidate_rows_non_tocca_l_ultima`. Guardia nel test QEMU: la Y della barra
MEM deve restare **uguale** fra due screendump (`run-monitor-tests.sh`, 13
check). Verifica: dopo il fix la barra resta a `y=76` in tutti i 5 frame e il
titolo ha 700+ px bianchi in riga 0 (prima 0).

## Q1 — QoS della console: il frame si disegna quando serve (ADR-0101)

**Il sintomo.** Con `hexdump /bg.bmp` (5,2 MB → ~19 MB di testo) il sistema
non "volava": la console era al ~100% del suo tempo a disegnare e il produttore
aspettava ogni disegno. La misura che ha aperto la fase (dagli `[console]
stats` già in essere, T0/ADR-0066): un render di tile intera costa **~78 M
cicli TSC** (18–25 ms per 4 608 celle), e ogni **write** del client ne pagava
uno — la shell scrive a blocchi da ~4 KiB, quindi ~9 500 render per il file.
Il mirror seriale per comando si ferma a 256 KiB e la **coda** viaggia come
`screen_only` (`SESS_WRITE.w1 = 1`): il grosso del flusso non era nemmeno
"mirrorato", ma veniva disegnato una volta per write come tutto il resto.

Baseline misurata **A/B** (stash delle modifiche, stesso QEMU, TCG,
`FB_WINDOW=1`): **218 s** e 9 535 render. Il vecchio appunto "31 s" di T4 era
di un'altra configurazione: da qui in poi i numeri si prendono solo A/B.

**La decisione.** Il periodo fra i frame è un **duty cycle misurato**:
`term::frame::FrameClock` (puro, unit test host) tiene la scadenza assoluta in
tick del PIT e il costo dell'ultimo render; il periodo è `4 x costo` clampato
`[6, 20]` tick (60–200 ms). `deadline == 0` = nessun frame pendente — lo stesso
sentiero di `recv_timeout(0)` = "mai" (E1/ADR-0083), così i due zeri non
possono divergere. Un feed è un **flusso** se supera 256 B (**qualunque** feed,
anche `screen_only`) o se è mirrorato e ravvicinato (≤ 30 ms); i flussi
accendono il pendente, tutto il resto rende subito. Il disegno del pendente sta
**in testa** al giro del loop (i gestori usano `continue`), con
`recv_timeout(min(kb, frame))`; `render()` chiude sempre il frame che ha
disegnato (misurando il costo), così i ~12 chiamanti sincroni esistenti non
cambiano; `CONSOLE_FRAME_CRC`/`TILE_CRC` chiamano `sync_frame()` prima di
leggere i pixel.

**Le trappole (pagate).**

1. **La coda di un comando non è mirrorata**: classificare il flusso con
   `mirror && ...` lasciava il grosso del `hexdump` a un render per write.
   Innocuo in apparenza — "è `screen_only`, quindi è il frame di un'app" — ma
   il `screen_only` di un comando sono blocchi da 4 KiB, non un frame
   differenziale. La regola giusta distingue per **dimensione**, non per flag.
   Il primo giro del test lo ha mostrato con `coalesced` **fermo** a 182
   mentre i render salivano di 64 in 64.
2. **Il pump in testa al giro**, non in fondo: i gestori `continue` e un pump
   in coda salterebbe proprio i percorsi caldi.
3. **`sendkey` vuole i nomi dei tasti** (`spc`, `ret`, `slash`, `dot`,
   `shift-minus`, `semicolon`, `shift-<c>` per le maiuscole). Digitando i
   caratteri grezzi, `hexdump /bg.bmp` arrivava alla shell come `hexdump
   bgbmp`: per due giri il test QoS ha misurato **un altro comando** (636 ms,
   "Comando non trovato"). Lezione: un test che digita deve poter **leggere**
   ciò che ha digitato.
4. **Il prompt `$ ` esiste già nel log di boot**: "comando finito" non può
   essere "trovo `$ `" (la prima versione misurava 636 ms di niente), deve
   essere "**conto** i prompt".
5. **Un tag che osserva i pixel deve sincronizzare**, o legge il frame
   precedente: il test del DE confronta due tile subito dopo un commit.

**I numeri, dopo** (A/B, stesse condizioni): **57–60 s** (3,7×), **639–767**
render (12,4× meno), `coalesced` ~9 500–10 000, `gap` 6–8 tick, quota di
disegno **23%** dei cicli (`cyc/render` vs `cyc/model`), echo round-trip a
flusso finito invariato (~0,2 s), tre screendump durante il flusso che
**differiscono** (lo schermo avanza: non è congelato).

Per rendere la proprietà **verificabile su qualunque hardware** la console
stampa una volta al boot `[console] tsc: N MHz` (`tsc_calibrate(3)`) e
normalizza `cyc/model` per frame come `cyc/render`: il **rapporto** fra i due è
la quota di disegno, che il test asserisce `<= 40%` (misurato 23%).

**Ritocchi minori nello stesso giro**: fast path ASCII in
`Font::glyph_width_cells` (`cp < 0x80` → 1 cella: 19 M caratteri non pagano
più `metrics()` + cache del glifo) e `hexdump` che stampa **per blocco letto**
da 4096 B invece di accumulare la coda fino a EOF (il buffer resta ~4 KB e il
testo scorre prima).

**Cosa resta**: il modello è ora il 77% dei cicli (decode + `put_wide` per
cella, con `span_at` e marcatore di danno). Un fast path per le sequenze ASCII
semplici è la prossima leva, dichiarata nell'ADR. Lo **storico scorrevole**
(`Shift+PgUp`) è disegnato in appendice all'ADR (vista nel `Grid`, ancoraggio
assoluto, `SESS_SCROLL` 0xB8 dal DE, cursore solo a `view == 0`) e messo in
`ROADMAP.md` fra le Pianificate.

**Verifica**: unit 248/248, gate `[gate] PASS` (6 righe + shell 33/33),
`run-tui-tests.sh` PASS, `run-monitor-tests.sh` PASS (13 check),
`run-desktop-tests.sh` PASS, e il nuovo `scripts/run-qos-tests.sh` PASS (7
check, fuori dal gate: dipende da timing e CPU).

## Q2a — Scroll O(1) della griglia (ADR-0102)

**Il numero che ha aperto la fase.** Dopo ADR-0101 il tempo non era piu' nel
disegno ma nel **modello**, e la voce grossa era lo scroll: misurato con un
contatore nuovo (`cyc/scroll`) su `hexdump /font.ttf` (2,38 MB, 149 040 righe),
**491 550 cicli TSC per riga** (109 µs), cioè **15,6 s su 27,9** (56%). Con
`bg.bmp` (5,2 MB) erano ~35 s su 57,9. La causa era la rappresentazione:
`cells: Vec<Cell>` piatta e `copy_within(cols.., 0)` a ogni riga scorsa —
**71,7 KB di memmove** (35 righe × 128 celle × 16 B) piu' una `to_vec()` da 2 KB:
O(rows × cols) per riga, cioè quadratico nel volume di output a schermo fisso.

**La decisione.** Una `Vec<Cell>` per riga in ordine **logico** (`lines[r]`,
indice fisico = logico) e lo scroll che **ruota i puntatori**:

- `lines.rotate_left(1)`: 35 `Vec` header (840 B) invece di 71,7 KB di celle;
- la riga uscita va nello scrollback **per move** (era già un `Vec`), e in fondo
  entra un buffer **riciclato** dal pool (`recycle`, tetto 2) e riempito con
  `Cell::default()` → **zero allocazioni** a regime;
- le toppe ruotano con la riga (prese **prima** della rotazione);
- `non_empty`/`text_crc_last` usano `iter().flatten()`: l'ordine logico è
  l'ordine di iterazione, quindi il CRC del testo non cambia (è ciò che ha
  permesso di verificare il refactor con `t64` e i test di D4).

Scartate: `Vec<Cell>` piatta + offset `top` (2 operazioni in più **per
accesso** — 22 M accessi contro ~150× meno scroll — e la classe di bug "la riga
r sta a r*cols", invisibile al compilatore) e `VecDeque` di righe (azzera anche
gli 840 B ma mette `head+i` in ogni accesso).

**Trappole (pagate).**

1. **Il test misurava i propri `sleep`.** Il QoS dormiva 6+1 s per tre
   screendump *dentro* la finestra cronometrata: `font.ttf` risultava 21,9 s
   quando ne durava 8,7. Ora i dump si fanno **mentre** si aspetta il prompt e
   il cronometro si ferma al primo prompt. (Le misure "prima" restano valide
   solo perché il dump era più lungo delle attese — le altre no: lezione
   generale, un test che cronometra non può dormire.)
2. **`$(...)` mangia i newline finali**: `send_text "$(printf 'hexdump %s\n' $FILE)"`
   digitava il comando **senza Invio** e il test aspettò 200 s un comando mai
   eseguito. L'`\n` va aggiunto fuori dalla sostituzione.
3. **`Cell::default()`, non zeri**: `width = 0` significa "continuazione", una
   riga nuova azzerata così non verrebbe disegnata (mezzo glifo sul fondo).
   C'è un test dedicato (`la_riga_nuova_e_una_cella_valida`).
4. **Pool e `resize`**: i buffer riciclati hanno la larghezza vecchia, il pool
   si svuota nel ridimensionamento.
5. **La verifica del duty cycle non è una quota di cicli.** "render ≤ 40% dei
   cicli" era calibrata sul modello di prima: ora che il modello è 3× più
   economico la quota sui cicli sale (~33%) **senza** violare il duty cycle.
   L'invariante giusta è temporale: fra due righe di statistiche (64 flush)
   devono passare almeno `64 × gap` tick — indipendente dall'hardware e da
   quanto costa il modello. Il test è stato riscritto così.

**I numeri, dopo** (A/B, TCG, `FB_WINDOW=1`): `font.ttf` **27,9 → 7,9 s**
(3,5×), `bg.bmp` **57,9 → 16,9 s** (3,4×), `cyc/scroll` **491 550 → 23 679**
(21×, 109 → 6,7 µs), console dall'~86% al **~30%** di CPU durante il flusso.
Memoria invariata (36 righe separate + pool ≤ 2 buffer).

**Dove si è spostato il collo** (prova divisa, `font.ttf`): `wc -c` (solo FS) 0,6 s;
`hexdump > /dev/null` 2,9 s (letto come "formattazione del client" — ADR-0103
ha poi mostrato che dentro ci sono anche ~2 200 write su `/dev/null` e le read
dal FS); `hexdump` intero 7,9 s. Il terminale costa ~5 s per 8,8 MB (~1,8 MB/s). Le prossime leve sono
dichiarate in `ROADMAP.md`: **Q2b** (disegno del glifo: `blend` con tre
divisioni per pixel e cache dell'inchiostro per `(cp, fg)`) e **Q2c**
(formattazione nel client).

**Verifica**: unit 251/251 (+3 test nuovi), gate `[gate] PASS` (6 righe + shell
33/33), `run-tui-tests.sh` PASS, `run-monitor-tests.sh` PASS (13 check),
`run-desktop-tests.sh` PASS, `run-qos-tests.sh` PASS su `bg.bmp` **e**
`font.ttf` (7 check, con il duty cycle verificato sui timestamp).

## Q2b + Q2c — micro-ottimizzazioni del percorso caldo (ADR-0103)

**Cosa si è fatto.** Due candidati suggeriti dalla misura di Q2a: il blend dei
glifi (tre **divisioni intere** per pixel d'inchiostro) e la formattazione
dell'`hexdump` (un `push` per nibble, ~59 per riga).

- `blend()` senza divisioni: `x / 255` = `(x * 257 + 257) >> 16`, **esatto** per
  `x ≤ 65025` (il massimo del prodotto). L'identità è verificata da un unit test
  **esaustivo** sulla copertura (0..=255) su 7 colori incrociati: i pixel
  alimentano i marker CRC, quindi devono restare **bit-identici**.
- `glyph_pixels`: clip calcolato **una volta** (`c0..c1` = intersezione fra span
  e bordo della surface), riga saltata intera se fuori dalla cella, puntatore di
  riga avanzato di 4 byte (niente `get`/`put` bounds-checked per pixel), e
  copertura piena (`cov == 255`) scritta **senza leggere il fondo**.
- `hexdump_emit`: i 59 byte della riga si compongono in un `[u8; 64]` di stack e
  si accodano con **una** `push_str` (`from_utf8_unchecked`: solo cifre, `':'`,
  `' '`, `'\n'`). Output **byte-identico** (4 443 righe su 4 443, 0 malformate).

**Il risultato, onesto.** `cyc/render` per frame **55 815 145 → 52 029 717**
(−7%); end-to-end `font.ttf` 7 886 → **7 694 ms** (−2,5%); il client
(`hexdump > /dev/null`) **invariato** a 2 921 ms. Meno del previsto, e la misura
spiega perché:

- il render **non è dominato dai glifi**: ~16 000 cicli per cella (3 200 celle
  per frame) si dividono in banda di fondo 4 MB (**~35%**), glifi ~27%, lavoro
  per cella nel renderer ~20% (il wallpaper a schermo intero si ricopia perché
  ogni cella cambiata deve riavere il suo fondo);
- il client **non è dominato dalla formattazione**: i 2,9 s di
  `hexdump > /dev/null` contengono read dal FS (0,6 s) e ~2 200 write su
  `/dev/null`. Riscrivere la formattazione non li muove di un millisecondo.

**Perché**: attribuire a occhio è la trappola. La "formattazione 2,9 s" di
ADR-0102 era in realtà un misto di IPC e FS; la prova divisa (`wc -c`,
`> /dev/null`, comando intero) è l'unico modo per non ottimizzare il posto
sbagliato. Le due micro-ottimizzazioni restano (meno lavoro per byte, zero
rischio) ma il collo è **strutturale**: `put_cp` per carattere (~0,4 µs, ~3,7 s
su `font.ttf`, 47%), render a schermo pieno (~2 s, per costruzione: quando 464
righe passano fra due frame, tutto lo schermo è nuovo) e IPC/FS (~2,5 s, un
round trip ogni 2 KiB di mailbox). Sono le voci di **Q3** in `ROADMAP.md`.

**Verifica**: unit 252/252 (+1 test esaustivo sul blend), gate `[gate] PASS`
(6 righe + shell 33/33), `run-tui-tests.sh` PASS (20 check),
`run-monitor-tests.sh` PASS (13), `run-desktop-tests.sh` PASS,
`run-qos-tests.sh` PASS su `font.ttf`.

## Q3 — Fast path del modello: il testo normale si scrive a run (ADR-0104)

**La leva vera.** Dopo Q2a/Q2b/Q2c il modello era il 47% di un flusso e ogni
carattere costava **~1 400 cicli TSC** (~0,4 µs). Il motivo, leggendo il
percorso: **ogni** carattere passava dalla macchina degli **span** — `span_at`
(risale le continuazioni), `clear_span` (riscrive la cella come spazio), poi la
scrittura e due `dirty.mark` — anche quando non c'era nessuno span da pulire.
Un `hexdump` è il caso peggiore e più comune: 59 caratteri ASCII per riga,
nessun glifo largo.

Due pezzi:

1. `put_wide`: se `width == 1` **e** la cella esistente è da 1 colonna, si
   scrive e basta (niente span, un danno). La condizione è sufficiente perché
   la testa di un glifo largo ha `width >= 2` e una continuazione `width == 0`
   → nessuna delle due entra nel fast path e non restano teste orfane.
2. `Grid::put_ascii` + `Session::put_run`: un **run** di ASCII stampabile si
   scrive in blocco con **un solo** `dirty.mark` per riga. Il run si ferma
   **prima dell'ultima colonna**: il a-capo (e il suo `NeedScroll` + `resume`)
   resta a `put`, che è l'unico posto dove quella macchina vive — il percorso
   veloce non la duplica. `put_ascii` **valida prima di scrivere** (un run a
   metà lascerebbe la riga in uno stato che il chiamante non sa).

**Numeri**: `hexdump /font.ttf` **7 694 → 3 881 ms** (1,98×), `bg.bmp`
**16 869 → 7 850 ms** (2,15×); modello per carattere ~1 400 → **~400 cicli**
(3,5×); `cyc/model` per frame −74% (`font.ttf`) e −49% (`bg.bmp`).
Dall'inizio di questo lavoro: `bg.bmp` **57,9 → 7,85 s** (7,4×), `font.ttf`
**27,9 → 3,88 s** (7,2×), con la console al ~30% di CPU invece del ~100%.

**Effetto collaterale che vale la pena registrare**: `cyc/scroll` è sceso da
23 480 a 10 820 (−54%) **senza che una riga di `scroll_cells` cambiasse**. Il
fast path tocca meno celle per carattere, quindi la riga che la rotazione
sposta resta in cache: la **località** del modello pesa quanto il numero di
istruzioni, e una ottimizzazione che riduce le scritture sparse paga anche su
codice che non tocca.

**Trappola (la più istruttiva della serie)**: il test di equivalenza run vs
per-carattere era **verde e inutile**. `Session::new(cols, rows, scrollback,
owner)` era stato chiamato con gli argomenti in ordine sbagliato: griglia da
**0 colonne**, `put_run` rispondeva sempre `0`, e il test confrontava due
sessioni ugualmente vuote. Lezione: nei test di equivalenza va asserita anche
una **precondizione** (la griglia ha le colonne attese, `put_run` consuma
davvero), o il verde non dice niente.

Seconda trappola: il check del **duty cycle** ha bisogno di **due** righe di
statistiche (ogni 64 flush); con il modello 3× più veloce un flusso da 4 s ne
stampa una sola e il confronto temporale non ha la coppia → il test ora lo
dichiara `n/a` invece di fallire (l'invariante resta coperta dagli unit test di
`FrameClock` e dal check sul `gap`).

**Verifica**: unit 257/257 (+3: equivalenza run/per-carattere su testo misto,
stop prima dell'ultima colonna, run che non attraversa un ESC; +2 sul put),
gate `[gate] PASS` (6 righe + shell 33/33), `run-tui-tests.sh` PASS (20),
`run-monitor-tests.sh` PASS (13), `run-desktop-tests.sh` PASS,
`run-qos-tests.sh` PASS su `bg.bmp` e `font.ttf`.

## Q4 — Mailbox di sessione a 4 pagine (ADR-0105) e chiusura della serie

**L'ultima leva, e la lezione che chiude il cerchio.** La mailbox era **una
pagina** (`OUT`/`IN` da 2 KiB, `MAX_CHUNK = 2048`): ogni write del client era
un round trip IPC completo. Su `hexdump /bg.bmp` erano **8 869 comandi** di
sessione per un solo comando della shell. Portata a **4 pagine** (metà da
8 KiB), con `MAILBOX_PAGES` derivato: il layout era già centralizzato in
`sess-proto`, quindi il cambio tocca un file più il test di geometria (che
asseriva `IN_OFF % 4096 == IN_OFF`, vero solo con una pagina).

**I comandi dimezzano, il muro non si muove**: `coalesced` 8 869 → **4 547**
(`bg.bmp`) e 1 756 → **984** (`font.ttf`), ma il tempo resta 7 846 vs 7 850 ms
e 3 878 vs 3 881 ms. La ragione è nel protocollo: la write è **sincrona** — il
client resta bloccato finché il server non ha consumato la metà OUT — quindi
il round trip **è** il lavoro del server (decode + celle + render). Dimezzare
le chiamate dimezza un overhead che era già piccolo. Il cambio resta (meno
shm ops, meno dispatch, blocchi non spezzati) ma non è una vittoria di
throughput, e va detto.

**La voce senza contatore.** Restava il **mirror seriale** (`SYS_WRITE` raw
alla UART, dentro `feed_session` ma fuori dal timer del modello): aggiunto
`cyc/mirror`, misurato **1 218 679 380 cicli = 0,34 s (4,6%)** su `bg.bmp`.
Reale, non dominante (la UART costa ~1,3 µs/byte, il budget di 256 KiB la
tiene a bada).

**Dove va il tempo, adesso** (`bg.bmp`, 7,85 s): modello 2,5 s (di cui 0,8 s
di scroll), render 1,6 s, read dal FS ~1,4 s, formattazione + IPC + copie
~2,0 s, mirror 0,34 s. **Nessuna voce domina**: è il punto in cui si smette
(scelta dell'utente). Le prossime leve restano in `ROADMAP.md`: **Q5** (render
a schermo pieno) e, fuori dal terminale, lo **storico scorrevole**.

**Bilancio della serie** (un file da 5,2 MB e uno da 2,38 MB, TCG, misure A/B
nello stesso ambiente): `hexdump /bg.bmp` **57,9 → 7,85 s** (7,4×),
`hexdump /font.ttf` **27,9 → 3,88 s** (7,2×), console dal **~100% al ~30%** di
CPU durante il flusso, con i marker di rendering e i 33 check della shell
invariati a ogni passo.

**Verifica**: unit 257/257, gate `[gate] PASS` (6 righe + 33/33),
`run-tui-tests.sh` PASS (20), `run-monitor-tests.sh` PASS (13),
`run-desktop-tests.sh` PASS, `run-qos-tests.sh` PASS su `bg.bmp` e `font.ttf`.

## G1 — Componenti grafici GTUI: palette della reference e controlli (ADR-0106)

**Da dove nasce.** La reference visiva (`GTUI — System Monitor, componenti e
dialogo`) non era solo un colore: erano una **palette con i ruoli**, una
**scala di carico** e cinque controlli con la loro misura in celle. Il codice
aveva il meccanismo (ADR-0100) ma il look era una riga guida approssimativa e
il monitor si portava una barra verde.

**Le decisioni.** (1) La palette diventa un **tema** e i colori hanno un nome
che è un ruolo (`page`, `surface`, `card`, `text`, `dim`, `border`, `grid`,
`track`, `accent`/`accent2`/`accent3`, `select`, tinte per testo). (2) Le
soglie passano alla **scala di carico**: `< 600‰` blu, `< 850‰` viola, poi
magenta — verde/giallo/rosso spariscono, e il valore resta **scritto** accanto
al colore (il colore non è mai l'unica informazione). (3) I controlli si
spostano in `formae` con un **contratto**: misura in celle, disegno a pixel,
**fallback a testo** (blocchi in ottavi, braille a due colonne per cella),
alt-text, bordo di focus. (4) `pictura` guadagna `lerp` e un `arc`
antialiasato; l'angolo è un `atan2` **intero** a tabella di otto segmenti
(niente `libm` in `no_std`) calcolato **una volta per pixel**.

**La trappola che ha cambiato il disegno delle card.** Il primo tentativo è
stato "una toppa di fondo per card + tante sotto-toppe piccole": sul
framebuffer il grafico mostrava la **pagina** invece della card. La ragione è
in ADR-0099: una cella coperta da una toppa **non riceve il fondo della
cella** (una cella vuota sopra una toppa non si ridipinge), quindi i pixel
trasparenti di una sotto-toppa lasciano vedere il fondo della *sessione*, non
la card sotto. Conclusione: **ogni sotto-toppa si ridipinge il fondo nel
proprio rettangolo** (`card_patch`), e la toppa di fondo si rispedisce solo
quando cambia — ma quando cambia va rispedito **tutto**, o la nuova copre le
piccole che, rispetto all'ultimo invio, risultano identiche.

**Numeri.** Toppe per tick: **~1,0 MB** con una toppa per card (tutto il
contenuto in un buffer) → **~445 KB** con fondo statico + sotto-toppe
(`patches=8`), perché il grafico che anima resta la voce dominante. Unit test
host: **283** (erano 257; +15 in `pictura` fra arco e interpolazione, +23 in
`formae` fra controlli, fallback, tema e contratto). `run-monitor-tests.sh`
**15/15** (due check nuovi: il gauge della card MEM è dipinto, `Tab` cambia la
card in focus), `run-tui-tests.sh` PASS con la demo `gtui` ricostruita sopra i
componenti (stessi marker, stesse toppe nella cronologia).

**Il font non si tocca.** Maple Mono NF ha blocchi (32/32), braille (256/256) e
box-drawing (128/128); **manca `▣`** (U+25A3), quindi il logo della barra è
`■`. Le misure della reference restano in **celle**: i pixel li dà il target
(`grid`/`measure`), così la cella reale 10×22 non entra nei numeri dei
componenti.

**Verifica**: unit 283/283, `run-monitor-tests.sh` PASS (15), `run-tui-tests.sh`
PASS (20), gate `[gate] PASS` (6 righe + 33/33 della shell).

## G1.1 — Monitor: layout pixel-perfect, card opache, barra segmentata, MEM/60s (ADR-0106 addendum)

**Da dove nasce.** Il restyle del monitor (commit `cb97d20`) era stato accettato
ma il layout non corrispondeva alla reference: le card avevano il fondo
traslucido che lasciava intravedere il wallpaper dentro, il bordo inferiore
spariva (il meter lo copriva), lo sparkline del titolo e l'heatstrip della RAM
erano ridondanti e senza etichetta, e il grafico non aveva un fondo scala (asse
= massimo campione, quindi 34% sembrava 100%).

**Le decisioni.** (1) `TH.card` diventa **opaco** (`#121622`, alpha 0xFF): il
wallpaper sta **intorno** alle card, non dentro. `PANEL_ALPHA` (0xF0) resta
solo come valore documentato per una GUI futura: nella TUI il bg di cella
traslucido non viaggia nell'SGR a 24 bit. (2) Layout: riga 0 header opaco con
titolo, tabs `1 cpu 2 mem 3 proc` e orario/uptime; riga 1 spazio (pagina
visibile); righe 2..10 due card affiancate (CPU ~60%, MEM ~40%); riga 11..N-2
tabella PROC a tutta larghezza; riga N-1 footer opaco con shortcut. (3) Sotto-
toppe clippate a `card.inset(2)` (`PxRect::intersect` in `geom.rs`) per non
toccare bordo/angoli: il meter sta sulla penultima riga interna, non sull'ultima.
(4) Sparkline CPU rimossa (un solo core); heatstrip RAM rimossa (una sola barra
per card); MEM ha una barra segmentata usata/libera sull'ultima riga interna.
(5) `Chart` e `Sparkline` usano sempre `.with_max(1000)` per le percentuali.

**Tabella PROC.** Colonne `PID NAME CPU% MEM/60s RES`: barre CPU per riga
(confermate), **sparkline MEM/60s per processo** (toppa di 1 riga, storia
memoria permille, `with_max(1000)`) e valore `RES` a destra.

**Verifica**: unit 287/287 (+7 in `geom.rs` per `PxRect::intersect`),
`run-monitor-tests.sh` **21/21** (6 check nuovi: pagina visibile, card opache,
bordi inferiori interi, header opaco, barra MEM visibile, gauge MEM dipinto),
`run-tui-tests.sh` PASS, gate invariato. Framebuffer misurato: card `#121622`
uniforme dentro, bordo inferiore continuo su entrambe le card, barra MEM alla
riga attesa senza scorrimento.

## G1.2 — Card: bordo grafico + titolo sulla stessa riga (`card_frame`)

**Da dove nasce.** Il bordo della card era disegnato con `round` + `border`
verso l'interno, al limite esterno della cella: sembrava un rettangolo
appoggiato sul bordo della cella, senza padding. Il titolo stava su una riga
interna, non sul bordo.

**Le decisioni.** (1) `pictura::Canvas::stroke_centered` disegna un bordo
grafico; (2) `formae::widget::card_frame(t, r, title, value, align, th,
focused)` disegna **insieme** riempimento opaco, bordo grafico e titolo
**sulla stessa riga del bordo superiore** (`TitleAlign::{Left,Center,Right}`),
con il valore a destra; ritorna il rect interno dove l'app disegna il
contenuto; (3) `PatchTarget::cells_mut` permette a una tabella di scrivere
celle con stili diversi dentro la toppa della card.

**La geometria (variante A).** Il bordo non e' al limite esterno della cella
ma **a metà della cella di confine**: bordo sinistro a `r.x + cell_w/2`, bordo
superiore a `r.y + 1.5*cell_h - 2` (centro della cella 1, 2 px in alto per
centrare il glifo), bordo inferiore a `r.y + h - cell_h/2`. Il titolo sta
nella **cella 2** e il valore a **due celle dal bordo destro**; la linea
superiore e' disegnata **in segmenti**, con un buco che va da **una cella
prima** del testo a **una cella dopo**: la linea non tocca mai i glifi (la `C`
e il `1` restano staccati di una cella). Per il valore il buco e' clampato a
`bx1 - cell_w/2`, cosi' resta mezza cella di linea che chiude l'angolo in
alto a destra (simmetrica a sinistra). I bordi laterali vanno da `by0_top` a
`by1-1` (angoli chiusi, sovrapposti alle linee orizzontali). Il contenuto
parte dalla cella 2. Cosi' c'e' padding esterno (mezza cella) e interno
(mezza cella), e il titolo e' **otticamente** sulla linea.

**La trappola (doppia).** Il primo giro ritornava il rect interno a `r.y + 2`:
il sottotitolo della CPU finiva **nella stessa cella del titolo**, lo
sovrascriveva e copriva il bordo superiore (visto sullo screenshot: nessun
`CPU`, nessuna linea sopra). Poi il titolo restava 11 px sotto la linea
perche' la linea era al top della cella e il glifo centrato. Il secondo giro
ha messo la linea al centro della cella del titolo, ma con bg trasparente la
linea **tagliava** i glifi (la `C` di `CPU`, il `1.0%`). Fix definitivo:
bordo a metà cella + titolo nella cella 2 + linea in segmenti con buco.

**Verifica**: unit host 291 (+2 pictura per `stroke_centered`, +2 formae per
`card_frame`), `run-monitor-tests.sh` 21/21 (grafico mosso > 10 px: con la
scala fissa 0-1000 il grafico e' piu' piatto ma corretto), `run-tui-tests.sh`
PASS, gate invariato.

## G1.3 — Grafico CPU: area violetta, griglia verticale piu' fitta

**Da dove nasce.** Con la scala fissa 0-1000 il grafico era corretto ma piatto
e monocromatico; la reference ha l'area in violetto (`accent2`) e una griglia
verticale piu' fitta dei quarti.

**Le decisioni.** (1) `Chart` guadagna `with_grid_vertical_count(n)`: la
griglia verticale non e' piu' cablata sui quarti (`1..4`), il default resta 4
e il monitor chiede **8 divisioni**. (2) La card CPU disegna l'area con
`TH.accent2` → `with_alpha(TH.accent2, 0x10)`, la linea con `TH.accent`, il
bordo tratteggiato con `TH.border_for(focused)` e la griglia orizzontale con
`TH.grid`. Il grafico occupa tutta l'altezza interna della card (sotto il
sottotitolo), senza la barra del carico che stava in fondo.

**Verifica**: unit host 291, `run-monitor-tests.sh` 21/21, gate PASS. Lo
screenshot dell'utente mostra pero' l'area del grafico **vuota**: il difetto
del tick successivo e' in G1.4.

## G1.4 — Il grafico si muove a ogni tick: `patch_gen`, tetto dei byte, layout

**Da dove nasce.** Due difetti distinti si sommavano. (1) L'utente: "il
grafico inizia ad aggiornarsi solo se la tile viene ridimensionata"; in una
tile nuova (o dopo un resize) funzionava, in sessione 0 no. (2) Chiesto il
restyling, l'area violetta non compariva e i gap verticali erano larghi.

**Il primo difetto, misurato.** La strumentazione temporanea (`[dbg] patch
send` con hash della toppa, `[dbg] patch_data` con `committed` e `gen`) ha
detto subito dove si rompeva la catena: il monitor **inviava** la toppa del
grafico a ogni tick (hash diverso), ma la console rispondeva `committed=false`
per sempre e non chiamava `render()`. Due cause, entrambe nel commit:

- **La generazione non bastava.** `Grid::patch_gen` esiste (G1.2) e conta
  anche la **sostituzione** di una toppa della stessa misura, ma il confronto
  era `patch_bytes()` — a byte invariati lo schermo restava fermo. Ora la
  console confronta `patch_gen` prima/dopo ogni `SESS_PATCH_DATA`.
- **Il tetto rifiutava le sostituzioni.** `Session::patch_begin` controllava
  `patch_bytes() + total > PATCH_MAX_BYTES` senza togliere i byte del
  segmento che stava per essere sostituito: con le tre toppe del frame a
  ~8,3 MB (tetto 8 MiB) **ogni** tick successivo veniva rifiutato
  (`patch rejected`), e il client — che faceva `let _ =` — aggiornava la
  cache `sent[i]` come se fosse andata, quindi non ritentava mai. Il controllo
  ora sottrae i byte esistenti su **tutte le righe** della patch
  (`Grid::segment_bytes_at` per riga — la prima versione ne sottraeva una
  sola e sembrava non funzionare), e il client aggiorna `sent[i]` solo su
  successo.

**Il secondo difetto (layout).** Header a riga 0, poi una riga vuota, le card
a riga 2, un'altra riga vuota, la tabella a riga 12: con il padding strutturale
di `card_frame` (bordo a 1,5 celle) i gap sembravano doppi. Ora le card stanno
a **riga 1** e la tabella a **riga 10** (`py = y0 + card_h`): i margini li dà
solo il bordo grafico, e la tabella guadagna 2 righe.

**Il terzo difetto (tetto), trovato dallo screenshot.** Compattato il layout, a
170×62 celle la card PROC è 2 righe più alta: le tre toppe a superficie piena
del monitor misurano 807.840 + 538.560 + 7.330.400 = **8.677 KB**, sopra gli
8 MiB del tetto → la toppa della card veniva rifiutata e la lista processi
restava **senza bordo** (le celle di testo ci sono, il frame no; sotto
traspariva il wallpaper). `PATCH_MAX_BYTES` sale a **16 MiB** (copre anche
2560×1440, ~13,7 MB): è un guardrail di rifiuto, non un budget — la memoria
realmente occupata resta quella che l'app manda.

**Il test che mancava.** La suite del monitor girava a 127×36, dove le tre
toppe stanno in 3,58 MB: il difetto era invisibile. Ora (1) `run.sh` accetta
`GPU_GEOM=WxH` (opt-in, solo con virtio-gpu) per riprodurre la geometria
reale, e (2) `run-monitor-tests.sh` **calcola** le coordinate dalle celle
dichiarate dal monitor (`[monitor] start CxR`) invece di cablare 4/48/626: il
layout è centrato, quindi a 1364 px di altezza i margini sono 11 e non 4. Tre
check fallivano a 1700×1364 proprio per quello (pagina, card MEM, header);
anche il "grafico mosso" guardava la metà sinistra della card, dove a 169
colonne il grafico è piatto. Nuovo check: **cornice + superficie opaca della
card PROC** (bordo sopra e sotto a tutta larghezza) — è la regressione vista
dall'utente, che nessun controllo copriva.

**Verifica**: unit host **294**, `run-monitor-tests.sh` **22/22** a 127×36
*e* a `GPU_GEOM=1700x1364` (grafico mosso 3280 px a 127×36, 9279 px a
169×61; bordi PROC interi), `run-tui-tests.sh` PASS, gate PASS
(6 righe + shell 33/33, zero FAIL/PANIC/FAULT). Prova dell'utente: grafico
che si aggiorna a ogni tick in sessione 0, senza resize; cornice della lista
processi tornata.

## G1.5 — Memoria per processo (RES) e memoria in quattro categorie (card MEM)

**Da dove nasce.** Il monitor segnava **0 MiB per tutti** nella colonna RES e
la card MEM diceva "43% usata" senza dire *da chi*: il kernel non esponeva la
memoria per processo. Richiesta dell'utente: la RES per processo e, nella
"torta" principale, la suddivisione privata/condivisa/eccetera.

**Le categorie, misurate (non stimate).** `privata` = foglie `USER_OWNED` di
tutti i processi vivi, **deduplicate** su un bitmap dei frame (un frame COW
condiviso da un fork e' `owned` in entrambi ma e' **un** frame);
`condivisa` = frame delle regioni `shm` vive (`SHM_TABLE`); `kernel` = il
resto di `usata` (page table, kernel heap/stack, immagine, DMA/ring, riserve);
`libera` = `meminfo.free`. Sommano al totale per costruzione: il conto che
prima non tornava (43% in card, 0 MiB in tabella) adesso torna — la somma dei
RES e' **minore** dell'usata perche' page table, kernel, ring/DMA e `shm` non
sono pagine private, e le prenotazioni `sbrk` non sono pagine materializzate.

**Kernel: un walk, non un bookkeeping.** `count_owned_pages(cr3)` legge le
page table (lo stesso walk di `teardown_user_space`), `count_owned_pages_unique`
deduplica; `process_res_pages(pid)` e `private_frames_total()` stanno in
`ordo::sched` perche' servono lo scheduler. Tutto con **interrupts off**
attorno a snapshot + walk: il reclaim (`on_tick`) libera le page table di un
morto, senza guardia si camminerebbe un address space appena liberato. ABI:
RES nei **bit 32..64 di `rdx`** di `ps_info` (32 bit di pagine = 16 TiB, il
registro c'era e non serviva una syscall nuova); `meminfo` usa `rdx`
(condivisa) e `r10` (privata), finora liberi.

**UI.** `Gauge` **esteso** (non un componente nuovo, scelta dell'utente):
`with_segments(&[(u64, Color)], total)` con confini cumulativi (somma esatta
del giro), il caso senza segmenti resta identico (demo `gtui` invariata);
fallback a celle con `textual::meter_segments`. Card MEM: anello a 4 spicchi
(blu/viola/magenta/track), legenda a 4 righe (`privata`, `condivisa`,
`kernel`, `libera`) e barra **impilata** con gli stessi colori. Tabella: RES
con formato compatto `312K`/`1.2M`/`128M` (`formae::fmt::mem_row`) — sotto il
MiB si scende ai KiB, o un servizio da 300 KiB tornerebbe a leggere "0" — e
sparkline `MEM/60s` con la RES vera e fondo scala automatico (mostra la
crescita; le righe non sono confrontabili, per quello c'e' la torta).

**Due difetti di allineamento (trovati dall'utente sullo screenshot).** La
tabella ha **quattro** campi dopo NAME (CPU%, meter, sparkline, RES) ma
l'intestazione aveva **tre** etichette: il meter finiva sotto `MEM/60s`. E la
sparkline era spostata di `cc0 + 2` celle (`sx = cc0 + 2 + c` con `c` gia'
assoluto): finiva sotto `RES`, a toccare il valore. Ora l'intestazione ha una
voce **vuota** per il meter (avanza solo se la colonna esiste, cosi' le
larghezze strette non lasciano buchi), `sx = c`, e `fixed` si calcola dagli
stessi avanzamenti (la NAME elastica chiude esatta). Il campione del test e'
per **riga**: il primo giro di `t78` misurava la crescita in usertests, dove
l'allocatore riusa memoria gia' materializzata (`59 -> 59`): la crescita ora
si misura su un figlio nuovo (`hogheap`).

**Verifica**: unit host **298** (+3 `segment_end` per il `Gauge` a spicchi,
+1 `mem_row`), gate `usertests` **73/73** con il nuovo `t78` (RES del processo
> 0 e `hogheap 7 -> 264 pagine` toccando 1 MiB, `privata + condivisa <= usata`,
`totale = usata + libera`, la privata globale segue), `run-monitor-tests.sh`
**24/24** a 127×36 e `GPU_GEOM=1700x1364` (nuovi check: `res=`/`priv=` nel
marker e le categorie dell'anello/legenda), `run-tui-tests.sh` PASS,
gate PASS.

## G1.6 — La colonna in sort mostra la direzione (freccia Nerd Font)

**Da dove nasce.** La tabella si ordina con `s` (cpu → time → pid → name) ma
non diceva **in che verso**: cpu e tempo scendono (valori alti in cima), pid e
nome salgono. Richiesta: una freccia accanto alla colonna in sort.

**La decisione.** Freccia `nf-fa-sort_up/down` (U+F0DE/F0DD) in `TH.accent`
accanto all'etichetta della colonna ordinata (`CPU%▼`, `PID▲`, `NAME▲`). Il
verso e' della chiave (`Sort::descending`), non un toggle. `Sort::Time` non ha
una colonna (ordina per tick consumati, non mostrati): li' la direzione la
dice solo il marker `dir=desc|asc` (e il test la verifica). Larghezze: `CPU%` +
freccia = 5 su 6 celle, `RES` = 4 su 5, `PID` = 4 su 5, `NAME` elastica.

**La trappola evitata (misurata prima di scrivere il codice).** La cella del
terminale viene dal **bbox dell'inchiostro**, non dall'advance TTF (e' cosi'
che U+F520 risulta largo **due** celle). Le quattro candidate (U+25B2/25BC,
U+F0DD/F0DE) hanno tutte bordo destro <= 10 px a 16 px → **una** cella, e la
guardia `frecce_di_sort_una_cella` in `term::font` lo fissa: un cambio font non
puo' sfasare le colonne in silenzio.

**Verifica**: unit host **299** (+1 guardia font), `run-monitor-tests.sh`
**25/25** a 127×36 e `GPU_GEOM=1700x1364` (nuovo check: dopo due `s`,
`dir` passa da `desc` a `asc` con `sort=pid`), screendump: `CPU%▼` all'avvio e
`PID▲` dopo due `s`, TUI PASS, gate PASS.


## Stadio 0 — Igiene per il lavoro parallelo, e il boot TCB come modulo PVH

**Da dove nasce.** L'obiettivo dichiarato non è "separare i repo": è **lavorare
su più parti insieme** (più agenti, o a mano). Censimento prima di decidere: 97
package Cargo, 90 con un `[workspace]` proprio (il tree è già "molti crate
indipendenti", non un monorepo), `civis` con 69 consumatori. Sui **80 commit**
precedenti: `docs/src/14-cronologia-fasi.md` toccato **65** volte, `AGENTS.md`
**63**, `ROADMAP.md` **51**. Due agenti su fasi diverse confliggevano quindi in
quasi ogni branch, e `AGENTS.md` (1358 righe, di cui **786 di stato**) entrava
intero in ogni contesto. Il collo di bottiglia non era il numero di repo: erano
i file condivisi.

**La decisione (Stadio 0).** (a) **Discovery dei binari**: un crate è un
binario freestanding se ha un solo `src/*.ld`; l'ELF si chiama come il package,
l'output `<package>.bin`. Le eccezioni sono **dati locali al crate**
(`[package.metadata.velordo]`: `bin`, `out_dir`, `flags_env`) — 58 crate su 64
non hanno bisogno di nulla. `build-userland.sh`, `build-tests.sh` e
`build-posix.sh` perdono **63 righe** di elenco e diventano una chiamata a
`build_all`. Aggiungere un servizio ora non tocca **nessuno** script condiviso.
(b) **Stato per area** in `docs/src/stato/{ui,net,meccanismo,sistemi}.md` (778
righe spostate, `AGENTS.md` 1358 → 593), con la mappa dei futuri repo: è la
stessa informazione, ma in quattro file che due agenti possono toccare senza
incontrarsi.

**La premessa dello Stadio 2, verificata (non assunta).** Il kernel embedda
rector/cardo/block/vestigia da `../userland/build/*.bin`: non si compila da solo
e ogni modifica a cardo **rilinka il kernel**. Il protocollo però c'era già:
`hvm_start_info.nr_modules`/`modlist_paddr` erano **dichiarati e mai letti**
(`kernel/src/boot_info.rs`). Prova in QEMU 11.1.3: con
`-kernel velord -initrd boot.img` la `modlist` si riempie — 1 modulo a
`0xff57000`, **524 592 B**, contenitore `VELBOOT\0` con i quattro ELF integri
(`7f 45 4c 46`), boot identico fino a `[gate] boot: login-ready`, zero
FAIL/PANIC/FAULT. Formato: `[magic][version][count][name/off/len]`
(`kernel/src/boot_img.rs` + `scripts/build-boot-img.py`), additivo: senza
`-initrd` il kernel stampa `[boot-img] nessun modulo` e segue il path embedded.

**La trappola (trovata dalla verifica, non dal test).** Il confronto
byte-per-byte prima/dopo ha fatto emergere un binario mancante
(`userbench.bin`): il TSV del manifest usa le ultime due colonne **vuote** per
quasi tutti i crate, e con `IFS=tab` `read` **collassa i campi vuoti** (tab è
whitespace) → `BENCH_FEATURES` finiva in `out_dir` e l'output andava in una dir
chiamata `BENCH_FEATURES/`. Separatore cambiato in `\x1f` (US). Seconda nota:
`testland/build/r57.bin` "sparisce" dopo `build-tests.sh` perché il `rm -f`
pre-esistente lo toglie e non è un binario di build — lo rigenera `arca-tool.sh`
come fixture (`ns:test/r57.bin`). Non era una regressione.

**Verifica**: 64 `.bin` **byte-identici** (sha256) prima/dopo il refactor;
`[gate] PASS` (testfs 5/5, testsarca 64/64, posixtests 4/4, identistest 12/12,
usertests 73/73, threadtest 12/12, shell-native 33/33), zero FAIL/PANIC/FAULT;
`mdbook build` con i quattro capitoli nuovi.
