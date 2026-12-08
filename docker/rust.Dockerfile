# Rust toolchain image for the CCMCP dev stack. One image serves four
# compose roles — migrate, app (HTTP server), queue (worker), and the
# `laravel` command container — because the `laravel` CLI itself drives
# `cargo build` before running app commands, so it cannot live apart from
# the toolchain.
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

WORKDIR /app
COPY docker/entrypoint/rust.sh /usr/local/bin/ccmcp-rust
RUN chmod +x /usr/local/bin/ccmcp-rust

ENTRYPOINT ["ccmcp-rust"]
CMD ["serve"]