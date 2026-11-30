#![cfg_attr(not(test), no_std)]

//! Layout della **mailbox di sessione** (D8c1, ADR-0089).
//!
//! Una sessione di `littera` ha una shm condivisa (creata dal server, mappata
//! in RW da server e client) divisa in due meta':
//!
//! ```text
//! 0x0000..0x2000  OUT  client -> server  (SESS_WRITE, SESS_TEST_INPUT)
//! 0x2000..0x4000  IN   server -> client  (SESS_READ, SESS_DUMP)
//! ```
//!
//! L'accesso e' **sincrono**: il client riempie la sua meta' e resta bloccato
//! nella `send` mentre il server consuma; non serve un cursore head/tail.
//! Il formato e' condiviso da `civis::sess` (client) e `littera` (server):
//! una sola fonte, come `net-ep` per i ring di rete.
//!
//! Q4 (ADR-0105): la mailbox e' **4 pagine**, non una. Con una meta' da 2 KiB
//! ogni blocco di testo pagava un round trip IPC completo; il caso vero (un
//! comando che scrive a blocchi da ~4 KiB) ora entra in **un** comando, e un
//! frame di un'app (che si spezzava a 2 KiB) costa meta' dei giri.

/// Dimensione della mailbox (quattro pagine: due per meta').
pub const MAILBOX_BYTES: usize = 16384;

/// Inizio della meta' di **uscita** (client → sessione).
pub const OUT_OFF: usize = 0;

/// Inizio della meta' di **ingresso** (sessione → client).
pub const IN_OFF: usize = 8192;

/// Dimensione di ciascuna meta': il massimo trasferibile per comando.
///
/// 8 KiB coprono un blocco di `hexdump` (4000 B), una riga lunga e una fetta
/// di differenziale di un'app senza spezzarli.
pub const HALF: usize = 8192;

/// Il massimo numero di byte di un singolo comando (`SESS_WRITE`,
/// `SESS_READ`, `SESS_DUMP`): la capienza di una meta'.
pub const MAX_CHUNK: usize = HALF;

/// Pagine della mailbox: il `munmap` vuole geometria di pagina (si
/// mappa/smappa `MAILBOX_BYTES`).
pub const MAILBOX_PAGES: usize = MAILBOX_BYTES / 4096;

/// Lunghezza massima dell'**alt-text** di una toppa (ADR-0099): sta nel
/// byte alto di `SESS_PATCH_BEGIN.w1`.
pub const ALT_MAX: usize = 255;

/// Lunghezza massima del **nome utente autenticato** di una sessione
/// (S3.3c, `SESS_AUTH_SET`/`SESS_AUTH`). Deve combaciare con
/// `littera::AUTH_USER_MAX` (il modello rifiuta oltre, il client prende la
/// stessa misura).
pub const AUTH_NAME_MAX: usize = 32;

/// `true` se `len` sta in una meta'. I server lo usano per validare il
/// comando invece di fidarsi del chiamante.
pub const fn fits(len: usize) -> bool {
    len <= MAX_CHUNK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_meta_non_si_sovrappongono() {
        assert_eq!(OUT_OFF, 0);
        assert_eq!(OUT_OFF + HALF, IN_OFF);
        assert_eq!(IN_OFF + HALF, MAILBOX_BYTES);
        assert_eq!(HALF * 2, MAILBOX_BYTES);
    }

    #[test]
    fn chunk_entro_le_meta() {
        assert!(fits(0));
        assert!(fits(MAX_CHUNK));
        assert!(!fits(MAX_CHUNK + 1));
        assert!(!fits(MAILBOX_BYTES));
    }

    #[test]
    fn geometria_di_pagina() {
        assert_eq!(MAILBOX_PAGES * 4096, MAILBOX_BYTES);
        assert_eq!(IN_OFF % 4096, 0, "IN comincia a un confine di pagina");
        assert_eq!(OUT_OFF % 4096, 0);
        // Due pagine per meta': il chunk comodo di un comando di testo.
        assert!(MAX_CHUNK >= 4096, "una write da 4 KiB deve stare in un comando");
    }
}
