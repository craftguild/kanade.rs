# MP3 component notices and rebuilding

MP3 encoding includes LAME through `mp3lame-encoder` 0.3.0 and `mp3lame-sys` 0.2.0. Their package licenses are LGPL-3.0. The native package includes LAME 4.0 and its own COPYING. The kanade application source remains MIT OR Apache-2.0.

Run `kanade licenses` to print the embedded notices, LGPL-3.0, GPL-3.0 and LAME COPYING. Copies are in [assets/third-party](../../assets/third-party). `kanade sbom` identifies the locked dependencies. LAME is developed at [lame.sourceforge.io](https://lame.sourceforge.io/).

The exact upstream source archives are available from [mp3lame-encoder 0.3.0](https://crates.io/api/v1/crates/mp3lame-encoder/0.3.0/download) and [mp3lame-sys 0.2.0](https://crates.io/api/v1/crates/mp3lame-sys/0.2.0/download). No local changes are made to those components. FLAC uses the Rust `flacenc` encoder under Apache-2.0.

To rebuild with modified MP3 components, extract the source archives, modify those copies and add local `[patch.crates-io]` entries for the two packages in the workspace Cargo.toml. Update Cargo.lock with Cargo, then follow the normal `make setup`, dependency preparation and `make build` instructions. Rust 1.95.0 and the existing pinned build recipe produce the application again with the modified components. No proprietary linker, external signing service or original executable is required. `make check` and `make acceptance` check the resulting build.

Source distributions and executable releases must retain the component notices and provide the corresponding application and component sources and build instructions.
Use the matching release tag for the application source and its Cargo.lock for the exact component versions.
