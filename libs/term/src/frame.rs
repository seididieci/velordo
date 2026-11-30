//! QoS della console (ADR-0101): **quando** disegnare un frame.
//!
//! Un terminale che riceve un flusso di testo (l'output di `hexdump`, `cat`,
//! un test verboso) non deve disegnare una volta per write: il render di una
//! tile intera costa ~68 M cicli TSC (4572 celle) e con un render ogni 16 KiB
//! di testo la console spende **tutto** il suo tempo a disegnare (misurato:
//! ~800 KB/s di throughput, `hexdump /bg.bmp` in 31 s).
//!
//! Il flusso accende un frame **pendente**; il loop del server lo disegna alla
//! scadenza. La distanza fra due frame si adatta al costo misurato dell'ultimo
//! render: il periodo e' `FRAME_COST_DUTY × costo`, quindi la console spende
//! al massimo ~1/`FRAME_COST_DUTY` del tempo a disegnare — su qualunque
//! hardware (TCG o KVM) e con qualunque misura della tile.
//!
//! Le unita' sono **tick del PIT** (100 Hz, 10 ms): l'unico orologio che il
//! server ha gia' in mano senza calibrare il TSC.
//!
//! Cosa **non** passa da qui: la write interattiva (una riga di prompt, un
//! eco) e i frame `screen_only` delle app a schermo intero (ADR-0098): si
//! disegnano subito, come sempre.

/// Periodo del frame = `FRAME_COST_DUTY ×` costo dell'ultimo render: il
/// disegno resta sotto ~25% del tempo.
pub const FRAME_COST_DUTY: u64 = 4;

/// Mai piu' spesso di cosi' (tick): anche un render economico non fa un frame
/// per write. 6 tick = 60 ms (16 frame/s): un flusso di testo scorre fluido.
pub const FRAME_MIN_TICKS: u64 = 6;

/// Mai meno spesso (tick): un render lentissimo non deve congelare lo schermo.
/// 20 tick = 200 ms (5 frame/s).
pub const FRAME_MAX_TICKS: u64 = 20;

/// L'orologio dei frame: una scadenza assoluta (tick) e il costo dell'ultimo
/// render misurato.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameClock {
    /// Tick assoluto al quale il frame pendente si puo' disegnare.
    /// `0` = **nessun** frame pendente (ed e' anche il valore che
    /// `recv_timeout` interpreta come "mai": le due cose coincidono apposta).
    deadline: u64,
    /// Costo dell'ultimo render **programmato**, in tick (0 = mai misurato).
    last_cost: u64,
}

impl FrameClock {
    pub const fn new() -> Self {
        Self {
            deadline: 0,
            last_cost: 0,
        }
    }

    /// C'e' un frame da disegnare?
    pub fn pending(&self) -> bool {
        self.deadline != 0
    }

    /// Scadenza per `recv_timeout` (0 = nessun frame pendente).
    pub fn deadline(&self) -> u64 {
        self.deadline
    }

    /// Distanza **minima** fra due frame, dal costo dell'ultimo render.
    pub fn gap(&self) -> u64 {
        self.last_cost
            .saturating_mul(FRAME_COST_DUTY)
            .clamp(FRAME_MIN_TICKS, FRAME_MAX_TICKS)
    }

    /// Programma un frame **se non ce n'e' gia' uno**: il primo feed del
    /// flusso fissa la scadenza, i successivi la lasciano stare (coalescenza).
    pub fn schedule(&mut self, now: u64) {
        if self.deadline == 0 {
            self.deadline = now.saturating_add(self.gap());
        }
    }

    /// Il frame pendente e' scaduto?
    pub fn due(&self, now: u64) -> bool {
        self.deadline != 0 && now >= self.deadline
    }

    /// Il frame e' stato disegnato: `start`/`end` sono i tick attorno al
    /// render, da cui si misura il costo che regola il prossimo periodo.
    pub fn rendered(&mut self, start: u64, end: u64) {
        self.deadline = 0;
        // Un render piu' corto di un tick resta "1": un costo 0 darebbe un
        // periodo 0 e il duty cycle non sarebbe piu' limitato.
        self.last_cost = end.saturating_sub(start).max(1);
    }

    /// Il frame e' stato disegnato **da un chiamante sincrono** (prompt,
    /// repaint, resize): il pendente sparisce, il costo misurato resta quello
    /// dell'ultimo frame programmato (non si falsa la stima col suo costo).
    pub fn cancel(&mut self) {
        self.deadline = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn il_primo_frame_usa_il_minimo() {
        let mut c = FrameClock::new();
        assert!(!c.pending());
        assert_eq!(c.deadline(), 0, "0 = nessun frame (e 'mai' per recv_timeout)");
        c.schedule(100);
        assert!(c.pending());
        assert_eq!(c.deadline(), 100 + FRAME_MIN_TICKS);
        assert!(!c.due(100 + FRAME_MIN_TICKS - 1));
        assert!(c.due(100 + FRAME_MIN_TICKS));
    }

    #[test]
    fn la_coalescenza_non_sposta_la_scadenza() {
        let mut c = FrameClock::new();
        c.schedule(100);
        let d = c.deadline();
        for now in 101..120 {
            c.schedule(now);
            assert_eq!(c.deadline(), d, "un frame gia' programmato non si sposta");
        }
    }

    #[test]
    fn il_costo_del_render_regola_il_periodo() {
        let mut c = FrameClock::new();
        // Un render da 3 tick (30 ms) -> periodo 12 tick (120 ms, ~25%).
        c.schedule(0);
        c.rendered(10, 13);
        assert!(!c.pending());
        assert_eq!(c.gap(), 12);
        c.schedule(100);
        assert_eq!(c.deadline(), 112);
    }

    #[test]
    fn i_limiti_del_periodo() {
        let mut c = FrameClock::new();
        c.rendered(0, 1); // costo minimo
        assert_eq!(c.gap(), FRAME_MIN_TICKS);
        c.rendered(0, 50); // render lentissimo
        assert_eq!(c.gap(), FRAME_MAX_TICKS);
        c.rendered(0, 0); // costo non misurabile: mai periodo 0
        assert_eq!(c.gap(), FRAME_MIN_TICKS);
    }

    #[test]
    fn cancel_toglie_il_pendente_ma_tiene_il_costo() {
        let mut c = FrameClock::new();
        c.schedule(0);
        c.rendered(0, 2);
        c.schedule(50);
        c.cancel();
        assert!(!c.pending());
        assert_eq!(c.gap(), 8, "il costo misurato resta (duty 4 x 2)");
    }
}
