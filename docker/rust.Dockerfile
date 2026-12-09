# Rust toolchain image for the CCMCP dev stack. One image serves two
# compose roles — the `app` service (HTTP server and queue worker from a
# single build) and the `laravel` command container — because the `laravel`
# CLI itself drives `cargo build` before running app commands, so it cannot
# live apart from the toolchain.
FROM rust:1-alpine

# tzdata: the app's scheduled tasks name time zones ("UTC") that resolve
# against the system tz database; without it, app commands fail at boot.
# curl/xz: the Laravel CLI installer unpacks a .tar.xz.
RUN apk add --no-cache tzdata curl xz

# rust-toolchain.toml pins the `stable` channel with rustfmt and clippy.
# Bake the toolchain in so containers never download one at runtime.
RUN rustup toolchain install stable --profile minimal --component rustfmt,clippy \
    && rustup default stable

# The `laravel` CLI ships a musl-static build for Linux; the installer
# verifies its checksum.
RUN curl -fsSL https://laravel.com/install.sh | sh \
    && ln -s /root/.laravel/bin/laravel /usr/local/bin/laravel

# cargo-watch drives the dev stack's watch-and-rebuild loop for the `app`
# service (see docker/entrypoint/rust.sh). It installs with a scratch
# CARGO_HOME and an explicit --root so the binary lands in /usr/local/bin — an
# image layer — instead of /usr/local/cargo, which the cargo-home volume
# shadows on volumes created before this tool existed.
RUN CARGO_HOME=/tmp/cargo-watch-home cargo install cargo-watch --locked --root /usr/local \
    && rm -rf /tmp/cargo-watch-home

WORKDIR /app
COPY docker/entrypoint/rust.sh /usr/local/bin/ccmcp-rust
RUN chmod +x /usr/local/bin/ccmcp-rust

# No CMD: with no arguments the entrypoint runs the dev stack's pair (server +
# queue worker). The `laravel` service overrides this with `idle`.
ENTRYPOINT ["ccmcp-rust"]