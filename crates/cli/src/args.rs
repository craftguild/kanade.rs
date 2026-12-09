use std::{
    net::{IpAddr, Ipv4Addr},
    path::PathBuf,
};

pub const HELP: &str = "Usage: kanade [--help | --version | sbom | licenses | serve | ui]\n\nCommands:\n  serve   Stream USB I/Q and expose receiver control; no Web UI\n  ui      Host the Web UI using --loopback, --connect HOST:PORT or --standalone\n  licenses Print MP3 component notices and licenses\n  sbom    Print the embedded CycloneDX SBOM\n\nGlobal options (serve / ui --loopback):\n  --config-dir PATH      SQLite state directory (default: ~/.config/kanade.rs)\n  --recordings-dir PATH  Audio data directory (default: ~/kanade.rs)\n\nUse kanade serve --help or kanade ui --help for options.\n";
pub const SERVE_HELP: &str = "Usage: kanade serve [--bind IP] [--port PORT]\n\nStream USB I/Q and receiver control without Web assets.\nDefault bind: 127.0.0.1; default port: 8080.\nUSB is acquired for listening or recording. Global storage options are accepted before or after the command.\n";
pub const UI_HELP: &str = "Usage: kanade ui (--loopback | --connect HOST:PORT | --standalone) [--port PORT]\n\n  --loopback           Read local USB and provide the Web UI\n  --standalone         Serve static UI; Chrome connects directly using WebUSB\n  --connect HOST:PORT  Relay receiver control and I/Q from kanade serve\n\nStorage options --config-dir and --recordings-dir apply to --loopback only.\nChoose exactly one source. The UI binds to 127.0.0.1 (default port: 8080).\n";

pub enum Command {
    Help(&'static str),
    Version,
    Sbom,
    Licenses,
    Serve {
        bind: IpAddr,
        port: u16,
        storage: Storage,
    },
    Ui {
        upstream: Option<String>,
        standalone: bool,
        port: u16,
        storage: Storage,
    },
}

#[derive(Default)]
pub struct Storage {
    pub config: Option<PathBuf>,
    pub recordings: Option<PathBuf>,
}
impl Storage {
    pub fn resolve(self) -> Result<(PathBuf, PathBuf), String> {
        let directory = std::env::var_os("HOME").map(PathBuf::from);
        let resolve = |value: Option<PathBuf>, suffix: &str| -> Result<PathBuf, String> {
            match value {
                Some(path) if path.starts_with("~") => directory
                    .as_ref()
                    .map(|home| home.join(path.strip_prefix("~").unwrap()))
                    .ok_or_else(|| "Cannot expand ~ without a home directory".into()),
                Some(path) => Ok(path),
                None => directory
                    .as_ref()
                    .map(|home| home.join(suffix))
                    .ok_or_else(|| {
                        "Set --config-dir and --recordings-dir when HOME is unavailable".into()
                    }),
            }
        };
        Ok((
            resolve(self.config, ".config/kanade.rs")?,
            resolve(self.recordings, "kanade.rs")?,
        ))
    }
}

pub fn parse(input: &[String]) -> Result<Command, String> {
    let mut storage = Storage::default();
    let mut args = Vec::new();
    let mut input = input.iter();
    while let Some(arg) = input.next() {
        let target = match arg.as_str() {
            "--config-dir" => Some(&mut storage.config),
            "--recordings-dir" => Some(&mut storage.recordings),
            _ => None,
        };
        if let Some(target) = target {
            if target.is_some() {
                return Err(format!("Duplicate option: {arg}"));
            }
            *target = Some(PathBuf::from(value(&mut input, arg)?));
        } else {
            args.push(arg.clone());
        }
    }
    let args = args.as_slice();
    let Some((command, flags)) = args.split_first() else {
        return Ok(Command::Help(HELP));
    };
    if args.len() == 1 {
        match command.as_str() {
            "--help" | "-h" => return Ok(Command::Help(HELP)),
            "--version" | "-V" => return Ok(Command::Version),
            "sbom" => return Ok(Command::Sbom),
            "licenses" => return Ok(Command::Licenses),
            _ => {}
        }
    }
    if !["serve", "ui"].contains(&command.as_str()) {
        return Err("Unknown arguments; use --help".into());
    }
    if flags.iter().any(|flag| flag == "--help" || flag == "-h") {
        return Ok(Command::Help(if command == "serve" {
            SERVE_HELP
        } else {
            UI_HELP
        }));
    }
    let mut port = None;
    let mut bind = None;
    let mut local = false;
    let mut standalone = false;
    let mut upstream = None;
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        match flag.as_str() {
            "--port" if port.is_none() => {
                port = Some(
                    value(&mut flags, flag)?
                        .parse::<u16>()
                        .map_err(|_| "Invalid port")?,
                )
            }
            "--bind" if command == "serve" && bind.is_none() => {
                bind = Some(
                    value(&mut flags, flag)?
                        .parse::<IpAddr>()
                        .map_err(|_| "--bind requires an IP address")?,
                )
            }
            "--loopback" if command == "ui" && !local => local = true,
            "--standalone" if command == "ui" && !standalone => standalone = true,
            "--connect" if command == "ui" && upstream.is_none() => {
                upstream = Some(value(&mut flags, flag)?.to_owned())
            }
            _ => return Err(format!("Unknown, duplicate or inapplicable option: {flag}")),
        }
    }
    let port = port.unwrap_or(8080);
    if command == "serve" {
        return Ok(Command::Serve {
            bind: bind.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            port,
            storage,
        });
    }
    if usize::from(local) + usize::from(standalone) + usize::from(upstream.is_some()) != 1 {
        return Err(
            "Specify exactly one of --loopback, --connect HOST:PORT or --standalone; use ui --help"
                .into(),
        );
    }
    if !local && (storage.config.is_some() || storage.recordings.is_some()) {
        return Err(
            "Storage options apply to serve and ui --loopback only; configure the upstream serve for ui --connect"
                .into(),
        );
    }
    Ok(Command::Ui {
        upstream,
        standalone,
        port,
        storage,
    })
}

fn value<'a>(flags: &mut impl Iterator<Item = &'a String>, flag: &str) -> Result<&'a str, String> {
    flags
        .next()
        .filter(|value| !value.starts_with('-'))
        .map(String::as_str)
        .ok_or_else(|| format!("Missing value for {flag}"))
}
