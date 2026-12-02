# Stato — identità, privilegi, personalità POSIX

> Stato corrente dell'area, estratto da `AGENTS.md` (Stadio 0: lo stato
> vive per area, non in un unico file che ogni fase riscrive).
> Repo di destinazione: **velordo-system**. Le *istruzioni* (convenzioni,
> pitfall, gate) restano in `AGENTS.md`; le decisioni in `docs/src/adr/`.

- **Personalità POSIX separata (Fase 58, ADR-0041, chiusa)**: meccanismo
  `libs/civis` (ex `libs/libr`), personalità `flavours/posix/libr`; binari in
  `flavours/posix/{server,shell,cli}` → `flavours/posix/build`, suite test in
  `flavours/posix/tests` → `flavours/posix/tests/build`. Servizi nativi in
  `userland/` (bins in `userland/build`).
- **Gestione utenti (ADR-0055/0058, Fase 3.1)**: il servizio `Identis`
  (`userland/identis`, `Service::Identis = 11`) detiene **da solo** il bucket
  `identis:config` (`nome:hash_hex` per riga) e parla col protocollo
  condiviso `libs/identis-proto` (framing chunked, magic `ACLI`/`ACUS`,
  codici `R_*`). **S3.3c (ADR-0094)**: **niente token**. `VERIFY` riuscito
  lega il **pid chiamante** all'utente (credenziale locale in RAM, mai
  trasmessa, purgata su `EXIT_NOTIFY`); le altre operazioni risolvono il
  chiamante per pid — credenziale locale **oppure** sessione autenticata
  (`SESS_AUTH` al server `console`, che risale i padri via `ps_info.parent`).
  `IDENTIS_WHOAMI` prende `w1` = pid (0 = il chiamante; un altro pid solo
  `System`): cosi' `Custos` risolve i ruoli del richiedente. `ADD_USER`
  richiede autorita' dell'identita' attestata (root per `root`). La
  **password non transita mai in chiaro**: il client hasha in locale
  (BLAKE2s-256) e manda solo l'hash. La transazione IPC e' **legata al
  canale**: un secondo client riceve `R_BUSY` e ritenta (non corrompe il
  buffer altrui). **Debiti dichiarati**: il bucket `identis:config` non e'
  ancora protetto in cardo, la provenienza del consenso (`usr:<nome>:consent`)
  porta un nome che il client dichiara (non decide nulla), manca `su`/cambio
  utente e il bucket home `usr:<nome>`.
- **Il login e' il gate (ADR-0062, D5)**: `userland/identis-login` prova 3
  volte e **la shell parte solo dopo l'autenticazione** (prima partiva
  comunque: login fallito = shell aperta). **D8f**: il login e' il
  **capo-sessione** — dopo l'autenticazione scrive il **nome** nella sessione 0
  (`SESS_AUTH_SET`), spawma il DE **senza ambiente**, aspetta la sua morte (= fine
  sessione), azzera l'identita' (`SESS_AUTH_SET` vuoto) ed esce 0. `init` lo supervisiona come un **getty**
  (`Service::Login = 13`, `OnDeath::LoginGate`): **uscita 0 = sessione
  conclusa → prompt subito** (contatore fallimenti azzerato); **uscita != 0 =
  accesso negato → backoff e tetto ai riavvii**. Il boot finisce quindi al
  **prompt** del login: il gate di regressione si chiude col timeout (le righe
  `PASS` sono il contratto). L'eco del backspace c'e' in **ogni** campo (nel
  campo username senza, si autenticava una stringa diversa da quella
  mostrata).
- **Diritti ereditari all'avvio (S3.4, ADR-0093)**: un figlio **non ha piu'
  diritti del padre**. `SpawnMeta.rights` (64 B, packed: floor di classe nei
  bit 0..8, maschera ops nei bit 8..40, `0` = eredita) e il PCB
  (`class_floor`, `ops_ceiling`): `create_user` applica
  `floor = max(padre, richiesto)` / `ops = padre & richiesta` e **rifiuta** se
  `floor <= class(immagine) <= classe_del_padre` non vale; `exec` **conserva**
  floor e ops (monotonia); `spawn_copy`/`create_thread` li copiano
  esplicitamente. `SYS_PEER_INFO` espone i diritti packed in `r10`.
  `cardo::policy::ceiling_for = policy & peer_info_ops` (fail-closed su `0`).
  La shell nativa lancia i programmi con floor `ThirdParty`: un `Untrusted`
  viene rifiutato dal **kernel**, un `exec` verso `System` non eleva.
  **Hardening**: `SYS_TRUST_IMAGE` e `SYS_SPAWN` per nome richiedono anche la
  classe `System` del chiamante (init degradato non riapre la trust table né
  spawana il TCB); `spawn_copy`/`create_thread` copiano `image_class` dal
  padre/leader. Test: `t77` nel gate (`usertests 72/72`: vie di creazione,
  bit riservati, `ceiling_for` con `rightshelper` `OPEN|READ`, fork floor/ops,
  gate strutturali) + `scripts/run-rights-tests.sh` fuori gate
  (`floorprobe` e `floorposix`: floor `ThirdParty`, `Untrusted` rifiutato,
  `ThirdParty` ammesso, `exec`/`spawn` di `System` negati). **Subtree**: cardo
  tiene `pid → subtree` e all'handshake risale i padri (`ps_info.parent`, bound
  16) per ereditare il **prefisso di path** (attestazione, non trasferimento);
  `R_RIGHTS_DROP` solo in restringimento. Test: `subtreehelper`+`subtreechild`
  in `t77` (padre restringe a `tmp`, il figlio legge dentro e non fuori).
  Trappole: **ogni** via di creazione (`create_user`/`exec_current`/
  `create_spawn_copy`/`create_thread`) va bonificata, o il default permissivo
  riapre la falla in silenzio; su cardo l'handshake con `ps_info` va in una
  funzione `#[inline(never)]` (firewall), o LTO sfonda lo stack di 16 KiB
  (`#PF` user-mode sotto la guardia).
- **Identita' di sessione per attestazione (S3.3c, ADR-0094)**: il **token
  bearer non esiste piu'**. I tag `0xAD`/`0xAE` sono **ritirati** (numeri non
  riusati); al loro posto `SESS_AUTH_SET` (0xAF: `w0` = len del nome nella
  meta' OUT, scrive l'utente sulla sessione **attaccata**, solo `System`,
  `len = 0` = deautentica) e `SESS_AUTH` (0xB7: `w0` = pid, `0` = la sessione
  attaccata → `w0` = 1/0, `w1` = len nella meta' IN, solo `System`).
  `littera::Session` ha `auth_user`/`auth_len`/`auth_by` (chi l'ha stabilita:
  alla sua morte l'identita' sparisce) e `purge_pid` la pulisce. **Due fonti,
  in ordine**: (1) credenziale locale in Identis (`VERIFY` riuscito lega il
  pid, mai trasmessa, purgata su `EXIT_NOTIFY`); (2) sessione autenticata
  (`SESS_AUTH`, che risale i padri) — la via normale: login scrive il nome
  sulla 0, il DE lo propaga alle tile, i comandi lo ereditano per
  attestazione. `IDENTIS_ADD_USER`/`LIST` perdono il token; `IDENTIS_WHOAMI`
  prende il **pid** in `w1` (0 = il chiamante, un altro pid solo `System`);
  `CUSTOS_GRANT`/`CONSENT` pure (Custos ricava il pid da `TXN_PID` e chiede i
  ruoli a Identis). `R_TOKEN_INVALID` → `R_NO_IDENTITY` (valore 2). Il gate
  resta 72/72 + 33/33 (negativi dentro `identistest` t2/t4/t10 e `t74`).
  **Trappole**: il fallback di **sessione** in Identis non e' opzionale (la
  shell non fa mai `VERIFY`: solo credenziale ⇒ `create-user` risponde
  `R_NO_IDENTITY`); in `impluvium::split` prima si legge la 0, poi ci si
  attacca alla tile e **poi** si scrive l'utente (invertendo finisce sulla
  tile sbagliata); `ensure_mailbox` ritorna l'**id della shm**, non un
  puntatore (usarlo come puntatore = `#PF` a `0x805` e il server muore:
  `sess_mb` e' il puntatore, `ensure_mailbox` serve solo a creare).
- **Credenziali riservate (ADR-0096)**: le credenziali sono il dato
  `sys:identis` (bucket `sys`, non piu' `ns:identis:config`). Scrittura:
  carve-out `identis_writer` (init o Identis, **anche con `RIGHTS_ALL`**).
  Lettura: `policy::read_allowed` in `cardo/src/server.rs` — `R_OPEN` del path
  e `R_OBJ_GET` di `(sys, identis)` solo Identis/init. Chi elenca usa
  `IDENTIS_LIST` (**pull a 4 byte**: `w0` = offset → `w1` = 4 byte di
  `nome:ruoli`, `R_DONE` 9 a fine elenco; mai l'hash): il push in N messaggi
  si perderebbe (coda 8 slot). `users` non apre piu' il bucket. Test:
  `identistest` 12/12 (t11 elenco senza hash, t12 lettura negata) +
  `foreign` bit8 (t57 → 511). Pattern riusabile da S3.2b.
- **Niente identita' in ambiente (S3.3d, ADR-0095)**: `USER` non esiste piu'.
  `identis-login` spawma il DE e `impluvium` spawma le shell **senza env**;
  il prompt chiede il nome a ogni riga (`civis::sess::auth()` →
  `SESS_AUTH(0)`), senza cache, con `forget_current` + un tentativo su errore
  (console ripartita). Costo: una IPC per prompt (CPU al prompt invariata). Il
  **nome** ora ha una sola fonte (il server): chi cambia l'identita' non deve
  inseguire copie. `su` come shell annidata **scartato** (ADR-0095
  §Alternative: consenso per azione, tile-sessione e classe dell'immagine
  coprono le tre esigenze); `runas` (identita' per albero + `exec`, niente
  shell) e' parcheggiato in ROADMAP con i suoi trigger.
