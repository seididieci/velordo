# Stato — Rete

> Stato corrente dell'area, estratto da `AGENTS.md` (Stadio 0: lo stato
> vive per area, non in un unico file che ogni fase riscrive).
> Repo di destinazione: **velordo-net**. Le *istruzioni* (convenzioni,
> pitfall, gate) restano in `AGENTS.md`; le decisioni in `docs/src/adr/`.

- **Rete (N1–N6.3, ADR-0068/0069/0072)**: stack nativo in userspace — `libs/net`
  core `no_std` 100% safe (Ethernet/IPv6/ICMPv6/NDP, SLAAC, RA guard,
  neighbor cache **STALE + NS di verifica** (non si butta la entry a 30 s:
  il MAC resta usabile, si scarta dopo 3 NS senza risposta), IID
  randomizzato, no DAD; **TCP reale** (N6.1: `tcp/conn.rs`, macchina a stati
  pura con 10 stati, finestra 2–4 segmenti, go-back-N RTO 1/2/4 s, solo
  in-order, FIN/RST/TIME_WAIT, listener + backlog 4); 54 unit test host
  IPv6/NDP/TCP/SIIT/DNS/parse), `userland/netdev` driver virtio-net (1 RX + 1 TX,
  64 descrittori, 2048 B, no offload, MSI-X, ring condiviso via shm),
  `userland/net` servizio (attach, RX a eventi N8, SLAAC, ping6 + endpoint a
  capability: `NET_EP_OPEN/TX/CLOSE/STATS`, tag `0x6F`/`0x73`/`0x81`/`0x82`,
  shm ring SPSC per endpoint; TCP: connessioni **nel core**, id di
  connessione, `EV_ACCEPT`/`EV_SYNACK`/`EV_FIN`/`EV_RST`, `NET_EP_TX` TCP = 0
  preso in carico), `userland/netecho` (echo UDP porta 7 + listener TCP porta
  8; l'handshake è del core, niente SYN+ACK applicativo),
  `userland/siit` (traduttore IPv4 SIIT/NAT64, `Service::Siit` slot 16,
  endpoint UDP porta 30000, tabella NAPT, API `SIIT_EP_OPEN/TX/CLOSE`,
  tag `0x84`/`0x85`/`0x86`), `userland/dns` (resolver, `Service::Dns`
  slot 17, API `DNS_EP_OPEN/TX/CLOSE/STATS`, tag `0x87`/`0x88`/`0x89`/`0x8A`,
  tabella statica `example.com` A e `ipv6.example.com` AAAA; **N6.0**:
  inoltro upstream **plain UDP** per i nomi fuori tabella, config
  `sys:dns.conf` (`upstream = auto|<ipv6>`, `port`, `mode = plain|dot|off`,
  `timeout_ms`), endpoint UDP effimero + single-flight + deadline + `txid`
  rimappato, SERVFAIL se l'upstream è configurato ma muto/invalido,
  NXDOMAIN solo senza upstream; **N6.3**: `mode = dot` reale (una connessione
  TLS per query, vedi sotto); `upstream = auto` usa il tag **`NET_ADDR`
  (0x8B)** di `net` (selettore link-local/global/router, 16 byte in due
  parole)).
  Kernel:
  `Service::Net=14`/`NetDev=15`/`Siit=16`/`Dns=17`/`Custos=18`/`NetBroker=19`,
  `MSI_VECTOR_NET=0x51`, finestra MMIO per servizio, grant DMA per NetDev,
  `SERVICE_COUNT=20`.
  I servizi partono solo con `net=1` in cmdline (run dedicato, fuori dal
  gate). Test: `./scripts/run-net-tests.sh` (passt, IPv6 reale): SLAAC +
  **echo reply** (N1), `[netudp] risultato: PASS` (N2: endpoint ephemeral →
  `::1:7` con validazione echo, server `netecho` su porta 7),
  `[net3] risultato: PASS` (N3: endpoint TCP → `::1:8`, validazione invio
  SYN accettato, server `netecho` TCP su porta 8), `[net4] risultato: PASS`
  (N4: endpoint UDP presso `siit` verso indirizzo IPv4 in formato SIIT
  `64:ff9b::/96`, validazione accettazione payload), `[dns] risultato: PASS`
  + `[dns] upstream: PASS` (N5/N6.0: query A per `example.com` →
  `93.184.216.34` e per `upstream.test` → `198.51.100.7` via responder
  Python sull'host su `[::]:5353`, seed di `sys:dns.conf` gated su
  `NET_DNS_UPSTREAM_PORT`).
  **N6.2 (ADR-0072, completato)**: `libs/tls` è un adattatore **puro**
  (niente `civis`: trasporto e orologio iniettati) sopra `embedded-tls`
  `=0.19.0` (`default-features = false`, features
  `rustpki`+`rsa`+`p384`+`alloc`: `webpki` è std-only, `rsa` serve alle
  catene RSA-4096, `p384` alle firme ECDSA-SHA384 — senza, le arm gated di
  `pki` rifiutano la catena DigiCert G3 di Quad9). Moduli:
  `transport` (trait + adapter `embedded_io`), `drbg` (ChaCha20, RDRAND con
  gate CPUID, fallback `rdtsc`, reseed 1 MiB), `trust` (`CertVerifier` con
  `TlsClock`, `CERT_SIZE` 4 KiB fail-loud, record 16640/16384), `session`.
  L'unico aggancio al sistema è la feature `civis-clock` (`SystemClock` su
  `civis::time::wall_secs()`): i 12 test host girano senza. Prova reale in
  QEMU: `testland/tlsprobe` (stack grande) + `scripts/run-tls-tests.sh`
  contro un server TLS sull'host (certificati da `tools/tls-test-certs`,
  server Python `ssl`, ALPN `dot`), catena **e** hostname verificati +
  record applicativo HTTP. **Bug TCP trovato dalla prova**: `next_tx`
  spediva dati in `SynSent` con ACK=0 (passt resetta; invisibile sul
  loopback perché il SYN+ACK è sincrono) — corretto in
  `libs/net/src/tcp/conn.rs` (dati solo in `Established`/`CloseWait`, FIN
  solo a buffer vuoto), regressione in
  `no_data_before_handshake_completes`. **Nota heap**: `ChaCha20Rng` ha
  align 16 e l'heap di civis accetta solo align ≤ 8 → il DRBG lo avvolge in
  un wrapper a align 8.
  **N6.3 (ADR-0072, completato, → Accepted)**: `dns` in `mode = dot` —
  `libs/tls-net` (`TcpStream` sull'endpoint `net` + `impl tls::Transport` +
  `SystemClock`) condiviso con `tlsprobe`; `libs/tls` resta puro (via la
  feature `civis-clock`) e un `&mut T: Transport` lascia il socket al
  chiamante. Framing RFC 7858 (`frame_tcp`/`tcp_prefix_len` in
  `libs/net::dns`), **una connessione per query ma endpoint persistente**
  (il ring si mappa una volta; `EV_ABORT` libera lo slot TCP e azzera
  `conn_id`). Config `sys:dns.conf` con `sni`,
  CA obbligatoria da `sys:ca.der`, `mode = dot` mal configurato o
  TLS/certificato invalido → **SERVFAIL** (mai NXDOMAIN, mai plaintext).
  Due invariant di `net` corretti: su RST l'endpoint CONNECT non viene più
  liberato (ring smappato per il client) e gli eventi stantii vanno scartati
  al reconnect. Prova in `scripts/run-tls-tests.sh` (un boot): `dot: PASS`
  ×2 (query + reconnect) + `dotfail: PASS` con certificato fuori trust.
  **N7.0 (ADR-0074, completato)**: il lato **client** del protocollo a
  endpoint era copiato in otto posti con tre politiche di backpressure e due
  modelli di cursore. Ora il formato è in `libs/net-ep` (puro, zero
  dipendenze, layout IPv6/IPv4, 6 unit test host) e il client nel meccanismo:
  `civis::net::{Endpoint, Stream}`. Invarianti unici: cursore TX **locale**
  (i contatori del ring TX del servizio sono consultivi), `w0 == 0` = preso
  in carico / `!0` = `Full` senza drop silenzioso / errore IPC = `Dead`; testa
  RX avanzata solo dopo la copia; `len` invalido consumato e saltato;
  `attach` non azzera i contatori; `close` idempotente. `libs/tls-net` è ora
  un newtype (orphan rule) su `civis::net::Stream`. Migrati `netecho`, `dns`,
  `testland/{netudp,net3,nettcp}`; `siit`, il server `net` e il lato client
  di `dns` usano il codec. Nessuna syscall/tag/ABI nuova. Il workspace root
  ha `exclude = ["libs/net-ep"]` (path dep con workspace proprio per i test
  host). Verifica: unit host 117/117, net tests PASS, TLS/DoT PASS, gate 6/6.
  **N7.1 (ADR-0076, completato)**: la personalità espone le socket sopra il
  client del meccanismo — `libr::sock` con
  `socket/connect/send/sendto/recv/recvfrom/close`, **zero syscall e kernel
  intatto**. Scelta dichiarata (b): fd `64..72` riservati alle socket, i fd
  < 64 restano ai file (fd table unificata = follow-up); solo `AF_INET6`
  (`AF_INET` → `EAFNOSUPPORT`, IPv4 via `siit` è un follow-up); errori come
  `-errno`. Invarianti: `Full` → `-EAGAIN` (mai drop silenzioso), attese
  sull'**evento** del servizio (`Endpoint::wait`, E2/ADR-0084), e **su TCP
  gli eventi di controllo non sono dati** (`SynAck` scartato; `Fin`→0 = EOF,
  `Rst`→`-ECONNRESET` — il primo giro del probe leggeva 0 byte e lo chiamava
  EOF). Vittoria: probe
  `testland/posixsock` (init lo spawana con `net=1` dopo `dnsprobe`) fa echo
  UDP `netecho:7` + TCP `netecho:8` con le sole API POSIX →
  `[posixsock] risultato: PASS` in `scripts/run-net-tests.sh`; lo stesso
  binario è in `usr/bin/posixsock.bin` per l'uso manuale dalla shell. Gate
  invariato (6/6, zero FAIL/PANIC/FAULT).
  **E2 (ADR-0084, completato)**: `NET_EP_EVENT` (0x8C) è l'hint coalescente
  che `net` manda al proprietario di un endpoint quando scrive slot nuovi nel
  suo ring RX (dati/accept/fin/rst/abort); `civis::net::{wait, pending}` +
  `Endpoint::{pending, wait}` dormono su `recv_timeout` (E1) con **una sola**
  attesa e il ring come verità. Migrati `netecho`, `dns` (loop + upstream),
  `siit`, `netbroker`, `Stream` (DoT/TLS) e `libr::sock::recvfrom`: **zero
  risvegli a tick** (`rg futex_wait libs/civis/src/net libs/tls-net` → 0,
  gate strutturale in `run-net-tests.sh`); nei servizi restano solo i retry
  di boot `service_lookup` (ADR-0067). **Trappola trovata a runtime**: la reply è
  implicita al messaggio corrente — leggere un hint con una reply in sospeso
  ne sposta il target (client appeso, reply spaiata): **si conferma prima
  (ack) e si pubblica dopo nel ring** (in `dns`), mai dormire con una reply
  aperta. Seconda trappola: `net::wait` che mette da parte un messaggio
  estraneo e **resta** addormentato = deadlock del broker servito ai client →
  `Event` significa "c'è qualcosa da fare" e i messaggi estranei vanno nello
  stash di `civis::ipc` (letti da `recv`/`recv_poll`, mai persi).
  **N8 (ADR-0085, completato)**: anche il **servizio** `net` è a eventi — il
  driver `netdev` manda `NET_RX_EVENT` (0x8D, fire-and-forget, canale appreso
  al `NET_ATTACH`) quando il ring RX condiviso passa da vuoto a non vuoto, e
  il servizio dorme su `recv_timeout(Net::next_deadline())` (retransmission
  TCP, TIME_WAIT, RS/echo, aging NDP; `None` → `0` = mai). Niente più
  `NET_POLL` a tick (tag **rimosso** dall'ABI: la guardia è il compilatore),
  kick `NET_TX` solo se `head != tail`, driver che drena il TX anche su IRQ.
  Corretto un bug latente: `Conn::rto_expired` chiudeva una connessione
  **inattiva** dopo `MAX_RETRIES` poll. CPU idle misurata **0,0%** (soglia
  5%, boot dedicato nello script). Trappole: il primo RS ha bisogno del suo
  kick; il confronto per il kick è head-vs-tail (non "ho scritto io"); le
  deadline devono coprire anche i byte bufferizzati e mai partiti.
  Prossimo: DoH (N6.4), poi VT-d.
