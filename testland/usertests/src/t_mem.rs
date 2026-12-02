//! t78 — memoria per processo (G1.5): `ps_info` espone le pagine **private**
//! (RES) e `meminfo` la suddivisione (privata / condivisa / kernel).
//!
//! Il difetto che ha fatto nascere il test: il monitor segnava 0 MiB per tutti
//! perche' il kernel non aveva un numero da dare.
//!
//! La crescita si misura su un processo **nuovo** (`hogheap`, che alloca e
//! tocca MB di heap): in usertests l'allocatore riusa memoria gia'
//! materializzata dai test precedenti, quindi un'allocazione qui non
//! produce pagine nuove (primo giro del test: RES 59 -> 59, +0). Un figlio
//! appena spawato parte con il free-list vuoto: ogni pagina toccata e' un
//! fault demand-zero e la RES **deve** salire.

use super::*;

/// Soglia di pagine (4 KiB l'una) che `hogheap` supera sempre: alloca e tocca
/// blocchi fino a 1 MiB, quindi materializza ≥ 256 pagine di heap oltre a
/// codice e stack.
const HOG_MIN_PAGES: u32 = 256;

pub fn t_process_res() -> bool {
    let me = civis::getpid() as u32;
    let base = match civis::sys::ps_info(me) {
        Some(e) => e.res_pages,
        None => {
            println!("[usertests] t78: ps_info(self) assente");
            return false;
        }
    };
    // Il processo ha almeno il codice e lo stack: una RES a 0 e' il difetto.
    if base == 0 {
        println!("[usertests] t78: RES del processo a 0 (kernel non espone?)");
        return false;
    }
    // `meminfo` deve riportare una suddivisione coerente: privata+condivisa
    // entro l'usato, e il totale pari a usata+libera.
    let (free, total, used, shared, private) = civis::sys::meminfo_breakdown();
    if total != used + free {
        println!(
            "[usertests] t78: total {} != used {} + free {}",
            total, used, free
        );
        return false;
    }
    if private == 0 || private + shared > used || private < base as u64 {
        println!(
            "[usertests] t78: suddivisione incoerente (privata {}, condivisa {}, usata {}, RES {})",
            private, shared, used, base
        );
        return false;
    }

    // ── Crescita reale: processo nuovo che tocca 1 MiB di heap ──
    let img = match civis::load_file("/test/hogheap.bin") {
        Some(i) => i,
        None => {
            println!("[usertests] t78: /test/hogheap.bin non caricabile");
            return false;
        }
    };
    let meta = match civis::SpawnMeta::new("hogheap", 16, &[]) {
        Some(m) => m,
        None => {
            println!("[usertests] t78: SpawnMeta fallita");
            return false;
        }
    };
    let chan = match civis::spawn_image(&img, &meta) {
        Ok(c) => c as u64,
        Err(_) => {
            println!("[usertests] t78: spawn di hogheap fallito");
            return false;
        }
    };
    let pid = match civis::peer_pid(chan) {
        Ok(p) if p > 0 => p as u32,
        _ => {
            println!("[usertests] t78: peer_pid di hogheap assente");
            return false;
        }
    };
    let first = civis::sys::ps_info(pid).map(|e| e.res_pages).unwrap_or(0);
    // Attesa bounded (600 tick): hogheap tocca ~1,5 MB per giro, la RES sale
    // in pochi giri; i `spin_loop` lasciano correre il figlio (prelazione).
    let t0 = civis::get_ticks();
    let mut best = first;
    let mut gone = false;
    while civis::get_ticks() - t0 < 600 {
        match civis::sys::ps_info(pid) {
            Some(e) => {
                best = best.max(e.res_pages);
                if best >= HOG_MIN_PAGES {
                    break;
                }
            }
            None => {
                gone = true;
                break;
            }
        }
        for _ in 0..512 {
            core::hint::spin_loop();
        }
    }
    // Igiene: il figlio e' nostro (kill parent-scoped) e non deve restare.
    let _ = civis::kill(pid as i64, 0);
    if gone {
        println!("[usertests] t78: hogheap e' morto prima di allocare");
        return false;
    }
    if best < HOG_MIN_PAGES {
        println!(
            "[usertests] t78: hogheap RES {} -> {} pagine (attese >= {})",
            first, best, HOG_MIN_PAGES
        );
        return false;
    }
    // La privata globale segue: il contributo del figlio e' dentro.
    let (_, _, _, _, private2) = civis::sys::meminfo_breakdown();
    if private2 < private {
        println!(
            "[usertests] t78: privata globale calata ({} -> {})",
            private, private2
        );
        return false;
    }
    println!(
        "[usertests] t78: RES self {} pagine, hogheap {} -> {} pagine, privata {} -> {} frame",
        base, first, best, private, private2
    );
    true
}
