#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::{
    archive::{EvaluationArchive, hash_reader},
    config::{GenerateOptions, Modulation},
    generate::generate_audio,
};
use serde_json::Value;
use std::{io::Read, path::Path};

type Members = Vec<(String, Vec<u8>)>;
fn fixture(path: &Path) -> Members {
    generate_audio(
        &support::source(0.04),
        path,
        &GenerateOptions {
            duration_seconds: 0.04,
            padding_seconds: 0.02,
            iq_rate: 1_024_000,
            ..GenerateOptions::for_mode(Modulation::Am)
        },
    )
    .unwrap();
    tar::Archive::new(std::fs::File::open(path).unwrap())
        .entries()
        .unwrap()
        .map(|entry| {
            let mut entry = entry.unwrap();
            let name = entry.path().unwrap().to_str().unwrap().to_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (name, bytes)
        })
        .collect()
}
fn bytes<'a>(members: &'a mut Members, name: &str) -> &'a mut Vec<u8> {
    &mut members.iter_mut().find(|m| m.0 == name).unwrap().1
}
fn write(path: &Path, members: &Members) {
    let mut tar = tar::Builder::new(std::fs::File::create(path).unwrap());
    for (name, data) in members {
        let mut header = tar::Header::new_ustar();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, name, data.as_slice()).unwrap();
    }
    tar.finish().unwrap();
}

#[test]
fn missing_duplicate_and_metadata_damaged_members_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let members = fixture(&dir.path().join("valid.sigmf"));
    let mut missing = members.clone();
    missing.retain(|m| m.0 != "baseline.sigmf-data");
    let mut duplicate = members.clone();
    duplicate.push(members[0].clone());
    let mut damaged = members.clone();
    bytes(&mut damaged, "capture.sigmf-meta")[0] ^= 1;
    for (index, data) in [missing, duplicate, damaged].iter().enumerate() {
        let path = dir.path().join(format!("invalid-{index}.sigmf"));
        write(&path, data);
        assert!(EvaluationArchive::open(&path).is_err(), "{index}");
    }
}

#[test]
fn distinct_roles_cannot_alias_one_recording_to_fabricate_the_baseline() {
    let dir = tempfile::tempdir().unwrap();
    let mut members = fixture(&dir.path().join("valid.sigmf"));
    let data = bytes(&mut members, "evaluation.json");
    let mut manifest: Value = serde_json::from_slice(data).unwrap();
    let recordings = manifest["recordings"].as_array_mut().unwrap();
    let mut clean = recordings
        .iter()
        .find(|r| r["role"] == "clean")
        .unwrap()
        .clone();
    clean["role"] = "baseline".into();
    *recordings
        .iter_mut()
        .find(|r| r["role"] == "baseline")
        .unwrap() = clean;
    *data = serde_json::to_vec(&manifest).unwrap();
    let path = dir.path().join("aliased.sigmf");
    write(&path, &members);
    assert!(EvaluationArchive::open(&path).is_err());
}

#[test]
fn one_missing_active_pcm_frame_is_rejected_even_with_consistent_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let mut members = fixture(&dir.path().join("valid.sigmf"));
    let mut manifest: Value =
        serde_json::from_slice(bytes(&mut members, "evaluation.json")).unwrap();
    let frames = (manifest["active_seconds"][1].as_f64().unwrap() * 48_000.0).round() as usize - 1;
    let data = bytes(&mut members, "original.sigmf-data");
    data.truncate(frames * 4);
    let hash = hash_reader(data.as_slice()).unwrap();
    let recording = manifest["recordings"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["role"] == "original")
        .unwrap();
    recording["frames"] = frames.into();
    recording["bytes"] = (frames * 4).into();
    recording["sha512"] = hash.clone().into();
    let meta = bytes(&mut members, "original.sigmf-meta");
    let mut parsed: Value = serde_json::from_slice(meta).unwrap();
    parsed["global"]["core:sha512"] = hash.into();
    *meta = serde_json::to_vec(&parsed).unwrap();
    let metadata_hash = hash_reader(meta.as_slice()).unwrap();
    recording["metadata_sha512"] = metadata_hash.clone().into();
    *bytes(&mut members, "evaluation.json") = serde_json::to_vec(&manifest).unwrap();
    let collection = bytes(&mut members, "evaluation.sigmf-collection");
    let mut parsed: Value = serde_json::from_slice(collection).unwrap();
    for stream in parsed["collection"]["core:streams"].as_array_mut().unwrap() {
        if stream["name"] == "original" {
            stream["hash"] = metadata_hash.clone().into();
        }
    }
    *collection = serde_json::to_vec(&parsed).unwrap();
    let path = dir.path().join("short-original.sigmf");
    write(&path, &members);
    assert!(EvaluationArchive::open(&path).is_err());
}
