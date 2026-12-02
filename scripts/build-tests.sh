#!/usr/bin/env bash
# Build dei binari della TEST SUITE in modalita' freestanding.
#
# testland/ contiene ogni binario NON "ad uso utente": demo, i test
# ramfs/ArcaFS (usertestfs/usertestsarca), gli strumenti di stress (hogheap,
# gli strumenti di stress (hogheap, devreader) e la suite di regressione
# completa (usertests + helper client/spin).
#
# Prodotto: testland/build/*.bin, iniettati in /fat/test via inject-bins.sh
# e spawnati da disco (spawn_image); solo init/disk/fs restano embedded.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/build_common.sh

BUILD="testland/build"
TARGET_DIR="$BUILD/target"
export CARGO_TARGET_DIR="$TARGET_DIR"

# Fase 58.5: i .bin test stanno in testland/build (meccanismo) e
# flavours/posix/tests/build (personalita' POSIX). Pulisco i .bin stantii.
rm -f "$BUILD"/*.bin flavours/posix/tests/build/*.bin

# Manifest hash dei servizi (Fase 36): generato da build-userland.sh (che gira
# sempre prima, vedi run.sh). Riesportato qui per i crate test che lo
# includono (usertests t51: peer_info atteso); se manca, fail loud subito.
if [ ! -f "build-meta/manifest.txt" ]; then
    echo "[build-tests] ERROR: build-meta/manifest.txt mancante (build-userland.sh prima)" >&2
    exit 1
fi

# I binari della suite si **scoprono** dai crate (Stadio 0): un crate con un
# solo `src/*.ld` e' un binario, il `.bin` si chiama `<package>.bin` (le
# eccezioni sono dati locali al crate, `[package.metadata.velordo]`). Radici:
# `testland/` (meccanismo) e `flavours/posix/tests` (personalita'), che
# dichiara da se' la propria `out_dir` — non serve piu' il `BUILD=...` inline.
#
# Il ruolo di ciascun test sta nel `//!` del suo crate; qui resta solo cio' che
# riguarda la *build*.

# Bench: BENCH_REDUCED=1 compila il profilo ridotto (feature `reduced`), per la
# validazione rapida su host lenti. Mai nel gate. Il flag arriva a `build_one`
# via `BENCH_FEATURES`: il crate lo dichiara con `flags_env`.
BENCH_FEATURES=""
if [ "${BENCH_REDUCED:-0}" = "1" ]; then
    BENCH_FEATURES="--features reduced"
    echo "[build] userbench CON profilo reduced"
fi

build_all testland flavours/posix/tests

# Tabella policy test (Fase 45, sandbox build): hash testland -> ALL, inclusa
# SOLO da cardo (niente ciclo: i test non la includono). Segue il rebuild di
# cardo (unico consumatore): cardo.bin in userland/build viene rigenerato
# QUI (prima del kernel che lo embedda e di inject-bins.sh che lo copia su
# /fat per i restart da disco). Fixpoint in un passaggio (cardo e' fuori da
# entrambe le tabelle, i test non dipendono da questa).
bash scripts/gen-test-policy.sh
# ADR-0078 (fase 1): cardo NON incorpora piu' la tabella test (legge
# `sys:test-policy` a runtime), quindi il rebuild mirato di cardo in coda a
# questo script non serve piu': cardo.bin resta quello di build-userland.sh.
