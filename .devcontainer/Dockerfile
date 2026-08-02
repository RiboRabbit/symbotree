# Symbotree universal Dev Container (SETUP-001 + SETUP-004 bpftime toolchain)
FROM mcr.microsoft.com/devcontainers/base:ubuntu-24.04

ARG RUST_VERSION=1.83.0
ARG PYTHON_VERSION=3.12
ENV DEBIAN_FRONTEND=noninteractive \
    CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    PATH=/home/vscode/.bpftime:/usr/local/cargo/bin:${PATH} \
    SYMBOTREE_BPFTIME_HOME=/home/vscode/.bpftime

RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential \
        binutils-dev \
        ca-certificates \
        clang \
        cmake \
        curl \
        g++ \
        git \
        libboost-all-dev \
        libbpf-dev \
        libclang-dev \
        libelf-dev \
        libssl-dev \
        libstdc++-14-dev \
        libyaml-cpp-dev \
        llvm \
        llvm-dev \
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

# Ensure vscode owns ~/.bpftime so postCreate can install the CLI without sudo.
RUN mkdir -p /home/vscode/.bpftime \
    && chown -R vscode:vscode /home/vscode/.bpftime \
    && echo 'export PATH="/home/vscode/.bpftime:${PATH}"' > /etc/profile.d/symbotree-bpftime.sh \
    && chmod 644 /etc/profile.d/symbotree-bpftime.sh

WORKDIR /workspaces/symbotree
