//! AGENT-3722 Phase 3: lovability suite F15–F18 next to the 3703 harness.
//!
//! Scripted eval (no live agent). Select and |P| unchanged. mcp_tools_new=0.

#![cfg(test)]

use std::sync::Mutex;
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{
    run_lovability_eval, run_self_evolution_eval, LOVABILITY_MIN_RATE, MAX_PLAYBOOKS, UNLOCK_ENV,
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn agent_3722_lovability_suite_gates() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    let load = std::env::var("LOAD").unwrap_or_else(|_| "0".into());
    assert_eq!(load, "0", "integration under LOAD=0");

    let names: Vec<_> = mcp_tools().into_iter().map(|t| t.name).collect();
    assert!(!names.iter().any(|n| n == "mission"));
    assert_eq!(names.len(), 17);

    let report = run_lovability_eval();
    assert!(
        report.gate_pass,
        "F15={:.3} F16={:.3} F17={:.3} F18={:.3} fixtures={} |P|={}",
        report.f15_compile_first,
        report.f16_unmissable_next,
        report.f17_recovery_playbook,
        report.f18_cheap_first_stream,
        report.fixture_count,
        report.playbook_count
    );
    assert!(report.f15_compile_first >= LOVABILITY_MIN_RATE);
    assert!(report.f16_unmissable_next >= LOVABILITY_MIN_RATE);
    assert_eq!(report.f17_recovery_playbook, 1.0);
    assert!(report.f18_cheap_first_stream >= LOVABILITY_MIN_RATE);
    assert_eq!(report.mcp_tools_new, 0);
    assert!(report.playbook_count <= MAX_PLAYBOOKS);
    assert_eq!(report.playbook_count, 20);
    assert!(report.fixture_count >= 20);

    let evo = run_self_evolution_eval();
    assert!(
        evo.gate_pass,
        "self-evolution loop failed: design={} done={} pony={} surgery_first={} fresh={}",
        evo.design_council,
        evo.council_done,
        evo.implement_ponytail,
        evo.implement_surgery_first,
        evo.fresh_implement_without_council
    );
    assert!(evo.face_fingerprint_clean);
    assert!(evo.lexicon_design_ok);
    assert!(evo.lexicon_implement_ok);
    assert_eq!(evo.lexicon_file_count, 5);
    assert_eq!(evo.mcp_tools_new, 0);
}
