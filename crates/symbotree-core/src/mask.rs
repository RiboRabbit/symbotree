//! Local secret masking & zero-trust anonymization (CACHE-203).
//!
//! # Where masking happens
//!
//! Detection and replacement run **at the local parser boundary**
//! ([`symbotree_parser::parse_source`]): the source text is scanned and
//! rewritten *before* Tree-sitter ever sees it, so every downstream artifact
//! -- the [`crate::AstNode`] payload, its content hashes, the CLI's JSON
//! output and the SQLite cache -- is derived from masked text and cannot
//! carry a plaintext credential out of the process. Nothing in this module
//! touches the network, and nothing outside [`crate::vault`] persists a
//! plaintext secret.
//!
//! Masking before hashing is mandatory, not incidental: the content hash's
//! preimage is the verbatim leaf token text (see [`crate::hash`]), so
//! hashing first and masking afterwards would both leak a hash of the secret
//! and make masked and unmasked parses of the same file disagree.
//!
//! # Mask shape
//!
//! A secret is replaced by `#CRED_` plus the first
//! [`DEFAULT_MASK_HEX_LEN`] hex characters of a domain-separated SHA-256
//! digest of the secret itself (e.g. `#CRED_a7f9b2`). Deriving the token by
//! hashing rather than by a counter is what makes it *deterministic across
//! files and runs*: the same API key embedded in two different files, or in
//! the same file re-parsed tomorrow, always yields the exact same token, so
//! CACHE-202's invalidation stays stable and a re-parse of an unchanged file
//! still reports zero changed subtrees.
//!
//! The token is short by design (it has to survive being read by humans and
//! by an LLM), so it is **not** a confidentiality mechanism on its own: it is
//! an opaque, stable handle whose reverse mapping lives only in the local
//! encrypted vault ([`crate::vault`]).
//!
//! # Replacement granularity
//!
//! Only the credential itself is replaced, never the syntax around it:
//! `api_key = "AKIA..."` becomes `api_key = "#CRED_a7f9b2"`, keeping the
//! quotes, the assignment and therefore the AST shape intact. Replacing the
//! whole statement (as the pre-CACHE-203 preview stub did) would have
//! produced text that is a comment in Python and a syntax error nearly
//! everywhere else.
//!
//! # False positives vs. misses
//!
//! The detectors deliberately lean towards masking: a false positive is
//! recoverable (the vault restores the exact plaintext byte-for-byte when
//! DECODER-500 writes native code back out), whereas a miss is an
//! irreversible leak. The one class of false positive that is pure noise --
//! obvious placeholders such as `password = "changeme"`, `${DB_PASSWORD}`,
//! `<your-api-key>`, `xxxxxxxx` -- is filtered out explicitly, because
//! masking those buys no privacy and costs the engine real context.

use crate::Redaction;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

use regex::Regex;

/// Prefix of every structural credential mask.
pub const MASK_PREFIX: &str = "#CRED_";

/// Hex characters of digest carried by a mask token, per the documented
/// `#CRED_a7f9b2` shape.
pub const DEFAULT_MASK_HEX_LEN: usize = 6;

/// Domain separator, so a mask digest can never collide with a node hash
/// digest computed over the same bytes.
const MASK_DOMAIN: &[u8] = b"symbotree/mask/cred/v1";

/// Minimum length of an assigned literal before it is considered a
/// credential; anything shorter is noise (`db = "x"`, `token = "a"`).
const MIN_ASSIGNED_SECRET_LEN: usize = 8;

/// What kind of credential a detector matched. Reported alongside the mask
/// so the engine still learns *that* a database URL or an AWS key lived
/// here, without learning which one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretKind {
    /// A mask token that was already present in the input.
    AlreadyMasked,
    /// PEM-encoded private key block.
    PrivateKeyBlock,
    /// `postgres://user:pass@host/db`-style URI, including the internal
    /// host/database/schema names it embeds.
    DbConnectionUri,
    /// ADO.NET/ODBC/libpq keyword connection string
    /// (`Server=...;Database=...;Password=...`).
    DbConnectionKeyValue,
    /// AWS access key id (`AKIA...`, `ASIA...`, ...).
    AwsAccessKeyId,
    /// Vendor-prefixed API token (`sk-`, `gh*_`, `xox*-`, `AIza`, ...).
    ProviderToken,
    /// `Authorization: Bearer <token>`.
    BearerToken,
    /// A literal assigned to an identifier whose name marks it as secret
    /// (`api_key`, `password`, `client_secret`, ...).
    CredentialAssignment,
}

impl SecretKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AlreadyMasked => "already_masked",
            Self::PrivateKeyBlock => "private_key_block",
            Self::DbConnectionUri => "db_connection_uri",
            Self::DbConnectionKeyValue => "db_connection_key_value",
            Self::AwsAccessKeyId => "aws_access_key_id",
            Self::ProviderToken => "provider_token",
            Self::BearerToken => "bearer_token",
            Self::CredentialAssignment => "credential_assignment",
        }
    }
}

/// The deterministic mask for `secret`, e.g. `#CRED_a7f9b2`.
pub fn mask_token(secret: &str) -> String {
    mask_token_with_len(secret, DEFAULT_MASK_HEX_LEN)
}

/// [`mask_token`] with an explicit digest length, used by
/// [`crate::vault::SecretVault`] to widen a token when two distinct secrets
/// would otherwise share one.
pub fn mask_token_with_len(secret: &str, hex_len: usize) -> String {
    let hex_len = hex_len.clamp(2, 64);
    let mut hasher = Sha256::new();
    hasher.update(MASK_DOMAIN);
    hasher.update([0u8]);
    hasher.update(secret.as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("{MASK_PREFIX}{}", &digest[..hex_len])
}

/// True when `text` is exactly a mask token.
pub fn is_mask_token(text: &str) -> bool {
    text.strip_prefix(MASK_PREFIX).is_some_and(|hex| {
        (2..=64).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// Every mask token occurring in `text`, in order of appearance.
pub fn find_mask_tokens(text: &str) -> Vec<String> {
    mask_token_regex()
        .find_iter(text)
        .map(|m| m.as_str().to_string())
        .collect()
}

/// A credential located in a source buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretMatch {
    pub kind: SecretKind,
    /// Byte span of the credential itself (not of the surrounding
    /// assignment) in the scanned buffer.
    pub start_byte: usize,
    pub end_byte: usize,
    /// The plaintext. Never serialize this.
    pub secret: String,
}

/// A secret discovered while masking, paired with the token that replaced
/// it. Deliberately not [`Serialize`]: the only legitimate consumer is
/// [`crate::vault::SecretVault`], which encrypts it at rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredSecret {
    pub mask: String,
    pub kind: SecretKind,
    pub plaintext: String,
}

/// The outcome of masking a buffer.
///
/// [`MaskedSource::text`] and [`MaskedSource::redactions`] are safe to hand
/// downstream; the plaintexts are reachable only through the explicit
/// [`MaskedSource::discovered_secrets`] accessor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskedSource {
    /// The buffer with every detected credential replaced by its mask.
    pub text: String,
    /// One entry per mask present in [`MaskedSource::text`], with spans in
    /// *masked* coordinates. Carries no plaintext.
    pub redactions: Vec<Redaction>,
    secrets: Vec<DiscoveredSecret>,
}

impl MaskedSource {
    /// A buffer that needed no masking (also used when masking is disabled).
    pub fn passthrough(source: &str) -> Self {
        Self {
            text: source.to_string(),
            redactions: Vec::new(),
            secrets: Vec::new(),
        }
    }

    /// Secrets replaced during *this* masking pass, i.e. excluding tokens
    /// that were already masked in the input.
    pub fn discovered_secrets(&self) -> &[DiscoveredSecret] {
        &self.secrets
    }

    /// Whether anything was replaced.
    pub fn is_masked(&self) -> bool {
        !self.secrets.is_empty()
    }
}

/// Detection policy applied at the parser boundary.
///
/// Masking is on by default and there is intentionally no ambient
/// environment switch to turn it off: a zero-trust boundary that can be
/// disabled by an inherited variable is not a boundary. Callers that
/// genuinely need raw text (the masking tests themselves) opt out
/// explicitly with [`MaskPolicy::disabled`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaskPolicy {
    enabled: bool,
}

impl Default for MaskPolicy {
    fn default() -> Self {
        Self::enabled()
    }
}

impl MaskPolicy {
    pub const fn enabled() -> Self {
        Self { enabled: true }
    }

    pub const fn disabled() -> Self {
        Self { enabled: false }
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Mask `source` under this policy.
    pub fn apply(&self, source: &str) -> MaskedSource {
        if self.enabled {
            mask_source(source)
        } else {
            MaskedSource::passthrough(source)
        }
    }
}

/// A credential shape that survived masking -- i.e. a leak.
///
/// Reports *where* and *what kind*, plus the mask the value should have
/// been replaced by, and never the value itself, so audit reports are
/// themselves safe to emit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditFinding {
    pub kind: SecretKind,
    pub start_byte: usize,
    pub end_byte: usize,
    /// The mask this value would have been replaced by.
    pub expected_mask: String,
}

/// Scan an outbound payload (masked source, serialized AST, CLI JSON, ...)
/// for credential shapes that are still in plaintext.
///
/// This is the leak gate the CLI's `mask --audit` and the orchestrator's
/// leak-audit node assert on: masking is only trustworthy if re-running
/// detection over what is about to leave the process finds nothing.
pub fn audit_payload(text: &str) -> Vec<AuditFinding> {
    scan(text)
        .into_iter()
        .filter(|m| m.kind != SecretKind::AlreadyMasked)
        .map(|m| AuditFinding {
            kind: m.kind,
            start_byte: m.start_byte,
            end_byte: m.end_byte,
            expected_mask: mask_token(&m.secret),
        })
        .collect()
}

/// Locate every credential in `source`.
///
/// Overlapping detector hits are resolved to a single non-overlapping,
/// left-to-right cover: the longest span wins, and on an exact tie the more
/// specific detector wins (so an already-present mask is never re-masked,
/// and a connection URI inside `db_url = "..."` is reported as a URI).
pub fn scan(source: &str) -> Vec<SecretMatch> {
    let mut hits: Vec<(u8, SecretMatch)> = Vec::new();
    for rule in rules() {
        for caps in rule.regex.captures_iter(source) {
            let Some(m) = caps.get(rule.group) else {
                continue;
            };
            if !(rule.validate)(m.as_str()) {
                continue;
            }
            hits.push((
                rule.priority,
                SecretMatch {
                    kind: rule.kind,
                    start_byte: m.start(),
                    end_byte: m.end(),
                    secret: m.as_str().to_string(),
                },
            ));
        }
    }

    hits.sort_by(|(a_priority, a), (b_priority, b)| {
        a.start_byte
            .cmp(&b.start_byte)
            .then_with(|| (b.end_byte - b.start_byte).cmp(&(a.end_byte - a.start_byte)))
            .then_with(|| a_priority.cmp(b_priority))
    });

    let mut kept: Vec<SecretMatch> = Vec::new();
    let mut cursor = 0usize;
    for (_, hit) in hits {
        if hit.start_byte >= cursor {
            cursor = hit.end_byte;
            kept.push(hit);
        }
    }
    kept
}

/// Replace every credential in `source` with its deterministic mask.
pub fn mask_source(source: &str) -> MaskedSource {
    mask_source_with(source, &mut |secret, _kind| mask_token(secret))
}

/// [`mask_source`] with a caller-supplied token assignment.
///
/// The resolver exists so a vault can widen a token when two distinct
/// secrets collide on the default 24-bit digest prefix; it must stay a pure
/// function of the secret for masking to remain deterministic.
pub fn mask_source_with(
    source: &str,
    resolve: &mut dyn FnMut(&str, SecretKind) -> String,
) -> MaskedSource {
    let matches = scan(source);
    if matches.is_empty() {
        return MaskedSource::passthrough(source);
    }

    let mut text = String::with_capacity(source.len());
    let mut redactions = Vec::with_capacity(matches.len());
    let mut secrets = Vec::new();
    let mut copied = 0usize;

    for hit in matches {
        text.push_str(&source[copied..hit.start_byte]);
        copied = hit.end_byte;

        let start_byte = text.len();
        let (mask, kind) = if hit.kind == SecretKind::AlreadyMasked {
            text.push_str(&hit.secret);
            (hit.secret.clone(), SecretKind::AlreadyMasked)
        } else {
            let mask = resolve(&hit.secret, hit.kind);
            text.push_str(&mask);
            secrets.push(DiscoveredSecret {
                mask: mask.clone(),
                kind: hit.kind,
                plaintext: hit.secret,
            });
            (mask, hit.kind)
        };

        redactions.push(Redaction {
            mask,
            kind: kind.as_str().to_string(),
            start_byte,
            end_byte: text.len(),
            node_id: None,
        });
    }
    text.push_str(&source[copied..]);

    MaskedSource {
        text,
        redactions,
        secrets,
    }
}

struct Rule {
    kind: SecretKind,
    /// Tie-breaker for detectors matching the exact same span; lower is
    /// more specific.
    priority: u8,
    regex: Regex,
    /// Capture group holding the credential (0 = the whole match).
    group: usize,
    validate: fn(&str) -> bool,
}

fn mask_token_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"#CRED_[0-9a-f]{2,64}").expect("valid mask token regex"))
}

fn rules() -> &'static [Rule] {
    static RULES: OnceLock<Vec<Rule>> = OnceLock::new();
    RULES.get_or_init(build_rules)
}

fn always(_: &str) -> bool {
    true
}

fn build_rules() -> Vec<Rule> {
    let rule = |kind: SecretKind, priority: u8, pattern: &str, group: usize, validate| Rule {
        kind,
        priority,
        regex: Regex::new(pattern)
            .unwrap_or_else(|e| panic!("invalid detector regex for {}: {e}", kind.as_str())),
        group,
        validate,
    };

    vec![
        rule(
            SecretKind::AlreadyMasked,
            0,
            r"#CRED_[0-9a-f]{2,64}",
            0,
            always,
        ),
        rule(
            SecretKind::PrivateKeyBlock,
            1,
            r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
            0,
            always,
        ),
        // Database URIs. The scheme list is explicit so `https://` links and
        // package URLs are never touched; the credentials, the internal host
        // and the database/schema name are all masked as one unit.
        rule(
            SecretKind::DbConnectionUri,
            2,
            r#"(?i)\b(?:postgresql|postgres|mysqlx?|mariadb|mongodb\+srv|mongodb|rediss|redis|amqps|amqp|mssql|sqlserver|oracle|clickhouse|cockroachdb|snowflake|cassandra|jdbc:[a-z0-9]+)://[^\s'"`<>\\)\]}]+"#,
            0,
            always,
        ),
        // ADO.NET / ODBC keyword connection strings.
        rule(
            SecretKind::DbConnectionKeyValue,
            3,
            r#"(?i)(?:[A-Za-z][A-Za-z0-9 _.]{0,28}=[^;"'\n]{0,200};\s*){1,10}(?:[A-Za-z][A-Za-z0-9 _.]{0,28}=[^;"'\n]{0,200};?)"#,
            0,
            is_semicolon_connection_string,
        ),
        // libpq / psql keyword strings (`host=... dbname=... password=...`).
        rule(
            SecretKind::DbConnectionKeyValue,
            3,
            r#"(?i)\b(?:host|hostaddr|port|dbname|database|user|uid|password|sslmode|application_name)=[^\s;"'\n]+(?:\s+(?:host|hostaddr|port|dbname|database|user|uid|password|sslmode|application_name)=[^\s;"'\n]+){1,10}"#,
            0,
            is_libpq_connection_string,
        ),
        rule(
            SecretKind::AwsAccessKeyId,
            4,
            r"\b(?:A3T[A-Z0-9]|AKIA|ASIA|AGPA|AIDA|AROA|AIPA|ANPA|ANVA|ABIA)[A-Z0-9]{16}\b",
            0,
            always,
        ),
        rule(
            SecretKind::ProviderToken,
            5,
            r"\b(?:sk-[A-Za-z0-9_-]{16,}|rk-[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|glpat-[A-Za-z0-9_-]{16,}|xox[baprse]-[A-Za-z0-9-]{12,}|AIza[0-9A-Za-z_-]{35}|npm_[A-Za-z0-9]{30,})",
            0,
            always,
        ),
        rule(
            SecretKind::BearerToken,
            6,
            r"(?i)\bbearer\s+([A-Za-z0-9._~+/=-]{20,})",
            1,
            is_plausible_secret_value,
        ),
        // An identifier whose *name* marks it secret, assigned a literal.
        // The name pattern allows prefixes/suffixes (`aws_secret_access_key`,
        // `DB_PASSWORD`, `self.api_key`) which a `\bsecret\b`-style match
        // would miss, since `_` is a word character. Quote styles need two
        // rules because `regex` has no backreferences to pair them with.
        rule(
            SecretKind::CredentialAssignment,
            7,
            &format!("{CREDENTIAL_NAME}{ASSIGNMENT}\"([^\"\\n]+)\""),
            1,
            is_plausible_secret_value,
        ),
        rule(
            SecretKind::CredentialAssignment,
            7,
            &format!("{CREDENTIAL_NAME}{ASSIGNMENT}'([^'\\n]+)'"),
            1,
            is_plausible_secret_value,
        ),
    ]
}

/// An identifier (optionally qualified or subscripted) whose name marks its
/// value as a credential.
const CREDENTIAL_NAME: &str = r#"(?i)[A-Za-z0-9_.$\[\]"'-]{0,60}?(?:api[_-]?key|apikey|secret|token|passwd|password|pwd|credential|access[_-]?key|private[_-]?key|conn(?:ection)?[_-]?str(?:ing)?|dsn)[A-Za-z0-9_.$\[\]"'-]{0,40}"#;

/// The assignment/binding operators the credential detectors accept, covering
/// `=`, `:=`, `=>` and mapping-style `:`.
const ASSIGNMENT: &str = r"\s*(?::|=>|:=|=)\s*";

/// Reject values that carry no secret worth protecting: placeholders,
/// environment-variable references, template holes and repeated filler.
/// Masking those would cost the engine real context for zero privacy gain.
fn is_plausible_secret_value(value: &str) -> bool {
    if value.len() < MIN_ASSIGNED_SECRET_LEN || value.starts_with(MASK_PREFIX) {
        return false;
    }
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();

    // `${VAR}`, `$VAR`, `{{ var }}`, `{var}`, `<your-key>`, `%(key)s`.
    let interpolated = (trimmed.starts_with('$')
        || trimmed.starts_with('<')
        || trimmed.starts_with("{{")
        || trimmed.starts_with('%')
        || (trimmed.starts_with('{') && trimmed.ends_with('}')))
        && !lower.contains("://");
    if interpolated {
        return false;
    }

    // Filler such as `xxxxxxxx`, `********`, `--------`.
    let mut chars = trimmed.chars();
    if let Some(first) = chars.next() {
        if "xX*.-_0".contains(first) && chars.all(|c| c == first) {
            return false;
        }
    }

    const PLACEHOLDERS: [&str; 16] = [
        "changeme",
        "change_me",
        "change-me",
        "password",
        "secret",
        "token",
        "example",
        "placeholder",
        "dummy",
        "redacted",
        "unset",
        "none",
        "null",
        "nil",
        "todo",
        "tbd",
    ];
    if PLACEHOLDERS.contains(&lower.as_str()) {
        return false;
    }
    !(lower.starts_with("your-")
        || lower.starts_with("your_")
        || lower.starts_with("insert-")
        || lower.starts_with("insert_")
        || lower.starts_with("replace-")
        || lower.starts_with("replace_"))
}

/// Keys present in a `key=value;key=value` run, lowercased and trimmed.
fn keyword_keys(candidate: &str, separator: char) -> Vec<String> {
    candidate
        .split(separator)
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, _)| key.trim().to_ascii_lowercase())
        .collect()
}

fn has_secret_and_locator(keys: &[String]) -> bool {
    const SECRET_KEYS: [&str; 4] = ["password", "pwd", "secret", "private key"];
    const LOCATOR_KEYS: [&str; 10] = [
        "server",
        "data source",
        "host",
        "hostaddr",
        "database",
        "dbname",
        "initial catalog",
        "uid",
        "user id",
        "user",
    ];
    keys.iter()
        .any(|key| SECRET_KEYS.iter().any(|needle| key.contains(needle)))
        && keys
            .iter()
            .any(|key| LOCATOR_KEYS.iter().any(|needle| key == needle))
}

/// A `;`-separated keyword connection string only counts when it names both
/// a credential and something to connect to; otherwise any `a=1; b=2` run
/// (C-style code, CSS, shell) would match.
fn is_semicolon_connection_string(candidate: &str) -> bool {
    has_secret_and_locator(&keyword_keys(candidate, ';'))
}

fn is_libpq_connection_string(candidate: &str) -> bool {
    has_secret_and_locator(&keyword_keys(candidate, ' '))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AWS's own documentation example key: syntactically a real access key
    /// id, semantically inert.
    const AWS_KEY: &str = "AKIAIOSFODNN7EXAMPLE";

    fn kinds(source: &str) -> Vec<SecretKind> {
        scan(source).into_iter().map(|m| m.kind).collect()
    }

    #[test]
    fn mask_tokens_have_the_documented_shape() {
        let token = mask_token(AWS_KEY);
        assert!(token.starts_with("#CRED_"), "{token}");
        assert_eq!(token.len(), MASK_PREFIX.len() + DEFAULT_MASK_HEX_LEN);
        assert!(is_mask_token(&token));
        assert!(token[MASK_PREFIX.len()..]
            .bytes()
            .all(|b| b.is_ascii_hexdigit()));
    }

    #[test]
    fn the_same_secret_masks_identically_in_two_different_files() {
        let file_a = format!("aws_access_key_id = \"{AWS_KEY}\"\n");
        let file_b = format!("def connect():\n    key = \"{AWS_KEY}\"\n    return key\n");

        let a = mask_source(&file_a);
        let b = mask_source(&file_b);
        assert_eq!(a.redactions[0].mask, b.redactions[0].mask);
        assert_eq!(a.redactions[0].mask, mask_token(AWS_KEY));
        assert!(!a.text.contains(AWS_KEY));
        assert!(!b.text.contains(AWS_KEY));
    }

    #[test]
    fn distinct_secrets_get_distinct_masks() {
        let first = mask_token("AKIAIOSFODNN7EXAMPLE");
        let second = mask_token("AKIAIOSFODNN7EXAMPLF");
        assert_ne!(first, second);
    }

    #[test]
    fn masking_is_idempotent() {
        let source = format!("api_key = \"{AWS_KEY}\"\nurl = \"postgres://u:p@db.internal/app\"\n");
        let once = mask_source(&source);
        let twice = mask_source(&once.text);
        assert_eq!(once.text, twice.text);
        assert!(twice.discovered_secrets().is_empty());
        assert_eq!(
            once.redactions.len(),
            twice.redactions.len(),
            "an already-masked buffer still reports its masks"
        );
        assert!(twice
            .redactions
            .iter()
            .all(|r| r.kind == SecretKind::AlreadyMasked.as_str()));
    }

    #[test]
    fn only_the_literal_is_replaced_so_syntax_survives() {
        let masked = mask_source(&format!("api_key = \"{AWS_KEY}\"\n")).text;
        assert!(masked.starts_with("api_key = \""), "{masked}");
        assert!(masked.trim_end().ends_with('"'), "{masked}");
        assert!(masked.contains(MASK_PREFIX));
    }

    #[test]
    fn detects_aws_keys_connection_strings_and_assignments() {
        assert_eq!(
            kinds(&format!("x = {AWS_KEY}")),
            vec![SecretKind::AwsAccessKeyId]
        );
        assert_eq!(
            kinds(r#"DSN = "postgresql://svc:hunter2@db.internal:5432/payments""#),
            vec![SecretKind::DbConnectionUri]
        );
        assert_eq!(
            kinds(
                r#"conn = "Server=sql.internal;Initial Catalog=Ledger;User Id=svc;Password=s3cr3tpw;""#
            ),
            vec![SecretKind::DbConnectionKeyValue]
        );
        assert_eq!(
            kinds("dsn = \"host=db.internal port=5432 dbname=ledger user=svc password=s3cr3tpw\""),
            vec![SecretKind::DbConnectionKeyValue]
        );
        assert_eq!(
            kinds(r#"client_secret = "9f8b7c6d5e4f3a2b1c0d9e8f""#),
            vec![SecretKind::CredentialAssignment]
        );
        assert_eq!(
            kinds("headers = {\"Authorization\": \"Bearer eyJhbGciOiJIUzI1NiJ9.payloadpayload\"}"),
            vec![SecretKind::BearerToken]
        );
        assert_eq!(
            kinds("-----BEGIN RSA PRIVATE KEY-----\nMIIBOgIBAAJBAK\n-----END RSA PRIVATE KEY-----"),
            vec![SecretKind::PrivateKeyBlock]
        );
    }

    #[test]
    fn nested_identifiers_still_match_the_secret_name() {
        // `\bsecret\b` would miss all of these, because `_` is a word char.
        for source in [
            r#"aws_secret_access_key = "wJalrXUtnFEMIK7MDENGbPxRfiCYEXAMPLEKEY""#,
            r#"self.api_key = "9f8b7c6d5e4f3a2b1c0d9e8f""#,
            r#"DB_PASSWORD: "s3cr3t-p4ssw0rd-value""#,
            r#"config["service_token"] = "9f8b7c6d5e4f3a2b1c0d9e8f""#,
        ] {
            assert!(!kinds(source).is_empty(), "no detector fired for: {source}");
        }
    }

    #[test]
    fn placeholders_and_env_references_are_not_masked() {
        for source in [
            r#"password = "changeme""#,
            r#"api_key = "${OPENAI_API_KEY}""#,
            r#"token = "<your-token-here>""#,
            r#"secret = "xxxxxxxxxxxx""#,
            r#"password = "{{ vault_password }}""#,
            r#"api_key = "your-api-key""#,
            r#"token = "abc""#,
        ] {
            assert!(
                scan(source).is_empty(),
                "false positive on placeholder: {source}"
            );
        }
    }

    #[test]
    fn unrelated_urls_and_key_value_runs_are_not_masked() {
        for source in [
            "url = \"https://github.com/RiboRabbit/symbotree.git\"",
            "for (int i = 0; i < n; i++) { total += i; }",
            "style = \"margin=0; padding=0; border=none\"",
            "let a = 1; let b = 2;",
        ] {
            assert!(scan(source).is_empty(), "false positive: {source}");
        }
    }

    #[test]
    fn a_longer_assignment_value_wins_over_an_embedded_key() {
        // The AWS pattern matches a prefix of the value; masking only that
        // prefix would leave the rest of the credential in plaintext.
        let source = format!(r#"password = "{AWS_KEY}TRAILINGSECRET""#);
        let masked = mask_source(&source);
        assert_eq!(masked.redactions.len(), 1);
        assert!(!masked.text.contains(AWS_KEY));
        assert!(!masked.text.contains("TRAILINGSECRET"));
    }

    #[test]
    fn audit_reports_plaintext_and_clears_after_masking() {
        let source = format!("api_key = \"{AWS_KEY}\"\ndsn = \"postgres://u:p@db.internal/app\"\n");
        let findings = audit_payload(&source);
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert!(findings
            .iter()
            .all(|f| f.expected_mask.starts_with(MASK_PREFIX)));

        let masked = mask_source(&source);
        assert!(audit_payload(&masked.text).is_empty());
    }

    #[test]
    fn redaction_spans_point_at_the_masks_in_the_masked_text() {
        let source = format!("a = \"{AWS_KEY}\"\nb = \"postgres://u:p@db.internal/app\"\n");
        let masked = mask_source(&source);
        assert_eq!(masked.redactions.len(), 2);
        for redaction in &masked.redactions {
            assert_eq!(
                &masked.text[redaction.start_byte..redaction.end_byte],
                redaction.mask
            );
        }
        assert_eq!(find_mask_tokens(&masked.text).len(), 2);
    }

    #[test]
    fn a_disabled_policy_passes_source_through_untouched() {
        let source = format!("api_key = \"{AWS_KEY}\"");
        let masked = MaskPolicy::disabled().apply(&source);
        assert_eq!(masked.text, source);
        assert!(masked.redactions.is_empty());
        assert!(MaskPolicy::default().is_enabled());
    }

    #[test]
    fn a_custom_resolver_can_widen_tokens() {
        let source = format!("api_key = \"{AWS_KEY}\"");
        let masked = mask_source_with(&source, &mut |secret, _| mask_token_with_len(secret, 12));
        let token = &masked.redactions[0].mask;
        assert_eq!(token.len(), MASK_PREFIX.len() + 12);
        assert!(token.starts_with(&mask_token(AWS_KEY)));
    }
}
