//! Blocking raw-I/Q or DSP/audio worker, independent of WebSocket clients.
use crate::{CaptureBlock, Error, Result, Run, Store};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use tokio::{runtime::Handle, sync::mpsc};
mod output;
use output::Segments;

pub const STOP_NORMAL: u8 = 1;
pub const STOP_SHUTDOWN: u8 = 2;
const SEGMENT_BYTE_LIMIT: u64 = 3_758_096_384;
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    Cancelled,
}
pub fn record(
    store: Store,
    run: Run,
    mut input: mpsc::Receiver<CaptureBlock>,
    stop: Arc<AtomicU8>,
    handle: Handle,
) -> Result<Outcome> {
    let Some(first) = input.blocking_recv() else {
        return if stop.load(Ordering::Acquire) != 0 {
            Ok(Outcome::Cancelled)
        } else {
            Err(Error("Capture ended before recording started".into()))
        };
    };
    if stop.load(Ordering::Acquire) != 0 {
        return Ok(Outcome::Cancelled);
    }
    let raw = run.request.encoding.format == crate::RecordingFormat::Iq;
    tracing::info!(run=%run.id,sample_rate=first.sample_rate,center_hz=first.center_hz,generation=first.generation,frequency=run.request.tuning.frequency,mode=%run.request.tuning.mode,format=%run.request.encoding.format,"recording capture starting");
    let generation = first.generation;
    let center = first.center_hz;
    let sample_rate = first.sample_rate;
    let capture = raw.then(|| crate::codec::iq::CaptureInfo {
        sample_rate,
        center_hz: center,
        generation,
        host_started_at: crate::now(),
    });
    let mut dsp = if raw {
        None
    } else {
        let config = run.request.tuning.config(sample_rate, center)?;
        Some(kanade_dsp::Receiver::new(config).map_err(|e| Error(e.to_string()))?)
    };
    handle.block_on(store.run_state(&run.id, "recording", None))?;
    let limit = SEGMENT_BYTE_LIMIT / if raw { 2 } else { 4 };
    let mut outputs = Segments::new(store.clone(), run.clone(), handle.clone(), limit, capture);
    let mut next = Some(first);
    let result = (|| -> Result<()> {
        while let Some(block) = next.take().or_else(|| input.blocking_recv()) {
            if stop.load(Ordering::Acquire) != 0 {
                break;
            }
            if block.generation != generation
                || block.sample_rate != sample_rate
                || block.center_hz != center
            {
                return Err(Error(
                    "Capture configuration changed during recording".into(),
                ));
            }
            match &mut dsp {
                Some(dsp) => {
                    let pcm = dsp.process(&block.data).map_err(|e| Error(e.to_string()))?;
                    outputs.write(&pcm)?;
                }
                None => outputs.write_iq(&block.data)?,
            }
        }
        if stop.load(Ordering::Acquire) == 0 {
            return Err(Error(
                "USB capture ended or the recording worker fell behind".into(),
            ));
        }
        Ok(())
    })();
    // Preserve and finalize the valid prefix even if capture later fails.
    handle.block_on(store.run_state(&run.id, "finalizing", None))?;
    outputs.finish()?;
    result.map(|_| Outcome::Completed)
}
