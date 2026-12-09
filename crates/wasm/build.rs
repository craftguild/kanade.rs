fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    craftguild_cli_build::emit(&root, "kanade-wasm")?;
    Ok(())
}
