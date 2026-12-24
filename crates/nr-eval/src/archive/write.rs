use super::{Manifest, Recording, hash_reader};
use crate::{Result, audio::Audio, invalid};
use serde_json::json;
use std::{
    fs::File,
    io::{Read, Seek, Write},
    path::Path,
};

pub(crate) struct Writer {
    tar: tar::Builder<tempfile::NamedTempFile>,
    recordings: Vec<Recording>,
    bandwidth_hz: f32,
}
impl Writer {
    pub fn new(output: &Path, bandwidth_hz: f32) -> Result<Self> {
        if output.exists() {
            return Err(invalid("Output already exists").into());
        }
        let parent = output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        Ok(Self {
            tar: tar::Builder::new(tempfile::NamedTempFile::new_in(parent)?),
            recordings: Vec::new(),
            bandwidth_hz,
        })
    }
    pub fn recording(
        &mut self,
        role: &str,
        name: &str,
        audio: Option<&Audio>,
        iq: Option<(&mut File, u32, u64)>,
    ) -> Result<()> {
        let (datatype, rate, channels, frames, bytes, hash) = if let Some(audio) = audio {
            audio.validate()?;
            let data = audio.pcm_bytes();
            let hash = hash_reader(data.as_slice())?;
            self.append(
                &format!("{name}.sigmf-data"),
                data.as_slice(),
                data.len() as u64,
            )?;
            (
                "rf32_le",
                audio.sample_rate,
                audio.channels,
                audio.frames() as u64,
                data.len() as u64,
                hash,
            )
        } else {
            let (file, rate, frames) = iq.ok_or_else(|| invalid("Missing recording data"))?;
            file.rewind()?;
            let hash = hash_reader(&mut *file)?;
            file.rewind()?;
            let bytes = frames
                .checked_mul(2)
                .ok_or_else(|| invalid("I/Q length overflow"))?;
            if file.metadata()?.len() != bytes {
                return Err(invalid("I/Q length mismatch").into());
            }
            self.append(&format!("{name}.sigmf-data"), file, bytes)?;
            ("cu8", rate, 1, frames, bytes, hash)
        };
        let annotations = if datatype == "cu8" {
            vec![json!({"core:sample_start":0,"core:sample_count":frames,
            "core:freq_lower_edge":crate::config::OFFSET_HZ - self.bandwidth_hz*0.5,
            "core:freq_upper_edge":crate::config::OFFSET_HZ + self.bandwidth_hz*0.5,
            "core:label":"Synthetic selected channel"})]
        } else {
            Vec::new()
        };
        let meta = serde_json::to_vec_pretty(&json!({
            "global": {"core:datatype":datatype,"core:sample_rate":rate,"core:num_channels":channels,
                "core:version":"1.2.6","core:sha512":hash,"core:collection":"evaluation",
                "core:recorder":concat!("kanade-nr-eval ",env!("CARGO_PKG_VERSION")),
                "core:description":format!("Synthetic NR evaluation: {role}")},
            "captures":[{"core:sample_start":0,"core:frequency":0}],"annotations":annotations
        }))?;
        let metadata_sha512 = hash_reader(meta.as_slice())?;
        self.append(
            &format!("{name}.sigmf-meta"),
            meta.as_slice(),
            meta.len() as u64,
        )?;
        self.recordings.push(Recording {
            role: role.into(),
            name: name.into(),
            datatype: datatype.into(),
            sample_rate: rate,
            channels,
            frames,
            bytes,
            sha512: hash,
            metadata_sha512,
        });
        Ok(())
    }
    fn append(&mut self, name: &str, data: impl Read, length: u64) -> Result<()> {
        let mut header = tar::Header::new_ustar();
        header.set_size(length);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_cksum();
        self.tar.append_data(&mut header, name, data)?;
        Ok(())
    }
    pub fn finish(mut self, output: &Path, mut manifest: Manifest) -> Result<Manifest> {
        manifest.recordings = self.recordings.clone();
        let streams: Vec<_> = self
            .recordings
            .iter()
            .map(|r| json!({"name":r.name,"hash":r.metadata_sha512}))
            .collect();
        let collection = serde_json::to_vec_pretty(
            &json!({"collection":{"core:version":"1.2.6","core:streams":streams}}),
        )?;
        self.append(
            "evaluation.sigmf-collection",
            collection.as_slice(),
            collection.len() as u64,
        )?;
        let data = serde_json::to_vec_pretty(&manifest)?;
        if data.len() > super::MANIFEST_LIMIT {
            return Err(invalid("Evaluation metadata is too large").into());
        }
        self.append("evaluation.json", data.as_slice(), data.len() as u64)?;
        self.tar.finish()?;
        let mut file = self.tar.into_inner()?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist_noclobber(output)
            .map_err(|error| error.error)?;
        Ok(manifest)
    }
}
