use super::{Manifest, hash_reader};
use crate::{Result, audio::Audio, invalid, noise::NoiseSchedule};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub struct EvaluationArchive {
    pub manifest: Manifest,
    file: File,
    entries: BTreeMap<String, (u64, u64)>,
}
impl EvaluationArchive {
    pub fn open(path: &Path) -> Result<Self> {
        let mut tar = tar::Archive::new(File::open(path)?);
        let mut entries = BTreeMap::new();
        for entry in tar.entries_with_seek()? {
            let entry = entry?;
            let name = entry
                .path()?
                .to_str()
                .ok_or_else(|| invalid("Non-UTF8 archive member"))?
                .to_owned();
            if !entry.header().entry_type().is_file()
                || entries
                    .insert(name, (entry.raw_file_position(), entry.size()))
                    .is_some()
            {
                return Err(invalid("Duplicate or non-file archive member").into());
            }
        }
        let mut file = tar.into_inner();
        let data = member(
            &mut file,
            &entries,
            "evaluation.json",
            super::MANIFEST_LIMIT as u64,
        )?;
        let manifest: Manifest = serde_json::from_slice(&data)?;
        manifest.options.validate()?;
        if ![1, 2, 3].contains(&manifest.schema_version)
            || !(1..=2).contains(&manifest.channels)
            || manifest.recordings.len() != 4
            || manifest.active_seconds.iter().any(|x| !x.is_finite())
            || manifest.active_seconds[0] < 0.0
            || manifest.active_seconds[1] <= manifest.active_seconds[0]
            || !manifest.iq_gain.is_finite()
            || manifest.iq_gain <= 0.0
            || !manifest.rf_signal_power.is_finite()
            || manifest.rf_signal_power <= 0.0
            || manifest.carrier_offset_hz != crate::config::OFFSET_HZ
        {
            return Err(invalid("Invalid evaluation manifest").into());
        }
        let expected_schedule = NoiseSchedule::new(
            manifest.options.noise.clone(),
            manifest.active_seconds[1] - manifest.active_seconds[0],
        )?;
        let near = |a: f64, b: f64| a.is_finite() && (a - b).abs() <= 1e-10 * b.abs().max(1.0);
        if manifest.schedule.algorithm != expected_schedule.algorithm
            || !near(
                manifest.schedule.duration_seconds,
                expected_schedule.duration_seconds,
            )
            || serde_json::to_value(&manifest.schedule.config)?
                != serde_json::to_value(&manifest.options.noise)?
            || manifest.schedule.points.len() != expected_schedule.points.len()
            || manifest
                .schedule
                .points
                .iter()
                .zip(&expected_schedule.points)
                .any(|(a, b)| !near(a.seconds, b.seconds) || !near(a.snr_db, b.snr_db))
        {
            return Err(invalid("Noise schedule does not match generation conditions").into());
        }
        let mut roles = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        let collection: serde_json::Value = serde_json::from_slice(&member(
            &mut file,
            &entries,
            "evaluation.sigmf-collection",
            1_048_576,
        )?)?;
        let streams = collection["collection"]["core:streams"]
            .as_array()
            .ok_or_else(|| invalid("Missing SigMF collection"))?;
        if streams.len() != 4 {
            return Err(invalid("Invalid SigMF collection size").into());
        }
        for recording in &manifest.recordings {
            if !["iq", "original", "clean", "baseline"].contains(&recording.role.as_str())
                || !roles.insert(recording.role.clone())
                || !names.insert(recording.name.clone())
            {
                return Err(invalid("Duplicate or unknown recording role").into());
            }
            let iq = recording.role == "iq";
            let size = if iq { 2u64 } else { 4 };
            let expected = recording
                .frames
                .checked_mul(u64::from(recording.channels))
                .and_then(|x| x.checked_mul(size));
            let data_name = format!("{}.sigmf-data", recording.name);
            let &(position, length) = entries
                .get(&data_name)
                .ok_or_else(|| invalid("Missing SigMF data"))?;
            if expected != Some(length)
                || recording.bytes != length
                || recording.frames == 0
                || recording.sample_rate
                    != if iq {
                        manifest.options.iq_rate
                    } else {
                        crate::config::AUDIO_RATE
                    }
                || recording.channels != if iq { 1 } else { manifest.channels }
                || recording.datatype != if iq { "cu8" } else { "rf32_le" }
            {
                return Err(invalid("Inconsistent SigMF geometry").into());
            }
            file.seek(SeekFrom::Start(position))?;
            if hash_reader((&mut file).take(length))? != recording.sha512 {
                return Err(invalid("SigMF data checksum mismatch").into());
            }
            let metadata = member(
                &mut file,
                &entries,
                &format!("{}.sigmf-meta", recording.name),
                1_048_576,
            )?;
            let metadata_hash = hash_reader(metadata.as_slice())?;
            if metadata_hash != recording.metadata_sha512
                || !streams
                    .iter()
                    .any(|s| s["name"] == recording.name && s["hash"] == metadata_hash)
            {
                return Err(invalid("SigMF metadata checksum mismatch").into());
            }
            let meta: serde_json::Value = serde_json::from_slice(&metadata)?;
            let global = &meta["global"];
            if global["core:datatype"] != recording.datatype
                || global["core:sha512"] != recording.sha512
                || global["core:sample_rate"] != recording.sample_rate
                || global["core:num_channels"] != recording.channels
            {
                return Err(invalid("SigMF metadata disagrees with evaluation metadata").into());
            }
            if !iq
                && recording.frames as f64 / f64::from(recording.sample_rate)
                    + 2.0 / f64::from(recording.sample_rate)
                    < manifest.active_seconds[1]
            {
                return Err(invalid("PCM does not cover the active interval").into());
            }
        }
        let frames = |role: &str| {
            manifest
                .recordings
                .iter()
                .find(|r| r.role == role)
                .unwrap()
                .frames
        };
        let clean_frames = frames("clean");
        let first =
            (manifest.active_seconds[0] * f64::from(crate::config::AUDIO_RATE)).round() as u64;
        let last =
            (manifest.active_seconds[1] * f64::from(crate::config::AUDIO_RATE)).round() as u64;
        let active_end = last.min(clean_frames);
        if frames("baseline") != clean_frames
            || first >= active_end
            || last > clean_frames.saturating_add(1)
            || frames("original") < active_end
        {
            return Err(invalid("PCM recordings do not share a covered active interval").into());
        }
        match (manifest.schema_version, &manifest.propagation) {
            (1, None) if manifest.options.propagation.is_disabled() => {}
            (2 | 3, Some(metadata)) => metadata.validate(&manifest.options, frames("original"))?,
            _ => return Err(invalid("Missing or incompatible propagation metadata").into()),
        }
        match (&manifest.options.stereo_impairment, &manifest.stereo) {
            (None, None) => {}
            (Some(config), Some(schedule)) if manifest.schema_version == 3 => {
                if manifest
                    .options
                    .resolved_channels(manifest.source_channels)?
                    != 2
                {
                    return Err(invalid("Stereo schedule requires stereo recordings").into());
                }
                schedule.validate(
                    config,
                    (frames("original") as f64 * f64::from(manifest.options.mode.working_rate())
                        / f64::from(crate::config::AUDIO_RATE))
                    .round()
                        / f64::from(manifest.options.mode.working_rate()),
                    manifest.options.noise.seed,
                )?;
            }
            _ => return Err(invalid("Missing or incompatible stereo schedule").into()),
        }
        Ok(Self {
            manifest,
            file,
            entries,
        })
    }
    pub fn reader(&mut self, role: &str) -> Result<std::io::Take<&mut File>> {
        let recording = self
            .manifest
            .recordings
            .iter()
            .find(|r| r.role == role)
            .ok_or_else(|| invalid("Missing recording role"))?;
        let (position, length) = self.entries[&format!("{}.sigmf-data", recording.name)];
        self.file.seek(SeekFrom::Start(position))?;
        Ok((&mut self.file).take(length))
    }
    pub fn audio(&mut self, role: &str) -> Result<Audio> {
        let recording = self
            .manifest
            .recordings
            .iter()
            .find(|r| r.role == role)
            .ok_or_else(|| invalid("Missing PCM role"))?
            .clone();
        if recording.datatype != "rf32_le" {
            return Err(invalid("Recording is not float PCM").into());
        }
        let mut data = Vec::new();
        self.reader(role)?.read_to_end(&mut data)?;
        let samples = data
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        let audio = Audio {
            samples,
            sample_rate: recording.sample_rate,
            channels: recording.channels,
        };
        audio.validate()?;
        Ok(audio)
    }
}

fn member(
    file: &mut File,
    entries: &BTreeMap<String, (u64, u64)>,
    name: &str,
    limit: u64,
) -> Result<Vec<u8>> {
    let &(position, length) = entries
        .get(name)
        .ok_or_else(|| invalid(format!("Missing archive member: {name}")))?;
    if length > limit {
        return Err(invalid("Archive metadata is too large").into());
    }
    file.seek(SeekFrom::Start(position))?;
    let mut data = Vec::with_capacity(length as usize);
    (&mut *file).take(length).read_to_end(&mut data)?;
    Ok(data)
}
