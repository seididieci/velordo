#!/usr/bin/env bash
# Build dei binari userspace in modalita' freestanding.
#
# Qui stanno SOLO i servizi utente (userland/): init, gpu, fs, vela,
# disk, shell, uptime, kbd, tty, posix, time, log — i binari "ad uso utente" dell'OS. I binari della test suite
# (testland/) sono compilati da scripts/build-tests.sh.
#
# Prodotto: userland/build/*.bin, codice raw caricato a USER_CODE dai processi
# user; solo init/disk/fs sono embedded nel kernel, il resto va in ArcaFS
# via inject-bins.sh (servizi da disco, Fase 21).
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/build_common.sh

BUILD="userland/build"
TARGET_DIR="$BUILD/target"
export CARGO_TARGET_DIR="$TARGET_DIR"

# Fase 58.4: i .bin sono per-dir (nativi qui, POSIX in flavours/posix/build).
# Pulisco i .bin stantii (es. binari POSIX prima dello spostamento) cosi' il
# manifest degli hash non li vede due volte (E0428 duplicate const).
# ADR-0078 (fase 1): NIENTE `rm -f *.bin` — `build_one` confronta l'output con
# il `.bin` esistente e lo lascia intatto se identico (mtime stabile). Cosi'
# ricompilare un servizio non tocca i binari embedded nel kernel e il kernel
# non si ricompila. Un `.bin` orfano (crate rimosso) resta: innocuo (manifest e
# seed sono per nome), si toglie a mano se serve.

# Suite di test: di default init la SALTA (feature `skip_tests`, boot di
# produzione dritto alla shell). Con RUN_TESTS=1 (run-tests.sh) init
# viene compilato con `--no-default-features` ed esegue la suite completa.
if [ "${RUN_TESTS:-0}" = "1" ]; then
    RECTOR_FEATURES="--no-default-features"
    echo "[build] rector CON test suite (RUN_TESTS=1)"
else
    RECTOR_FEATURES=""
    echo "[build] rector production (test saltati)"
fi

# Bench throughput (Fase 23, scripts/bench.sh): feature `bench` ortogonale a
# skip_tests (il bench gira anche senza suite, mai nel gate).
if [ "${RUN_BENCH:-0}" = "1" ]; then
    RECTOR_FEATURES="$RECTOR_FEATURES --features bench"
    echo "[build] rector CON bench (RUN_BENCH=1)"
fi
# ADR-0059: la suite FAT32 esce dal gate — gira solo nel run dedicato con
# un disco FAT (scripts/run-fat-tests.sh).
if [ "${RUN_FAT_TESTS:-0}" = "1" ]; then
    RECTOR_FEATURES="$RECTOR_FEATURES --features fat_tests"
    echo "[build] rector CON suite FAT (RUN_FAT_TESTS=1)"
fi

# Servizi utente: i binari si **scoprono** dal crate, non si elencano qui
# (Stadio 0). Un crate sotto `userland/` con un solo `src/*.ld` e' un binario
# freestanding; l'ELF si chiama come il package, il `.bin` come `<elf>.bin`.
# Le eccezioni (`net.bin`, `shell.bin`) sono dati locali al crate
# (`[package.metadata.velordo]`), il ruolo e gli ADR di ogni servizio stanno
# nel `//!` del suo `main.rs`: aggiungere un servizio non tocca nessun file
# condiviso.
#
# cardo e rector restano ESPLICITI e DOPO `gen-service-hashes`: includono il
# manifest a compile time, quindi il loro hash non puo' stare nel manifest
# (`gen-service-hashes.sh` li esclude per nome) e vanno costruiti quando il
# file esiste gia'.
VELORDO_EXCLUDE="userland/cardo userland/rector" build_all userland

# Personalita' POSIX (Fase 58.4, ADR-0041): server/shell/cli vivono in
# flavours/posix/ e producono flavours/posix/build/*.bin. Costruiti PRIMA di
# gen-service-hashes cosi' il manifest Strato 2 li copre (HASH_USERPOSIX,
# HASH_USERSHELL, HASH_USERRUNHELLO).
bash scripts/build-posix.sh

# Manifest degli hash dei servizi (Fase 36, Strato 2; ADR-0078): BLAKE2s sui
# `.bin` appena prodotti, emesso come **dato** (`build-meta/manifest.txt`).
bash scripts/gen-service-hashes.sh
# ADR-0078 (fase 1): manifest e policy sono dati (`build-meta/*.txt`), seedati
# in `sys:` da arca-tool.sh e letti a runtime da init/cardo. Nessun `include!`,
# nessun export: cambiare un servizio non ricompila il kernel.

build_one userland/cardo   userland/cardo/src/cardo.ld     cardo.bin       cardo
build_one userland/rector  userland/rector/src/rector.ld   rector.bin      rector $RECTOR_FEATURES
