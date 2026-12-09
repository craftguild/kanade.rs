use crate::domain::Error;
use kanade_protocol::MAX_SAMPLES;
use std::collections::VecDeque;
use tokio::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Stopped,
    Buffering,
    Flowing,
}

pub struct Delivery {
    pub bytes: Vec<u8>,
    pub discontinuity: bool,
}

pub struct IqPool {
    chunks: VecDeque<Vec<u8>>,
    head: usize,
    queued: usize,
    rate: u32,
    target: usize,
    chunk: usize,
    largest_read: usize,
    period: Duration,
    phase: Phase,
    next: Option<Instant>,
    last_sent: Option<Instant>,
    discontinuity: bool,
}

impl IqPool {
    pub fn new(rate: u32) -> Self {
        let mut pool = Self {
            chunks: VecDeque::new(),
            head: 0,
            queued: 0,
            rate,
            target: 0,
            chunk: 0,
            largest_read: 0,
            period: Duration::ZERO,
            phase: Phase::Stopped,
            next: None,
            last_sent: None,
            discontinuity: false,
        };
        pool.reset(rate, false);
        pool
    }

    pub fn reset(&mut self, rate: u32, running: bool) {
        self.chunks.clear();
        self.head = 0;
        self.queued = 0;
        self.rate = rate;
        self.target = (u64::from(rate) * 200).div_ceil(1000) as usize * 2;
        let samples = (rate as usize * 16 / 1000).clamp(1, MAX_SAMPLES);
        self.chunk = samples * 2;
        self.largest_read = self.chunk;
        self.period = Duration::from_secs_f64(samples as f64 / rate as f64);
        self.phase = if running {
            Phase::Buffering
        } else {
            Phase::Stopped
        };
        self.next = None;
        self.last_sent = None;
        self.discontinuity = false;
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.next.map(|next| {
            self.last_sent
                .map_or(next, |sent| next.max(sent + self.period / 2))
        })
    }
    pub fn buffered_ms(&self) -> f64 {
        self.queued as f64 * 500.0 / self.rate as f64
    }

    pub fn push(&mut self, bytes: Vec<u8>, now: Instant) -> Result<usize, Error> {
        if !bytes.len().is_multiple_of(2) {
            return Err(Error(
                "The IQ source returned an incomplete I/Q pair".into(),
            ));
        }
        if self.phase == Phase::Stopped || bytes.is_empty() {
            return Ok(0);
        }
        self.largest_read = self.largest_read.max(bytes.len());
        self.queued += bytes.len();
        self.chunks.push_back(bytes);
        let capacity = self.target + self.largest_read + self.chunk;
        let dropped = self.queued.saturating_sub(capacity).div_ceil(self.chunk);
        if dropped > 0 {
            self.consume(dropped * self.chunk, None);
            self.discontinuity = true;
        }
        if self.phase == Phase::Buffering && self.queued >= self.target {
            self.phase = Phase::Flowing;
            self.next = Some(now);
        }
        Ok(dropped)
    }

    pub fn take(&mut self, now: Instant) -> Option<Delivery> {
        let deadline = self.deadline()?;
        if now < deadline {
            return None;
        }
        if self.queued < self.chunk {
            self.phase = Phase::Buffering;
            self.next = None;
            return None;
        }
        let mut bytes = Vec::with_capacity(self.chunk);
        self.consume(self.chunk, Some(&mut bytes));
        // Preserve the sample clock after late wakeups, but recover at no more
        // than twice the nominal rate rather than dumping a same-tick burst.
        self.next = Some(self.next.unwrap() + self.period);
        self.last_sent = Some(now);
        let discontinuity = std::mem::take(&mut self.discontinuity);
        Some(Delivery {
            bytes,
            discontinuity,
        })
    }

    fn consume(&mut self, mut count: usize, mut output: Option<&mut Vec<u8>>) {
        while count > 0 {
            let front = self.chunks.front().unwrap();
            let take = count.min(front.len() - self.head);
            if let Some(output) = &mut output {
                output.extend_from_slice(&front[self.head..self.head + take]);
            }
            self.head += take;
            self.queued -= take;
            count -= take;
            if self.head == front.len() {
                self.chunks.pop_front();
                self.head = 0;
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/iq_pool.rs"]
mod tests;
