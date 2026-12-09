//! Periodic RF samples keep synthetic input cheaper than the DSP it exercises.
use std::f64::consts::TAU;

const PERIODS_PER_SECOND: u32 = 100;

pub(super) struct Waveform {
    rate: u32,
    am: bool,
    loud: Vec<u8>,
    quiet: Vec<u8>,
}

impl Waveform {
    pub(super) fn new(rate: u32, am: bool) -> Option<Self> {
        if rate == 0 || !rate.is_multiple_of(PERIODS_PER_SECOND) {
            return None;
        }
        // Every tone, pilot, sideband and RF carrier is a multiple of 100 Hz.
        // Their integrated FM phase also returns after 10 ms. The two program
        // envelopes each last a whole second, so table boundaries stay coherent.
        let period = rate / PERIODS_PER_SECOND;
        let samples = |envelope| {
            let mut phase = 0.0;
            (0..period)
                .flat_map(|clock| pair(rate, am, clock as u64, envelope, &mut phase))
                .collect()
        };
        Some(Self {
            rate,
            am,
            loud: samples(1.0),
            quiet: samples(0.1),
        })
    }

    pub(super) fn matches(&self, rate: u32, am: bool) -> bool {
        self.rate == rate && self.am == am
    }

    pub(super) fn read(&self, clock: &mut u64, count: usize) -> Vec<u8> {
        let mut output = Vec::with_capacity(count * 2);
        while output.len() < count * 2 {
            let second = *clock / self.rate as u64;
            let table = if second.is_multiple_of(2) {
                &self.loud
            } else {
                &self.quiet
            };
            let index = (*clock % (table.len() / 2) as u64) as usize;
            let available = (count - output.len() / 2)
                .min(table.len() / 2 - index)
                .min((self.rate as u64 - *clock % self.rate as u64) as usize);
            output.extend_from_slice(&table[index * 2..(index + available) * 2]);
            *clock += available as u64;
        }
        output
    }
}

pub(super) fn pair(rate: u32, am: bool, clock: u64, envelope: f64, phase: &mut f64) -> [u8; 2] {
    let t = clock as f64 / rate as f64;
    let left = envelope * 0.3 * (TAU * 1000.0 * t).sin();
    let right = envelope * 0.2 * (TAU * 1700.0 * t).sin();
    let mpx = (left + right) / 2.0
        + (left - right) / 2.0 * (TAU * 38_000.0 * t).cos()
        + 0.1 * (TAU * 19_000.0 * t).cos();
    *phase = (*phase
        + TAU * (-512_000.0 + if am { 0.0 } else { 10_000.0 + mpx * 75_000.0 }) / rate as f64)
        .rem_euclid(TAU);
    let amplitude = if am { 0.5 * (1.0 + left) } else { 0.65 };
    [phase.cos(), phase.sin()].map(|value| {
        (127.5 + 127.5 * amplitude * value)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

#[cfg(test)]
mod tests;
