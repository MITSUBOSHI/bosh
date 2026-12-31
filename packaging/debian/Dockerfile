FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential dpkg-dev python3 ca-certificates curl git zsh direnv \
    && rm -rf /var/lib/apt/lists/*
ENV PATH="/root/.cargo/bin:${PATH}"
WORKDIR /work
COPY rust-toolchain.toml ./
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup.sh \
    && sh /tmp/rustup.sh -y --profile minimal --default-toolchain none \
    && rustup toolchain install "$(python3 -c 'import tomllib; print(tomllib.load(open("rust-toolchain.toml", "rb"))["toolchain"]["channel"])')" --profile minimal --component rustfmt --component clippy
COPY . .
RUN cargo fetch --locked \
    && cargo fmt --check \
    && cargo clippy --locked --all-targets -- -D warnings \
    && timeout 120s cargo test --locked \
    && timeout 120s cargo test --release --locked \
    && cargo build --release --locked \
    && sh scripts/check-behavior.sh "$PWD/target/release/bosh" \
    && python3 scripts/test_packaging.py \
    && python3 scripts/package.py deb --binary target/release/bosh --output /out \
    && sh packaging/verify-deb.sh /out/*.deb
CMD ["/bin/sh"]
