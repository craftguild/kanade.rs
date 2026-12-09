"""Build and qualify a source snapshot in an isolated Linux x86_64 container."""
from pathlib import Path
import os
import subprocess
import tarfile

root = Path(__file__).resolve().parent.parent
archive = root / "target/linux-source.tar"
archive.parent.mkdir(exist_ok=True)
names = subprocess.check_output(
    ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=root
).decode().split("\0")
with tarfile.open(archive, "w") as output:
    for name in sorted(set(filter(None, names))):
        output.add(root / name, arcname=name, recursive=False)

subprocess.run([
    "docker", "build", "--platform", "linux/amd64", "-f", "tools/linux.Dockerfile",
    "-t", "kanade-build-linux:local", "tools",
], cwd=root, check=True)
container = f"kanade-linux-{os.getpid()}"
mounts = []
for name, directory in [
    ("registry", "/usr/local/cargo/registry"),
    ("git", "/usr/local/cargo/git"),
    ("target", "/work/target"),
    ("engine-cache", "/work/.craftguild/cache"),
]:
    mounts += ["--mount", f"type=volume,source=kanade-linux-x64-{name},target={directory}"]
script = """set -eu
tar -xf /tmp/kanade-source.tar -C /work
git init -b main
make setup
make deps
make build
cargo test --locked --release --workspace --exclude kanade --exclude kanade-wasm --features kanade-server/test-source
make acceptance ACCEPTANCE_ARGS='--gate binary'
"""
subprocess.run([
    "docker", "create", "--platform", "linux/amd64", "--name", container,
    *mounts,
    "kanade-build-linux:local", "sh", "-c", script,
], cwd=root, check=True)
try:
    subprocess.run(["docker", "cp", str(archive), f"{container}:/tmp/kanade-source.tar"], check=True)
    subprocess.run(["docker", "start", "-a", container], check=True)
    result = root / "target/x86_64-unknown-linux-gnu/release"
    result.mkdir(parents=True, exist_ok=True)
    for source, destination in [
        ("target/x86_64-unknown-linux-gnu/release/kanade", result / "kanade"),
        (".craftguild/kanade/bom.json", result / "kanade.bom.json"),
        (".craftguild/kanade/receipt.json", result / "kanade.receipt.json"),
    ]:
        subprocess.run(["docker", "cp", f"{container}:/work/{source}", str(destination)], check=True)
    print(f"Linux x86_64 artifact and separate container evidence: {result}")
finally:
    subprocess.run(["docker", "rm", "-f", container], check=False)
