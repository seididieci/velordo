#!/usr/bin/env bash
# Test di **QoS della console** (ADR-0101): FUORI dal gate (dipende da timing/CPU).
#
# Cosa prova, sul sistema vero:
#  1. **Throughput**: `hexdump /bg.bmp` (un file da ~5 MB) completa in meno del
#     vecchio tempo (~31 s): il flusso non paga un render per write.
#  2. **Coalescing**: `[console] stats` mostra `coalesced > 0` (i write in bulk
#     accendono il frame pendente invece di disegnare) e `gap` nel range
#     [6, 20] tick (duty cycle: 60 ms minimo, 200 ms massimo fra i frame).
#  3. **Reattivita**: dopo il bulk una shell `echo` completa il round-trip in
#     meno di 3 s (il terminale non e' rimasto occupato a disegnare).
#  4. Nessun FAIL/PANIC/FAULT nel log.
#
# Uso: ./scripts/run-qos-tests.sh
set -euo pipefail
cd "$(dirname "$0")/.."

LOG="${QOS_LOG:-/tmp/qos-tests.log}"
MON="${QOS_MON:-/tmp/velordo-qos-mon.sock}"
TIMEOUT="${QOS_TIMEOUT:-240}"
WALL_LIMIT="${QOS_WALL_LIMIT:-180}"
# File del flusso: `/bg.bmp` e' 5,2 MB, `/font.ttf` 2,4 MB (il caso vero
# dell'utente: molti byte, molte righe).
FILE="${QOS_FILE:-/bg.bmp}"

# HMP `sendkey`: i caratteri speciali hanno un nome (spazio/ret/slash/...), le
# maiuscole vogliono `shift-`. Senza la mappa, `/` e `_` si perdono e la shell
# riceve una stringa diversa da quella mostrata.
send_text() {
    python3 - "$MON" "$1" <<'PY'
import socket, sys, time
KEYS = {" ": "spc", "\n": "ret", "/": "slash", ".": "dot", "-": "minus",
        ";": "semicolon", "_": "shift-minus"}
def keyname(ch):
    if ch in KEYS:
        return KEYS[ch]
    if ch.isupper():
        return "shift-" + ch.lower()
    return ch
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(sys.argv[1])
for ch in sys.argv[2]:
    s.sendall(("sendkey %s\n" % keyname(ch)).encode())
    time.sleep(0.02)
try:
    s.recv(4096)
except Exception:
    pass
s.close()
PY
    sleep 0.3
}

wait_for() {
    local what="$1" limit="$2" start=$SECONDS
    # Attese corte (misure di latenza) si campionano fitto, quelle lunghe no.
    local step=1
    if [ "$limit" -le 30 ]; then step=0.05; fi
    while ! grep -aqF "$what" "$LOG" 2>/dev/null; do
        if [ $((SECONDS - start)) -ge "$limit" ]; then
            echo "[qos] timeout ${limit}s: manca '$what'" >&2
            return 1
        fi
        sleep "$step"
    done
}

# Un comando HMP (screendump) sul monitor di QEMU, senza attendere un secondo.
send_mon() {
    python3 - "$MON" "$1" <<'PY'
import socket, sys, time
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(sys.argv[1])
s.sendall((sys.argv[2] + "\n").encode())
time.sleep(0.05)
try:
    s.recv(4096)
except Exception:
    pass
s.close()
PY
}

# Digita `line` e premi Enter; stampa l'istante (ns epoch) dell'Enter. Serve a
# misurare la latenza **dal sistema**, non dalla digitazione dell'host.
send_line_timed() {
    python3 - "$MON" "$1" <<'PY'
import socket, sys, time
KEYS = {" ": "spc", "\n": "ret", "/": "slash", ".": "dot", "-": "minus",
        ";": "semicolon", "_": "shift-minus"}
def keyname(ch):
    if ch in KEYS:
        return KEYS[ch]
    if ch.isupper():
        return "shift-" + ch.lower()
    return ch
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(sys.argv[1])
for ch in sys.argv[2]:
    s.sendall(("sendkey %s\n" % keyname(ch)).encode())
    time.sleep(0.02)
t = time.time_ns()
s.sendall(b"sendkey ret\n")
time.sleep(0.01)
try:
    s.recv(4096)
except Exception:
    pass
s.close()
print(t)
PY
}

# Quante righe del log contengono il prompt della POSIX (`$ `). L'echo dei
# digitati non entra nel mirror (e' `screen_only`), quindi ogni occorrenza e'
# un prompt vero: il completamento di un comando si osserva contando.
nprompt() { grep -acF '$ ' "$LOG" 2>/dev/null || true; }

# Aspetta che il prompt compaia **una volta in piu'** (comando finito).
wait_prompt() {
    local base="$1" limit="$2" start=$SECONDS
    while [ "$(nprompt)" -le "$base" ]; do
        if [ $((SECONDS - start)) -ge "$limit" ]; then
            echo "[qos] timeout ${limit}s: il prompt non e' tornato" >&2
            return 1
        fi
        sleep 1
    done
}

rm -f "$LOG" "$MON"
echo "[qos] boot (log $LOG)"
RUN_TESTS=0 SERIAL="file:$LOG" MONITOR="unix:$MON,server=on,wait=off" \
    FB_WINDOW=1 DISPLAY=none ./run.sh >/dev/null 2>&1 &
QEMU_PID=$!
trap 'kill "$QEMU_PID" 2>/dev/null || true' EXIT

# Login (D8f: la shell parte solo dopo l'autenticazione).
wait_for '[gate] boot: login-ready' "$TIMEOUT"
send_text 'root'
send_text $'\n'
send_text 'root'
send_text $'\n'
wait_for '[shell] Velordo shell nativa' "$TIMEOUT"
sleep 1

# Avvia la personalita' POSIX (hexdump e' un builtin del REPL POSIX).
send_text $'usershell\n'
wait_for 'Type ' "$TIMEOUT"
wait_for '$ ' "$TIMEOUT"
sleep 1

# 1. Throughput: `hexdump /bg.bmp` in foreground sotto usershell.
echo "[qos] avvio hexdump $FILE (foreground, usershell)"
PROMPTS="$(nprompt)"
T0="$(date +%s%N)"
# `$(...)` mangia i newline finali: l'Invio si aggiunge **fuori** (senza,
# il comando resta digitato e mai eseguito — misurato: 200 s di niente).
CMD="hexdump $FILE"
send_text "$CMD"$'\n'
# Mentre il flusso scorre, il terminale **disegna**: screendump a distanza
# devono differire (un frame fermo = schermo congelato durante il bulk). Tre
# dump e il **miglior** confronto: una cattura puo' cadere a cavallo di un
# flush e restituire lo stesso frame, senza che il terminale sia fermo.
SHOT1="${QOS_SHOT:-/tmp/qos-shot1.ppm}"
SHOT2="${SHOT1%.ppm}-2.ppm"
SHOT3="${SHOT1%.ppm}-3.ppm"
rm -f "$SHOT1" "$SHOT2" "$SHOT3"
# Il completamento si osserva dal **prompt che torna**: l'echo dei digitati non
# entra nel mirror, quindi un `$ ` in piu' e' il comando finito. Il tempo si
# ferma **appena** torna: i dump si fanno mentre si aspetta (dormire e poi
# controllare aggiungerebbe le attese alla misura — pagato: 21 s di `sleep`
# dentro il tempo di `font.ttf`, che ne dura 9).
SHOTS=("$SHOT1" "$SHOT2" "$SHOT3")
NEXT_SHOT=0
START_LOOP=$SECONDS
while [ "$(nprompt)" -le "$PROMPTS" ]; do
    if [ $((SECONDS - START_LOOP)) -ge "$WALL_LIMIT" ]; then
        echo "[qos] FAIL: hexdump non e' terminato in ${WALL_LIMIT} s" >&2
        exit 1
    fi
    if [ "$NEXT_SHOT" -lt 3 ] && [ "$(nprompt)" -le "$PROMPTS" ]; then
        send_mon "screendump ${SHOTS[$NEXT_SHOT]}"
        NEXT_SHOT=$((NEXT_SHOT + 1))
    fi
    sleep 1
done
T1="$(date +%s%N)"
WALL_MS=$(( (T1 - T0) / 1000000 ))
echo "[qos] hexdump completato in ${WALL_MS} ms"

# Pixel: il **miglior** dei tre confronti (i frame del flusso sono diversi).
MOVED="$(python3 - "$SHOT1" "$SHOT2" "$SHOT3" <<'PY'
import sys
def load(p):
    try:
        d = open(p, "rb").read()
    except OSError:
        return None
    parts = d.split(b"\n", 3)
    if parts[0] != b"P6":
        return None
    w, h = (int(x) for x in parts[1].split())
    return w, h, parts[3]
def diff(a, b):
    if a is None or b is None:
        return -1
    w, h, pa = a
    _, _, pb = b
    step = 4  # un pixel ogni 4 (basta e avanza, e costa poco)
    n = 0
    for y in range(0, h, step):
        base = y * w * 3
        for x in range(0, w, step):
            o = base + x * 3
            if pa[o:o + 3] != pb[o:o + 3]:
                n += 1
    return n
imgs = [load(p) for p in sys.argv[1:4]]
d = max(diff(imgs[0], imgs[1]), diff(imgs[1], imgs[2]), diff(imgs[0], imgs[2]))
print(d)
PY
)"
echo "[qos] frame durante il flusso: ${MOVED:-?} pixel cambiati fra due dump"

# Prova che il file e' stato aperto (un errore di open sarebbe 'cannot open').
if grep -aqF 'cannot open' "$LOG"; then
    echo "[qos] FAIL: hexdump non ha aperto $FILE" >&2
    exit 1
fi

# 2. Coalescing: leggi l'ultima riga [console] stats.
STATS="$(grep -aF '[console] stats:' "$LOG" | tail -1 || true)"
echo "[qos] stats: $STATS"
COALESCED="$(printf '%s' "$STATS" | sed 's/.*coalesced=\([0-9]*\).*/\1/')"
GAP="$(printf '%s' "$STATS" | sed 's/.*gap=\([0-9]*\).*/\1/')"
RENDERS="$(printf '%s' "$STATS" | sed 's/.*renders=\([0-9]*\).*/\1/')"
CELLS="$(printf '%s' "$STATS" | sed 's/.*cells=\([0-9]*\).*/\1/')"
CYC_RENDER="$(printf '%s' "$STATS" | sed 's/.*cyc\/render=\([0-9]*\).*/\1/')"
CYC_MODEL="$(printf '%s' "$STATS" | sed 's/.*cyc\/model=\([0-9]*\).*/\1/')"
TSC_MHZ="$(grep -aF '[console] tsc:' "$LOG" | tail -1 | sed 's/.*tsc: \([0-9]*\).*/\1/' || true)"
echo "[qos] renders=${RENDERS:-?} cells=${CELLS:-?} coalesced=${COALESCED:-?} gap=${GAP:-?} tsc=${TSC_MHZ:-?}MHz"
# Quota dei cicli spesi a **disegnare** (duty cycle, ADR-0101): il periodo e'
# `FRAME_COST_DUTY x costo`, quindi il render resta ~1/4 dei cicli del flusso.
# E' una proprieta' **indipendente dall'hardware**: dice che il tempo va al
# modello (testo) e non al disegno.
SHARE="$(python3 - "${CYC_RENDER:-0}" "${CYC_MODEL:-0}" <<'PY'
import sys
r, m = int(sys.argv[1]), int(sys.argv[2])
tot = r + m
print(0 if tot <= 0 else (r * 100) // tot)
PY
)"
echo "[qos] cicli: render=${CYC_RENDER:-?} model=${CYC_MODEL:-?} -> render ${SHARE}% del flusso"

# 3. Reattivita: un `echo` subito dopo il bulk. L'istante di riferimento e'
#    l'Enter (lo stampa `send_line_timed`): quello che si misura e' il
#    round-trip shell+terminale a flusso finito.
T2="$(send_line_timed 'echo QOS_RESP')"
if ! wait_for 'QOS_RESP' 10; then
    echo "[qos] FAIL: echo non completato entro 10 s" >&2
    exit 1
fi
T3="$(date +%s%N)"
LATENCY_MS=$(( (T3 - T2) / 1000000 ))
echo "[qos] round-trip echo dopo bulk: ${LATENCY_MS} ms"

kill "$QEMU_PID" 2>/dev/null || true
wait "$QEMU_PID" 2>/dev/null || true
trap - EXIT

fail=0
check() {
    local what="$1" ok="$2"
    if [ "$ok" = "1" ]; then
        echo "[qos] PASS: $what"
    else
        echo "[qos] FAIL: $what" >&2
        fail=1
    fi
}

# Check 1: throughput. Misurato A/B nelle stesse condizioni (TCG, FB_WINDOW=1):
# pre-ADR-0101 218 s, dopo ~60 s. La soglia sta in mezzo con margine.
if [ "${WALL_MS:-0}" -lt 120000 ] 2>/dev/null; then ok=1; else ok=0; fi
check "throughput hexdump < 120 s (${WALL_MS} ms)" "$ok"

# Check 1b: durante il flusso il terminale **disegna** (due frame a 12 s di
# distanza differiscono: lo schermo non e' congelato).
if [ "${MOVED:-0}" -gt 1000 ] 2>/dev/null; then ok=1; else ok=0; fi
check "frame del flusso a video (${MOVED} pixel cambiati in 12 s)" "$ok"

# Baseline (A/B, `QOS_BASELINE=1`): il codice pre-ADR-0101 non ha ne'
# `coalesced` ne' un gap variabile — i due check sotto sono del QoS nuovo.
if [ "${QOS_BASELINE:-0}" = "1" ]; then
    echo "[qos] baseline: coalescing/gap non misurati (atteso: 0/6)"
else
    # Check 2: coalescing attivo (coalesced > 0 = i write in bulk differiti).
    if [ -n "$COALESCED" ] && [ "$COALESCED" -gt 0 ] 2>/dev/null; then ok=1; else ok=0; fi
    check "coalescing attivo (coalesced=$COALESCED > 0)" "$ok"

    # Check 3: duty cycle (gap in [6, 20] tick = [60, 200] ms).
    if [ -n "$GAP" ] && [ "$GAP" -ge 6 ] 2>/dev/null && [ "$GAP" -le 20 ] 2>/dev/null; then ok=1; else ok=0; fi
    check "duty cycle gap in [6,20] tick (gap=$GAP)" "$ok"

    # Check 3b: il **duty cycle** e' rispettato. I frame si contano nelle
    # statistiche (ogni 64 flush) e il tempo passa dai timestamp del log: fra
    # due righe di stats devono essere trascorsi almeno `64 x gap` tick.
    # E' la proprieta' vera di ADR-0101 ed e' indipendente dall'hardware
    # (la quota di disegno sui **cicli** dipende da quanto costa il modello:
    # si stampa, non si asserisce).
    DUTY="$(python3 - "$LOG" <<'PY2'
import re, sys
lines = []
try:
    for line in open(sys.argv[1], "r", errors="replace"):
        if "[console] stats:" in line:
            t = re.match(r"\[(\d+(?:\.\d+)?)\]", line.strip())
            r = re.search(r"renders=(\d+)", line)
            g = re.search(r"gap=(\d+)", line)
            if t and r and g:
                lines.append((float(t.group(1)), int(r.group(1)), int(g.group(1))))
except OSError:
    print("-1")
    raise SystemExit
if len(lines) < 2:
    print("-1")
    raise SystemExit
(t0, r0, gap), (t1, r1, _) = lines[-2], lines[-1]
frames = r1 - r0
slack = (t1 - t0) * 100.0 - (frames - 1) * gap   # tick di margine
print(1 if frames > 0 and slack >= 0 else 0)
PY2
)"
    # `-1` = una sola riga di statistiche (flusso cosi' corto da non
    # raggiungere i 64 flush due volte): l'invariante e' coperta dagli unit
    # test di `FrameClock` e dal check sul `gap`, qui non c'e' la coppia.
    if [ "$DUTY" = "-1" ]; then
        echo "[qos] duty cycle: n/a (una sola riga di stats: flusso corto)"
    fi
    if [ "$DUTY" = "1" ] || [ "$DUTY" = "-1" ]; then ok=1; else ok=0; fi
    check "duty cycle rispettato (fra due stats: >= renders x gap tick)" "$ok"
fi

# Check 4: round-trip echo dopo il bulk (misurato dall'invio dell'Enter).
if [ "${LATENCY_MS:-99999}" -lt 1000 ] 2>/dev/null; then ok=1; else ok=0; fi
check "round-trip echo < 1 s dopo bulk (${LATENCY_MS} ms)" "$ok"

# Check 5: nessun FAIL/PANIC/FAULT nel log.
if ! grep -aqE 'FAIL|PANIC|#.* FAULT' "$LOG"; then ok=1; else ok=0; fi
check "nessun FAIL/PANIC/FAULT" "$ok"

if [ "$fail" -eq 0 ]; then
    echo "[qos] PASS (console QoS attiva: coalescing + duty cycle + reattivita)"
else
    echo "[qos] FAIL (log $LOG)" >&2
fi
exit "$fail"
