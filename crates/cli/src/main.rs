use craftguild_cli::{Brand, help, sbom, version};
use std::io::Write;
mod args;
mod assets;
mod runtime;
include!(concat!(env!("OUT_DIR"), "/craftguild.rs"));

fn main() {
    if let Err(error) = run() {
        eprintln!("kanade: {error}");
        std::process::exit(1);
    }
}
fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let brand = Brand {
        banner: include_str!("../../../assets/banner.txt"),
        project: "kanade",
    };
    let command = args::parse(&args)?;
    let mut out = std::io::stdout().lock();
    match command {
        args::Command::Help(text) => help(&mut out, brand, text)?,
        args::Command::Version => version(&mut out, brand, BUILD_INFO)?,
        args::Command::Sbom => sbom(&mut out, SBOM)?,
        args::Command::Licenses => out.write_all(
            concat!(
                include_str!("../../../assets/third-party/NOTICE.txt"),
                "\n",
                include_str!("../../../assets/third-party/LGPL-3.0.txt"),
                "\n",
                include_str!("../../../assets/third-party/GPL-3.0.txt"),
                "\n",
                include_str!("../../../assets/third-party/LAME-COPYING.txt")
            )
            .as_bytes(),
        )?,
        command => {
            drop(out);
            return runtime::run(command);
        }
    }
    out.flush()?;
    Ok(())
}
