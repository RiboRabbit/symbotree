//! Token-based local-socket authentication for CLI-1102.
//!
//! Every RPC request must present `Authorization: Bearer <token>` (or the
//! `X-Symbotree-Token` header). Tokens are compared in constant time after a
//! domain-separated SHA-256 digest so timing side-channels cannot leak the
//! raw secret across the UNIX socket boundary.

use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Domain-separated digest prefix so RPC tokens never collide with CACHE-203
/// mask digests or vault key material.
const TOKEN_DOMAIN: &[u8] = b"symbotree.rpc.token.v1";

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("missing RPC authentication token")]
    MissingToken,
    #[error("invalid RPC authentication token")]
    InvalidToken,
    #[error("failed to persist RPC token at {path}: {source}")]
    Persist {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read RPC token at {path}: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

/// Opaque bearer token securing local RPC access.
#[derive(Debug, Clone)]
pub struct AuthToken {
    raw: String,
    digest: [u8; 32],
}

impl AuthToken {
    pub fn new(raw: impl Into<String>) -> Self {
        // Avoid `&raw`: tree-sitter-rust 0.23 misparses it as a Rust-2024
        // raw-pointer introducer (BOOTSTRAP-701 ERROR-free host-parse).
        let token = raw.into();
        let digest = digest_token(&token);
        Self { raw: token, digest }
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Constant-time equality against a presented bearer value.
    pub fn matches(&self, presented: &str) -> bool {
        let other = digest_token(presented);
        constant_time_eq(&self.digest, &other)
    }

    pub fn write_file(&self, path: &Path) -> Result<(), AuthError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| AuthError::Persist {
                path: path.display().to_string(),
                source,
            })?;
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|source| AuthError::Persist {
                path: path.display().to_string(),
                source,
            })?;
        file.write_all(self.raw.as_bytes())
            .and_then(|_| file.write_all(b"\n"))
            .map_err(|source| AuthError::Persist {
                path: path.display().to_string(),
                source,
            })?;
        Ok(())
    }
}

fn digest_token(raw: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(TOKEN_DOMAIN);
    hasher.update(raw.as_bytes());
    hasher.finalize().into()
}

fn constant_time_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Cryptographically random 32-byte token rendered as hex.
pub fn generate_token() -> Result<AuthToken, AuthError> {
    let mut bytes = [0u8; 32];
    getrandom_fill(&mut bytes).map_err(|source| AuthError::Persist {
        path: "<csprng>".into(),
        source,
    })?;
    Ok(AuthToken::new(hex::encode(bytes)))
}

fn getrandom_fill(buf: &mut [u8]) -> Result<(), std::io::Error> {
    // Prefer the OS CSPRNG via getrandom (already in the workspace for vault).
    use getrandom::getrandom;
    getrandom(buf).map_err(|err| std::io::Error::other(err.to_string()))
}

/// Resolve the daemon token from CLI / env / file, generating one when absent.
pub fn resolve_token(
    explicit: Option<String>,
    token_file: Option<PathBuf>,
    persist_generated: bool,
) -> Result<(AuthToken, Option<PathBuf>), AuthError> {
    if let Some(raw) = explicit {
        return Ok((AuthToken::new(raw.trim()), token_file));
    }
    if let Ok(raw) = std::env::var("SYMBOTREE_RPC_TOKEN") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Ok((AuthToken::new(trimmed), token_file));
        }
    }
    if let Some(path) = token_file.as_ref() {
        if path.is_file() {
            let raw = fs::read_to_string(path).map_err(|source| AuthError::Read {
                path: path.display().to_string(),
                source,
            })?;
            return Ok((AuthToken::new(raw.trim()), Some(path.clone())));
        }
    }
    let token = generate_token()?;
    let persist_path = token_file.or_else(|| {
        if persist_generated {
            Some(default_token_path())
        } else {
            None
        }
    });
    if let Some(path) = persist_path.as_ref() {
        token.write_file(path)?;
    }
    Ok((token, persist_path))
}

/// CI/dev-friendly token path (never requires root `/var/run` write access).
pub fn default_token_path() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir).join("symbotree.token");
    }
    std::env::temp_dir().join(format!("symbotree-{}.token", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_tokens_accept() {
        let token = AuthToken::new("s3cret");
        assert!(token.matches("s3cret"));
        assert!(!token.matches("s3creT"));
        assert!(!token.matches(""));
    }

    #[test]
    fn token_file_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tok");
        let token = AuthToken::new("round-trip-token");
        token.write_file(&path).unwrap();
        let (loaded, _) = resolve_token(None, Some(path.clone()), false).unwrap();
        assert!(loaded.matches("round-trip-token"));
    }
}
