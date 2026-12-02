#!/usr/bin/env python3
"""Discovery dei binari freestanding (Stadio 0).

Sostituisce le liste `build_one ...` scritte a mano in `build-userland.sh`,
`build-tests.sh` e `build-posix.sh`: aggiungere un servizio non tocca piu'
nessuno script condiviso (era il primo conflitto fra agenti che lavorano in
parallelo), basta creare il crate.

CONVENZIONE (nessun dato richiesto):
  - un crate e' un binario freestanding se ha `Cargo.toml` e **esattamente un**
    `src/*.ld` (il suo linker script);
  - il nome dell'ELF e' il `[package] name` del Cargo.toml;
  - il `.bin` di output e' `<elf>.bin`.

ECCEZIONI (dichiarate nel crate, dove sono un fatto locale):

  [package.metadata.velordo]
  bin      = "net.bin"                       # output diverso da <elf>.bin
  out_dir  = "flavours/posix/tests/build"    # dir di output diversa
  flags_env = "RECTOR_FEATURES"              # variabile d'ambiente con flag cargo

Uso:
    scripts/velordo-manifest.py --root userland
    scripts/velordo-manifest.py --root testland --root flavours/posix/tests

Output (una riga per binario, campi separati da US = 0x1F, ordine stabile):
    crate<US>ld<US>out_name<US>elf<US>out_dir<US>flags_env

Il separatore e' `\x1f` e non la tabulazione: con IFS=tab `read` **collassa i
campi vuoti** (tab e' whitespace), e le ultime due colonne sono vuote per la
maggior parte dei crate — i campi finirebbero disallineati (bug trovato dalla
verifica byte-per-byte dello Stadio 0: `BENCH_FEATURES` finiva in `out_dir`).
"""

import argparse
import pathlib
import sys

try:
    import tomllib
except ModuleNotFoundError:  # Python < 3.11
    raise SystemExit("[manifest] serve Python >= 3.11 (modulo tomllib)")

# Dir che non contengono crate sorgente ma output/target (evita di scendere
# nei `target/` dei crate freestanding, che hanno il proprio CARGO_TARGET_DIR
# dentro `build/`).
SKIP = {"target", "build"}

# Separatore di campo: US (0x1F), NON tabulazione. Con IFS=tab `read` collassa
# i campi vuoti e le colonne finali (vuote per quasi tutti i crate) si
# disallineano. US non e' whitespace: i campi vuoti sono preservati.
SEP = "\x1f"


def crates(root: pathlib.Path):
    """Crate freestanding sotto `root` (ricorsivo, senza target/build)."""
    for manifest in sorted(root.rglob("Cargo.toml")):
        if SKIP & set(manifest.parts):
            continue
        crate = manifest.parent
        lds = sorted(crate.glob("src/*.ld"))
        if not lds:
            continue
        if len(lds) > 1:
            raise SystemExit(f"[manifest] {crate}: {len(lds)} linker script in src/ (atteso 1)")
        yield crate, manifest, lds[0]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", action="append", required=True, help="radice da scandire")
    ap.add_argument("--exclude", action="append", default=[], help="crate da saltare (path)")
    args = ap.parse_args()

    excluded = {e.rstrip("/") for e in args.exclude}
    rows = []
    for root in args.root:
        base = pathlib.Path(root)
        if not base.is_dir():
            raise SystemExit(f"[manifest] {base}: non e' una directory")
        for crate, manifest, ld in crates(base):
            if str(crate) in excluded:
                continue
            with open(manifest, "rb") as f:
                toml = tomllib.load(f)
            pkg = toml.get("package")
            if not pkg or "name" not in pkg:
                raise SystemExit(f"[manifest] {manifest}: manca [package] name")
            elf = pkg["name"]
            meta = pkg.get("metadata", {}).get("velordo", {})
            out_name = meta.get("bin", f"{elf}.bin")
            out_dir = meta.get("out_dir", "")
            flags_env = meta.get("flags_env", "")
            rows.append((str(crate), str(ld), out_name, elf, out_dir, flags_env))

    # Ordine stabile: per percorso. Le dipendenze di build sono tutte interne
    # (nessun crate freestanding dipende da un altro *binario*), l'unico
    # vincolo d'ordine e' quello del manifest degli hash ed e' gestito da chi
    # chiama (cardo/rector, che lo includono a compile time).
    rows.sort()
    for r in rows:
        print(SEP.join(r))
    if not rows:
        print("[manifest] nessun crate freestanding trovato", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
