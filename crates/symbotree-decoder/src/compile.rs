//! Native compilation checks for surgically rewritten source (DECODER-501)
//! and QUANT-902 low-latency C++ execution module binaries.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::Builder;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeCompiler {
    Gcc,
    /// GNU g++ driver used for QUANT-902 execution-module binaries.
    Gpp,
    Javac,
    /// AGENT-3704: `rustc --edition=2021 --crate-type=lib` syntax check.
    Rustc,
    /// AGENT-3704: `node --check` parse check.
    Node,
    /// AGENT-3704: `python3 -m py_compile` syntax check.
    Python,
}

impl NativeCompiler {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gcc => "gcc",
            Self::Gpp => "g++",
            Self::Javac => "javac",
            Self::Rustc => "rustc",
            Self::Node => "node",
            Self::Python => "python3",
        }
    }

    pub fn from_path(path: &str) -> Option<Self> {
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".cpp") || lower.ends_with(".cc") || lower.ends_with(".cxx") {
            // Prefer g++ when available for C++ TUs; fall back to gcc.
            if which("g++").is_some() {
                Some(Self::Gpp)
            } else {
                Some(Self::Gcc)
            }
        } else if lower.ends_with(".c") {
            Some(Self::Gcc)
        } else if lower.ends_with(".java") {
            Some(Self::Javac)
        } else if lower.ends_with(".rs") {
            Some(Self::Rustc)
        } else if lower.ends_with(".js") || lower.ends_with(".mjs") || lower.ends_with(".cjs") {
            Some(Self::Node)
        } else if lower.ends_with(".py") {
            Some(Self::Python)
        } else {
            None
        }
    }
}

#[derive(Debug, Error)]
pub enum CompileError {
    #[error("failed to create temp file for native compile: {0}")]
    Temp(String),
    #[error("failed to spawn {compiler}: {detail}")]
    Spawn { compiler: String, detail: String },
    #[error("native compiler `{0}` is not available on PATH")]
    MissingToolchain(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileReport {
    pub compiler: NativeCompiler,
    pub success: bool,
    pub status_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub source_path: String,
    /// Present when [`compile_cpp_binary`] linked an executable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_path: Option<String>,
}

/// Compile `source` with a native syntax checker (`gcc` / `g++` / `javac` /
/// `rustc` / `node --check` / `python3 -m py_compile`) without linking a full
/// project.
pub fn compile_native(
    compiler: NativeCompiler,
    logical_path: &str,
    source: &str,
) -> Result<CompileReport, CompileError> {
    let bin = compiler.as_str();
    if which(bin).is_none() {
        return Err(CompileError::MissingToolchain(bin.into()));
    }

    let suffix = match compiler {
        NativeCompiler::Gcc => {
            if logical_path.ends_with(".cpp") || logical_path.ends_with(".cc") {
                ".cpp"
            } else {
                ".c"
            }
        }
        NativeCompiler::Gpp => ".cpp",
        NativeCompiler::Javac => ".java",
        NativeCompiler::Rustc => ".rs",
        NativeCompiler::Node => ".js",
        NativeCompiler::Python => ".py",
    };

    let mut temp = Builder::new()
        .prefix("symbotree-decode-")
        .suffix(suffix)
        .tempfile()
        .map_err(|err| CompileError::Temp(err.to_string()))?;
    temp.write_all(source.as_bytes())
        .map_err(|err| CompileError::Temp(err.to_string()))?;
    temp.flush()
        .map_err(|err| CompileError::Temp(err.to_string()))?;
    let path = temp.path().to_path_buf();

    let output = match compiler {
        NativeCompiler::Gcc => {
            let mut cmd = Command::new("gcc");
            cmd.args(["-fsyntax-only", "-Wall", "-Wextra"]);
            if suffix == ".cpp" {
                cmd.arg("-std=c++17");
            }
            cmd.arg(&path).output()
        }
        NativeCompiler::Gpp => Command::new("g++")
            .args(["-fsyntax-only", "-Wall", "-Wextra", "-std=c++17"])
            .arg(&path)
            .output(),
        NativeCompiler::Javac => {
            // javac needs the public class name to match the file name for
            // public classes; our fixtures use package-private / no public class.
            Command::new("javac").arg(&path).output()
        }
        NativeCompiler::Rustc => Command::new("rustc")
            .args([
                "--edition=2021",
                "--crate-type=lib",
                "--emit=metadata",
                "-o",
            ])
            .arg(path.with_extension("rmeta"))
            .arg(&path)
            .output(),
        NativeCompiler::Node => Command::new("node").args(["--check"]).arg(&path).output(),
        NativeCompiler::Python => Command::new("python3")
            .args(["-m", "py_compile"])
            .arg(&path)
            .output(),
    }
    .map_err(|err| CompileError::Spawn {
        compiler: bin.into(),
        detail: err.to_string(),
    })?;

    Ok(CompileReport {
        compiler,
        success: output.status.success(),
        status_code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        source_path: logical_path.to_string(),
        binary_path: None,
    })
}

/// QUANT-902: compile a C++ execution module to a native binary with
/// latency-oriented flags (`-O3`, contiguous codegen, C++17).
///
/// Uses `g++` when available, otherwise `gcc` with `-x c++`. Deterministic:
/// no LTO randomness beyond the toolchain's fixed `-O3` pipeline.
pub fn compile_cpp_binary(
    logical_path: &str,
    source: &str,
    output_binary: &Path,
) -> Result<CompileReport, CompileError> {
    let use_gpp = which("g++").is_some();
    let compiler = if use_gpp {
        NativeCompiler::Gpp
    } else if which("gcc").is_some() {
        NativeCompiler::Gcc
    } else {
        return Err(CompileError::MissingToolchain("g++".into()));
    };

    let mut temp = Builder::new()
        .prefix("symbotree-quant-mod-")
        .suffix(".cpp")
        .tempfile()
        .map_err(|err| CompileError::Temp(err.to_string()))?;
    temp.write_all(source.as_bytes())
        .map_err(|err| CompileError::Temp(err.to_string()))?;
    temp.flush()
        .map_err(|err| CompileError::Temp(err.to_string()))?;
    let src_path = temp.path().to_path_buf();

    if let Some(parent) = output_binary.parent() {
        std::fs::create_dir_all(parent).map_err(|err| CompileError::Temp(err.to_string()))?;
    }

    let mut cmd = if use_gpp {
        Command::new("g++")
    } else {
        let mut c = Command::new("gcc");
        c.args(["-x", "c++"]);
        c
    };
    // Latency-oriented but deterministic flags (QUANT-902). Avoid
    // `-march=native` so CI hosts stay reproducible across microarch.
    let output = cmd
        .args(["-O3", "-std=c++17", "-Wall", "-Wextra", "-o"])
        .arg(output_binary)
        .arg(&src_path)
        .output()
        .map_err(|err| CompileError::Spawn {
            compiler: compiler.as_str().into(),
            detail: err.to_string(),
        })?;

    Ok(CompileReport {
        compiler,
        success: output.status.success(),
        status_code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        source_path: logical_path.to_string(),
        binary_path: Some(output_binary.display().to_string()),
    })
}

/// True when a C++ toolchain capable of linking QUANT-902 modules is on PATH.
pub fn cpp_toolchain_available() -> bool {
    which("g++").is_some() || which("gcc").is_some()
}

pub(crate) fn which(bin: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    })
}
