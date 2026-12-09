FROM node:24-bookworm-slim@sha256:f3690d9da7fcdea20facb2f14f08cbd0f6e442164d8b4bae44f11e850597b48f AS node
FROM rust:1.95.0-slim-trixie@sha256:e14e87345b4d5964ddcc3491d27ee046a0f23820f340c3c1e24da6880141f7c0
COPY --from=node /usr/local/ /usr/local/
RUN apt-get update && apt-get install -y --no-install-recommends build-essential git curl python3 ca-certificates pkg-config && rm -rf /var/lib/apt/lists/*
RUN rustup target add wasm32-unknown-unknown && rustup component add rustfmt clippy
RUN curl -fsSL https://github.com/wasm-bindgen/wasm-bindgen/releases/download/0.2.126/wasm-bindgen-0.2.126-x86_64-unknown-linux-musl.tar.gz -o /tmp/bindgen.tar.gz && echo '064948d58e2d6c0a745216477a639ba696216d6309aaa902939d1b865b1d869d  /tmp/bindgen.tar.gz' | sha256sum -c - && mkdir /tmp/bindgen && tar -xzf /tmp/bindgen.tar.gz --strip-components=1 -C /tmp/bindgen && install /tmp/bindgen/wasm-bindgen /usr/local/bin/wasm-bindgen && rm -rf /tmp/bindgen /tmp/bindgen.tar.gz
WORKDIR /work
