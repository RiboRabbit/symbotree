//! AGENT-3711 — Offline mission Q / σ near-Ĵ tie-break gates.

#![cfg(test)]

use std::path::PathBuf;
use std::sync::Mutex;
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{compile_mission, MissionGoal, MATURITY_SHA256_PIN};
use symbotree_daemon::mission_q::{
    job_a_cannot_steal_via_tiebreak, load_pins_fail_closed, EPSILON_J, MATURITY_CONTENT_HASH_PIN,
    MISSION_Q_LOAD_FLAG, PLASTICITY_FLAG,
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
fn agent_3711_fail_closed_defaults_and_job_a_non_steal() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(MISSION_Q_LOAD_FLAG);
    std::env::remove_var(PLASTICITY_FLAG);
    std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");

    assert_eq!(EPSILON_J, 25.0);
    assert!(job_a_cannot_steal_via_tiebreak(280.0)); // greenfield
    assert!(job_a_cannot_steal_via_tiebreak(180.0)); // closed_loop gap 40
    assert!(job_a_cannot_steal_via_tiebreak(175.0)); // l5 gap 45
    assert!(!job_a_cannot_steal_via_tiebreak(230.0)); // inside band

    let pins = load_pins_fail_closed();
    assert_eq!(pins["fail_closed"], true);

    let names: Vec<_> = mcp_tools().into_iter().map(|t| t.name).collect();
    assert!(!names.iter().any(|n| n == "mission"));
    assert_eq!(names.len(), 17); // mcp_tools_new=0

    assert_eq!(MATURITY_SHA256_PIN, WORLD_MATURITY_PIN);
    let maturity_before =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_before.is_empty() {
        assert_eq!(maturity_before, MATURITY_SHA256_PIN);
    }

    let golden = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    });
    assert!(golden.ok);
    assert_eq!(golden.playbook_id, Some("locate_edit_known_symbol"));
    assert_eq!(golden.j_estimate, Some(220.0));
    assert!(!golden.q.q_tiebreak_applied);
    assert_eq!(golden.q.load_source, "fail_closed");
    assert_eq!(golden.q.maturity_pin_sha256, MATURITY_SHA256_PIN);
    assert_eq!(
        golden.q.maturity_pin_content_hash,
        MATURITY_CONTENT_HASH_PIN
    );
    assert_eq!(golden.mcp_tools_new, 0);

    // 3710 non-regress: l5 playbook still selectable by keyword; not Job A.
    let l5 = compile_mission(&MissionGoal {
        goal: "l5 promote human unlock".into(),
        ..Default::default()
    });
    assert!(l5.ok);
    assert_eq!(l5.playbook_id, Some("l5_promote_human"));
    assert_eq!(l5.j_estimate, Some(175.0));

    let maturity_after =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_after.is_empty() {
        assert_eq!(maturity_after, MATURITY_SHA256_PIN);
    }
    let _ = workspace_root();
}

#[test]
fn agent_3711_plasticity_armed_refuses_q_apply() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var(MISSION_Q_LOAD_FLAG, "1");
    std::env::set_var(PLASTICITY_FLAG, "1");
    let reply = compile_mission(&MissionGoal {
        goal: "verify on apply bundle".into(),
        ..Default::default()
    });
    assert!(reply.ok);
    assert!(!reply.q.q_tiebreak_applied);
    assert_eq!(reply.q.q_refuse_code, Some("mission_q_plasticity_refuse"));
    std::env::remove_var(MISSION_Q_LOAD_FLAG);
    std::env::remove_var(PLASTICITY_FLAG);
}
