use crate::domain::{Error, Rf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    pub frequency_hz: u32,
    pub bandwidth_hz: u32,
}
impl Channel {
    pub fn validate(self) -> Result<Self, Error> {
        if !(100_000..=1_766_000_000).contains(&self.frequency_hz)
            || !(100..=220_000).contains(&self.bandwidth_hz)
        {
            return Err(Error(
                "Channel frequency or bandwidth is outside the supported range".into(),
            ));
        }
        Ok(self)
    }
    fn low(self) -> f64 {
        self.frequency_hz as f64 - self.bandwidth_hz as f64 / 2.0
    }
    fn high(self) -> f64 {
        self.frequency_hz as f64 + self.bandwidth_hz as f64 / 2.0
    }
    pub fn fits(self, rf: Rf) -> bool {
        let half = rf.sample_rate_hz as f64 * 0.44;
        self.low() >= rf.center_hz as f64 - half && self.high() <= rf.center_hz as f64 + half
    }
}
pub fn automatic_rate(maximum: Option<u32>) -> u32 {
    maximum
        .filter(|value| *value > 0)
        .map(|value| (value as u64 * 3 / 4) as u32)
        .unwrap_or(Rf::default().sample_rate_hz)
}
pub fn select_center(
    rf: Rf,
    requested: Channel,
    peers: &[Channel],
    hardware_minimum: u32,
) -> Result<u32, Error> {
    let half = rf.sample_rate_hz as f64 * 0.44;
    let mut low = requested.low();
    let mut high = requested.high();
    for peer in peers {
        low = low.min(peer.low());
        high = high.max(peer.high());
    }
    let minimum = (high - half).ceil().max(hardware_minimum as f64);
    let maximum = (low + half).floor().min(1_766_000_000.0);
    if minimum > maximum {
        return Err(Error("Channels exceed the shared capture width".into()));
    }
    let current = rf.center_hz as f64;
    if current >= minimum && current <= maximum {
        return Ok(rf.center_hz);
    }
    let preferred = if peers.is_empty() {
        requested.frequency_hz as f64 + rf.sample_rate_hz as f64 / 4.0
    } else {
        current
    };
    Ok(preferred.clamp(minimum, maximum).round() as u32)
}

pub fn available_range(rate: u32, bandwidth: u32, peers: &[Channel], minimum: u32) -> (u32, u32) {
    if peers.is_empty() {
        return (minimum, 1_766_000_000);
    }
    let occupied_low = peers
        .iter()
        .map(|channel| channel.low())
        .fold(f64::INFINITY, f64::min);
    let occupied_high = peers
        .iter()
        .map(|channel| channel.high())
        .fold(f64::NEG_INFINITY, f64::max);
    let width = rate as f64 * 0.88;
    let margin = bandwidth as f64 / 2.0;
    (
        (occupied_high - width + margin).ceil().max(minimum as f64) as u32,
        (occupied_low + width - margin).floor().min(1_766_000_000.0) as u32,
    )
}
