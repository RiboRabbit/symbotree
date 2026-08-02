//! Local encrypted mask -> plaintext lookup table (CACHE-203).
//!
//! Masking is only half of zero-trust anonymization: DECODER-500's AST
//! surgery stage has to write *native* code back out, so the mapping from
//! `#CRED_a7f9b2` to the credential it replaced must survive locally --
//! and only locally.
//!
//! # Threat model
//!
//! The vault protects secrets **at rest on the developer's machine** and
//! guarantees they never reach the SQLite AST cache, the CLI's stdout, or
//! anything else that crosses the process boundary. It does not defend
//! against an attacker who already has code execution as the user (they can
//! read the key file the same way this crate does); it defends against the
//! realistic failure modes for a tool like this: a cache database or an AST
//! payload getting copied, committed, uploaded to an LLM, or attached to a
//! bug report.
//!
//! # Key management
//!
//! Two sources, no network, in priority order:
//!
//! 1. `SYMBOTREE_MASK_KEY` -- 64 hex characters (32 bytes). Intended for
//!    CI and for sites that already run a secret manager and want to inject
//!    the key themselves; nothing is written to disk in that case.
//! 2. A key file -- `SYMBOTREE_MASK_KEY_FILE`, else `<vault>.key`.
//!    Created on first use from the OS CSPRNG with mode `0600` inside a
//!    `0700` directory, and *refused* if it is group- or world-readable, so
//!    a key that has been made readable by others fails loudly instead of
//!    silently protecting nothing.
//!
//! Deriving the key from a passphrase was rejected: it would either prompt
//! interactively (breaking the CLI's use inside a graph node) or cache the
//! derived key anyway, with strictly less entropy than the CSPRNG.
//!
//! # Record format
//!
//! Each entry is a ChaCha20-Poly1305 AEAD ciphertext with a fresh random
//! 96-bit nonce, using the mask token as associated data so a ciphertext
//! cannot be moved from one mask to another without the tag failing. The
//! vault file is JSON (auditable by hand), written atomically, mode `0600`,
//! and holds no plaintext at all -- not even the file the secret came from.

use crate::mask::{
    self, mask_token_with_len, DiscoveredSecret, MaskedSource, SecretKind, DEFAULT_MASK_HEX_LEN,
};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// On-disk format version of the vault file.
pub const VAULT_FORMAT_VERSION: u32 = 1;

/// Environment variable holding a hex-encoded 32-byte masking key.
pub const KEY_ENV_VAR: &str = "SYMBOTREE_MASK_KEY";
/// Environment variable pointing at the key file to use.
pub const KEY_FILE_ENV_VAR: &str = "SYMBOTREE_MASK_KEY_FILE";

const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("vault io error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("vault file {path} is not valid JSON: {source}")]
    Corrupt {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("unsupported vault format version {found} (this build understands {expected})")]
    UnsupportedVersion { found: u32, expected: u32 },
    #[error("{KEY_ENV_VAR} must be {} hex characters ({KEY_LEN} bytes)", KEY_LEN * 2)]
    MalformedEnvKey,
    #[error("key file {path} must be exactly {} hex characters", KEY_LEN * 2)]
    MalformedKeyFile { path: PathBuf },
    #[error(
        "key file {path} is readable by group/other (mode {mode:04o}); \
         run `chmod 600 {path}` or re-create it"
    )]
    InsecureKeyFile { path: PathBuf, mode: u32 },
    #[error(
        "vault {path} was written with a different masking key \
         (expected key id {expected}, got {found})"
    )]
    KeyMismatch {
        path: PathBuf,
        expected: String,
        found: String,
    },
    #[error("no masking key available: set {KEY_ENV_VAR} or allow a key file to be created")]
    MissingKey,
    #[error("failed to draw randomness from the OS: {0}")]
    Random(#[from] getrandom::Error),
    #[error("mask {mask} could not be decrypted with the configured key")]
    Decrypt { mask: String },
    #[error("stored plaintext for {mask} is not valid UTF-8")]
    NotUtf8 { mask: String },
    #[error("two distinct secrets collide on every mask length for {mask}")]
    MaskCollision { mask: String },
}

type Result<T> = std::result::Result<T, VaultError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VaultEntry {
    kind: String,
    /// Hex-encoded 96-bit nonce, unique per record.
    nonce: String,
    /// Hex-encoded ChaCha20-Poly1305 ciphertext (with tag).
    ciphertext: String,
    /// Unix seconds; coarse provenance for vault hygiene, no plaintext.
    created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VaultFile {
    version: u32,
    /// Fingerprint of the key that wrote this file, so a mismatched key is
    /// reported as such instead of surfacing as an authentication failure
    /// on every single record.
    key_id: String,
    entries: BTreeMap<String, VaultEntry>,
}

/// Where the active masking key came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySource {
    /// Injected via [`KEY_ENV_VAR`]; nothing was written to disk.
    Environment,
    /// Supplied programmatically by the caller.
    Explicit,
    /// Read from (or created at) this path.
    File(PathBuf),
}

impl KeySource {
    pub fn describe(&self) -> String {
        match self {
            Self::Environment => format!("env:{KEY_ENV_VAR}"),
            Self::Explicit => "explicit".to_string(),
            Self::File(path) => format!("file:{}", path.display()),
        }
    }
}

/// The local encrypted mask -> plaintext table.
pub struct SecretVault {
    path: PathBuf,
    key_path: PathBuf,
    key: Option<[u8; KEY_LEN]>,
    key_source: Option<KeySource>,
    entries: BTreeMap<String, VaultEntry>,
    dirty: bool,
}

/// Hand-written so a stray `{:?}` can never print the masking key or a
/// ciphertext.
impl std::fmt::Debug for SecretVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecretVault")
            .field("path", &self.path)
            .field("entries", &self.entries.len())
            .field(
                "key_source",
                &self.key_source.as_ref().map(KeySource::describe),
            )
            .finish_non_exhaustive()
    }
}

impl SecretVault {
    /// Open (or prepare to create) the vault at `path`.
    ///
    /// Nothing is written -- not the vault, not the key file -- until a
    /// secret is actually recorded, so parsing a repository that contains no
    /// credentials leaves no artifacts behind.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let key_path = match std::env::var(KEY_FILE_ENV_VAR) {
            Ok(value) if !value.trim().is_empty() => PathBuf::from(value),
            _ => default_key_path(&path),
        };

        let mut vault = Self {
            path,
            key_path,
            key: None,
            key_source: None,
            entries: BTreeMap::new(),
            dirty: false,
        };

        if vault.path.exists() {
            vault.load()?;
        }
        Ok(vault)
    }

    /// Open a vault with an explicit key, bypassing env/key-file discovery.
    pub fn open_with_key(path: impl AsRef<Path>, key: [u8; KEY_LEN]) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let key_path = default_key_path(&path);
        let mut vault = Self {
            path,
            key_path,
            key: Some(key),
            key_source: Some(KeySource::Explicit),
            entries: BTreeMap::new(),
            dirty: false,
        };
        if vault.path.exists() {
            vault.load()?;
        }
        Ok(vault)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn key_source(&self) -> Option<&KeySource> {
        self.key_source.as_ref()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every mask token this vault can restore.
    pub fn masks(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Mask `source` and persist every newly discovered secret.
    ///
    /// Returns the masked buffer; the plaintexts are consumed here and are
    /// not exposed to the caller beyond
    /// [`MaskedSource::discovered_secrets`], which the parser never reads.
    pub fn mask_and_record(&mut self, source: &str) -> Result<MaskedSource> {
        let matches = mask::scan(source);
        let has_new_secrets = matches.iter().any(|m| m.kind != SecretKind::AlreadyMasked);
        if !has_new_secrets {
            // Nothing to store: no key is needed and no file is created.
            return Ok(mask::mask_source(source));
        }

        self.ensure_key()?;

        // Token assignment has to happen up front because resolving a
        // collision requires decrypting an existing record, which can fail;
        // the masking resolver itself must stay infallible.
        let mut tokens: HashMap<String, String> = HashMap::new();
        for hit in &matches {
            if hit.kind == SecretKind::AlreadyMasked || tokens.contains_key(&hit.secret) {
                continue;
            }
            let token = self.assign_token(&hit.secret)?;
            tokens.insert(hit.secret.clone(), token);
        }

        let masked = mask::mask_source_with(source, &mut |secret, _kind| {
            tokens
                .get(secret)
                .cloned()
                .unwrap_or_else(|| mask::mask_token(secret))
        });

        for secret in masked.discovered_secrets() {
            self.insert(secret)?;
        }
        self.flush()?;
        Ok(masked)
    }

    /// Record a single mask -> plaintext pair (used by tests and by callers
    /// that mask through [`mask::mask_source`] themselves).
    pub fn record(&mut self, kind: SecretKind, plaintext: &str) -> Result<String> {
        self.ensure_key()?;
        let mask = self.assign_token(plaintext)?;
        self.insert(&DiscoveredSecret {
            mask: mask.clone(),
            kind,
            plaintext: plaintext.to_string(),
        })?;
        self.flush()?;
        Ok(mask)
    }

    /// The plaintext behind `mask`, or `None` when this vault never saw it.
    pub fn restore(&self, mask: &str) -> Result<Option<String>> {
        let Some(entry) = self.entries.get(mask) else {
            return Ok(None);
        };
        let key = self.key.ok_or(VaultError::MissingKey)?;
        Ok(Some(decrypt(&key, mask, entry)?))
    }

    /// Replace every mask token in `text` with its plaintext.
    ///
    /// This is DECODER-500's entry point: the engine reasons over masked
    /// code, and the surgery stage restores native credentials immediately
    /// before writing to disk. Unknown tokens are left untouched.
    pub fn unmask(&self, text: &str) -> Result<String> {
        let mut out = text.to_string();
        for token in mask::find_mask_tokens(text) {
            if let Some(plaintext) = self.restore(&token)? {
                out = out.replace(&token, &plaintext);
            }
        }
        Ok(out)
    }

    /// Resolve the masking key, creating a key file if necessary.
    fn ensure_key(&mut self) -> Result<()> {
        if self.key.is_some() {
            return Ok(());
        }
        let (key, source) = load_or_create_key(&self.key_path)?;
        self.key = Some(key);
        self.key_source = Some(source);
        Ok(())
    }

    /// The token for `secret`, widened past any collision with a *different*
    /// secret already in the vault.
    ///
    /// A 24-bit prefix is short enough that two secrets can collide in a
    /// large repository; restoring the wrong credential would be a silent
    /// data-corruption bug, so the token grows deterministically instead.
    fn assign_token(&self, secret: &str) -> Result<String> {
        let key = self.key.ok_or(VaultError::MissingKey)?;
        let mut hex_len = DEFAULT_MASK_HEX_LEN;
        loop {
            let token = mask_token_with_len(secret, hex_len);
            match self.entries.get(&token) {
                None => return Ok(token),
                Some(entry) if decrypt(&key, &token, entry)? == secret => return Ok(token),
                Some(_) => {
                    if hex_len >= 64 {
                        return Err(VaultError::MaskCollision { mask: token });
                    }
                    hex_len = (hex_len + 2).min(64);
                }
            }
        }
    }

    fn insert(&mut self, secret: &DiscoveredSecret) -> Result<()> {
        if self.entries.contains_key(&secret.mask) {
            // assign_token already proved an existing record holds exactly
            // this plaintext; rewriting it would only churn the nonce.
            return Ok(());
        }
        let key = self.key.ok_or(VaultError::MissingKey)?;
        let mut nonce = [0u8; NONCE_LEN];
        getrandom::getrandom(&mut nonce)?;
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
        let ciphertext = cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: secret.plaintext.as_bytes(),
                    aad: secret.mask.as_bytes(),
                },
            )
            .map_err(|_| VaultError::Decrypt {
                mask: secret.mask.clone(),
            })?;
        self.entries.insert(
            secret.mask.clone(),
            VaultEntry {
                kind: secret.kind.as_str().to_string(),
                nonce: hex::encode(nonce),
                ciphertext: hex::encode(ciphertext),
                created_at: unix_seconds(),
            },
        );
        self.dirty = true;
        Ok(())
    }

    fn load(&mut self) -> Result<()> {
        // Avoid `&raw`: tree-sitter-rust 0.23 misparses it as a Rust-2024
        // raw-pointer introducer (BOOTSTRAP-701 ERROR-free host-parse).
        let contents = fs::read_to_string(&self.path).map_err(|source| VaultError::Io {
            path: self.path.clone(),
            source,
        })?;
        let file: VaultFile =
            serde_json::from_str(&contents).map_err(|source| VaultError::Corrupt {
                path: self.path.clone(),
                source,
            })?;
        if file.version != VAULT_FORMAT_VERSION {
            return Err(VaultError::UnsupportedVersion {
                found: file.version,
                expected: VAULT_FORMAT_VERSION,
            });
        }
        self.ensure_key()?;
        let key_id = key_id(&self.key.ok_or(VaultError::MissingKey)?);
        if key_id != file.key_id {
            return Err(VaultError::KeyMismatch {
                path: self.path.clone(),
                expected: file.key_id,
                found: key_id,
            });
        }
        self.entries = file.entries;
        Ok(())
    }

    /// Write the vault out atomically with `0600` permissions.
    fn flush(&mut self) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let key = self.key.ok_or(VaultError::MissingKey)?;
        let file = VaultFile {
            version: VAULT_FORMAT_VERSION,
            key_id: key_id(&key),
            entries: self.entries.clone(),
        };
        let json = serde_json::to_string_pretty(&file).map_err(|source| VaultError::Corrupt {
            path: self.path.clone(),
            source,
        })?;

        if let Some(parent) = self.path.parent() {
            create_private_dir(parent)?;
        }
        let tmp = self.path.with_extension("vault.tmp");
        write_private_file(&tmp, json.as_bytes())?;
        fs::rename(&tmp, &self.path).map_err(|source| VaultError::Io {
            path: self.path.clone(),
            source,
        })?;
        self.dirty = false;
        Ok(())
    }
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

fn default_key_path(vault_path: &Path) -> PathBuf {
    let mut key_path = vault_path.to_path_buf();
    key_path.set_extension("key");
    key_path
}

fn key_id(key: &[u8; KEY_LEN]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"symbotree/vault/key-id/v1");
    hasher.update(key);
    hex::encode(&hasher.finalize()[..8])
}

fn decrypt(key: &[u8; KEY_LEN], mask: &str, entry: &VaultEntry) -> Result<String> {
    let nonce = hex::decode(&entry.nonce).map_err(|_| VaultError::Decrypt {
        mask: mask.to_string(),
    })?;
    let ciphertext = hex::decode(&entry.ciphertext).map_err(|_| VaultError::Decrypt {
        mask: mask.to_string(),
    })?;
    if nonce.len() != NONCE_LEN {
        return Err(VaultError::Decrypt {
            mask: mask.to_string(),
        });
    }
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &ciphertext,
                aad: mask.as_bytes(),
            },
        )
        .map_err(|_| VaultError::Decrypt {
            mask: mask.to_string(),
        })?;
    String::from_utf8(plaintext).map_err(|_| VaultError::NotUtf8 {
        mask: mask.to_string(),
    })
}

fn load_or_create_key(key_path: &Path) -> Result<([u8; KEY_LEN], KeySource)> {
    if let Ok(value) = std::env::var(KEY_ENV_VAR) {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Ok((parse_hex_key(trimmed)?, KeySource::Environment));
        }
    }

    if key_path.exists() {
        check_key_permissions(key_path)?;
        let raw = fs::read_to_string(key_path).map_err(|source| VaultError::Io {
            path: key_path.to_path_buf(),
            source,
        })?;
        let key = parse_hex_key(raw.trim()).map_err(|_| VaultError::MalformedKeyFile {
            path: key_path.to_path_buf(),
        })?;
        return Ok((key, KeySource::File(key_path.to_path_buf())));
    }

    let mut key = [0u8; KEY_LEN];
    getrandom::getrandom(&mut key)?;
    if let Some(parent) = key_path.parent() {
        create_private_dir(parent)?;
    }
    write_private_file(key_path, format!("{}\n", hex::encode(key)).as_bytes())?;
    Ok((key, KeySource::File(key_path.to_path_buf())))
}

fn parse_hex_key(value: &str) -> Result<[u8; KEY_LEN]> {
    let bytes = hex::decode(value).map_err(|_| VaultError::MalformedEnvKey)?;
    let key: [u8; KEY_LEN] = bytes.try_into().map_err(|_| VaultError::MalformedEnvKey)?;
    Ok(key)
}

fn create_private_dir(dir: &Path) -> Result<()> {
    if dir.as_os_str().is_empty() || dir.exists() {
        return Ok(());
    }
    fs::create_dir_all(dir).map_err(|source| VaultError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(|source| {
            VaultError::Io {
                path: dir.to_path_buf(),
                source,
            }
        })?;
    }
    Ok(())
}

fn write_private_file(path: &Path, contents: &[u8]) -> Result<()> {
    let io_err = |source| VaultError::Io {
        path: path.to_path_buf(),
        source,
    };
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(io_err)?;
    file.write_all(contents).map_err(io_err)?;
    file.sync_all().map_err(io_err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(io_err)?;
    }
    Ok(())
}

#[cfg(unix)]
fn check_key_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let metadata = fs::metadata(path).map_err(|source| VaultError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mode = metadata.permissions().mode() & 0o777;
    if mode & 0o077 != 0 {
        return Err(VaultError::InsecureKeyFile {
            path: path.to_path_buf(),
            mode,
        });
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_key_permissions(_path: &Path) -> Result<()> {
    // Windows ACLs are not expressible as a mode; the file is created inside
    // the user profile and inherits its ACL.
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const AWS_KEY: &str = "AKIAIOSFODNN7EXAMPLE";
    const TEST_KEY: [u8; KEY_LEN] = [7u8; KEY_LEN];

    fn vault_in(dir: &Path) -> SecretVault {
        SecretVault::open_with_key(dir.join("secrets.vault"), TEST_KEY).unwrap()
    }

    #[test]
    fn round_trips_a_masked_secret_back_to_plaintext() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = vault_in(dir.path());

        let source = format!("api_key = \"{AWS_KEY}\"\n");
        let masked = vault.mask_and_record(&source).unwrap();

        assert!(!masked.text.contains(AWS_KEY));
        let mask = masked.redactions[0].mask.clone();
        assert_eq!(vault.restore(&mask).unwrap().as_deref(), Some(AWS_KEY));
        assert_eq!(vault.unmask(&masked.text).unwrap(), source);
    }

    #[test]
    fn survives_a_reopen_and_keeps_masks_stable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.vault");
        let source = format!("token = \"{AWS_KEY}\"\n");

        let mask = {
            let mut vault = SecretVault::open_with_key(&path, TEST_KEY).unwrap();
            vault.mask_and_record(&source).unwrap().redactions[0]
                .mask
                .clone()
        };

        let mut reopened = SecretVault::open_with_key(&path, TEST_KEY).unwrap();
        assert_eq!(reopened.len(), 1);
        assert_eq!(reopened.restore(&mask).unwrap().as_deref(), Some(AWS_KEY));
        // Re-recording the same secret is a no-op that yields the same mask.
        let again = reopened.mask_and_record(&source).unwrap();
        assert_eq!(again.redactions[0].mask, mask);
        assert_eq!(reopened.len(), 1);
    }

    #[test]
    fn plaintext_is_never_written_to_the_vault_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.vault");
        let mut vault = SecretVault::open_with_key(&path, TEST_KEY).unwrap();
        vault
            .mask_and_record(&format!(
                "api_key = \"{AWS_KEY}\"\ndsn = \"postgres://svc:hunter2@db.internal/app\"\n"
            ))
            .unwrap();

        let bytes = fs::read(&path).unwrap();
        for needle in [AWS_KEY, "hunter2", "db.internal"] {
            assert!(
                !contains(&bytes, needle.as_bytes()),
                "vault file leaked {needle}"
            );
        }
        assert!(contains(&bytes, b"#CRED_"));
    }

    #[test]
    fn a_different_key_cannot_open_the_vault() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.vault");
        let mut vault = SecretVault::open_with_key(&path, TEST_KEY).unwrap();
        vault
            .mask_and_record(&format!("api_key = \"{AWS_KEY}\"\n"))
            .unwrap();

        let err = SecretVault::open_with_key(&path, [9u8; KEY_LEN]).unwrap_err();
        assert!(
            matches!(err, VaultError::KeyMismatch { .. }),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn a_ciphertext_moved_to_another_mask_fails_authentication() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = vault_in(dir.path());
        let mask = vault.record(SecretKind::AwsAccessKeyId, AWS_KEY).unwrap();
        let entry = vault.entries.get(&mask).unwrap().clone();

        // The mask is the AEAD's associated data, so the same ciphertext
        // filed under a different token must not decrypt.
        let err = decrypt(&TEST_KEY, "#CRED_000000", &entry).unwrap_err();
        assert!(matches!(err, VaultError::Decrypt { .. }), "{err}");
    }

    #[test]
    fn colliding_masks_are_widened_rather_than_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = vault_in(dir.path());

        // Force a collision by pre-filing an unrelated secret under the
        // token the next one is going to want.
        let first = "hunter2-first-secret-value";
        let second = "hunter2-second-secret-value";
        let colliding_token = mask::mask_token(second);
        vault
            .insert(&DiscoveredSecret {
                mask: colliding_token.clone(),
                kind: SecretKind::CredentialAssignment,
                plaintext: first.to_string(),
            })
            .unwrap();

        let widened = vault.assign_token(second).unwrap();
        assert_ne!(widened, colliding_token);
        assert!(widened.starts_with(&colliding_token));
        assert_eq!(
            vault.restore(&colliding_token).unwrap().as_deref(),
            Some(first)
        );
    }

    #[test]
    fn a_source_without_secrets_creates_no_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("secrets.vault");
        let mut vault = SecretVault::open(&path).unwrap();
        let masked = vault
            .mask_and_record("def add(a, b):\n    return a + b\n")
            .unwrap();

        assert!(!masked.is_masked());
        assert!(!path.exists(), "vault file created for a clean source");
        assert!(!path.with_extension("key").exists());
    }

    #[test]
    #[cfg(unix)]
    fn key_and_vault_files_are_created_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("secrets.vault");
        with_key_env(None, || {
            let mut vault = SecretVault::open(&path).unwrap();
            vault
                .mask_and_record(&format!("api_key = \"{AWS_KEY}\"\n"))
                .unwrap();
            assert!(matches!(vault.key_source(), Some(KeySource::File(_))));
        });

        for created in [path.clone(), path.with_extension("key")] {
            let mode = fs::metadata(&created).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "{} has mode {mode:04o}", created.display());
        }
    }

    #[test]
    #[cfg(unix)]
    fn a_world_readable_key_file_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let key_path = dir.path().join("secrets.key");
        fs::write(&key_path, hex::encode(TEST_KEY)).unwrap();
        fs::set_permissions(&key_path, fs::Permissions::from_mode(0o644)).unwrap();

        let err = check_key_permissions(&key_path).unwrap_err();
        assert!(matches!(err, VaultError::InsecureKeyFile { .. }), "{err}");
    }

    /// The key environment variable is process-global, so tests that read or
    /// write it run one at a time and always restore what they found.
    fn with_key_env<T>(value: Option<&str>, body: impl FnOnce() -> T) -> T {
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let previous = std::env::var(KEY_ENV_VAR).ok();
        match value {
            Some(value) => std::env::set_var(KEY_ENV_VAR, value),
            None => std::env::remove_var(KEY_ENV_VAR),
        }
        let outcome = body();
        match previous {
            Some(value) => std::env::set_var(KEY_ENV_VAR, value),
            None => std::env::remove_var(KEY_ENV_VAR),
        }
        outcome
    }

    #[test]
    fn an_environment_key_is_used_verbatim() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.vault");
        let mask = with_key_env(Some(&hex::encode(TEST_KEY)), || {
            let mut vault = SecretVault::open(&path).unwrap();
            let mask = vault
                .record(SecretKind::ProviderToken, "sk-abcdefghijklmnop")
                .unwrap();
            assert_eq!(vault.key_source(), Some(&KeySource::Environment));
            mask
        });

        assert!(
            !path.with_extension("key").exists(),
            "an injected key must never be persisted"
        );
        // The same key opened explicitly reads the same records back.
        let reopened = SecretVault::open_with_key(&path, TEST_KEY).unwrap();
        assert_eq!(
            reopened.restore(&mask).unwrap().as_deref(),
            Some("sk-abcdefghijklmnop")
        );
    }

    #[test]
    fn unknown_masks_survive_unmasking_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let vault = vault_in(dir.path());
        let text = "value = \"#CRED_abcdef\"";
        assert_eq!(vault.unmask(text).unwrap(), text);
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }
}
