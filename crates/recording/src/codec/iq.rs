//! Unchanged cu8 I/Q and reproducible reception metadata in a SigMF archive.
//! SigMF 1.2.6 specifies the tar archive and core metadata/data representation:
//! https://sigmf.org/index.html#sigmf-file-types
use crate::{Error, RecordRequest, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs::{File, OpenOptions},
    io::{BufWriter, Seek, SeekFrom, Write},
    path::Path,
};
use tar::{Builder, Header};

pub const DATA_NAME: &str = "capture.sigmf-data";
pub const META_NAME: &str = "capture.sigmf-meta";
pub const CONTEXT_NAME: &str = "kanade.json";
const TAR_BLOCK_BYTES: usize = 512;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureInfo {
    pub sample_rate: u32,
    pub center_hz: u32,
    pub generation: u32,
    /// Host time when the recorder receives its first block, not a hardware clock.
    pub host_started_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    pub version: u32,
    pub run_id: String,
    pub part: i32,
    pub request: RecordRequest,
    pub capture: CaptureInfo,
    pub sample_offset: u64,
    pub sample_count: u64,
}

pub struct Iq {
    file: BufWriter<File>,
    header: Header,
    metadata: Metadata,
}
impl Iq {
    pub fn open(path: &Path, metadata: Metadata) -> Result<Self> {
        if metadata.capture.sample_rate == 0 || metadata.sample_count != 0 {
            return Err(Error("Invalid I/Q capture metadata".into()));
        }
        let mut header = Header::new_ustar();
        header.set_path(DATA_NAME)?;
        header.set_mode(0o644);
        header.set_size(0);
        header.set_cksum();
        let mut file = BufWriter::new(OpenOptions::new().write(true).create_new(true).open(path)?);
        file.write_all(header.as_bytes())?;
        Ok(Self {
            file,
            header,
            metadata,
        })
    }

    pub fn write(&mut self, iq: &[u8]) -> Result<()> {
        if !iq.len().is_multiple_of(2) {
            return Err(Error(
                "I/Q data requires complete unsigned-byte I/Q pairs".into(),
            ));
        }
        self.file.write_all(iq)?;
        self.metadata.sample_count += (iq.len() / 2) as u64;
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        let bytes = self.metadata.sample_count * 2;
        self.file.flush()?;
        let end = TAR_BLOCK_BYTES as u64 + bytes;
        // Discard an unacknowledged partial write before publishing a prefix.
        self.file.get_ref().set_len(end)?;
        self.file.seek(SeekFrom::Start(end))?;
        let padding = (TAR_BLOCK_BYTES - bytes as usize % TAR_BLOCK_BYTES) % TAR_BLOCK_BYTES;
        self.file.write_all(&[0; TAR_BLOCK_BYTES][..padding])?;
        // Fill the initially unknown data size without rereading/copying the
        // recording; the standard tar builder owns the remaining members/trailer.
        self.header.set_size(bytes);
        self.header.set_cksum();
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(self.header.as_bytes())?;
        self.file.seek(SeekFrom::End(0))?;
        let c = &self.metadata.capture;
        let start_ms = c.host_started_at
            + (self.metadata.sample_offset * 1000 / u64::from(c.sample_rate)) as i64;
        let datetime = chrono::DateTime::from_timestamp_millis(start_ms)
            .ok_or_else(|| Error("Invalid I/Q capture timestamp".into()))?
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let request = &self.metadata.request;
        let (low, high) = request.edges();
        let sigmf = json!({
            "global": {
                "core:datatype": "cu8", "core:sample_rate": c.sample_rate,
                "core:version": "1.2.6", "core:num_channels": 1,
                "core:recorder": concat!("kanade.rs ", env!("CARGO_PKG_VERSION")),
                "core:hw": request.device_name,
                "core:description": "Unprocessed receiver I/Q. Capture datetime is a host-block-receipt estimate, not a hardware timestamp."
            },
            "captures": [{"core:sample_start": 0, "core:frequency": c.center_hz, "core:datetime": datetime}],
            "annotations": [{"core:sample_start":0,"core:sample_count":self.metadata.sample_count,
                "core:freq_lower_edge":low,"core:freq_upper_edge":high,"core:label":"Selected channel"}]
        });
        let mut archive = Builder::new(self.file);
        append_json(&mut archive, META_NAME, &sigmf)?;
        append_json(&mut archive, CONTEXT_NAME, &self.metadata)?;
        archive.into_inner()?.flush()?;
        Ok(())
    }
}

fn append_json(
    archive: &mut Builder<BufWriter<File>>,
    name: &str,
    value: &impl Serialize,
) -> Result<()> {
    let bytes =
        serde_json::to_vec_pretty(value).map_err(|e| Error(format!("I/Q metadata: {e}")))?;
    let mut header = Header::new_ustar();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o644);
    archive.append_data(&mut header, name, bytes.as_slice())?;
    Ok(())
}
