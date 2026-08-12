//! AGENT-3713 — integration gate for task algebra suite F + Cov_T.

use std::path::PathBuf;
use symbotree_daemon::task_algebra_suite::{
    estimate_flakiness, published_f, published_f_json, run_suite, AtomClass, COV_T_MIN, FLAKE_REPEATS,
    FLAKE_SEED, F_MIN, TICKET,
};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn agent_3713_task_algebra_suite_gates() {
    let load = std::env::var("SYMBOTREE_SIGMA_WEIGHTS_LOAD").unwrap_or_else(|_| "0".into());
    assert_eq!(load, "0", "CI pin SYMBOTREE_SIGMA_WEIGHTS_LOAD=0");

    let f = published_f();
    assert!(f.len() >= F_MIN, "|F|={} < {}", f.len(), F_MIN);

    let mut primary = std::collections::BTreeMap::<&str, usize>::new();
    for a in AtomClass::ALL {
        primary.insert(a.as_str(), 0);
    }
    for g in &f {
        *primary.entry(g.atoms[0].as_str()).or_insert(0) += 1;
    }
    for a in AtomClass::ALL {
        assert!(
            primary.get(a.as_str()).copied().unwrap_or(0) > 0,
            "atom {} missing",
            a.as_str()
        );
    }

    let suite = run_suite();
    assert_eq!(suite["ticket"], TICKET);
    assert!(suite["cov_t"].as_f64().unwrap() >= COV_T_MIN);
    assert_eq!(suite["uncovered_count"].as_u64().unwrap(), 0);
    assert!(suite["quarantined_unlock_absent"].as_u64().unwrap() >= 1);
    assert!(suite["land_on_known_hard_fail_caught"].as_bool().unwrap());
    assert!(suite["harness_ok"].as_bool().unwrap());
    assert!(suite["gate_pass"].as_bool().unwrap());
    assert_eq!(suite["mcp_tools_new"].as_u64().unwrap(), 0);

    let flake = estimate_flakiness(FLAKE_REPEATS, FLAKE_SEED);
    assert!(flake["ok"].as_bool().unwrap(), "flakiness={}", flake);
    assert!(flake["f_hat"].as_f64().unwrap() <= 0.01);

    // Published artifact path must exist after this ticket (written in repo).
    let artifact = workspace_root().join(
        "docs/project-files/16-agent-fluency/AGENT-3713-task-algebra-suite.json",
    );
    assert!(
        artifact.is_file(),
        "missing published suite artifact {}",
        artifact.display()
    );
    let on_disk: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&artifact).expect("read artifact"))
            .expect("parse artifact");
    let live = published_f_json();
    assert_eq!(
        on_disk["goals"].as_array().map(|a| a.len()),
        live.as_array().map(|a| a.len()),
        "published artifact |F| drift"
    );
}
