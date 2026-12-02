# Stato — meccanismo (IPC, input, recv)

> Stato corrente dell'area, estratto da `AGENTS.md` (Stadio 0: lo stato
> vive per area, non in un unico file che ogni fase riscrive).
> Repo di destinazione: **civis**. Le *istruzioni* (convenzioni,
> pitfall, gate) restano in `AGENTS.md`; le decisioni in `docs/src/adr/`.

- **Input a eventi (E0, ADR-0082)**: il device `/dev/input/keyboard` risponde
  subito (`0` = vuoto), quindi l'evento arriva per IPC: `porta` tiene i
  sottoscrittori (`INPUT_ATTACH`/`INPUT_DETACH`, tag 0x46/0x47) con focus
  **LIFO** e manda `INPUT_NOTIFY` (0x48, fire-and-forget, hint coalescente)
  al titolare quando decodifica tasti; il client dorme in `recv()`
  (`civis::input::wait`, su morte di porta una riattaccata poi uscita loud) e
  **drena** il device finche' `civis::input::read` non ritorna 0. **Nessuna
  modifica al kernel.** `interpres`, `identis-login` e `create-user` non
  pollano piu' (CPU al prompt 1,0% / 2,0% misurata; gate `< 5%` su entrambi i
  prompt); la shell POSIX resta a polling (personalita', debito dichiarato).
  E2 (eventi di rete) e' il seguito dichiarato nello stesso ADR.
- **`recv` con deadline (E1, ADR-0083)**: `SYS_RECV` (17) prende `arg1` = tick
  assoluto di scadenza (`0` = mai: i chiamanti esistenti non cambiano), alla
  scadenza `rax = -2` e **nessun messaggio consumato**; **la coda vince** (un
  messaggio arrivato mentre il timer scadeva si consegna sempre). La scadenza
  vive nel PCB (`Process::recv_deadline`) e la scandisce `on_tick` accanto ai
  futex (`tick_recv_deadlines`): nessuna tabella di timer, nessuno slot orfano,
  nessun PID riusato che eredita una deadline. Attenzione all'anti-deadlock di
  `pick_next()` (nessun altro runnable = resta `Ready` e ritorna `-1`): la
  syscall controlla l'orologio **prima** di bloccarsi, cosi' un timer scaduto
  non diventa un errore. Meccanismo: `civis::ipc::recv_timeout` (`RecvError::
  {Timeout, Dead}`), `task::Sleep` + `Receivable::deadline()` (l'executor dorme
  sulla deadline **minima** fra i task pending, `Join` propaga quella dei figli),
  `input::wait_until` (`Wait::{Event, Timeout, Dead}`; `wait()` =
  `matches!(wait_until(0), Wait::Event)`). Vittoria: l'orologio del prompt della
  shell **avanza mentre dorme** — repaint **in-place** di 8 cifre (`ESC[D`×13 +
  `HH:MM:SS` + `ESC[C`×5, **saldo zero**; il console server muove di UNA cella per sequenza,
  ignora i parametri CSI), solo con buffer vuoto e fuori continuazione, e **mai**
  il prompt intero (il gate conta i `" > "`); `get_time_str` restituisce
  esattamente 8 byte (il `\0` di prima finiva in una cella del prompt).
  `useruptime` usa `block_on(Sleep)` al posto del futex-timer. Test: t71 (scade;
  messaggio in gara non perso; 1 tick) e t72 (`Sleep` in `run`/`block_on` con
  misure di tick) → `usertests 68/68`; 33° check della shell (l'ora avanza al
  prompt fermo, forma esatta `ESC[D`×13 + ora + `ESC[C`×5). Guardia: `glyph_width_cells` di ✓ **e**
  ✗ = 1 cella (unit test host in `libs/term`).
