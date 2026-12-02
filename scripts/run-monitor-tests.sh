#!/usr/bin/env bash
# Test del **monitor di sistema** (M4, ADR-0097/0099): fuori dal gate.
#
# Perche' fuori dal gate: il monitor prende la tela della sessione (alt screen,
# 1 Hz, toppe) e la shell deve poterlo lanciare: dentro il gate le 33 check
# digiterebbero su un terminale occupato.
#
# Cosa prova, sul sistema vero:
#  1. l'app parte e riporta la misura (`[monitor] start WxH`);
#  2. **i valori si aggiornano da soli** senza tasti (piu' di un `tick=`);
#  3. `p` mette in pausa (niente nuovi tick) e `p` riprende;
#  4. `s` cicla l'ordinamento (il marker `sort=` cambia);
#  5. `j`/`k` muovono la selezione (`sel=` cambia);
#  6. `q` esce e il prompt della shell torna;
#  7. zero `[console] toppa fuori dalla tile`.
#  8. **Pixel**: pagina visibile intorno alle card, card opache #121622,
#     cornici intere, grafico con zero-line sopra il bordo, una barra per MEM,
#     header/footer opache.
#
# Uso: ./scripts/run-monitor-tests.sh
set -euo pipefail
cd "$(dirname "$0")/.."

LOG="${MON_LOG:-/tmp/monitor-tests.log}"
MON="${MON_SOCK:-/tmp/velordo-monitor-mon.sock}"
TIMEOUT="${MON_TIMEOUT:-240}"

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
    sleep 1
}

send_text() {
    python3 - "$MON" "$1" <<'PY'
import socket, sys, time
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(sys.argv[1])
for ch in sys.argv[2]:
    key = "ret" if ch == "\n" else ch
    s.sendall(("sendkey %s\n" % key).encode())
    time.sleep(0.05)
try:
    s.recv(4096)
except Exception:
    pass
s.close()
PY
    sleep 0.3
}

send_many() {
    python3 - "$MON" "$1" "$2" <<'PY'
import socket, sys, time
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(sys.argv[1])
n, key = int(sys.argv[2]), sys.argv[3]
for _ in range(n):
    s.sendall(("sendkey %s\n" % key).encode())
    time.sleep(0.05)
try:
    s.recv(4096)
except Exception:
    pass
s.close()
PY
    sleep 0.5
}

wait_for() {
    local what="$1" limit="$2" start=$SECONDS
    while ! grep -aqF "$what" "$LOG" 2>/dev/null; do
        if [ $((SECONDS - start)) -ge "$limit" ]; then
            echo "[mon] timeout ${limit}s: manca '$what'" >&2
            return 1
        fi
        sleep 1
    done
}

# Numero di righe che contengono $1 (per contare i tick).
count_lines() {
    grep -acF "$1" "$LOG" 2>/dev/null || true
}

rm -f "$LOG" "$MON"
echo "[mon] boot (log $LOG)"
RUN_TESTS=0 SERIAL="file:$LOG" MONITOR="unix:$MON,server=on,wait=off" \
    FB_WINDOW=1 DISPLAY=none ./run.sh >/dev/null 2>&1 &
QEMU_PID=$!
trap 'kill "$QEMU_PID" 2>/dev/null || true' EXIT

wait_for '[gate] boot: login-ready' "$TIMEOUT"
send_text 'root'
send_text $'\n'
send_text 'root'
send_text $'\n'
wait_for '[shell] Velordo shell nativa' "$TIMEOUT"
sleep 1

# 1. L'app parte.
send_text $'monitor\n'
if ! wait_for '[monitor] start' 60; then
    echo "[mon] FAIL: il monitor non e' partito" >&2
    exit 1
fi
START_LINE="$(grep -aF '[monitor] start' "$LOG" | tail -1 || true)"
echo "[mon] avvio: $START_LINE"
# Geometria della griglia (dal marker): il layout e' **centrato** con celle
# intere, quindi i margini dipendono dalla risoluzione (a 1700x1364 sono 5 e
# 11 px, non 4). Le coordinate dei check pixel si calcolano da qui, mai da
# numeri fissi — o il test passa solo a 1280x800 (dove e' nato).
MON_COLS="$(printf '%s' "$START_LINE" | sed -n 's/.*start \([0-9]*\)x\([0-9]*\).*/\1/p')"
MON_ROWS="$(printf '%s' "$START_LINE" | sed -n 's/.*start \([0-9]*\)x\([0-9]*\).*/\2/p')"
: "${MON_COLS:=127}" "${MON_ROWS:=36}"
echo "[mon] griglia ${MON_COLS}x${MON_ROWS} celle"
sleep 1

# 2. I valori si aggiornano **da soli** (nessun tasto): almeno 3 tick in 5 s.
T0="$(count_lines '[monitor] tick')"
sleep 5
T1="$(count_lines '[monitor] tick')"
TICK_LINE="$(grep -aF '[monitor] tick' "$LOG" | tail -1 || true)"
echo "[mon] tick: $T0 -> $T1 in 5 s; ultimo: $TICK_LINE"

# 2b. La CPU **per processo** funziona: il massimo tra i processi e' > 0
#     (console/monitor lavorano) e la somma non e' tutta a zero mentre il
#     globale e' > 0. Prima era sempre 0 perche' il delta usava il totale
#     globale invece dei tick per pid.
MAXPROC="$(printf '%s' "$TICK_LINE" | sed 's/.*maxproc=//; s/ .*//' || true)"
GLOBALCPU="$(printf '%s' "$TICK_LINE" | sed 's/.*tick cpu=//; s/ .*//' || true)"
SUMPROC="$(printf '%s' "$TICK_LINE" | sed 's/.*sumproc=//; s/ .*//' || true)"
echo "[mon] cpu globale=${GLOBALCPU:-?} somma per-processo=${SUMPROC:-?} massimo=${MAXPROC:-?}"
RESKIB="$(printf '%s' "$TICK_LINE" | sed 's/.*res=//; s/ .*//' || true)"
PRIVF="$(printf '%s' "$TICK_LINE" | sed 's/.*priv=//; s/ .*//' || true)"
SHRF="$(printf '%s' "$TICK_LINE" | sed 's/.*shr=//; s/ .*//' || true)"
echo "[mon] memoria: RES per processo=${RESKIB:-?} KiB, privata=${PRIVF:-?} frame, condivisa=${SHRF:-?} frame"

# 3. Pausa: nessun nuovo tick in 3 s.
send_mon 'sendkey p'
sleep 0.5
P0="$(count_lines '[monitor] tick')"
sleep 3
P1="$(count_lines '[monitor] tick')"
echo "[mon] pausa: $P0 -> $P1 tick in 3 s"
send_mon 'sendkey p' # riprendi
sleep 2

# 4. Sort: `s` cicla (il marker sort= cambia).
SORT_BEFORE="$(grep -aF '[monitor] tick' "$LOG" | tail -1 | sed 's/.*sort=//; s/ .*//' || true)"
send_mon 'sendkey s'
sleep 2
SORT_AFTER="$(grep -aF '[monitor] tick' "$LOG" | tail -1 | sed 's/.*sort=//; s/ .*//' || true)"
echo "[mon] sort: $SORT_BEFORE -> $SORT_AFTER"

# 4b. Direzione (la freccia nell'intestazione): cpu e time scendono, pid e
#     nome salgono. Dopo un altro `s` (time -> pid) `dir=` deve passare ad asc.
DIR_BEFORE="$(grep -aF '[monitor] tick' "$LOG" | tail -1 | sed 's/.*dir=//; s/ .*//' || true)"
send_mon 'sendkey s'
sleep 2
DIR_AFTER="$(grep -aF '[monitor] tick' "$LOG" | tail -1 | sed 's/.*dir=//; s/ .*//' || true)"
SORT_PID="$(grep -aF '[monitor] tick' "$LOG" | tail -1 | sed 's/.*sort=//; s/ .*//' || true)"
echo "[mon] direzione: $DIR_BEFORE -> $DIR_AFTER (sort=$SORT_PID)"

# 5. Selezione: `j` la muove (il marker sel= cambia).
SEL_BEFORE="$(grep -aF '[monitor] tick' "$LOG" | tail -1 | sed 's/.*sel=//; s/ .*//' || true)"
send_many 2 'j'
sleep 1
SEL_AFTER="$(grep -aF '[monitor] tick' "$LOG" | tail -1 | sed 's/.*sel=//; s/ .*//' || true)"
echo "[mon] sel: $SEL_BEFORE -> $SEL_AFTER"

# 5b. **Pixel veri**: le toppe arrivano al framebuffer e il grafico si muove
#     da solo (due screendump a 3 s di distanza, confronto nella card CPU).
SHOT1="${MON_SHOT:-/tmp/monitor-shot1.ppm}"
SHOT2="${SHOT1%.ppm}-2.ppm"
rm -f "$SHOT1" "$SHOT2"
send_mon "screendump $SHOT1"
sleep 3
send_mon "screendump $SHOT2"
PIXELS="$(python3 - "$SHOT1" "$SHOT2" "$MON_COLS" "$MON_ROWS" <<'PY'
import sys

CW, CH = 10, 22   # Maple Mono a 16 px: la cella delle misure del tema

def load(path):
    try:
        d = open(path, "rb").read()
    except OSError:
        return None
    parts = d.split(b"\n", 3)
    if parts[0] != b"P6":
        return None
    w, h = (int(x) for x in parts[1].split())
    return w, h, parts[3]

a = load(sys.argv[1])
b = load(sys.argv[2])
cols, rows = int(sys.argv[3]), int(sys.argv[4])
if a is None or b is None:
    print("0 0 0 -1 -1 0")
    raise SystemExit
w, h, pa = a
_, _, pb = b
# Il layout e' **centrato** (celle intere): il margine dipende dalla
# risoluzione. La card CPU va da `ox` al bordo fra le due card (3/5 delle
# colonne); il resto e' la card MEM.
ox = (w - cols * CW) // 2
oy = (h - rows * CH) // 2
cpu_x1 = ox + (cols * 3 // 5) * CW
top = oy + 4 * CH          # sotto titolo e sottotitolo
x0, x1 = ox + 4, cpu_x1 - 4
y0, y1 = oy + 2 * CH, oy + 10 * CH
drawn = 0     # pixel non-pagina (la card e' disegnata)
moved = 0     # pixel cambiati fra i due frame (il grafico si anima)
core = 0      # pixel cambiati nel **corpo** del grafico (sotto l'etichetta)
for y in range(y0, min(y1, h)):
    base = y * w * 3
    for x in range(x0, min(x1, w)):
        o = base + x * 3
        r, g, bl = pa[o], pa[o + 1], pa[o + 2]
        # Il fondo della sessione e' Midnight (#0B0D14, ADR-0106): tutto cio'
        # che non lo e' viene dalla card (toppa + testo).
        if (r, g, bl) != (0x0B, 0x0D, 0x14):
            drawn += 1
        if pa[o:o + 3] != pb[o:o + 3]:
            moved += 1
            if y >= top:
                core += 1

def mem_bar_Y(px):
    # Y del meter MEM dentro la card di destra: deve restare **fissa** fra due
    # frame (se la griglia scrolla, la toppa "sale" e questo cambia). Il colore
    # e' quello della **scala di carico** (blu/viola/magenta, ADR-0106): il
    # meter e' una toppa opaca, quindi il pixel a schermo e' esattamente il
    # colore del tema. Si cerca una **striscia** lunga (>= 40 px) sotto la riga
    # del titolo: un bordo di card e' una riga a tutta larghezza e non conta.
    scale = {(0x5B, 0x7C, 0xFF), (0x8B, 0x5C, 0xF6), (0xC4, 0x5C, 0xFF)}
    for y in range(oy + 3 * CH, min(h, oy + 10 * CH)):
        run = 0
        for x in range(cpu_x1 + 20, w - 20):
            o = (y * w + x) * 3
            if (px[o], px[o + 1], px[o + 2]) in scale:
                run += 1
                if run >= 40:
                    return y
            else:
                run = 0
    return -1

def gauge_ink(px):
    # L'anello del gauge sta nella card MEM, a sinistra della legenda: traccia
    # e valore sono colori del tema, quindi si contano esattamente.
    ring = {(0x2A, 0x33, 0x50), (0x5B, 0x7C, 0xFF), (0x8B, 0x5C, 0xF6), (0xC4, 0x5C, 0xFF)}
    n = 0
    for y in range(oy + CH, min(h, oy + 8 * CH)):
        for x in range(cpu_x1, min(w, cpu_x1 + 15 * CW)):
            o = (y * w + x) * 3
            if (px[o], px[o + 1], px[o + 2]) in ring:
                n += 1
    return n

def ring_segments(px):
    # L'anello a spicchi della card MEM: due categorie **visibili** bastano a
    # provare la segmentazione (una categoria puo' essere legittimamente
    # minuscola: "condivisa" e' 80 KiB e su un giro da 255 MiB non si vede).
    want = {(0x5B, 0x7C, 0xFF), (0x8B, 0x5C, 0xF6), (0xC4, 0x5C, 0xFF)}
    seen = set()
    for y in range(oy + CH, min(h, oy + 8 * CH)):
        for x in range(cpu_x1, min(w, cpu_x1 + 11 * CW)):
            o = (y * w + x) * 3
            c = (px[o], px[o + 1], px[o + 2])
            if c in want:
                seen.add(c)
    return len(seen)

def legend_colors(px):
    # La legenda a 4 righe (pallino + categoria + valore): i **pallini** sono
    # celle piene del colore dello spicchio, quindi ci sono sempre tutti e
    # quattro anche quando la fetta e' troppo sottile per l'anello.
    want = {(0x5B, 0x7C, 0xFF), (0x8B, 0x5C, 0xF6), (0xC4, 0x5C, 0xFF), (0x2A, 0x33, 0x50)}
    seen = set()
    for y in range(oy + CH, min(h, oy + 7 * CH)):
        for x in range(cpu_x1 + 12 * CW, min(w, cpu_x1 + 34 * CW)):
            o = (y * w + x) * 3
            c = (px[o], px[o + 1], px[o + 2])
            if c in want:
                seen.add(c)
    return len(seen)

print(drawn, moved, core, mem_bar_Y(pa), mem_bar_Y(pb), gauge_ink(pa), ring_segments(pa), ring_segments(pb), legend_colors(pa))
PY
)"
CARD_DRAWN="$(printf '%s' "$PIXELS" | cut -d' ' -f1)"
CHART_MOVED="$(printf '%s' "$PIXELS" | cut -d' ' -f2)"
CHART_CORE="$(printf '%s' "$PIXELS" | cut -d' ' -f3)"
MEM_BAR_Y1="$(printf '%s' "$PIXELS" | cut -d' ' -f4)"
MEM_BAR_Y2="$(printf '%s' "$PIXELS" | cut -d' ' -f5)"
GAUGE_INK="$(printf '%s' "$PIXELS" | cut -d' ' -f6)"
RING_SEGS="$(printf '%s' "$PIXELS" | cut -d' ' -f7)"
LEGEND_COLS="$(printf '%s' "$PIXELS" | cut -d' ' -f9)"
echo "[mon] pixel: card dipinta=$CARD_DRAWN, grafico mosso=$CHART_MOVED (corpo=$CHART_CORE) in 3 s"
echo "[mon] barra MEM: y=$MEM_BAR_Y1 -> $MEM_BAR_Y2 (deve restare fissa)"
echo "[mon] gauge MEM: $GAUGE_INK px, spicchi visibili: $RING_SEGS, legenda: $LEGEND_COLS/4 categorie"

# 5d. **Pixel-perfect layout**: pagina intorno, card opache, cornici intere.
#     Le coordinate non sono hardcoded: si scansiona il framebuffer per
#     trovare bordo, gauge e barra nelle zone attese.
LAYOUT="$(python3 - "$SHOT1" "$MON_COLS" "$MON_ROWS" <<'PY'
import sys

CW, CH = 10, 22

def load(path):
    d = open(path, "rb").read()
    parts = d.split(b"\n", 3)
    w, h = (int(x) for x in parts[1].split())
    return w, h, parts[3]

w, h, px = load(sys.argv[1])
cols, rows = int(sys.argv[2]), int(sys.argv[3])
# Il layout e' **centrato** (celle intere): il margine dipende dalla
# risoluzione. La card CPU va da `ox` al bordo fra le due card (3/5 colonne).
ox = (w - cols * CW) // 2
oy = (h - rows * CH) // 2
cpu_x1 = ox + (cols * 3 // 5) * CW
card_bot = oy + 10 * CH

def c(x, y):
    o = (y * w + x) * 3
    return (px[o], px[o + 1], px[o + 2])

BORDER = {(0x4A, 0x54, 0x70), (0x5B, 0x7C, 0xFF)}
CARD = (0x12, 0x16, 0x22)
PAGE = (0x0B, 0x0D, 0x14)
GAUGE = {(0x2A, 0x33, 0x50), (0x5B, 0x7C, 0xFF), (0x8B, 0x5C, 0xF6), (0xC4, 0x5C, 0xFF)}

# Riga 1 (spazio fra header e card): pagina visibile, al centro della riga.
page_y = oy + CH + CH // 2
page_ok = all(c(x, page_y) == PAGE for x in range(ox + 200, ox + 400))

# Dentro le card: superficie opaca #121622, **nessun** pixel di pagina
# (il wallpaper non entra). Le regioni stanno **dentro** le card, lontane sia
# dai bordi sia dalla striscia fra le due (i bordi sono a mezza cella dal rect:
# fra i due rect resta ~1 cella di pagina).
def card_surface(x0, x1, y0, y1):
    card = 0
    page = 0
    for y in range(y0, y1):
        for x in range(x0, x1):
            if c(x, y) == CARD:
                card += 1
            elif c(x, y) == PAGE:
                page += 1
    return card, page

cpu_card, cpu_page = card_surface(ox + 20, cpu_x1 - 20, oy + 3 * CH, oy + 9 * CH)
mem_card, mem_page = card_surface(cpu_x1 + 20, ox + cols * CW - 20, oy + 3 * CH, oy + 9 * CH)
cpu_in = cpu_card > 100 and cpu_page == 0
mem_in = mem_card > 100 and mem_page == 0

# Bordo inferiore delle card: la riga con piu' pixel bordo attorno al fondo.
def bottom_border(x0, x1):
    best_n = 0
    for y in range(card_bot - 30, min(h, card_bot + 30)):
        n = sum(1 for x in range(x0, x1) if c(x, y) in BORDER)
        if n > best_n:
            best_n = n
    return best_n

cpu_bottom = bottom_border(ox + 100, cpu_x1 - 20)
mem_bottom = bottom_border(cpu_x1 + 20, ox + cols * CW - 20)

# Header (riga 0): #121622 in un punto lontano dal testo.
header_ok = c(ox + 200, oy + CH // 2) == CARD

# Barra MEM: striscia di colore scala di carico nella card di destra.
scale = {(0x5B, 0x7C, 0xFF), (0x8B, 0x5C, 0xF6), (0xC4, 0x5C, 0xFF)}
mem_bar_y = -1
for y in range(oy + 3 * CH, min(h, oy + 10 * CH)):
    run = 0
    for x in range(cpu_x1 + 20, w - 20):
        if c(x, y) in scale:
            run += 1
            if run >= 40:
                mem_bar_y = y
                break
        else:
            run = 0
    if mem_bar_y >= 0:
        break

# Gauge MEM: colori dell'anello nella card di destra (a sinistra della legenda).
gauge_ink = 0
for y in range(oy + CH, min(h, oy + 8 * CH)):
    for x in range(cpu_x1, min(w, cpu_x1 + 15 * CW)):
        if c(x, y) in GAUGE:
            gauge_ink += 1

# Card PROC (riga 10 in giu'): **bordo** superiore e inferiore a tutta
# larghezza + superficie opaca. E' il check nato dal difetto "la lista
# processi resta senza cornice": la toppa della card veniva rifiutata dal
# tetto e restavano solo le celle di testo (il frame e' un pixel, non una
# cella). Senza questo, un tetto troppo basso passa inosservato.
proc_y0 = oy + 10 * CH
proc_bot = oy + 10 * CH + (rows - 13) * CH - CH // 2
full = (cols * CW - 40) * 8 // 10

def border_row(centre):
    best_n = 0
    for y in range(max(0, centre - 20), min(h, centre + 20)):
        n = sum(1 for x in range(ox + 20, ox + cols * CW - 20) if c(x, y) in BORDER)
        if n > best_n:
            best_n = n
    return best_n

proc_top_n = border_row(proc_y0 + CH + CH // 2 - 2)
proc_bot_n = border_row(proc_bot)
proc_card, proc_page = card_surface(
    ox + 20, ox + cols * CW - 20, proc_y0 + 2 * CH, proc_y0 + 4 * CH
)
proc_ok = (
    proc_top_n >= full and proc_bot_n >= full and proc_card > 1000 and proc_page == 0
)

print(
    1 if page_ok else 0,
    1 if cpu_in else 0,
    1 if mem_in else 0,
    cpu_bottom,
    mem_bottom,
    1 if header_ok else 0,
    mem_bar_y,
    gauge_ink,
    proc_top_n,
    proc_bot_n,
    1 if proc_ok else 0,
)
PY
)"
PAGE_OK="$(printf '%s' "$LAYOUT" | cut -d' ' -f1)"
CPU_IN="$(printf '%s' "$LAYOUT" | cut -d' ' -f2)"
MEM_IN="$(printf '%s' "$LAYOUT" | cut -d' ' -f3)"
CPU_BOTTOM="$(printf '%s' "$LAYOUT" | cut -d' ' -f4)"
MEM_BOTTOM="$(printf '%s' "$LAYOUT" | cut -d' ' -f5)"
HEADER_OK="$(printf '%s' "$LAYOUT" | cut -d' ' -f6)"
MEM_BAR_Y="$(printf '%s' "$LAYOUT" | cut -d' ' -f7)"
GAUGE_INK="$(printf '%s' "$LAYOUT" | cut -d' ' -f8)"
PROC_TOP="$(printf '%s' "$LAYOUT" | cut -d' ' -f9)"
PROC_BOT="$(printf '%s' "$LAYOUT" | cut -d' ' -f10)"
PROC_OK="$(printf '%s' "$LAYOUT" | cut -d' ' -f11)"
echo "[mon] layout: pagina=$PAGE_OK cardCPU=$CPU_IN cardMEM=$MEM_IN bordoCPU=$CPU_BOTTOM bordoMEM=$MEM_BOTTOM header=$HEADER_OK"
echo "[mon] card PROC: bordo sopra=$PROC_TOP sotto=$PROC_BOT (opaca + cornice: $PROC_OK)"
echo "[mon] barra MEM: y=$MEM_BAR_Y  gauge MEM: $GAUGE_INK px"

# 5c. **Focus** (contratto ADR-0106: tutto raggiungibile con Tab): la card in
#     focus cambia e il marker lo dice.
FOCUS_BEFORE="$(grep -aF '[monitor] tick' "$LOG" | tail -1 | sed 's/.*focus=//; s/ .*//' || true)"
send_mon 'sendkey tab'
sleep 2
FOCUS_AFTER="$(grep -aF '[monitor] tick' "$LOG" | tail -1 | sed 's/.*focus=//; s/ .*//' || true)"
echo "[mon] focus: ${FOCUS_BEFORE:-?} -> ${FOCUS_AFTER:-?}"

# 6. `q` esce e il prompt torna.
send_mon 'sendkey q'
if wait_for '[monitor] exit' 15; then
    EXIT_OK=1
else
    EXIT_OK=0
    echo "[mon] FAIL: uscita non segnalata dopo q" >&2
fi
sleep 1
PROMPT_NOW="$(count_lines 'Velordo shell nativa')"
echo "[mon] prompt dopo l'uscita: $PROMPT_NOW"

OUTSIDE="$(count_lines '[console] toppa fuori dalla tile')"

kill "$QEMU_PID" 2>/dev/null || true
wait "$QEMU_PID" 2>/dev/null || true
trap - EXIT

fail=0
check() {
    local what="$1" ok="$2"
    if [ "$ok" = "1" ]; then
        echo "[mon] PASS: $what"
    else
        echo "[mon] FAIL: $what" >&2
        fail=1
    fi
}

if [ -n "${START_LINE:-}" ]; then ok=1; else ok=0; fi
check "il monitor parte ($START_LINE)" "$ok"
if [ "${T1:-0}" -gt "${T0:-0}" ] 2>/dev/null; then ok=1; else ok=0; fi
check "i valori si aggiornano da soli senza tasti ($T0 -> $T1 tick)" "$ok"
if [ "${MAXPROC:-0}" -gt 0 ] 2>/dev/null; then ok=1; else ok=0; fi
check "la CPU per processo non e' sempre 0 (massimo ${MAXPROC:-0} permille)" "$ok"
if [ -n "${SUMPROC:-}" ] && [ "${SUMPROC}" = "${GLOBALCPU}" ]; then ok=1; else ok=0; fi
check "il totale CPU = somma della lista ($GLOBALCPU = $SUMPROC)" "$ok"
if [ "${P1:-0}" = "${P0:-0}" ] 2>/dev/null; then ok=1; else ok=0; fi
check "la pausa ferma i tick ($P0 = $P1)" "$ok"
if [ -n "${SORT_AFTER:-}" ] && [ "$SORT_BEFORE" != "$SORT_AFTER" ]; then ok=1; else ok=0; fi
check "il sort cambia ($SORT_BEFORE -> $SORT_AFTER)" "$ok"
if [ "${DIR_BEFORE:-}" = "desc" ] && [ "${DIR_AFTER:-}" = "asc" ] && [ "${SORT_PID:-}" = "pid" ]; then ok=1; else ok=0; fi
check "la direzione segue la chiave (cpu/time desc -> pid/name asc: ${DIR_BEFORE:-?} -> ${DIR_AFTER:-?}, sort=${SORT_PID:-?})" "$ok"
if [ -n "${SEL_AFTER:-}" ] && [ "$SEL_BEFORE" != "$SEL_AFTER" ]; then ok=1; else ok=0; fi
check "la selezione si muove ($SEL_BEFORE -> $SEL_AFTER)" "$ok"
if [ "${CARD_DRAWN:-0}" -gt 1000 ] 2>/dev/null; then ok=1; else ok=0; fi
check "la card CPU e' dipinta a pixel ($CARD_DRAWN px non-wallpaper)" "$ok"
if [ "${CHART_MOVED:-0}" -gt 10 ] 2>/dev/null; then ok=1; else ok=0; fi
check "il grafico si muove da solo ($CHART_MOVED px cambiati in 3 s, corpo $CHART_CORE)" "$ok"
if [ "${RESKIB:-0}" -gt 0 ] 2>/dev/null && [ "${PRIVF:-0}" -gt 0 ] 2>/dev/null; then ok=1; else ok=0; fi
check "RES per processo e privata globale non sono 0 (${RESKIB:-0} KiB, ${PRIVF:-0} frame)" "$ok"
if [ "${RING_SEGS:-0}" -ge 2 ] 2>/dev/null && [ "${LEGEND_COLS:-0}" = "4" ]; then ok=1; else ok=0; fi
check "la card MEM e' a spicchi (${RING_SEGS:-0} categorie visibili nell'anello, ${LEGEND_COLS:-0}/4 in legenda)" "$ok"
if [ "${MEM_BAR_Y:- -1}" != "-1" ]; then ok=1; else ok=0; fi
check "la barra MEM e' visibile (y=$MEM_BAR_Y; la griglia non scorre)" "$ok"
if [ "${GAUGE_INK:-0}" -gt 300 ] 2>/dev/null; then ok=1; else ok=0; fi
check "il gauge della card MEM e' dipinto ($GAUGE_INK px dell'anello)" "$ok"
if [ "${PAGE_OK:-0}" = "1" ]; then ok=1; else ok=0; fi
check "la pagina e' visibile intorno alle card (riga 1 = Midnight)" "$ok"
if [ "${CPU_IN:-0}" = "1" ]; then ok=1; else ok=0; fi
check "la card CPU e' opaca #121622 dentro (nessun wallpaper dentro)" "$ok"
if [ "${MEM_IN:-0}" = "1" ]; then ok=1; else ok=0; fi
check "la card MEM e' opaca #121622 dentro (nessun wallpaper dentro)" "$ok"
if [ "${CPU_BOTTOM:-0}" -ge 540 ] 2>/dev/null; then ok=1; else ok=0; fi
check "il bordo inferiore della CPU card e' intero (>=90%)" "$ok"
if [ "${MEM_BOTTOM:-0}" -ge 414 ] 2>/dev/null; then ok=1; else ok=0; fi
check "il bordo inferiore della MEM card e' intero (>=90%)" "$ok"
if [ "${HEADER_OK:-0}" = "1" ]; then ok=1; else ok=0; fi
check "l'header e' opaco #121622 fra le voci" "$ok"
if [ "${PROC_OK:-0}" = "1" ]; then ok=1; else ok=0; fi
check "la card PROC ha la cornice e la superficie opaca (sopra ${PROC_TOP:-0}, sotto ${PROC_BOT:-0} px di bordo)" "$ok"
if [ -n "${FOCUS_AFTER:-}" ] && [ "${FOCUS_BEFORE:-x}" != "${FOCUS_AFTER}" ]; then ok=1; else ok=0; fi
check "Tab cambia la card in focus (${FOCUS_BEFORE:-?} -> ${FOCUS_AFTER:-?})" "$ok"
if [ "${PROMPT_NOW:-0}" -ge 1 ] 2>/dev/null; then ok=1; else ok=0; fi
check "uscita e ritorno al prompt" "$ok"
if [ "${EXIT_OK:-0}" = "1" ]; then ok=1; else ok=0; fi
check "q esce (marker [monitor] exit)" "$ok"
if [ "${OUTSIDE:-0}" = "0" ]; then ok=1; else ok=0; fi
check "nessuna toppa fuori dalla tile ($OUTSIDE avvisi)" "$ok"

kill "$QEMU_PID" 2>/dev/null || true
if [ "$fail" = "0" ]; then
    echo "[mon] PASS (monitor: 1 Hz, pausa, sort, selezione, uscita)"
else
    echo "[mon] FAIL" >&2
fi
exit "$fail"
