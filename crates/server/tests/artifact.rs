//! Opt-in acceptance against the already built standalone executable.
use std::{
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
fn binary() -> PathBuf {
    if let Some(path) = std::env::var_os("KANADE_BINARY") {
        return PathBuf::from(path).canonicalize().unwrap();
    }
    let target = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        _ => panic!("Set KANADE_BINARY for this host"),
    };
    root().join(format!("target/{target}/release/kanade"))
}

#[test]
#[ignore = "Requires the canonical built artifact; run make acceptance"]
fn offline_presentation_uses_only_the_binary_and_embedded_sbom() {
    let directory =
        std::env::temp_dir().join(format!("kanade-acceptance-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let copied = directory.join("kanade");
    std::fs::copy(binary(), &copied).unwrap();
    std::fs::write(directory.join("craftguild.toml"), "invalid TOML").unwrap();
    let output = |args: &[&str]| {
        let result = Command::new(&copied)
            .args(args)
            .current_dir(&directory)
            .env_clear()
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        result.stdout
    };
    let help = output(&[]);
    let help_text = std::str::from_utf8(&help).unwrap();
    assert!(help_text.contains("Usage: kanade "));
    assert!(help_text.contains("craftguild/kanade"));
    assert_eq!(help, output(&["-h"]));
    assert_eq!(help, output(&["--help"]));
    assert_eq!(output(&["-V"]), output(&["--version"]));
    let licenses = output(&["licenses"]);
    assert!(String::from_utf8_lossy(&licenses).contains("GNU LESSER GENERAL PUBLIC LICENSE"));
    assert_eq!(
        help,
        output(&["--config-dir", "/does-not-exist/kanade-test", "--help"])
    );
    let bom = output(&["sbom"]);
    assert_eq!(
        bom,
        std::fs::read(root().join(".craftguild/kanade/bom.json")).unwrap()
    );
    let value: serde_json::Value = serde_json::from_slice(&bom).unwrap();
    assert_eq!(value["metadata"]["component"]["name"], "kanade");
    let names: Vec<_> = value["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v["name"].as_str())
        .collect();
    assert!(names.contains(&"next"));
    assert!(names.contains(&"kanade-wasm"));
    assert!(names.contains(&"kanade-server"));
    assert!(names.contains(&"@fontsource/ibm-plex-mono"));
    assert!(names.contains(&"chigiri"));
    for name in ["sea-orm", "jscalendar-kit", "flacenc", "mp3lame-encoder"] {
        assert!(names.contains(&name), "{name}");
    }
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 2);
    std::fs::remove_dir_all(directory).unwrap();
}

struct Child {
    process: std::process::Child,
    port: u16,
    _storage: tempfile::TempDir,
}
impl Child {
    fn base(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}
impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[tokio::test]
#[ignore = "Requires the canonical built artifact; run make acceptance"]
async fn serves_embedded_html_workers_wasm_and_isolation_headers() {
    let owner = spawn_role(&["ui", "--loopback"]).await;
    let base = owner.base();
    let client = reqwest::Client::new();
    for path in [
        "/",
        "/runtime/dsp-worker.js",
        "/runtime/pcm-worklet.js",
        "/runtime/kanade_wasm_bg.wasm",
        "/third-party/ibm-plex-mono/LICENSE",
        "/sw.js",
        "/manifest.webmanifest",
        "/favicon.png",
        "/icons/kanade-192.png",
        "/icons/kanade-512.png",
        "/icons/kanade-maskable-512.png",
        "/notices/lucide.txt",
    ] {
        let response = client.get(format!("{base}{path}")).send().await.unwrap();
        assert!(response.status().is_success(), "{path}");
        assert_eq!(
            response.headers()["cross-origin-opener-policy"],
            "same-origin"
        );
        assert_eq!(
            response.headers()["cross-origin-embedder-policy"],
            "require-corp"
        );
        if path.ends_with(".wasm") {
            assert_eq!(response.headers()["content-type"], "application/wasm");
            assert!(response.bytes().await.unwrap().starts_with(b"\0asm"));
        } else if path == "/sw.js" {
            assert_eq!(response.headers()["cache-control"], "no-cache");
            let worker = response.text().await.unwrap();
            assert!(worker.contains("kanade-static-"));
        } else if path == "/manifest.webmanifest" {
            let manifest: serde_json::Value = response.json().await.unwrap();
            assert_eq!(manifest["start_url"], "/");
            let icons = manifest["icons"].as_array().unwrap();
            assert_eq!(icons.len(), 3);
            assert!(icons.iter().any(|icon| {
                icon["purpose"] == "maskable" && icon["src"] == "/icons/kanade-maskable-512.png"
            }));
        } else {
            assert!(!response.bytes().await.unwrap().is_empty());
        }
    }
    assert_eq!(
        client
            .get(format!("{base}/missing"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
}

#[test]
#[ignore = "Requires the canonical built artifact; run make acceptance"]
fn ui_requires_an_explicit_unambiguous_source_and_role_help_is_offline() {
    for args in [["ui", "--help"], ["serve", "--help"]] {
        let output = Command::new(binary())
            .args(args)
            .env_clear()
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("Usage: kanade"));
    }
    for args in [
        vec!["ui"],
        vec!["ui", "--loopback", "--connect", "localhost:8081"],
        vec!["ui", "--standalone", "--loopback"],
        vec!["ui", "--standalone", "--connect", "localhost:8081"],
        vec!["ui", "--standalone", "--standalone"],
        vec!["ui", "--standalone", "--config-dir", "test"],
        vec!["ui", "--self"],
        vec!["ui", "--loopback", "--loopback"],
        vec!["ui", "--connect"],
        vec!["serve", "--loopback"],
        vec!["ui", "--connect", "localhost:8081", "--config-dir", "test"],
        vec!["serve", "--config-dir", "one", "--config-dir", "two"],
    ] {
        let output = Command::new(binary())
            .args(&args)
            .env_clear()
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
    }
}
async fn spawn_role(args: &[&str]) -> Child {
    let storage = tempfile::tempdir().unwrap();
    let mut command = Command::new(binary());
    command
        .args(args)
        .args(["--port", "0"])
        .env("HOME", storage.path());
    if !args.contains(&"--connect") && !args.contains(&"--standalone") {
        command
            .arg("--config-dir")
            .arg(storage.path().join("state"))
            .arg("--recordings-dir")
            .arg(storage.path().join("audio"));
    }
    let mut child = Child {
        process: command
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
        port: 0,
        _storage: storage,
    };
    // Let the child bind port 0 itself; reserving and releasing a guessed port
    // races parallel tests and even this test's outbound TCP connections.
    let stdout = child.process.stdout.take().unwrap();
    let line = tokio::time::timeout(
        Duration::from_secs(10),
        tokio::task::spawn_blocking(move || {
            let mut line = String::new();
            BufReader::new(stdout).read_line(&mut line).unwrap();
            line
        }),
    )
    .await
    .expect("role did not report its bound address")
    .unwrap();
    let address = line
        .split_whitespace()
        .find(|part| part.starts_with("http://"))
        .expect("role exited before reporting its address");
    child.port = reqwest::Url::parse(address).unwrap().port().unwrap();
    assert_ne!(child.port, 0);
    for _ in 0..100 {
        if reqwest::get(child.base()).await.is_ok() {
            return child;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("role did not bind its listener");
}
#[tokio::test]
#[ignore = "Requires the canonical built artifact; run make acceptance"]
async fn standalone_serves_browser_assets_without_receiver_apis_or_storage() {
    let owner = spawn_role(&["ui", "--standalone"]).await;
    let base = owner.base();
    let client = reqwest::Client::new();
    let config: serde_json::Value = client
        .get(format!("{base}/runtime/config.json"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(config, serde_json::json!({"standalone": true}));
    let page = client.get(&base).send().await.unwrap();
    assert_eq!(page.status(), 200);
    assert_eq!(page.headers()["cross-origin-opener-policy"], "same-origin");
    assert_eq!(
        page.headers()["cross-origin-embedder-policy"],
        "require-corp"
    );
    for path in ["/graphql", "/stream/iq", "/recordings/not-a-file/download"] {
        assert_eq!(
            client
                .get(format!("{base}{path}"))
                .send()
                .await
                .unwrap()
                .status(),
            404
        );
    }
    assert!(
        std::fs::read_dir(owner._storage.path())
            .unwrap()
            .next()
            .is_none()
    );
}
#[tokio::test]
#[ignore = "Requires the canonical built artifact; run make acceptance"]
async fn headless_source_and_remote_ui_separate_assets_and_relay_inventory() {
    let owner = spawn_role(&["serve"]).await;
    let source = owner.base();
    let client = reqwest::Client::new();
    for path in [
        "/",
        "/runtime/dsp-worker.js",
        "/runtime/kanade_wasm_bg.wasm",
    ] {
        assert_eq!(
            client
                .get(format!("{source}{path}"))
                .send()
                .await
                .unwrap()
                .status(),
            404
        );
    }
    let query = serde_json::json!({"query":"{devices{id name serial}}"});
    let native: serde_json::Value = client
        .post(format!("{source}/graphql"))
        .json(&query)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(native["data"]["devices"].is_array(), "{native}");
    assert_eq!(
        client
            .post(format!("{source}/graphql"))
            .header("Origin", "http://localhost")
            .json(&query)
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    let _ui = spawn_role(&["ui", "--connect", &format!("127.0.0.1:{}", owner.port)]).await;
    assert!(!_ui._storage.path().join(".config/kanade.rs").exists());
    let ui = _ui.base();
    let html = client.get(&ui).send().await.unwrap();
    assert_eq!(html.status(), 200);
    assert_eq!(
        html.headers()["cross-origin-embedder-policy"],
        "require-corp"
    );
    assert!(html.text().await.unwrap().contains("kanade.rs"));
    let relayed: serde_json::Value = client
        .post(format!("{ui}/graphql"))
        .header("Origin", &ui)
        .json(&query)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(relayed, native);
}
