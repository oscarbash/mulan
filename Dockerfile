# syntax=docker/dockerfile:1

# Usage, from the project root:
#
#     docker build --tag=mulan ./
#     docker run --rm --volume="$PWD/:/work/" --user="$(id -u):$(id -g)" mulan gen
#
# `--user` runs Mulan with your permissions,
# so root doesn't own the generated files.

# Keep in sync with `rust-toolchain.toml`.
ARG RUST_VERSION=1.101.0

FROM rust:${RUST_VERSION}-alpine3.25 AS builder

# Stops rustup from downloading the extra components
# listed in `rust-toolchain.toml`.
ARG RUST_VERSION
ENV RUSTUP_TOOLCHAIN=${RUST_VERSION}

WORKDIR /src/
# The source is mounted read-only,
# so Cargo builds into `/target/` instead of `/src/target/`.
RUN --mount=type=bind,target=/src/ \
    --mount=type=cache,target=/usr/local/cargo/registry/ \
    --mount=type=cache,target=/usr/local/cargo/git/ \
    --mount=type=cache,target=/target/ \
    cargo install --path=crates/mulan-cli/ --locked --root=/usr/local/ --target-dir=/target/

# Rust on Alpine builds a static binary,
# which runs without any system libraries.
FROM scratch

COPY --from=builder /usr/local/bin/mulan /usr/local/bin/mulan

WORKDIR /work/
ENTRYPOINT ["/usr/local/bin/mulan"]
