# Summary

[Introduzione](./00-introduzione.md)

---

# Architettura

- [Panoramica Architettura](./01-architettura.md)

# Componenti

- [Boot Process](./02-boot-process.md) — Fasi 1-2
- [Interrupt Handling](./03-interrupts.md) — Fase 3
- [Memory Management](./04-memory.md) — Fase 4
- [Process Scheduler](./05-scheduler.md) — Fase 5
- [System Calls](./06-syscalls.md) — Fase 6
- [IPC](./07-ipc.md) ⭐ — Fase 7
- [User Mode](./08-userspace.md) — Fase 8
- [File System](./09-filesystem.md) — Fase 9
- [RT Scheduler + CBS](./10-scheduler-rt-cbs.md) — Fase 11
- [Test Suite](./11-testing.md) — Fase 9.5
- [Utilities](./12-utilities.md) — Fase 18 (shell + utility utente)
- [Performance](./13-performance.md) — Fasi 23/24/25 (baseline + throughput + cache)
- [Cronologia di sviluppo](./14-cronologia-fasi.md) — log dettagliato per fase

# Stato per area

> Stato corrente estratto da `AGENTS.md` (Stadio 0). La colonna "repo" indica
> dove vivrà quando i pezzi si separeranno.

- [UI, terminale, DE](./stato/ui.md) — video, sessioni, tile, monitor (repo `velordo-ui`)
- [Rete](./stato/net.md) — IPv6/TCP/TLS/DNS/broker (repo `velordo-net`)
- [Meccanismo](./stato/meccanismo.md) — IPC, input a eventi, `recv` con deadline (repo `civis`)
- [Identità e privilegi](./stato/sistemi.md) — auth, diritti, personalità POSIX (repo `velordo-system`)

---

# Decisioni Architetturali

- [ADR-0001: Use Rust Nightly](./adr/0001-use-rust-nightly.md)
- [ADR-0002: Use bootloader crate](./adr/0002-bootloader-crate.md)
- [ADR-0003: VGA Text Mode](./adr/0003-vga-text-mode.md)
- [ADR-0004: Boot via PVH con stub custom](./adr/0004-custom-multiboot-boot.md)
- [ADR-0005: Architettura Microkernel](./adr/0005-microkernel-architecture.md)
- [ADR-0006: TSS per-processo con I/O bitmap](./adr/0006-per-process-tss.md)
- [ADR-0007: Scheduler RT + CBS](./adr/0007-rt-scheduler-cbs.md)
- [ADR-0008: IPC per nome — registry + channel](./adr/0008-ipc-by-name-channels.md)
- [ADR-0009: IPC asincrono — request-id interno](./adr/0009-async-ipc.md)
- [ADR-0010: Process lifecycle — cleanup kernel-side](./adr/0010-process-lifecycle-cleanup.md)
- [ADR-0011: Tastiera e terminale in userspace](./adr/0011-userspace-keyboard-terminal.md)
- [ADR-0012: Disk driver ATA in userspace](./adr/0012-userspace-disk-driver.md)
- [ADR-0013: Mount espliciti in userspace](./adr/0013-mount-syscall.md)
- [ADR-0014: Diritti per-canale lato server](./adr/0014-channel-rights-serverside.md)
- [ADR-0015: POSIX come API di libr](./adr/0015-posix-api-libr-protocollo-interno.md)
- [ADR-0016: FAT32 scrivibile](./adr/0016-fat-writable.md)
- [ADR-0017: Servizi caricati da disco](./adr/0017-servizi-da-disco.md)
- [ADR-0018: Cache settoriale write-through in userdisk](./adr/0018-sector-cache-userdisk.md)
- [ADR-0019: async/await in libr (piano, 4 passi)](./adr/0019-async-await-libr.md)
- [ADR-0020: Higher-half kernel + direct map](./adr/0020-higher-half-direct-map.md)
- [ADR-0021: Loader ELF per-segmento (W^X)](./adr/0021-elf-loader.md)
- [ADR-0022: Shared text ELF](./adr/0022-shared-text-elf.md)
- [ADR-0023: COW a livello di frame](./adr/0023-cow-frame-refcount.md)
- [ADR-0024: `fork` — COW dell'address space](./adr/0024-fork.md)
- [ADR-0025: Modello nativo + POSIX come personalità](./adr/0025-native-model-personalities.md)
- [ADR-0026: Threat model + hardening](./adr/0026-threat-model-hardening.md)
- [ADR-0027: Identità misurata (Strato 2)](./adr/0027-measured-identity.md)
- [ADR-0028: `exec` in-place + shell che lancia programmi](./adr/0028-exec-in-place.md)
- [ADR-0029: ATA DMA + IRQ](./adr/0029-ata-dma-irq.md)
- [ADR-0030: Fondamenta posix (Fase 39)](./adr/0030-posix-fondamenta.md)
- [ADR-0031: fd handoff + redirect file (disegno Fase 40)](./adr/0031-fd-handoff-redirect.md)
- [ADR-0032: pipe + heredoc (disegno Fase 42)](./adr/0032-pipe-heredoc.md)
- [ADR-0033: env/PATH/script (disegno Fase 43a)](./adr/0033-env-path-script.md)
- [ADR-0034: history + editing di linea (disegno Fase 43b)](./adr/0034-line-editing.md)
- [ADR-0035: job control (disegno Fase 44a)](./adr/0035-job-control.md)
- [ADR-0036: segnali nativi cooperativi (disegno Fase 44b)](./adr/0036-signals.md)
- [ADR-0037: policy su identita' + sandbox build (Fase 45)](./adr/0037-policy-identity-sandbox.md)
- [ADR-0038: Provider trait per filesystem (Fase 46)](./adr/0038-provider-trait.md)
- [ADR-0039: Logging L1 nativo (Fase 57)](./adr/0039-logging-l1.md)
- [ADR-0040: Pantheon dei nomi + rename a fasi (R0)](./adr/0040-naming-pantheon.md)
- [ADR-0041: Personalità POSIX separata (civis + flavours/posix, Fase 58)](./adr/0041-civis-flavours-posix.md)
- [ADR-0042: Namespace POSIX su ArcaFS — dir emergenti + set RAM (56.3)](./adr/0042-arcaposix-emergent-dirs.md)
- [ADR-0043: Bucket oggetti sys/vela/usr + tree bin, bin/posix, usr/bin (D1)](./adr/0043-object-buckets-sys-drv-usr.md)
- [ADR-0044: Quota e subvolumi ArcaFS — budget per bucket + ERR_NOSPC (A3)](./adr/0044-arca-quota-subvolumi.md)
- [ADR-0045: Self-hosting rustc — survey S0, gap PAL + scala S1…Sn](./adr/0045-selfhosting-s0.md)
- [ADR-0046: Thread kernel 1:1 + TLS + futex (S-T)](./adr/0046-thread-kernel-futex.md)
- [ADR-0047: PAL std Velordo — hello std nativo (S1.3)](./adr/0047-pal-std-velordo.md)
- [ADR-0048: Scope S2 — toolchain Rust nativa](./adr/0048-scope-s2-toolchain-nativa.md)
- [ADR-0049: FPU per thread, eager](./adr/0049-fpu-eager-per-thread.md)
- [ADR-0050: Layout extent ArcaFS (scrittura O(toccati))](./adr/0050-arca-extent-dinamici.md)
- [ADR-0051: Cache nodi write-through in cardo](./adr/0051-cardo-block-cache.md)
- [ADR-0052: Epoche transazionali minime in cardo (W4)](./adr/0052-cardo-epoche-minime.md)
- [ADR-0053: Packing sub-blocco stesso-bucket in ArcaFS (W5)](./adr/0053-packing-subblocco-stesso-bucket.md)
- [ADR-0054: Blocchi 64 KiB e rimozione cap 16 MiB in ArcaFS (W6)](./adr/0054-blocchi-64kiB-limite-16MiB.md)
- [ADR-0055: User and Authentication Management (S3.x)](./adr/0055-user-management.md)
- [ADR-0056: LAPIC minimale e MSI-X per virtio-gpu (L0a/L0b)](./adr/0056-lapic-msix-minimi.md)
- [ADR-0057: Grant MMIO device e trasporto virtio-gpu (L0b)](./adr/0057-mmio-device-grant-virtio.md)
- [ADR-0060: Console virtuale — il driver `gpu` e il servizio `console` (D3)](./adr/0060-console-virtuale-driver-display.md)
- [ADR-0061: Modeset e host-sync — chi comanda la risoluzione del display (D4)](./adr/0061-modeset-host-sync.md)
- [ADR-0062: Il display di default (terminale pixel) e il login come gate (Fase 59)](./adr/0062-display-default-e-login-gate.md)
- [ADR-0063: Lo sfondo immagine del terminale (layer 0) (Fase 60)](./adr/0063-sfondo-immagine-terminale.md)
- [ADR-0058: Creazione utenti, token di sessione e protocollo Identis (Fase 3.1)](./adr/0058-creazione-utenti-token-sessione.md)
- [ADR-0059: Il FAT esce dal boot e dalla suite — ArcaFS unico filesystem di sistema](./adr/0059-fat-fuori-boot-arcafs-unico.md)
- [ADR-0064: Bucket `binary` — namespace piatto di eseguibili](./adr/0064-bucket-binari-piatti.md)
- [ADR-0065: Interprete "Rust-like" per la shell di Velordo](./adr/0065-interprete-rust-like.md)
- [ADR-0066: Redraw del terminale — danno, rect di trasferimento, sfondo precomposto e scroll (D7)](./adr/0066-redraw-terminale-danno-rect-scroll.md)
- [ADR-0067: Attese di input in userland — futex, non spin](./adr/0067-attese-input-futex.md)
- [ADR-0068: Threat model e invarianti dello stack di rete](./adr/0068-threat-model-stack-rete.md)
- [ADR-0069: Stack di rete nativo — IPv6-first, servizi netdev/net, API a capability](./adr/0069-stack-rete-ipv6-capability.md)
- [ADR-0070: Policy di subtree per hash in cardo e bucket `sys:*`](./adr/0070-policy-subtree-bucket-sys.md)
- [ADR-0071: SSE2 nello userland (target separato) e crypto di sistema](./adr/0071-sse2-userland.md)
- [ADR-0072: TLS per DoT — `embedded-tls` dietro `libs/tls`, fiducia e limiti](./adr/0072-tls-dot-embedded-tls.md)
- [ADR-0073: Ownership e `destroy` della memoria condivisa](./adr/0073-shm-ownership-destroy.md)
- [ADR-0074: Client di rete nel meccanismo](./adr/0074-client-rete-meccanismo.md)
- [ADR-0075: Comandi esterni e client DNS nativo](./adr/0075-comandi-esterni-client-dns.md)
- [ADR-0076: Socket POSIX sopra `civis::net` (N7.1)](./adr/0076-posix-socket-civis-net.md)
- [ADR-0077: Bucket di fiducia protetti in cardo](./adr/0077-bucket-fiducia-protetti.md)
- [ADR-0078: Identità crittografica dei binari (digest, manifest, firma)](./adr/0078-identita-crittografica-binari.md)
- [ADR-0079: Classi di privilegio e spawn attestato](./adr/0079-classi-privilegio-spawn-attestato.md)
- [ADR-0080: Policy per identità, ruoli e broker di rete](./adr/0080-policy-identita-ruoli-broker.md)
- [ADR-0081: il gate end-to-end — la shell nativa nello stesso boot](./adr/0081-gate-shell-nativa.md)
- [ADR-0082: Eventi, non polling — l'input della tastiera](./adr/0082-eventi-input-tastiera.md)
- [ADR-0083: `recv` con deadline — un messaggio *oppure* il tempo](./adr/0083-recv-deadline.md)
- [ADR-0084: Eventi di rete — il client dorme sull'hint di `net`](./adr/0084-eventi-rete.md)
- [ADR-0085: RX a eventi — il driver sveglia `net`](./adr/0085-rx-a-eventi.md)
- [ADR-0086: Output dei programmi POSIX sulla console — il mirror seriale sta nel writer](./adr/0086-stdout-posix-console-mirror.md)
- [ADR-0087: Compositore del DE — crate `musivum` (D8a)](./adr/0087-compositor-musivum.md)
- [ADR-0088: Finestre del compositor — protocollo `WIN_*` e `civis::win` (D8b)](./adr/0088-finestre-compositor-win.md)
- [ADR-0089: Sessioni di terminale — `littera` e l'endpoint di sessione (D8c1)](./adr/0089-sessioni-terminale-littera.md)
- [ADR-0090: Ritiro di `/dev/console` — il testo è una sessione (D8c2)](./adr/0090-ritiro-dev-console.md)
- [ADR-0091: I tasti sono della sessione — input come capability (D8d)](./adr/0091-input-sessione-come-capability.md)
- [ADR-0092: Tile nel server e `impluvium` — il DE esiste (D8e)](./adr/0092-tile-e-impluvium.md)
- [ADR-0093: Diritti ereditari all'avvio — il figlio non ha più diritti del padre (S3.4)](./adr/0093-diritti-ereditari.md)
- [ADR-0094: Identità di sessione per attestazione — niente bearer token (S3.3c)](./adr/0094-identita-sessione-attestata.md)
- [ADR-0095: L'identità del terminale non è un ambiente — il prompt la chiede alla sessione (S3.3d)](./adr/0095-identita-senza-ambiente.md)
- [ADR-0096: `sys:identis` — credenziali riservate, elenco servito dal servizio](./adr/0096-sys-identis-riservato.md)
- [ADR-0097: Superficie, celle e toppe — il modello grafico del terminale](./adr/0097-modello-grafico-terminale.md)
- [ADR-0098: Sessione a schermo intero — alt screen, CSI con parametri, resize notificato](./adr/0098-sessione-schermo-intero.md)
- [ADR-0099: Toppe di pixel nelle celle — `SESS_PATCH`, vita = testo](./adr/0099-toppe-di-pixel.md)
- [ADR-0100: `formae` — componenti di disegno condivisi fra TUI e GUI](./adr/0100-componenti-formae.md)
- [ADR-0101: QoS della console — il frame si disegna quando serve](./adr/0101-qos-console-frame.md)
- [ADR-0102: scroll O(1) della griglia — una riga per `Vec`](./adr/0102-scroll-o1-griglia.md)
- [ADR-0103: micro-ottimizzazioni del percorso caldo — blend e `hexdump`](./adr/0103-micro-ottimizzazioni-percorso-caldo.md)
- [ADR-0104: fast path del modello — il testo normale si scrive a run](./adr/0104-fast-path-modello-run.md)
- [ADR-0105: mailbox di sessione a 4 pagine (Q4)](./adr/0105-mailbox-4-pagine.md)
- [ADR-0106: componenti grafici comuni (GTUI) — palette unica, controlli, fallback a testo](./adr/0106-componenti-grafici-gtui.md)
