//! AGENT-3703 integration: playbook DAG expansion + J harness under LOAD=0.
//!
//! Asserts known-symbol Γ≥6, suite-median Γ≥2.0, land-skip=1.0, heavy-roam
//! outlier does not flip median, mcp_tools_new=0, maturity pin unchanged.

#![cfg(test)]

use std::path::PathBuf;
use std::sync::Mutex;
use symbotree_daemon::agent_tool_paths::{
    gamma, harness_optimal_beats_naive, optimal_cost, suite_median_gamma,
    suite_median_gamma_without_heavy_roam, Job, HEAVY_ROAM_T, MIN_KNOWN_SYMBOL_GAMMA,
    MIN_SUITE_MEDIAN_GAMMA,
};
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{
    ci_gate_report, compile_mission, run_scripted_eval, MissionGoal, MATURITY_SHA256_PIN,
    MAX_PLAYBOOKS, MISSION_TICKET, UNLOCK_ENV,
};
use symbotree_daemon::world_commit::MATURITY_SHA256_PIN as WORLD_MATURITY_PIN;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn agent_3703_playbook_dag_and_harness_gates() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    let load = std::env::var("LOAD").unwrap_or_else(|_| "0".into());
    assert_eq!(load, "0", "integration under LOAD=0");

    assert_eq!(MISSION_TICKET, "AGENT-3703");
    assert_eq!(MATURITY_SHA256_PIN, WORLD_MATURITY_PIN);
    let maturity_before =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_before.is_empty() {
        assert_eq!(maturity_before, MATURITY_SHA256_PIN);
    }

    let names: Vec<_> = mcp_tools().into_iter().map(|t| t.name).collect();
    assert!(!names.iter().any(|n| n == "mission"));
    assert_eq!(names.len(), 17);

    // Golden: known-symbol never lands; J=220.
    let golden = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    });
    assert!(golden.ok);
    assert!(!golden.land_emitted);
    assert_eq!(golden.next_calls[0].tool, "query_ast_node");
    assert_eq!(
        golden.next_calls[1]
            .arguments
            .get("mode")
            .and_then(|m| m.as_str()),
        Some("edit")
    );
    assert_eq!(golden.j_estimate, Some(220.0));
    assert_eq!(golden.mcp_tools_new, 0);

    // Loc-only initiation shape.
    let loc = compile_mission(&MissionGoal {
        goal: "locate symbol allowlist.rs::from_names".into(),
        ..Default::default()
    });
    assert!(loc.ok);
    assert_eq!(loc.playbook_id, Some("locate_known_symbol"));
    assert!(!loc.land_emitted);
    assert_eq!(loc.next_calls.len(), 1);
    assert_eq!(loc.next_calls[0].tool, "query_ast_node");

    // SAST / Heal / Resume shapes.
    let sast = compile_mission(&MissionGoal {
        goal: "run sast scan on known file".into(),
        path: Some("samples/intent/raw_sql.c".into()),
        ..Default::default()
    });
    assert_eq!(sast.playbook_id, Some("sast_known_file"));
    assert!(!sast.land_emitted);

    let heal = compile_mission(&MissionGoal {
        goal: "drain heal queue".into(),
        ..Default::default()
    });
    assert_eq!(heal.playbook_id, Some("heal_queue_drain"));

    let resume = compile_mission(&MissionGoal {
        goal: "resume null-delta evolve since H(S)".into(),
        ..Default::default()
    });
    assert_eq!(resume.playbook_id, Some("resume_null_delta"));
    assert_eq!(
        resume.next_calls[0]
            .arguments
            .get("mode")
            .and_then(|m| m.as_str()),
        Some("evolve")
    );
    assert!(!resume.land_emitted);

    // Mut/New: greenfield_inject Full (3705); mutate_via_template Full (3715 Fluency).
    let gf = compile_mission(&MissionGoal {
        goal: "create new module under sandbox".into(),
        force_playbook: Some("greenfield_inject".into()),
        ..Default::default()
    });
    assert!(gf.ok, "{gf:?}");
    assert_eq!(gf.playbook_id, Some("greenfield_inject"));
    assert_eq!(gf.playbook_maturity, "full");
    assert!(
        gf.next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"),
        "greenfield next_calls must include execute_ast_surgery: {:?}",
        gf.next_calls
    );
    assert!(!gf.land_emitted);

    let mut_pb = compile_mission(&MissionGoal {
        goal: "x".into(),
        force_playbook: Some("mutate_via_template".into()),
        ..Default::default()
    });
    assert!(mut_pb.ok, "{mut_pb:?}");
    assert_eq!(mut_pb.playbook_id, Some("mutate_via_template"));
    assert_eq!(mut_pb.playbook_maturity, "full");
    assert_eq!(mut_pb.j_estimate, Some(270.0));
    assert!(
        mut_pb
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"),
        "mutate_via_template next_calls must include execute_ast_surgery: {:?}",
        mut_pb.next_calls
    );
    assert!(!mut_pb.land_emitted);

    let eval = run_scripted_eval();
    assert!(eval.gate_pass, "{eval:?}");
    assert_eq!(eval.land_skip_rate, 1.0);

    let harness = harness_optimal_beats_naive();
    assert_eq!(harness["ok"], true, "{harness}");
    assert!(harness["known_symbol"]["gamma"].as_f64().unwrap() >= MIN_KNOWN_SYMBOL_GAMMA);
    assert!(suite_median_gamma() >= MIN_SUITE_MEDIAN_GAMMA);
    assert!(suite_median_gamma_without_heavy_roam() >= MIN_SUITE_MEDIAN_GAMMA);
    assert!(gamma(Job::HeavyRoamExplore) < 2.0);
    assert_eq!(HEAVY_ROAM_T, 853.0);
    assert_eq!(optimal_cost(Job::LocateEditKnownSymbol).j(), 220.0);

    let root = workspace_root();
    let report = ci_gate_report(&root);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["mcp_tools_new"], 0);
    assert_eq!(report["harness_optimal_beats_naive"]["ok"], true);
    assert!(report["playbook_count"].as_u64().unwrap() <= MAX_PLAYBOOKS as u64);
    assert!(report["playbook_count"].as_u64().unwrap() >= 14);

    let maturity_after =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_before.is_empty() {
        assert_eq!(maturity_after, maturity_before);
    }
}
