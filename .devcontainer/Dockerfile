# Symbotree universal Dev Container (SETUP-001)
FROM mcr.microsoft.com/devcontainers/base:ubuntu-24.04

ARG RUST_VERSION=1.83.0
ARG PYTHON_VERSION=3.12
ENV DEBIAN_FRONTEND=noninteractive \
    CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    PATH=/usr/local/cargo/bin:/home/vscode/.bpftime:${PATH}

RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        clang \
        cmake \
        curl \
        git \
        libbpf-dev \
        libclang-dev \
        libssl-dev \
        llvm \
        pkg-config \
        python3 \
        python3-pip \
        python3-venv \
        sqlite3 \
        libsqlite3-dev \
        ninja-build \
        openjdk-17-jdk-headless \
        nodejs \
        npm \
        unzip \
        wget \
        zlib1g-dev \
    && rm -rf /var/lib/apt/lists/*

# Rust toolchain via rustup
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain ${RUST_VERSION} \
    && rustup component add rustfmt clippy \
    && chmod -R a+w ${RUSTUP_HOME} ${CARGO_HOME}

# Python tooling used by orchestrator + QA gates
RUN python3 -m pip install --break-system-packages --no-cache-dir \
        pre-commit \
        ruff \
        black \
        pytest \
        pyyaml

WORKDIR /workspaces/symbotree
