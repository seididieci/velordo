//! Contenitore del boot TCB (`boot.img`): il modulo PVH che porta i binari
//! che devono esistere **prima** che esista un file system — oggi
//! `rector` (init), `cardo` (fs), `block` (disco), `vestigia` (log).
//!
//! Formato little endian, offset assoluti dall'inizio del blob:
//!
//! ```text
//!   offset   size   campo
//!        0      8   magic "VELBOOT\0"
//!        8      4   version: u32 (oggi 1)
//!       12      4   count:   u32
//!       16  32*N     entries[N]: { name[16], off: u64, len: u64 }
//!      ...          blob (i contenuti puntati da off/len)
//! ```
//!
//! Perche' un contenitore nostro e non ArcaFS: viene letto prima che esistano
//! driver e volumi, quindi un errore qui deve essere una **stringa statica**,
//! non un codice di errore del file system. Il kernel conosce i **nomi**, mai
//! i crate: il contenuto lo decide chi assembla l'immagine
//! (`scripts/build-boot-img.py`, e in futuro il repo di distribuzione).

use crate::boot_info::HvmModlistEntry;

pub const MAGIC: [u8; 8] = *b"VELBOOT\0";
pub const VERSION: u32 = 1;
pub const NAME_LEN: usize = 16;
const HEADER: usize = 16;
const ENTRY: usize = 32;

/// Nomi del boot TCB atteso. Usato solo dal dump di verifica: il kernel non
/// decide *cosa* c'e' dentro il modulo, lo dichiara chi lo assembla.
pub const TCB: [&str; 4] = ["rector", "cardo", "block", "vestigia"];

fn u32_at(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn u64_at(b: &[u8], off: usize) -> Option<u64> {
    let s = b.get(off..off + 8)?;
    let mut a = [0u8; 8];
    a.copy_from_slice(s);
    Some(u64::from_le_bytes(a))
}

/// Vista validata sul contenitore.
pub struct Image<'a> {
    blob: &'a [u8],
    count: usize,
}

impl<'a> Image<'a> {
    /// Valida l'intestazione e la tabella. Ogni errore e' fail loud: un
    /// `boot.img` malformato non deve mai degradare in silenzio.
    pub fn parse(blob: &'a [u8]) -> Result<Image<'a>, &'static str> {
        if blob.len() < HEADER {
            return Err("boot.img: piu' corto dell'intestazione");
        }
        if blob[..8] != MAGIC {
            return Err("boot.img: magic assente");
        }
        let version = u32_at(blob, 8).ok_or("boot.img: version troncata")?;
        if version != VERSION {
            return Err("boot.img: versione non supportata");
        }
        let count = u32_at(blob, 12).ok_or("boot.img: count troncato")? as usize;
        if HEADER + count * ENTRY > blob.len() {
            return Err("boot.img: tabella oltre il blob");
        }
        Ok(Image { blob, count })
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// Nome e contenuto dell'entry `i`, se nome e range sono validi.
    pub fn entry(&self, i: usize) -> Option<(&'a str, &'a [u8])> {
        if i >= self.count {
            return None;
        }
        let base = HEADER + i * ENTRY;
        let raw = self.blob.get(base..base + NAME_LEN)?;
        let name_len = raw.iter().position(|&c| c == 0).unwrap_or(NAME_LEN);
        let name = core::str::from_utf8(&raw[..name_len]).ok()?;
        let off = u64_at(self.blob, base + NAME_LEN)? as usize;
        let len = u64_at(self.blob, base + NAME_LEN + 8)? as usize;
        let bytes = self.blob.get(off..off.checked_add(len)?)?;
        Some((name, bytes))
    }

    pub fn find(&self, name: &str) -> Option<&'a [u8]> {
        (0..self.count).find_map(|i| match self.entry(i)? {
            (n, b) if n == name => Some(b),
            _ => None,
        })
    }
}

/// Verifica a boot: il modulo c'e', si parsa, e contiene i 4 nomi del TCB.
pub fn dump(modules: &[HvmModlistEntry]) {
    let Some(first) = modules.first() else {
        crate::serial_println!("[boot-img] nessun modulo (-initrd assente)");
        return;
    };
    let blob = crate::boot_info::module_bytes(first);
    let img = match Image::parse(blob) {
        Ok(img) => img,
        Err(e) => {
            crate::serial_println!("[boot-img] INVALIDO: {}", e);
            return;
        }
    };
    crate::serial_println!(
        "[boot-img] v{} con {} voci, {} B",
        VERSION,
        img.count(),
        blob.len()
    );
    for i in 0..img.count() {
        match img.entry(i) {
            Some((n, b)) => {
                let head = b.len().min(4);
                crate::serial_println!("[boot-img]   {}: {} B, magic {:02x?}", n, b.len(), &b[..head]);
            }
            None => crate::serial_println!("[boot-img]   entry {} non valida", i),
        }
    }
    for name in TCB {
        let stato = match img.find(name) {
            Some(b) => {
                if b.is_empty() {
                    "VUOTO"
                } else {
                    "ok"
                }
            }
            None => "MANCANTE",
        };
        crate::serial_println!("[boot-img] {}: {}", name, stato);
    }
}
