# CI-1004: Production runtime image for Stage 3 self-hosted Symbotree releases.
# Multi-stage build produces a slim image with `symbotree` + `symbotreed`.
# Buildx platforms: linux/amd64, linux/arm64 → ghcr.io/<owner>/symbotree:{latest,vX.Y.Z}

# syntax=docker/dockerfile:1.7

FROM rust:1-bookworm AS builder

WORKDIR /src
RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential \
        cmake \
        pkg-config \
        libssl-dev \
        zlib1g-dev \
    && rm -rf /var/lib/apt/lists/*

# Cache dependency crates before copying full sources.
COPY Cargo.toml Cargo.lock rust-toolchain.toml rustfmt.toml ./
COPY crates ./crates
COPY tests ./tests
COPY samples ./samples

RUN cargo build --release -p symbotree-cli -p symbotree-daemon \
    && strip target/release/symbotree target/release/symbotreed \
    && ./target/release/symbotree --help >/dev/null \
    && ./target/release/symbotreed --help >/dev/null

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        libgcc-s1 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 10001 --shell /usr/sbin/nologin symbotree

COPY --from=builder /src/target/release/symbotree /usr/local/bin/symbotree
COPY --from=builder /src/target/release/symbotreed /usr/local/bin/symbotreed
# CLOUD-1603: Cloud Run MCP edge entrypoint (binds 0.0.0.0:$PORT).
# Default ENTRYPOINT remains `symbotree` for CI-1004 / soak overrides;
# Cloud Run sets command to cloud_run_entrypoint.sh (see deploy/cloud-run/).
COPY scripts/cloud_run_entrypoint.sh /usr/local/bin/cloud_run_entrypoint.sh
RUN chmod 0755 /usr/local/bin/cloud_run_entrypoint.sh

USER symbotree
WORKDIR /work
ENTRYPOINT ["symbotree"]
CMD ["--help"]

LABEL org.opencontainers.image.title="Symbotree" \
      org.opencontainers.image.description="Neuro-symbolic AST platform (Stage 3 self-hosted runtime)" \
      org.opencontainers.image.source="https://github.com/RiboRabbit/symbotree" \
      org.symbotree.cloud-run.entrypoint="cloud_run_entrypoint.sh" \
      org.symbotree.cloud-run.health="/health"
