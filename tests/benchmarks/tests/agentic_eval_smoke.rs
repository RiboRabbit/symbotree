//! Workspace regression smoke for QA-1202 (full suite lives in the bench).

use symbotree_benchmarks::{load_manifest, run_scenario, SCENARIO_COUNT};

#[test]
fn manifest_loads_fifty_scenarios() {
    let manifest = load_manifest().expect("manifest");
    assert_eq!(manifest.scenarios.len(), SCENARIO_COUNT);
}

#[test]
fn smoke_one_scenario_per_language_and_category() {
    let manifest = load_manifest().expect("manifest");
    let picks = [
        "vuln-py-sql-01",
        "vuln-c-sql-01",
        "vuln-go-sql-01",
        "refactor-py-pandas-01",
    ];
    for id in picks {
        let scenario = manifest
            .scenarios
            .iter()
            .find(|s| s.id == id)
            .unwrap_or_else(|| panic!("missing scenario {id}"));
        let result = run_scenario(scenario).unwrap_or_else(|e| panic!("{id}: {e:#}"));
        assert!(
            !result.syntax_error,
            "{id} must have zero syntax errors: {}",
            result.detail
        );
        assert!(result.pass_at_1, "{id} Pass@1 failed: {}", result.detail);
    }
}
