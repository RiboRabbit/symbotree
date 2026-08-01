//! Native compilation checks for surgically rewritten source (DECODER-501).

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::process::Command;
use tempfile::Builder;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeCompiler {
    Gcc,
    Javac,
}

impl NativeCompiler {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gcc => "gcc",
            Self::Javac => "javac",
        }
    }

    pub fn from_path(path: &str) -> Option<Self> {
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".c") || lower.ends_with(".cpp") || lower.ends_with(".cc") {
            Some(Self::Gcc)
        } else if lower.ends_with(".java") {
            Some(Self::Javac)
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
}

/// Compile `source` with `gcc` or `javac` without linking a full project —
/// syntax / type-check only (`gcc -fsyntax-only`, `javac`).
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
        NativeCompiler::Javac => ".java",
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
        NativeCompiler::Gcc => Command::new("gcc")
            .args(["-fsyntax-only", "-Wall", "-Wextra"])
            .arg(&path)
            .output(),
        NativeCompiler::Javac => {
            // javac needs the public class name to match the file name for
            // public classes; our fixtures use package-private / no public class.
            Command::new("javac").arg(&path).output()
        }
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
    })
}

fn which(bin: &str) -> Option<std::path::PathBuf> {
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
