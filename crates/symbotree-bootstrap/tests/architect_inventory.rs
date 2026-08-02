//! AUTONOMY-1503 DoD: architect inventory covers every first-party crate;
//! findings link to path / H_node; missing-crate detection fails the ticket.

use std::path::PathBuf;

use symbotree_bootstrap::{
    assert_architect_inventory_dod, build_architect_inventory, detect_missing_crates,
    fixture_subset_paths, ArchitectInventoryOptions, REQUIRED_COMPONENTS,
};
use symbotree_cache::AstCache;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn inventory_covers_all_first_party_crates_with_h_node_links() {
    let root = workspace_root();
    let mut cache = AstCache::open_in_memory().expect("open in-memory cache");
    let inventory = build_architect_inventory(
        &root,
        &mut cache,
        &ArchitectInventoryOptions {
            threads: Some(2),
            ..ArchitectInventoryOptions::default()
        },
    )
    .expect("build_architect_inventory");

    assert_architect_inventory_dod(&inventory).expect("DoD");
    assert_eq!(inventory.components.len(), REQUIRED_COMPONENTS.len());
    assert!(inventory.missing_crates.is_empty());
    assert!(inventory.host_parse_files > 0);
    assert!(inventory.host_parse_mapped > 0);
    assert!(!inventory.fixture_subset.is_empty());

    for (component, crate_name) in REQUIRED_COMPONENTS {
        let slice = inventory
            .components
            .iter()
            .find(|c| c.component == *component)
            .unwrap_or_else(|| panic!("missing component {component}"));
        assert!(slice.present, "{component} must be present");
        assert_eq!(slice.crate_name, *crate_name);
        assert!(
            slice.entrypoint.is_some(),
            "{component} needs an entrypoint"
        );
        assert!(
            slice.root_h_node.is_some(),
            "{component} entrypoint must yield root H_node"
        );
        assert!(
            !slice.capabilities.is_empty(),
            "{component} capabilities empty"
        );
        assert!(!slice.hot_paths.is_empty(), "{component} hot_paths empty");
        assert!(!slice.footguns.is_empty(), "{component} footguns empty");
        assert!(
            !slice.error_prone_surfaces.is_empty(),
            "{component} error_prone empty"
        );
        assert!(
            !slice.optimization_candidates.is_empty(),
            "{component} optimization empty"
        );
    }

    // Stable JSON shape across two builds (same fixture subset → same counts).
    let mut cache2 = AstCache::open_in_memory().expect("open cache2");
    let again = build_architect_inventory(
        &root,
        &mut cache2,
        &ArchitectInventoryOptions {
            threads: Some(2),
            ..ArchitectInventoryOptions::default()
        },
    )
    .expect("second build");
    assert_eq!(inventory.components.len(), again.components.len());
    assert_eq!(inventory.findings.len(), again.findings.len());
    assert_eq!(inventory.fixture_subset, again.fixture_subset);
    let json1 = serde_json::to_string(&inventory.findings).unwrap();
    let json2 = serde_json::to_string(&again.findings).unwrap();
    assert_eq!(
        json1, json2,
        "fixture subset must produce stable inventory JSON"
    );
}

#[test]
fn missing_crate_detection_fails_ticket() {
    let tmp = tempfile::tempdir().unwrap();
    // Partial tree: only parser present → inventory must fail DoD.
    let parser = tmp.path().join("crates/symbotree-parser/src");
    std::fs::create_dir_all(&parser).unwrap();
    std::fs::write(parser.join("lib.rs"), "pub fn x() {}\n").unwrap();

    let missing = detect_missing_crates(tmp.path());
    assert_eq!(missing.len(), REQUIRED_COMPONENTS.len() - 1);

    let mut cache = AstCache::open_in_memory().unwrap();
    let inventory = build_architect_inventory(
        tmp.path(),
        &mut cache,
        &ArchitectInventoryOptions {
            threads: Some(1),
            ..ArchitectInventoryOptions::default()
        },
    )
    .expect("partial inventory still builds");
    assert!(!inventory.ok);
    assert!(!inventory.missing_crates.is_empty());
    assert!(assert_architect_inventory_dod(&inventory).is_err());
}

#[test]
fn fixture_subset_includes_crate_entrypoints() {
    let root = workspace_root();
    let subset = fixture_subset_paths(&root);
    assert!(subset
        .iter()
        .any(|p| p.ends_with("symbotree-parser/src/lib.rs")));
    assert!(subset
        .iter()
        .any(|p| p.ends_with("symbotree-cli/src/main.rs")));
    assert!(subset.iter().any(|p| p.contains("samples/")));
}
