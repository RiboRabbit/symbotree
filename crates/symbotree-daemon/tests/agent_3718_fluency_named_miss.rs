//! AGENT-3718 integration: named-miss continuation under LOAD=0.
//!
//! LIVE-0005 `ok=true not_found=true` must comprehend the file, never emit
//! unbound `<H_node_from_query>` edit packs. Non-edit playbook steps use
//! `advance`. mcp_tools_new=0. Does not register MCP `mission`.

#![cfg(test)]

use serde_json::json;
use std::sync::Mutex;
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{
    compile_mission, MissionGoal, ToolCall, CONTINUATION_J_HAT, MATURITY_SHA256_PIN,
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn agent_3718_named_miss_and_advance_gates() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let names: Vec<_> = mcp_tools().into_iter().map(|t| t.name).collect();
    assert!(!names.iter().any(|n| n == "mission"));
    assert_eq!(names.len(), 17);

    let miss = compile_mission(&MissionGoal {
        goal: "heal_off_by_one samples/heal-queue/known_bug.rs".into(),
        last_call: Some(ToolCall {
            tool: "query_ast_node".into(),
            arguments: json!({
                "name": "RawSQLExecution",
                "path": "samples/heal-queue/known_bug.rs"
            }),
        }),
        last_reply: Some(json!({
            "ok": true,
            "not_found": true,
            "match_count": 0,
            "name": "RawSQLExecution",
            "path": "samples/heal-queue/known_bug.rs",
            "tool": "query_ast_node"
        })),
        ..Default::default()
    });
    assert!(miss.ok, "{:?}", miss.refuse_code);
    assert_eq!(miss.continuation_kind, Some("named_miss"));
    assert_eq!(miss.next_calls[0].arguments["mode"], "comprehend");
    assert!(miss.next_calls[0].arguments.get("hash").is_none());
    assert_eq!(miss.j_estimate, Some(CONTINUATION_J_HAT));
    assert!(!miss.land_emitted);
    assert_eq!(miss.mcp_tools_new, 0);
    assert_eq!(miss.maturity_sha256_pin, MATURITY_SHA256_PIN);

    let adv = compile_mission(&MissionGoal {
        goal: "closed loop status".into(),
        last_call: Some(ToolCall {
            tool: "list_promote_status".into(),
            arguments: json!({}),
        }),
        last_reply: Some(json!({
            "ok": true,
            "tool": "list_promote_status"
        })),
        ..Default::default()
    });
    assert!(adv.ok, "{:?}", adv.refuse_code);
    assert_eq!(adv.continuation_kind, Some("advance"));
    assert_eq!(adv.next_calls[0].tool, "run_closed_loop");
    assert!(!adv.land_emitted);

    let golden = compile_mission(&MissionGoal {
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
    assert_eq!(golden.continuation_kind, Some("bind_edit"));
    assert_eq!(golden.j_estimate, Some(CONTINUATION_J_HAT));
}
