//! Deterministic RF fixture, compiled only by explicit test-source builds.
use crate::domain::Rf;
use rtlsdr_nusb::MAX_F32_IQ_SAMPLES_PER_TRANSFER as CAPTURE_SAMPLES;
use tokio::time::{Duration, Instant, sleep_until};
mod waveform;
use waveform::{Waveform, pair};

pub struct TestSource {
    stalled: bool,
    pub rf: Rf,
    clock: u64,
    phase: f64,
    next: Instant,
    waveform: Option<Waveform>,
}

impl Default for TestSource {
    fn default() -> Self {
        Self {
            stalled: false,
            rf: Rf::default(),
            clock: 0,
            phase: 0.0,
            next: Instant::now(),
            waveform: None,
        }
    }
}
impl TestSource {
    pub fn stalled() -> Self {
        Self {
            stalled: true,
            ..Self::default()
        }
    }
    pub fn restart(&mut self) {
        self.next = Instant::now();
    }
    fn schedule_next(&mut self, now: Instant) {
        let period =
            Duration::from_secs_f64(CAPTURE_SAMPLES as f64 / self.rf.sample_rate_hz as f64);
        // Keep ordinary timer jitter out of the sample clock. After a long
        // pause, resume from now instead of delivering overdue blocks in a burst.
        if now.saturating_duration_since(self.next) >= period / 2 {
            self.next = now;
        }
        self.next += period;
    }
    pub async fn read(&mut self) -> Vec<u8> {
        if self.stalled {
            return std::future::pending().await;
        }
        // A delayed producer can have an already elapsed deadline. Cooperate
        // before generating samples so other tasks can drain IQ and send ACKs.
        tokio::task::yield_now().await;
        sleep_until(self.next).await;
        // Match one native USB transfer. The IQ pool, not acquisition, splits
        // this into protocol-sized frames before WebSocket delivery.
        let count = CAPTURE_SAMPLES;
        self.schedule_next(Instant::now());
        let rate = self.rf.sample_rate_hz;
        let am = self.rf.center_hz < 30_000_000 || self.rf.center_hz >= 118_000_000;
        if self.waveform.as_ref().is_none_or(|w| !w.matches(rate, am)) {
            self.waveform = Waveform::new(rate, am);
        }
        if let Some(waveform) = &self.waveform {
            return waveform.read(&mut self.clock, count);
        }
        // Unusual rates without an integral 10 ms period retain direct synthesis.
        let mut iq = Vec::with_capacity(count * 2);
        for _ in 0..count {
            let envelope = if (self.clock / rate as u64).is_multiple_of(2) {
                1.0
            } else {
                0.1
            };
            iq.extend_from_slice(&pair(rate, am, self.clock, envelope, &mut self.phase));
            self.clock += 1;
        }
        iq
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_jitter_does_not_accumulate_in_the_capture_clock() {
        let mut source = TestSource::default();
        source.rf.sample_rate_hz = 2_400_000;
        let start = source.next;
        let period =
            Duration::from_secs_f64(CAPTURE_SAMPLES as f64 / source.rf.sample_rate_hz as f64);
        for _ in 0..200 {
            source.schedule_next(source.next + Duration::from_millis(1));
        }
        assert_eq!(source.next, start + period * 200);
    }

    #[tokio::test]
    async fn overdue_iq_generation_cooperates_before_advancing_samples() {
        let mut source = TestSource {
            next: Instant::now() - Duration::from_secs(60),
            ..TestSource::default()
        };
        let cooperated = tokio::select! {
            biased;
            _ = source.read() => false,
            _ = async {} => true,
        };
        assert!(
            cooperated,
            "An overdue source must allow other tasks to run"
        );
        assert_eq!(
            source.clock, 0,
            "Cancellation must not discard generated IQ"
        );
    }

    #[tokio::test]
    async fn delayed_producer_resumes_pacing_without_a_catch_up_burst() {
        let mut source = TestSource {
            next: Instant::now() - Duration::from_secs(60),
            ..TestSource::default()
        };
        let resumed = Instant::now();
        let iq = source.read().await;
        let duration =
            Duration::from_secs_f64(CAPTURE_SAMPLES as f64 / source.rf.sample_rate_hz as f64);
        assert!(source.next >= resumed + duration);
        assert_eq!(source.clock, CAPTURE_SAMPLES as u64);
        assert_eq!(iq.len(), CAPTURE_SAMPLES * 2);
    }
}
