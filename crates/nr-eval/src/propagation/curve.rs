use crate::noise::Random;

pub(super) struct Curve {
    values: Vec<f64>,
    interval: f64,
}
impl Curve {
    pub fn new(center: f64, span: f64, interval: f64, duration: f64, seed: u64) -> Self {
        let mut random = Random::new(seed);
        let count = if span == 0.0 {
            1
        } else {
            (duration / interval).ceil() as usize + 1
        };
        Self {
            interval,
            values: (0..count)
                .map(|_| {
                    if span == 0.0 {
                        center
                    } else {
                        center + span * (2.0 * random.uniform() - 1.0)
                    }
                })
                .collect(),
        }
    }
    pub fn at(&self, seconds: f64) -> f64 {
        let position = seconds.max(0.0) / self.interval;
        let index = (position.floor() as usize).min(self.values.len() - 1);
        let a = self.values[index];
        let Some(b) = self.values.get(index + 1) else {
            return a;
        };
        let u = (position - index as f64).clamp(0.0, 1.0);
        a + (b - a) * u * u * (3.0 - 2.0 * u)
    }
}
