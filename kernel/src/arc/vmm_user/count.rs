//! Contatori di memoria per processo ("RES") e globali (spicchi della card
//! MEM). Nascono dal monitor che segnava 0 MiB per tutti: il kernel non aveva
//! un numero da dare. Il conteggio e' un **walk read-only** delle page table,
//! non un bookkeeping da tenere sincronizzato: legge cio' che c'e' davvero —
//! le foglie `USER_OWNED`, cioe' le pagine **private** del processo (codice,
//! stack, heap, COW). Restano fuori page table, stack kernel, ring/DMA
//! (NON-owned) e le regioni `shm` (mappate non-owned): per questo la somma dei
//! RES e' **minore** della memoria usata, ed e' corretto.
//!
//! Il walk e' lo stesso di `teardown_user_space` (le entry PML4 condivise col
//! kernel non sono del processo); il chiamante deve tenerlo fuori da un
//! reclaim concorrente (interrupts off, vedi `ordo::sched`).

use super::layout::{PAGE_SIZE, PTE_ADDR_MASK, USER_OWNED};
use super::paging::{kernel_cr3, PTE_PRESENT};
use super::teardown::raw_entry;

/// Conta le foglie `owned` di una PT.
unsafe fn count_pt(pt_phys: u64) -> u32 {
    let mut n = 0;
    for i in 0..512 {
        let e = unsafe { raw_entry(pt_phys, i) };
        if e & PTE_PRESENT != 0 && e & USER_OWNED != 0 {
            n += 1;
        }
    }
    n
}

/// Conta le foglie `owned` sotto un PD (PD → PT → foglie).
unsafe fn count_pd(pd_phys: u64) -> u32 {
    let mut n = 0;
    for i in 0..512 {
        let e = unsafe { raw_entry(pd_phys, i) };
        if e & PTE_PRESENT != 0 {
            n += unsafe { count_pt(PTE_ADDR_MASK & e) };
        }
    }
    n
}

/// Pagine **private** (owned) dell'address space `cr3`.
///
/// # Safety
/// `cr3` deve essere un address space vivo e non liberato durante il walk.
pub unsafe fn count_owned_pages(cr3: u64) -> u32 {
    if cr3 == 0 {
        return 0;
    }
    let kernel_pml4 = kernel_cr3();
    let mut n = 0;
    for i in 0..512 {
        let e = unsafe { raw_entry(cr3, i) };
        if e & PTE_PRESENT == 0 {
            continue;
        }
        let tbl = PTE_ADDR_MASK & e;
        // Entry condivisa col kernel (mappa U=0): non e' del processo.
        let k = unsafe { raw_entry(kernel_pml4, i) } & PTE_ADDR_MASK;
        if tbl == k {
            continue;
        }
        for j in 0..512 {
            let e2 = unsafe { raw_entry(tbl, j) };
            if e2 & PTE_PRESENT != 0 {
                n += unsafe { count_pd(PTE_ADDR_MASK & e2) };
            }
        }
    }
    n
}

/// Come [`count_owned_pages`], ma conta ogni **frame una volta sola**:
/// `seen` ha un bit per frame fisico (`total_frames` bit) e un frame gia'
/// marcato non si conta. Serve allo spicchio "privata" globale: un frame COW
/// condiviso da un fork e' `owned` in entrambi i processi ma e' **un** frame.
///
/// # Safety
/// Come [`count_owned_pages`]; `seen` deve avere spazio per tutti i frame.
pub unsafe fn count_owned_pages_unique(cr3: u64, seen: &mut [u64]) -> u64 {
    if cr3 == 0 {
        return 0;
    }
    let kernel_pml4 = kernel_cr3();
    let mut n = 0u64;
    for i in 0..512 {
        let e = unsafe { raw_entry(cr3, i) };
        if e & PTE_PRESENT == 0 {
            continue;
        }
        let tbl = PTE_ADDR_MASK & e;
        let k = unsafe { raw_entry(kernel_pml4, i) } & PTE_ADDR_MASK;
        if tbl == k {
            continue;
        }
        for j in 0..512 {
            let e2 = unsafe { raw_entry(tbl, j) };
            if e2 & PTE_PRESENT == 0 {
                continue;
            }
            let pd = PTE_ADDR_MASK & e2;
            for l in 0..512 {
                let e3 = unsafe { raw_entry(pd, l) };
                if e3 & PTE_PRESENT == 0 {
                    continue;
                }
                let pt = PTE_ADDR_MASK & e3;
                for m in 0..512 {
                    let leaf = unsafe { raw_entry(pt, m) };
                    if leaf & PTE_PRESENT == 0 || leaf & USER_OWNED == 0 {
                        continue;
                    }
                    let frame = ((leaf & PTE_ADDR_MASK) / PAGE_SIZE) as usize;
                    let (word, bit) = (frame / 64, frame % 64);
                    if let Some(w) = seen.get_mut(word) {
                        if *w & (1u64 << bit) == 0 {
                            *w |= 1u64 << bit;
                            n += 1;
                        }
                    }
                }
            }
        }
    }
    n
}
