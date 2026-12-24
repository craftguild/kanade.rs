fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if std::env::var_os("CARGO_FEATURE_CLI").is_some() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()?;
        craftguild_cli_build::emit(&root, "kanade-nr-eval")?;
    }
    Ok(())
}
