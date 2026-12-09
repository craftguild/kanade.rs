use crate::{
    Error, Result, Run, Store,
    codec::{
        Writer,
        iq::{CaptureInfo, Metadata},
    },
};
use std::path::PathBuf;
use tokio::runtime::Handle;
struct Output {
    id: String,
    path: PathBuf,
    temporary: PathBuf,
    writer: Option<Writer>,
    frames: u64,
}
impl Output {
    fn open(
        store: &Store,
        run: &Run,
        part: i32,
        handle: &Handle,
        capture: Option<&CaptureInfo>,
        offset: u64,
    ) -> Result<Self> {
        let rate = capture.map_or(48_000, |c| c.sample_rate);
        let (id, path) = handle.block_on(store.create_output(
            &run.id,
            part,
            run.request.tuning.frequency,
            run.request.encoding.format,
            rate,
        ))?;
        let temporary = path.with_extension(format!(
            "{}.part",
            path.extension().unwrap().to_string_lossy()
        ));
        let writer = match capture {
            Some(capture) => crate::codec::iq::Iq::open(
                &temporary,
                Metadata {
                    version: 1,
                    run_id: run.id.clone(),
                    part,
                    request: run.request.clone(),
                    capture: capture.clone(),
                    sample_offset: offset,
                    sample_count: 0,
                },
            )
            .map(|w| Writer::Iq(Box::new(w))),
            None => Writer::open(&temporary, &run.request.encoding),
        };
        let writer = match writer {
            Ok(writer) => writer,
            Err(error) => {
                handle.block_on(store.output_state(&id, "incomplete", 0, 0))?;
                return Err(error);
            }
        };
        Ok(Self {
            id,
            path,
            temporary,
            writer: Some(writer),
            frames: 0,
        })
    }
    fn finish(&mut self, store: &Store, handle: &Handle) -> Result<()> {
        let writer = self.writer.take().unwrap();
        let result = if self.frames == 0 {
            Err(Error("No complete samples were written".into()))
        } else {
            writer.finish()
        };
        if let Err(error) = result {
            let bytes = std::fs::metadata(&self.temporary).map_or(0, |m| m.len() as i64);
            handle.block_on(store.output_state(
                &self.id,
                "incomplete",
                self.frames as i64,
                bytes,
            ))?;
            return Err(error);
        }
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&self.temporary)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&self.temporary, &self.path)?;
        let bytes = std::fs::metadata(&self.path)?.len() as i64;
        handle.block_on(store.output_state(&self.id, "ready", self.frames as i64, bytes))?;
        Ok(())
    }
}

pub(super) struct Segments {
    store: Store,
    run: Run,
    handle: Handle,
    output: Option<Output>,
    part: i32,
    limit: u64,
    total: u64,
    capture: Option<CaptureInfo>,
}
impl Segments {
    pub(super) fn new(
        store: Store,
        run: Run,
        handle: Handle,
        limit: u64,
        capture: Option<CaptureInfo>,
    ) -> Self {
        Self {
            store,
            run,
            handle,
            output: None,
            part: 0,
            limit,
            total: 0,
            capture,
        }
    }
    pub(super) fn write(&mut self, pcm: &[f32]) -> Result<()> {
        self.append(pcm.len() / 2, |writer, start, end| {
            writer.write(&pcm[start * 2..end * 2])
        })
    }
    pub(super) fn write_iq(&mut self, iq: &[u8]) -> Result<()> {
        if !iq.len().is_multiple_of(2) {
            return Err(Error(
                "I/Q data requires complete unsigned-byte I/Q pairs".into(),
            ));
        }
        self.append(iq.len() / 2, |writer, start, end| {
            writer.write_iq(&iq[start * 2..end * 2])
        })
    }
    fn append(
        &mut self,
        frames: usize,
        mut write: impl FnMut(&mut Writer, usize, usize) -> Result<()>,
    ) -> Result<()> {
        let mut start = 0;
        while start < frames {
            if self.output.is_none() {
                self.output = Some(Output::open(
                    &self.store,
                    &self.run,
                    self.part,
                    &self.handle,
                    self.capture.as_ref(),
                    self.total,
                )?);
            }
            let output = self.output.as_mut().unwrap();
            // Frame size is stereo s16 PCM for audio, or complex cu8 for I/Q.
            let count = (frames - start).min((self.limit - output.frames) as usize);
            write(output.writer.as_mut().unwrap(), start, start + count)?;
            output.frames += count as u64;
            self.total += count as u64;
            start += count;
            if output.frames == self.limit {
                self.output
                    .take()
                    .unwrap()
                    .finish(&self.store, &self.handle)?;
                self.part += 1;
            }
        }
        Ok(())
    }
    pub(super) fn finish(mut self) -> Result<()> {
        if let Some(mut output) = self.output.take() {
            output.finish(&self.store, &self.handle)?;
        }
        if self.total == 0 {
            return Err(Error(
                "No samples were produced before the recording stopped".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> crate::RecordRequest {
        serde_json::from_value(serde_json::json!({"deviceId":"test-iq","deviceName":"Test","tuning":{"frequency":80000000,"mode":"wfm","bandwidth":150000,"emphasis":50,"squelch":-80,"squelchMode":"off","audioMode":"auto","noiseReduction":false,"highPass":0,"lowPass":0,"iqCorrection":true,"invertIq":false},"source":{"gainDb":null,"ppm":0},"encoding":{"format":"WAV","bitrateMode":"vbr","bitrate":192,"quality":2,"compression":5}})).unwrap()
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn wav_splitting_preserves_frames_and_does_not_add_an_empty_final_segment() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(
            &directory.path().join("config"),
            &directory.path().join("audio"),
        )
        .await
        .unwrap();
        let request = request();
        let (run, _) = store
            .create_run("segments", &request, None, None)
            .await
            .unwrap();
        let worker_store = store.clone();
        let handle = Handle::current();
        tokio::task::spawn_blocking(move || {
            let mut segments = Segments::new(worker_store, run, handle, 100, None);
            segments.write(&vec![0.2; 400]).unwrap();
            segments.finish().unwrap();
        })
        .await
        .unwrap();
        let files = store.recordings(0).await.unwrap();
        assert_eq!(files.total, 2);
        for file in files.items {
            let path = store.download(&file.id).await.unwrap();
            assert_eq!(hound::WavReader::open(path).unwrap().duration(), 100);
        }
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn iq_rotation_keeps_samples_offsets_and_durations_without_empty_parts() {
        use crate::codec::iq::{CONTEXT_NAME, CaptureInfo, DATA_NAME, Metadata};
        use std::io::Read;
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(
            &directory.path().join("config"),
            &directory.path().join("data"),
        )
        .await
        .unwrap();
        let mut request = request();
        request.encoding.format = crate::RecordingFormat::Iq;
        let (run, _) = store
            .create_run("raw-segments", &request, None, None)
            .await
            .unwrap();
        let bytes: Vec<_> = (0..400).map(|n| (n % 256) as u8).collect();
        let (worker_store, handle, data) = (store.clone(), Handle::current(), bytes.clone());
        tokio::task::spawn_blocking(move || {
            let mut segments = Segments::new(
                worker_store,
                run,
                handle,
                100,
                Some(CaptureInfo {
                    sample_rate: 2_000_000,
                    center_hz: 80_000_000,
                    generation: 3,
                    host_started_at: crate::now(),
                }),
            );
            segments.write_iq(&data[..66]).unwrap();
            segments.write_iq(&data[66..]).unwrap();
            segments.finish().unwrap();
        })
        .await
        .unwrap();
        let files = store.recordings(0).await.unwrap();
        assert_eq!(files.total, 2);
        let mut parts = Vec::new();
        for file in files.items {
            assert_eq!(file.duration, 100. / 2_000_000.);
            let path = store.download(&file.id).await.unwrap();
            let mut archive = tar::Archive::new(std::fs::File::open(path).unwrap());
            let (mut data, mut metadata) = (None, None);
            for entry in archive.entries().unwrap() {
                let mut entry = entry.unwrap();
                let name = entry.path().unwrap().to_string_lossy().into_owned();
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                if name == DATA_NAME {
                    data = Some(bytes);
                } else if name == CONTEXT_NAME {
                    metadata = Some(serde_json::from_slice::<Metadata>(&bytes).unwrap());
                }
            }
            let metadata = metadata.unwrap();
            assert_eq!(metadata.sample_count, 100);
            parts.push((metadata.sample_offset, data.unwrap()));
        }
        parts.sort_by_key(|p| p.0);
        assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), vec![0, 100]);
        assert_eq!(
            parts.into_iter().flat_map(|p| p.1).collect::<Vec<_>>(),
            bytes
        );
    }
}
