//! AGENT-3717 integration: Fluency continuation under LOAD=0.
//!
//! Bind query→edit, refuse same-payload retry, never land on known symbols.
//! mcp_tools_new=0. Does not register MCP `mission`.

#![cfg(test)]

use serde_json::json;
use std::sync::Mutex;
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{
    compile_mission, MissionGoal, ToolCall, CONTINUATION_J_HAT, MATURITY_SHA256_PIN,
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn agent_3717_continuation_gates() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let names: Vec<_> = mcp_tools().into_iter().map(|t| t.name).collect();
    assert!(!names.iter().any(|n| n == "mission"));
    assert_eq!(names.len(), 17);

    let bound = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        last_reply: Some(json!({
            "ok": true,
            "hash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "node_id": 42,
            "matches": [{
                "hash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "node_id": 42
            }]
        })),
        ..Default::default()
    });
    assert!(bound.ok, "{:?}", bound.refuse_code);
    assert!(bound.continued);
    assert_eq!(bound.continuation_kind, Some("bind_edit"));
    assert_eq!(bound.next_calls.len(), 1);
    assert_eq!(bound.next_calls[0].arguments["node_id"], 42);
    assert_eq!(bound.j_estimate, Some(CONTINUATION_J_HAT));
    assert!(!bound.land_emitted);
    assert_eq!(bound.mcp_tools_new, 0);
    assert_eq!(bound.maturity_sha256_pin, MATURITY_SHA256_PIN);

    let retry = compile_mission(&MissionGoal {
        goal: "explore unknown crate atlas".into(),
        last_call: Some(ToolCall {
            tool: "pack_context".into(),
            arguments: json!({"mode": "comprehend", "path": "a.rs", "threshold": 95}),
        }),
        last_reply: Some(json!({
            "ok": true,
            "clamped": true,
            "mode": "comprehend",
            "path": "a.rs",
            "threshold": 95
        })),
        ..Default::default()
    });
    assert!(!retry.ok);
    assert_eq!(retry.refuse_code, Some("same_payload_retry"));

    let golden = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    });
    assert!(!golden.continued);
    assert_eq!(golden.j_estimate, Some(220.0));
    assert_eq!(golden.next_calls.len(), 2);
}
