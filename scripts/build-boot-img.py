#!/usr/bin/env python3
"""Assembla `boot.img`: il boot TCB come modulo PVH (`-initrd`).

Il contenitore e' quello documentato in `kernel/src/boot_img.rs`
(magic "VELBOOT\\0", version, count, tabella `{name[16], off, len}`, blob).
Qui vive la *decisione* su cosa contiene il boot: oggi i quattro servizi che
devono esistere prima del file system (rector, cardo, block, vestigia).
Il kernel conosce solo i nomi, mai i crate.

Uso:
    ./scripts/build-boot-img.py                     # -> build-meta/boot.img
    ./scripts/build-boot-img.py --out /tmp/b.img

NON e' ancora agganciato a `run.sh`: il kernel continua a usare i quattro
`include_bytes!` (Stadio 1/2 in ROADMAP). Per provare il path del modulo:

    ./scripts/build-boot-img.py
    qemu-system-x86_64 -m 256M -display none -serial stdio -no-reboot \\
        -kernel target/x86_64-unknown-none/release/velord \\
        -drive file=userland/disk/arca.img,format=raw,if=ide \\
        -append root=UUID=4152434100000001 \\
        -initrd build-meta/boot.img

Esce != 0 se un binario manca o e' vuoto: un boot.img incompleto e' peggio di
nessun boot.img (il kernel lo rifiuta a boot, ma meglio non produrlo).
"""

import argparse
import pathlib
import struct
import sys

MAGIC = b"VELBOOT\0"
VERSION = 1
NAME_LEN = 16
HEADER = 16
ENTRY = 32

# Ordine = ordine con cui il kernel li cerca; i nomi sono il contratto.
TCB = ["rector", "cardo", "block", "vestigia"]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--build", default="userland/build", help="dir dei .bin")
    ap.add_argument("--out", default="build-meta/boot.img")
    args = ap.parse_args()

    build = pathlib.Path(args.build)
    imgs = []
    for name in TCB:
        p = build / f"{name}.bin"
        if not p.is_file():
            print(f"[boot-img] errore: {p} mancante (build-userland.sh prima)", file=sys.stderr)
            return 1
        data = p.read_bytes()
        if not data:
            print(f"[boot-img] errore: {p} vuoto", file=sys.stderr)
            return 1
        imgs.append((name, data))

    table_len = HEADER + ENTRY * len(imgs)
    off = (table_len + 15) & ~15  # blob allineati a 16 B
    entries, blobs = [], []
    for name, data in imgs:
        raw = name.encode("ascii")
        if len(raw) >= NAME_LEN:
            print(f"[boot-img] errore: nome {name} >= {NAME_LEN} B", file=sys.stderr)
            return 1
        entries.append(struct.pack("<16sQQ", raw.ljust(NAME_LEN, b"\0"), off, len(data)))
        blobs.append(data)
        off = (off + len(data) + 15) & ~15

    out = bytearray()
    out += MAGIC
    out += struct.pack("<II", VERSION, len(imgs))
    out += b"".join(entries)
    out += b"\0" * ((table_len + 15) & ~15 - table_len)
    for data in blobs:
        out += data
        out += b"\0" * ((-len(out)) % 16)

    dest = pathlib.Path(args.out)
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(bytes(out))

    print(f"[boot-img] {dest}: {len(out)} B, {len(imgs)} voci")
    for i, (name, data) in enumerate(imgs):
        e = struct.unpack("<16sQQ", entries[i])
        print(f"[boot-img]   {name}: {len(data)} B @ {e[1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
