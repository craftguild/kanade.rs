//! Preserve Chigiri's canonical check and expose standard ownership.
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

fn hash(path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    Ok(format!("{:x}", Sha256::digest(std::fs::read(path)?)))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = chigiri_codegen::ResolvedManifest::load(Path::new("chigiri.toml"))?;
    let checked = chigiri_codegen::check_contract(&manifest)?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [mode, output] = args.as_slice() {
        if mode != "reproduce" {
            return Err("Expected reproduce EMPTY_DIRECTORY".into());
        }
        let directory = PathBuf::from(output);
        if !directory.is_dir()
            || directory.symlink_metadata()?.file_type().is_symlink()
            || directory.read_dir()?.next().is_some()
        {
            return Err("Reproduction requires an empty private directory".into());
        }
        for (name, bytes) in checked.render(&manifest)?.files() {
            let path = directory.join(name);
            std::fs::create_dir_all(path.parent().ok_or("Missing parent")?)?;
            std::fs::write(path, bytes)?;
        }
        return Ok(());
    }
    if args.as_slice() != ["ownership"] {
        return Err("Usage: kanade-contract-tools ownership | reproduce EMPTY_DIRECTORY".into());
    }
    let marker: serde_json::Value =
        serde_json::from_slice(&std::fs::read("generated/radio/chigiri-generated.json")?)?;
    let mut files = BTreeMap::new();
    for record in marker["files"].as_array().ok_or("Missing files")? {
        let path = format!(
            "generated/radio/{}",
            record["path"].as_str().ok_or("Missing path")?
        );
        files.insert(path.clone(), hash(Path::new(&path))?);
    }
    let marker_path = "generated/radio/chigiri-generated.json";
    files.insert(marker_path.into(), hash(Path::new(marker_path))?);
    let mut inputs = BTreeMap::new();
    for path in ["chigiri.toml", "graphql/schema.graphql", marker_path] {
        inputs.insert(path, hash(Path::new(path))?);
    }
    let record = serde_json::json!({ "schema_version": 1, "owner": "kanade-radio-contract",
        "generator_revision": marker["generator"]["git_commit"], "inputs": inputs, "files": files });
    std::fs::create_dir_all(".craftguild")?;
    std::fs::write(
        ".craftguild/radio-ownership.json",
        serde_json::to_vec_pretty(&record)?,
    )?;
    println!("Checked Chigiri ABI 8 and prepared standard ownership");
    Ok(())
}
