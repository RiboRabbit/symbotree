# Combined Cursor Cloud execution image (tinf + basic-test substitution).
#
# tinf (.github/workflows/n1.yml) contributed: compile toolchain for
# `symbotreed` + optional bpftime native deps.
# basic-test (.github/workflows/main.yml) contributed the *need* for a
# human-reachable desktop. Cursor Cloud remote control (web + desktop
# "Take control") already provides that desktop, so XFCE/xrdp/Tailscale
# from the GHA RDP flow are intentionally omitted.
#
# Do not COPY the repository. Cursor checks out the requested ref after
# the image is ready. Do not commit `.cursor/environment.json` to wire
# this file (CTXPACK-1802). The live Cloud Agent path is a dashboard
# snapshot of a VM that ran `scripts/cursor_cloud_install.sh`.
#
# Computer-use / remote desktop requires a Debian/Ubuntu base.

FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive \
    CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    PATH=/usr/local/cargo/bin:${PATH} \
    SYMBOTREE_BPFTIME_HOME=/home/ubuntu/.bpftime

RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        cmake \
        curl \
        git \
        libsqlite3-dev \
        libssl-dev \
        pkg-config \
        python3 \
        python3-pip \
        python3-venv \
        sqlite3 \
        zlib1g-dev \
    && rm -rf /var/lib/apt/lists/*

# Optional tinf live-bpftime native stack (not installed by default).
# Enable at image-build time with --build-arg SYMBOTREE_BOOTSTRAP_BPFTIME=1
# or at VM install time with the same env on cursor_cloud_install.sh.
ARG SYMBOTREE_BOOTSTRAP_BPFTIME=0
RUN if [ "${SYMBOTREE_BOOTSTRAP_BPFTIME}" = "1" ]; then \
      apt-get update && apt-get install -y --no-install-recommends \
        binutils-dev \
        clang \
        g++ \
        libboost-all-dev \
        libbpf-dev \
        libclang-dev \
        libelf-dev \
        llvm \
        llvm-dev \
        ninja-build \
      && rm -rf /var/lib/apt/lists/*; \
    fi

ARG RUST_VERSION=1.83.0
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --default-toolchain ${RUST_VERSION} \
    && rustup component add rustfmt clippy \
    && chmod -R a+w ${RUSTUP_HOME} ${CARGO_HOME}

RUN id ubuntu >/dev/null 2>&1 || useradd --create-home --uid 1000 --shell /bin/bash ubuntu
USER ubuntu
WORKDIR /workspace
