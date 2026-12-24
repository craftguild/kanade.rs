#![allow(dead_code)]
use std::{io::Read, path::Path};
pub fn rewrite_manifest(
    source: &Path,
    destination: &Path,
    change: impl FnOnce(&mut serde_json::Value),
) {
    let mut archive = tar::Archive::new(std::fs::File::open(source).unwrap());
    let mut members: Vec<_> = archive
        .entries()
        .unwrap()
        .map(|entry| {
            let mut entry = entry.unwrap();
            let name = entry.path().unwrap().to_str().unwrap().to_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            (name, data)
        })
        .collect();
    let data = &mut members
        .iter_mut()
        .find(|(name, _)| name == "evaluation.json")
        .unwrap()
        .1;
    let mut parsed = serde_json::from_slice(data).unwrap();
    change(&mut parsed);
    *data = serde_json::to_vec(&parsed).unwrap();
    let mut builder = tar::Builder::new(std::fs::File::create(destination).unwrap());
    for (name, data) in members {
        let mut header = tar::Header::new_ustar();
        header.set_mode(0o644);
        header.set_size(data.len() as u64);
        header.set_cksum();
        builder
            .append_data(&mut header, name, data.as_slice())
            .unwrap();
    }
    builder.finish().unwrap();
}
