//! CACHE-203 end-to-end: nothing a parse produces, and nothing the cache
//! persists, may contain a credential -- while the local encrypted vault
//! still restores the original text for DECODER-500.

use std::path::{Path, PathBuf};
use symbotree_cache::AstCache;
use symbotree_core::{
    mask_source, mask_token, Language, MaskPolicy, SecretKind, SecretVault, MASK_PREFIX,
};
use symbotree_parser::{parse_file, parse_masked_source, parse_source};

/// AWS's published example access key id; syntactically a real key id,
/// semantically inert.
const AWS_KEY: &str = "AKIAIOSFODNN7EXAMPLE";
const AWS_SECRET: &str = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";
const DB_URI: &str = "postgresql://ledger_svc:hunter2@db.internal:5432/payments";
const ADO_CONNECTION: &str =
    "Server=sql.internal;Initial Catalog=Ledger;User Id=ledger_svc;Password=P4ssw0rd-Ledger;";

/// Every plaintext embedded in the fixtures, including the fragments a
/// partial mask would leave behind.
const PLAINTEXTS: [&str; 8] = [
    AWS_KEY,
    AWS_SECRET,
    DB_URI,
    ADO_CONNECTION,
    "hunter2",
    "db.internal",
    "P4ssw0rd-Ledger",
    "sk-live-9f8b7c6d5e4f3a2b1c0d9e8f",
];

const TEST_KEY: [u8; 32] = [42u8; 32];

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn fixture(name: &str) -> String {
    workspace_root()
        .join("samples/secrets")
        .join(name)
        .to_str()
        .expect("utf-8 path")
        .to_string()
}

fn assert_scrubbed(label: &str, payload: &str) {
    for plaintext in PLAINTEXTS {
        assert!(
            !payload.contains(plaintext),
            "{label} leaked plaintext: {plaintext}"
        );
    }
}

fn database_bytes(path: &Path) -> Vec<u8> {
    // WAL pages count as part of the payload: a secret sitting in the
    // write-ahead log is just as leaked as one in the main database file.
    let mut bytes = std::fs::read(path).expect("read database");
    for suffix in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{suffix}", path.display()));
        if sidecar.exists() {
            bytes.extend(std::fs::read(sidecar).expect("read sidecar"));
        }
    }
    bytes
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// DoD: given a file with an AWS API key and a raw SQL connection string,
/// the outbound AST stream completely scrubs the plaintext.
#[test]
fn the_outbound_ast_stream_scrubs_aws_keys_and_connection_strings() {
    let parsed = parse_file(&fixture("payments_service.py")).unwrap();
    let payload = serde_json::to_string(&parsed).unwrap();

    assert_scrubbed("AST payload", &payload);
    assert!(payload.contains(MASK_PREFIX));
    assert_eq!(parsed.redactions.len(), 4, "{:?}", parsed.redactions);

    let kinds: Vec<&str> = parsed.redactions.iter().map(|r| r.kind.as_str()).collect();
    assert!(kinds.contains(&SecretKind::AwsAccessKeyId.as_str()));
    assert!(kinds.contains(&SecretKind::DbConnectionUri.as_str()));

    // The unmasked parse is what the guarantee is measured against: it does
    // contain the plaintext, so the assertions above are not vacuous.
    let source = std::fs::read_to_string(fixture("payments_service.py")).unwrap();
    let raw = parse_source_unmasked(&source);
    assert!(raw.contains(AWS_KEY));
}

fn parse_source_unmasked(source: &str) -> String {
    let parsed = symbotree_parser::parse_source_with(
        "payments_service.py",
        source,
        Language::Python,
        MaskPolicy::disabled(),
    )
    .unwrap();
    // Byte spans alone do not reveal text, so re-derive the leaf tokens the
    // way a hash preimage would.
    let mut out = String::new();
    collect_leaf_text(&parsed.root, source, &mut out);
    out
}

fn collect_leaf_text(node: &symbotree_core::AstNode, source: &str, out: &mut String) {
    if node.children.is_empty() {
        if let Some(text) = source.get(node.start_byte..node.end_byte) {
            out.push_str(text);
            out.push('\n');
        }
    }
    for child in &node.children {
        collect_leaf_text(child, source, out);
    }
}

/// DoD: the same API key embedded in two different files yields the exact
/// same `#CRED` mask.
#[test]
fn the_same_api_key_masks_identically_in_two_different_files() {
    let payments = parse_file(&fixture("payments_service.py")).unwrap();
    let ledger = parse_file(&fixture("ledger_client.py")).unwrap();

    let aws_mask = |parsed: &symbotree_core::ParseResult| {
        parsed
            .redactions
            .iter()
            .find(|r| r.kind == SecretKind::AwsAccessKeyId.as_str())
            .map(|r| r.mask.clone())
            .expect("aws key redaction")
    };

    assert_eq!(aws_mask(&payments), aws_mask(&ledger));
    assert_eq!(aws_mask(&payments), mask_token(AWS_KEY));
}

/// DoD: mock API keys embedded in Python strings end up in SQLite as
/// `#CRED_*` values, and the plaintext exists nowhere in the database
/// payload.
#[test]
fn sqlite_holds_masks_and_never_the_plaintext() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("cache.db");

    let payments = parse_file(&fixture("payments_service.py")).unwrap();
    let ledger = parse_file(&fixture("ledger_client.py")).unwrap();
    {
        let mut cache = AstCache::open(db_path.to_str().unwrap()).unwrap();
        cache.upsert_parse(&payments).unwrap();
        cache.upsert_parse(&ledger).unwrap();

        let redactions = cache.redactions(&payments.path).unwrap();
        assert_eq!(redactions.len(), 4);
        assert!(redactions.iter().all(|r| r.mask.starts_with(MASK_PREFIX)));
        assert!(redactions.iter().all(|r| r.node_id.is_some()));

        // Both files agree on the mask for the shared AWS key.
        let ledger_masks: Vec<String> = cache
            .redactions(&ledger.path)
            .unwrap()
            .into_iter()
            .map(|r| r.mask)
            .collect();
        assert!(ledger_masks.contains(&mask_token(AWS_KEY)));
        cache.validate_schema().unwrap();
    }

    let bytes = database_bytes(&db_path);
    for plaintext in PLAINTEXTS {
        assert!(
            !contains(&bytes, plaintext.as_bytes()),
            "database payload leaked {plaintext}"
        );
    }
    assert!(
        contains(&bytes, MASK_PREFIX.as_bytes()),
        "database payload should carry the #CRED masks"
    );
}

/// The CACHE-202 invariant CACHE-203 must not break: masking is
/// deterministic, so re-parsing an unchanged file still reports zero changed
/// subtrees.
#[test]
fn masking_leaves_the_differential_scan_invariant_intact() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let path = fixture("payments_service.py");

    let first = parse_file(&path).unwrap();
    cache.upsert_parse(&first).unwrap();

    let second = parse_file(&path).unwrap();
    let diff = cache.diff_parse(&second).unwrap();
    assert!(diff.is_unchanged(), "{diff:?}");
    assert!(cache.verify_merkle(&first.path).unwrap().is_consistent());

    // A formatting-only edit around the masked literal is still a cache hit.
    let source = std::fs::read_to_string(&path).unwrap();
    let reformatted = source.replace("AWS_ACCESS_KEY_ID = ", "AWS_ACCESS_KEY_ID  =  ");
    let reparsed = parse_source(&first.path, &reformatted, Language::Python).unwrap();
    assert!(cache.diff_parse(&reparsed).unwrap().is_unchanged());
}

/// DoD: the encrypted lookup table restores the original plaintext from a
/// mask, which is what lets DECODER-500 write native code back out.
#[test]
fn the_encrypted_vault_round_trips_a_mask_back_to_native_code() {
    let dir = tempfile::tempdir().unwrap();
    let vault_path = dir.path().join("secrets.vault");
    let source = std::fs::read_to_string(fixture("payments_service.py")).unwrap();

    let (masked_text, masks) = {
        let mut vault = SecretVault::open_with_key(&vault_path, TEST_KEY).unwrap();
        let masked = vault.mask_and_record(&source).unwrap();
        let masks: Vec<String> = masked.redactions.iter().map(|r| r.mask.clone()).collect();
        (masked.text, masks)
    };

    assert_scrubbed("masked source", &masked_text);
    let parsed = parse_masked_source(
        &fixture("payments_service.py"),
        mask_source(&masked_text),
        Language::Python,
    )
    .unwrap();
    assert_scrubbed("AST payload", &serde_json::to_string(&parsed).unwrap());

    // A fresh handle on the vault -- as DECODER-500 would open it in a later
    // process -- restores every mask, and the whole file byte for byte.
    let vault = SecretVault::open_with_key(&vault_path, TEST_KEY).unwrap();
    assert_eq!(
        vault.restore(&mask_token(AWS_KEY)).unwrap().as_deref(),
        Some(AWS_KEY)
    );
    for mask in &masks {
        assert!(vault.restore(mask).unwrap().is_some(), "{mask} unresolved");
    }
    assert_eq!(vault.unmask(&masked_text).unwrap(), source);
}

/// Placeholders are not credentials: a settings file full of `${VAR}` and
/// `changeme` must come through untouched.
#[test]
fn placeholder_only_sources_produce_no_redactions() {
    let parsed = parse_file(&fixture("clean_settings.py")).unwrap();
    assert!(parsed.redactions.is_empty(), "{:?}", parsed.redactions);
    assert!(!serde_json::to_string(&parsed)
        .unwrap()
        .contains(MASK_PREFIX));
}
