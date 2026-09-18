//! WORLD-4015 — SCIP symbol wires are not surgery `hash`.
//!
//! The CACHE-201 adapter lives in `symbotree_cache::scip_ingest`. This
//! module is the always-armed `execute_ast_surgery` refuse (ErrorId cap 20:
//! reuse `stale_hash`). Opt-in ingest does not relax this check.

use crate::structured_refuse::{tool_refuse, ErrorId, STRUCTURED_REFUSE_CLAIM_BOUND};
use serde_json::{json, Map, Value};
use symbotree_cache::scip_ingest::{
    is_scip_symbol_wire, CLAIM_BOUND, ROLE_EXTRACTOR_ADAPTER, TICKET,
};

pub fn refuse_as_surgery_hash(hash: &str) -> Option<Value> {
    if is_scip_symbol_wire(hash) {
        Some(surgery_refuse(hash))
    } else {
        None
    }
}

pub fn surgery_refuse(hash: &str) -> Value {
    let mut extras = Map::new();
    extras.insert("applied".into(), json!(0));
    extras.insert("persisted".into(), json!(false));
    extras.insert("scip_ingest_role".into(), json!(ROLE_EXTRACTOR_ADAPTER));
    extras.insert("scip_ingest_claim_bound".into(), json!(CLAIM_BOUND));
    extras.insert("scip_ingest_ticket".into(), json!(TICKET));
    extras.insert(
        "hash_preview".into(),
        json!(hash.chars().take(32).collect::<String>()),
    );
    extras.insert(
        "structured_claim_bound".into(),
        json!(STRUCTURED_REFUSE_CLAIM_BOUND),
    );
    tool_refuse(
        "execute_ast_surgery",
        ErrorId::StaleHash.as_str(),
        TICKET,
        "WORLD-4015: SCIP symbol is an extractor adapter; not H_node / nodes.hash / surgery address",
        json!({
            "action": "observe_then_bind_h_node_and_node_id",
            "next_call": {
                "tool": "query_ast_node",
                "note": "WORLD-4015 / CACHE-4401 D1: identity is H_node+node_id. SCIP wires must not type-pun into execute_ast_surgery hash."
            }
        }),
        extras,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::allowlist::AUTONOMY_EDGE_TOOLS;
    use crate::mcp::mcp_tools;
    use crate::mission_compiler::{
        compile_mission, playbook_fingerprints_match_sidecar, MissionGoal,
        MATURITY_CONTENT_HASH_PIN, MATURITY_SHA256_PIN, MAX_PLAYBOOKS,
        PLAYBOOKS_FINGERPRINT_SIDECAR_REL,
    };
    use crate::playbook_observation::repo_root_from_daemon;
    use serde_json::Value;
    use std::collections::BTreeSet;
    use symbotree_cache::scip_ingest::{
        encode_symbol, load_committed_fixture, EXTERNAL_STUB_PATH, FIXTURE_REL, SYMBOL_PREFIX,
    };

    #[test]
    fn world_4015_refuse_as_surgery_hash_check_exists() {
        let encoded = encode_symbol("rust . missing/external_bar().");
        let refuse = refuse_as_surgery_hash(&encoded).expect("check must exist");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["applied"], 0);
        assert_eq!(refuse["refuse_code"], "stale_hash");
        assert_eq!(refuse["ticket"], TICKET);
        assert_eq!(refuse["scip_ingest_role"], ROLE_EXTRACTOR_ADAPTER);
        assert_eq!(refuse["scip_ingest_claim_bound"], CLAIM_BOUND);
        assert_eq!(refuse["mcp_tools_new"], 0);
        assert!(refuse_as_surgery_hash(EXTERNAL_STUB_PATH).is_some());
        assert!(refuse_as_surgery_hash("cafebabe").is_none());
    }

    #[test]
    fn world_4015_catalog_sidecar_rails_byte_stable() {
        assert!(crate::mission_compiler::playbook_catalog_len() <= MAX_PLAYBOOKS);
        assert_eq!(crate::mission_compiler::playbook_catalog_len(), 20);
        let sidecar_path = repo_root_from_daemon().join(PLAYBOOKS_FINGERPRINT_SIDECAR_REL);
        let committed: Value =
            serde_json::from_str(&std::fs::read_to_string(sidecar_path).unwrap()).unwrap();
        assert!(playbook_fingerprints_match_sidecar(&committed));
        assert_eq!(committed["catalog_size"], 20);
        assert_eq!(committed["ticket"], "AGENT-3742");
        let tools = mcp_tools();
        let names: BTreeSet<&str> = tools.iter().map(|t| t.name.as_str()).collect();
        assert!(!names.contains("god_nodes"));
        assert!(!names.contains("query_graph"));
        assert!(!names.contains("fuzzy_cache"));
        assert!(!names.contains("semantic_search"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"god_nodes"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);

        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(job_a.next_calls[0].tool, "query_ast_node");
        assert_eq!(job_a.next_calls[1].arguments["mode"], "edit");
        assert!(!job_a.q.q_tiebreak_applied);
        assert_eq!(job_a.mcp_tools_new, 0);
        assert_eq!(job_a.maturity_sha256_pin, MATURITY_SHA256_PIN);
        assert_eq!(
            job_a.to_json()["maturity_pin_content_hash"],
            MATURITY_CONTENT_HASH_PIN
        );

        let connect = compile_mission(&MissionGoal {
            goal: "how does foo connect to bar".into(),
            ..Default::default()
        });
        assert_eq!(connect.playbook_id, Some("world_navigate"));
        assert_eq!(connect.next_calls[0].tool, "query_ast_node");
        assert_eq!(connect.next_calls[1].tool, "query_ast_node");
        assert_eq!(connect.next_calls[2].arguments["mode"], "travel");

        let fixture = repo_root_from_daemon().join(FIXTURE_REL);
        assert!(fixture.is_file());
        let graph = load_committed_fixture(&repo_root_from_daemon()).unwrap();
        assert!(graph.never_dangles());
        assert!(graph
            .nodes
            .iter()
            .all(|n| n.symbol_wire.starts_with(SYMBOL_PREFIX)));
    }

    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn world_4015_execute_ast_surgery_refuses_scip_hash() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let encoded = encode_symbol("rust . missing/external_bar().");
        assert!(refuse_as_surgery_hash(&encoded).is_some());
        let surgery =
            crate::platform::execute_ast_surgery(crate::platform::ExecuteAstSurgeryRequest {
                bound_path: None,
                node_id: None,
                hash: Some(encoded),
                intent_json: None,
                target_name: "alpha_world4015".into(),
                replacement_kind: "parameterized_query".into(),
                smt_gate: false,
                compile: false,
                cache: None,
                dry_run: true,
                apply: false,
                world_id: None,
                agent_id: None,
                caller_tenant_world: None,
                root: None,
                splice_ir: None,
                media_patch: None,
                working_set_cost: None,
                budget_tokens: None,
                force_verify_fail: false,
                force_verify_timeout: false,
            })
            .expect("structured refuse");
        assert_eq!(surgery["ok"], false, "{surgery}");
        assert_eq!(surgery["applied"], 0, "{surgery}");
        assert_eq!(surgery["refuse_code"], "stale_hash", "{surgery}");
        assert_eq!(surgery["ticket"], TICKET, "{surgery}");
        assert_eq!(
            surgery["scip_ingest_role"], ROLE_EXTRACTOR_ADAPTER,
            "{surgery}"
        );
        assert!(!surgery.to_string().contains("\"applied\":1"), "{surgery}");
    }
}
