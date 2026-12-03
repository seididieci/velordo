# ADR-0058: Protocollo Identis — creazione utenti e elenco (Fase 3.1)

## Status

Accepted

## Context

La gestione utenti di Velordo nasce con il servizio `Identis`, che detiene il
bucket `sys:identis` (rinominato da `identis:config` da ADR-0096) e con il
programma `create-user`, che interagisce con lui via IPC. La Fase 3.1 realizza
la parte **server** di quel disegno e il client `create-user`, ma il protocollo
si è evoluto rispetto al disegno originale e alcuni buchi vanno chiusi prima di
poter aggiungere un utente.

Stato del codice all'inizio della fase:

- `Identis` implementava **solo** `IDENTIS_VERIFY` (0x70). I tag
  `IDENTIS_ADD_USER` (0x71) e `IDENTIS_LIST` (0x72) erano dichiarati in
  `syscall-numbers` ma **non gestiti**: il server cadeva nel ramo `_ => {}` e
  **non rispondeva**. `civis::send` è bloccante (aspetta la reply): un client
  che avesse inviato 0x71 sarebbe **restato appeso per sempre**.
- La macchina a stati di ricezione aveva **una sola transazione globale** e non
  controllava il canale: in stato RECEIVING, `if !TXN_ACTIVE` decideva da solo
  se il messaggio era un header o un chunk. Un secondo client che bussava a
  metà trasmissione veniva **consumato come chunk del primo** → buffer
  corrotto (e reply su un canale sbagliato).
- Il modello di autorizzazione era aperto: chiunque risolvesse il canale di
  Identis poteva (in teoria) chiedere di creare utenti.

Due strade per l'autorizzazione erano sul tavolo: **identità misurata**
(hash FNV-1a del binario `create-user`, confrontato con `peer_info`) o
**identità di sessione** (attestata dal server delle sessioni). La prima ha un
ostacolo non banale: il manifest degli hash (`gen-service-hashes.sh`) è
generato **dopo** i binari userland, quindi un binario che lo include a
compile-time non può stare nel manifest (ciclo instabile, vedi ADR-0037).
Identis non può conoscere a compile-time l'hash di `create-user` senza perdere
il proprio pinning. La seconda è la via scelta: `ADD_USER` richiede una
sessione autenticata di root (`SESS_AUTH`, ADR-0094).

## Decisione

### 1. Un solo crate per il protocollo: `libs/identis-proto`

Il framing (magic + versione + campi), i codici di risposta, la costruzione e
il parsing dei payload e il client chunked vivono in **un crate condiviso**
(`identis-proto`, no_std, solo `core` + `civis`), usato da: il servizio
`identis`, il client `identis-login`, il client `create-user` e il test
`identistest`. Prima la stessa logica sarebbe stata copiata in quattro punti.
Il protocollo è un **dato** (magic, versione, campi), non una struttura
kernel: niente di tutto questo finisce nell'ABI delle syscall.

Framing (messaggi sincroni su canale IPC):

```
header: tag=OP, w0=total_len, w1=0
chunk:  tag=OP, w0=offset,   w1=4 byte payload (little-endian)
EOF:    tag=OP, w0=0xFFFFFFFF, w1=0
reply:  tag=OP, w0=codice,   w1=len (nella meta' OUT della reply)
```

### 2. `IDENTIS_ADD_USER` (0x71): creazione utente

Payload `ACUS`: magic + versione + nome + hash 32 byte. Identis valida, in
quest'ordine:

1. la sessione chiamante è autenticata e di **root** → altrimenti
   `R_NO_IDENTITY` / `R_UNAUTHORIZED` (risoluzione per pid via `SESS_AUTH`,
   ADR-0094);
2. nome conforme (`[a-z0-9_-]`, 1..32 byte) → altrimenti `R_NAME_INVALID`;
3. nome non già presente → altrimenti `R_EXISTS`;
4. append della riga `nome:hash_hex` al bucket `sys:identis` → altrimenti
   `R_FS_ERROR`.

Il controllo del nome è **server-side e autorevole**: il client può sbagliare,
il server no. **Solo Identis scrive nel bucket**: `create-user` non lo tocca
mai (decide il protocollo, non il formato). Il bucket è protetto per path
(ADR-0096): solo il canale di Identis (e init con `RIGHTS_ALL`) può aprirlo.

### 3. `IDENTIS_LIST` (0x72): elenco utenti

Pull a 4 byte: `w0` = offset → `w1` = 4 byte di `nome:ruoli`, `R_DONE` a fine
elenco; mai l'hash. L'elenco push in N messaggi si perderebbe (coda 8 slot),
quindi il client tira finché non legge `R_DONE`. Richiede identità
attestata (ADR-0094).

### 4. La transazione è legata al canale

La transazione in corso registra **tag e canale** di chi l'ha aperta. Un altro
client che bussa riceve `R_BUSY` e il suo messaggio **non** viene consumato
come chunk (il buffer del primo client resta intatto). I client **ritentano**
l'intera transazione su `R_BUSY` con attesa a spin puro (mai busy-loop su
syscall: mascherebbe gli interrupt e affamerebbe il timer). Timeout di
inattività (5 s) e `EXIT_NOTIFY` (morte del client) scattano la transazione.

### 5. Il bucket home `usr:<nome>` è rinviato

Il disegno originale della gestione utenti prevede un bucket home per utente.
Non è creato in 3.1: `mkdir`
in ArcaFS crea directory **in RAM** (ephemere, ADR-0042) e `open(CREATE)`
crea una chiave **file** (persistenza, ma non può contenere file). La scelta
del layout (file vs dir emergente) ha senso solo con il modello di sessione e
l'ACL per utente → Fase 3.2/3.3.

## Consequences

### Positive

- `IDENTIS_ADD_USER` e `IDENTIS_LIST` rispondono davvero: nessun client può
  più restare appeso su un tag dichiarato e non gestito.
- Il protocollo ha **una sola copia**: client e server non possono divergere
  nel framing.
- Un secondo client non corrompe più il buffer del primo (il bug era
  latente: con un solo client non si vedeva mai).
- L'autorizzazione è **esplicita e verificabile**: solo una sessione root
  crea utenti; il resto è negato con un codice preciso.
- Il gate copre il protocollo: sessione, verifica, creazione, duplicati,
  nomi non conformi, elenco e formato del bucket.

### Negative / limiti

- `create-user` in 3.1 **non è lanciato da nessuno**: il gate copre il
  protocollo, non il binario end-to-end. Il lancio arriva con la shell nativa
  (Fase 3.2).
- Ogni chunk è un round trip (protocollo sincrono): un payload da ~60 byte
  sono ~15 round trip. Accettabile per operazioni rare.
- Il bucket home `usr:<nome>` non esiste ancora (rinviato, §5).

### Neutral

- Il servizio resta **single-threaded** con stato statico (`static mut`,
  `#![allow(static_mut_refs)]`): i processi utente di Velordo non hanno
  thread reali (ADR-0046: 1:1 con thread del kernel).
- La tabella sessioni è fissa (8 slot): niente alloc, niente frammentazione.

## Alternatives Considered

- **Autorizzazione per hash del binario (`peer_info` vs manifest)**:
  scartato per il ciclo di build (il manifest è generato dopo i binari: un
  binario che lo include non può stare nel manifest) e perché non distingue
  *chi* esegue `create-user` da *cosa* è `create-user`.
- **`create-user` come client diretto del bucket** (scrive `sys:identis`
  da solo): scartato: rompe "solo Identis tocca il bucket" e duplica la
  validazione del nome in due posti.
- **Risposta multi-frame server→client per l'elenco utenti**: rinviata (non
  serve in 3.1; `LIST` conta e basta). Il protocollo di risposta multi-frame
  richiede un ping-pong ack/reply e complica il server: meglio introdurlo
  quando la shell lo richiede davvero.
- **Nome utente libero (spazi, maiuscole)**: scartato: il nome finisce in una
  riga `nome:hash` e nel path del bucket home; un charset stretto evita
  ambiguità e injection nelle righe.

## Testing

- Gate: `testland/identistest` → `[identistest] PASS 12/12`: lookup servizio,
  VERIFY ok, VERIFY fallito, ADD_USER senza identità, ADD_USER root ok,
  duplicato, nome non conforme, nome vuoto, login del nuovo utente, `LIST`,
  elenco senza hash, lettura del bucket negata.
- Il gate resta **6 righe di suite**: testfs 5/5, testsarca 64/64,
  posixtests 4/4, identistest 12/12, usertests 73/73, threadtest 12/12,
  zero FAIL/PANIC/FAULT.

## Relazioni con altre decisioni

- **ADR-0096** (`sys:identis` riservato): le credenziali si sono spostate dal
  namespace `ns` al bucket `sys`, protetto per path; solo Identis (e init) lo
  scrivono.
- **ADR-0094** (identità di sessione per attestazione): `ADD_USER` e `LIST`
  risolvono il chiamante per identità attestata, non per token bearer.
- **ADR-0008** (IPC per nome, reply implicita): `Identis` è un servizio
  risolto per nome; il reply è implicito, il chunking è un protocollo
  applicativo sopra.
- **ADR-0037** (policy su identità + sandbox build): il tetto per canale è
  il meccanismo usato per il bootstrap; la protezione per path del bucket
  (ADR-0096) si appoggia allo stesso primitivo.
- **ADR-0025** (meccanismo vs personalità): il protocollo è meccanismo
  condiviso; nessun POSIX coinvolto.
