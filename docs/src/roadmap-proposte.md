# Proposte non implementate (roadmap)

Questa pagina raccoglie le idee dichiarate che **non sono diventate ADR** (o
la cui ADR è stata accorciata/eliminata nel riordino dello Stadio 0). Sono
piano, non impegno: entrano in `ROADMAP.md` sezione "Pianificate" solo quando
viene dichiarato scope + vittoria.

---

## 1. Interprete "Rust-like" per la shell (era ADR-0065, eliminata)

Motivo: mai entrata nel codice, solo proposta. La shell nativa di Velordo
è un REPL bare-metal senza persistenza, introspezione o scripting.

Contenuto della proposta (non implementato):
- Tokenizer, parser, valutatore con sintassi Rust-like minimale.
- Assegnazione di valori (numeri, stringhe, array, oggetti, blob) a variabili di sessione.
- Builtin: `clear`, `dump`, `type`; esecuzione di binari nativi.
- Serializzazione JSON + blob binari (`Value::Blob(Vec<u8>)`).
- Escluse: macro, generics, async/await, pipe di I/O, regex.

Stato: **non avviata**. Richiede un decision gate prima di partire.

---

## 2. Gestione utenti: token bearer e ACL (era ADR-0055, eliminata)

Motivo: superata da ADR-0094/0095 (identità per sessione, niente token,
niente `USER` in ambiente).

Contenuto non realizzato:
- Bucket home `usr:<nome>` con ACL proprietario/altri.
- `su` come shell annidata (scartato, ADR-0095 §Alternative).
- `runas` (identità per albero + `exec`, niente shell) — parcheggiato in
  `ROADMAP.md` con i suoi trigger.
- Protezione del bucket `identis:config` per path (chiusa da ADR-0096).

Stato: **parte chiusa (0096), parte parcheggiata (runas)**.

---

## 3. Policy di subtree per bucket `sys:*` (era ADR-0070, eliminata)

Motivo: proposta di novembre 2026, mai implementata. Prerequisito per la
config dello stack di rete (`sys:net`) e chiusura del debito `identis:config`.

Contenuto non realizzato:
- `SERVICE_POLICY` diventa `(hash, ops_mask, subtree)`: il canale riceve
  il tetto `(ops, subtree)` all'handshake; il cliente può solo
  **restringere** (DROP), mai allargare.
- Bucket per servizio sotto `sys:`: `sys:identis` (Identis), `sys:net`
  (servizio net, read-only), init TCB può tutto.
- Migrazione: rinomina `identis:config` → `sys:identis`, nessun alias.

Stato: **non avviata**. `sys:identis` esiste già (ADR-0096) ma senza
subtree per canale.

---

## 4. Bootloader crate (era ADR-0002, eliminata, sostituita da 0004)

Motivo: superata da ADR-0004 (boot via protocollo PVH con stub custom,
senza il crate `bootloader`).

Contenuto: bootloader 0.11 + `bootimage` per avvio BIOS/UEFI.
Sostituito interamente da PVH + stub PM32 → long mode (`kernel/src/boot.asm`).

Stato: **chiuso, sostituito**.

---

## 5. T6–T7 del redraw del terminale (da ADR-0066, accorciata)

Contenuto non realizzato:
- **T5**: batching del present — accumulare il danno e trasferire una
  volta sola quando la coda IPC è vuota (o dopo un tick).
- **T6–T7**: scroll incrementale con shift dei pixel framebuffer (richiede
  sfondo riga-invariante), niente `volatile` sul framebuffer.

Stato: **fuori scope di D7**, documentate in ADR-0066 §"Fuori scope".

---

## 6. Fase 7 del consenso per immagine (da ADR-0080, parcheggiata)

Contenuto non realizzato:
- Prompt di consenso con dialogo, consenso one-shot.
- Richiede il DE (D8e) e la capability di sessione (S3.3(c)).

Stato: **parcheggiata**. Richiede il DE completo prima di poter partire.

---

## 7. D8f resto del DE (da ADR-0092, parcheggiato)

Contenuto non realizzato:
- Titoli in testo sulle tile, puntatore mouse, finestre floating.

Stato: **parcheggiato**. Dopo D8e il DE esiste come processo che decide;
questi sono rifiniture successive.

---

## Come promuovere una proposta

1. Scrivere l'ADR in `docs/src/adr/NNNN-titolo.md` con formato standard
   (`# ADR-NNNN: Titolo`, `## Status: Proposed`, `## Context`, `## Decision`,
   `## Consequences`, `## Relazioni con altre decisioni`).
2. Aggiungere la voce in `ROADMAP.md` sezione "Pianificate" con scope e
   vittoria dichiarati.
3. Quando implementata, cambiare `Status` in `Accepted` e aggiungere la
   riga di completamento in `docs/src/14-cronologia-fasi.md`.
