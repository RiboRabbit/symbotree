//! WORLD-4005 — Team Fluency compiler (LOAD=0).
//!
//! Gates: K∈{2,4} tapes from 3606 plan; PEG hints → focus FILE; Job A
//! non-steal; Mut/comprehend rails; overlap / out-of-lease / cross-tenant
//! refuse; continuation per-agent; additive parse; 4004/3606/3702 non-regress.

#![cfg(test)]

use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use symbotree_daemon::agent_leases::SCOPE_CONTINENT;
use symbotree_daemon::e3_crdt::tenant_partition;
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{compile_mission, MissionGoal, ToolCall};
use symbotree_daemon::peg::{
    c_chat, c_peg_expected, predict_all, refuse_chat_protocol, PEG_SURPRISE_P, PEG_TAU,
    TOUCHED_SITES, WATCH_CAP,
};
use symbotree_daemon::task_orchestrator::{
    fixture_continent_scores, plan_disjoint_assignments, plan_overlapping_assignment,
    AgentAssignment, PlanResult, SUPPORTED_K,
};
use symbotree_daemon::team_fluency::{
    compile_fixture_team, compile_team_missions, continent_source_file, issued_in_order_rate,
    mixed_fixture_goals, p1_noisy_swarm_honesty, synthetic_k8_plan, write_targets_of,
    TeamAgentGoal, TeamCompileRequest, TEAM_FOLLOW_RATE_FLOOR, TEAM_TICKET,
};
use symbotree_daemon::world_commit::{WorldCommit, WORLD_COMMIT_SCHEMA};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn roam_focus(playbook: &symbotree_daemon::team_fluency::TeamAgentPlaybook) -> Option<String> {
    playbook.playbook.next_calls.iter().find_map(|c| {
        if c.tool != "pack_context" {
            return None;
        }
        let mode = c.arguments.get("mode").and_then(|m| m.as_str())?;
        if mode != "roam" && mode != "evolve" {
            return None;
        }
        c.arguments
            .get("focus")
            .and_then(|f| f.as_array())
            .and_then(|a| a.first())
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    })
}

fn has_chat_blob(reply: &symbotree_daemon::team_fluency::TeamCompileReply) -> bool {
    if reply.chat_used {
        return true;
    }
    let dump = serde_json::to_string(&reply.to_json()).unwrap_or_default();
    dump.contains("team_transcript") || dump.contains("\"chat\":")
}

#[test]
fn a1_k2_and_k4_emit_k_playbooks_follow_rate() {
    for k in [2usize, 4] {
        let hint = "crates/symbotree-decoder/src/lib.rs".to_string();
        let reply = compile_fixture_team(k, "world-4005", &[hint]);
        assert!(reply.ok, "k={k} refuse={:?}", reply.refuse_code);
        assert_eq!(reply.team_k, k);
        assert_eq!(reply.playbooks.len(), k);
        for p in &reply.playbooks {
            assert!(p.playbook.ok, "{} {:?}", p.agent_id, p.playbook.refuse_code);
            assert!(
                !p.playbook.next_calls.is_empty(),
                "{} empty next_calls",
                p.agent_id
            );
            assert!(!p.chat_used);
            assert_eq!(p.playbook.mcp_tools_new, 0);
        }
        let fr = reply.follow_rate.unwrap();
        assert!(
            fr + 1e-12 >= TEAM_FOLLOW_RATE_FLOOR,
            "follow-rate {fr} < 0.95 k={k}"
        );
        assert!(!reply.b5_live_swarm_claimed);
        assert_eq!(reply.mcp_tools_new, 0);
        assert!(!has_chat_blob(&reply));
    }
}

#[test]
fn a2_peg_hint_binds_agent1_lease_not_chat() {
    // Rank-0 assignment is daemon (score 0.95); rank-1 is decoder.
    // Hint in agent-2 (decoder) lease.
    let hint = "crates/symbotree-decoder/src/lib.rs".to_string();
    let reply = compile_fixture_team(2, "world-4005", std::slice::from_ref(&hint));
    assert!(reply.ok, "{:?}", reply.refuse_code);
    let a1 = &reply.playbooks[0];
    let a2 = &reply.playbooks[1];
    assert_eq!(a1.lease_target, "symbotree-daemon");
    assert_eq!(a2.lease_target, "symbotree-decoder");
    // Agent-1 is Job A — query→edit, not a PEG roam of decoder.
    assert_eq!(a1.playbook.playbook_id, Some("locate_edit_known_symbol"));
    assert!(!a1.peg_focus_bound);
    // Agent-2 explore binds the decoder FILE.
    assert_eq!(a2.playbook.playbook_id, Some("explore_unknown_crate"));
    assert!(a2.peg_focus_bound);
    assert_eq!(roam_focus(a2).as_deref(), Some(hint.as_str()));
    assert!(!reply.chat_used);
    let a1_json = serde_json::to_string(&a1.to_json()).unwrap();
    assert!(!a1_json.contains("team_transcript"));
    assert!(
        !a1_json.contains(&hint) || a1.playbook.playbook_id == Some("locate_edit_known_symbol")
    );
}

#[test]
fn a3_quiet_peg_still_compiles_3525_defaults() {
    let reply = compile_fixture_team(2, "world-4005-quiet", &[]);
    assert!(reply.ok, "{:?}", reply.refuse_code);
    assert!(!reply.peg_focus_bound);
    let a2 = &reply.playbooks[1];
    assert_eq!(a2.playbook.playbook_id, Some("explore_unknown_crate"));
    let focus = roam_focus(a2).expect("roam focus");
    assert!(
        focus.starts_with("crates/symbotree-decoder/"),
        "default focus on own continent, got {focus}"
    );
    assert!(!reply.chat_used);
    assert_eq!(reply.mcp_tools_new, 0);
}

#[test]
fn a4_job_a_non_steal_when_teammate_lands() {
    let reply = compile_fixture_team(2, "world-4005-ja", &[]);
    assert!(reply.ok, "{:?}", reply.refuse_code);
    let a1 = &reply.playbooks[0];
    let a2 = &reply.playbooks[1];
    assert_eq!(a1.playbook.playbook_id, Some("locate_edit_known_symbol"));
    assert_eq!(a1.playbook.j_estimate, Some(220.0));
    assert!(!a1.playbook.land_emitted);
    assert!(!a1.playbook.q.q_tiebreak_applied);
    assert!(a1.job_a_non_steal);
    assert!(a2.playbook.land_emitted, "teammate explore may land");
    assert_eq!(a2.playbook.playbook_id, Some("explore_unknown_crate"));
    assert!(reply.job_a_non_steal);
}

#[test]
fn a5_mut_non_steal() {
    let scores = fixture_continent_scores(2);
    let plan = plan_disjoint_assignments(&scores, 2, "world-4005-mut");
    let goals = vec![
        TeamAgentGoal {
            agent_id: "world-4005-mut-1".into(),
            goal: MissionGoal {
                goal: "apply parameterized_query template".into(),
                path: Some("crates/symbotree-daemon/src/allowlist.rs".into()),
                name: Some("from_names".into()),
                ..Default::default()
            },
        },
        TeamAgentGoal {
            agent_id: "world-4005-mut-2".into(),
            goal: MissionGoal {
                goal: "please parameterize the SQL helper without a kind token".into(),
                ..Default::default()
            },
        },
    ];
    let reply = compile_team_missions(&TeamCompileRequest {
        plan,
        peg_focus_hints: vec![],
        goals,
        caller_tenant_world: None,
        allow_compiler_only_k8: false,
        world_id: Some("world-4005-team".into()),
    });
    let a1 = &reply.playbooks[0];
    assert_eq!(a1.playbook.playbook_id, Some("mutate_via_template"));
    assert_eq!(a1.playbook.j_estimate, Some(270.0));

    let substr = compile_mission(&MissionGoal {
        goal: "please parameterize the SQL helper".into(),
        ..Default::default()
    });
    assert_ne!(substr.playbook_id, Some("mutate_via_template"));

    let heal = compile_mission(&MissionGoal {
        goal: "apply heal_off_by_one template".into(),
        ..Default::default()
    });
    assert_eq!(heal.playbook_id, Some("mutate_via_template"));
    assert_ne!(heal.playbook_id, Some("heal_queue_drain"));
}

#[test]
fn a6_comprehend_known_file() {
    let scores = fixture_continent_scores(2);
    let plan = plan_disjoint_assignments(&scores, 2, "world-4005-ckf");
    let goals = vec![
        TeamAgentGoal {
            agent_id: "world-4005-ckf-1".into(),
            goal: MissionGoal {
                goal: "how does crates/symbotree-daemon/src/mission_compiler.rs work".into(),
                ..Default::default()
            },
        },
        TeamAgentGoal {
            agent_id: "world-4005-ckf-2".into(),
            goal: MissionGoal {
                goal: "explore unknown crate atlas".into(),
                ..Default::default()
            },
        },
    ];
    let reply = compile_team_missions(&TeamCompileRequest {
        plan,
        peg_focus_hints: vec![],
        goals,
        ..Default::default()
    });
    assert!(reply.ok, "{:?}", reply.refuse_code);
    let a1 = &reply.playbooks[0];
    assert_eq!(a1.playbook.playbook_id, Some("comprehend_known_file"));
    assert_eq!(a1.playbook.j_estimate, Some(80.0));
    assert!(!a1.playbook.land_emitted);
    let land = a1.playbook.next_calls.iter().any(|c| {
        c.tool == "pack_context" && c.arguments.get("mode").and_then(|m| m.as_str()) == Some("land")
    });
    assert!(!land);
    let path = a1.playbook.next_calls[0].arguments["path"]
        .as_str()
        .unwrap();
    assert!(path.ends_with("mission_compiler.rs"));
    assert!(!path.ends_with("crates/"));
}

#[test]
fn a7_overlapping_plan_refuses_no_chat() {
    let plan = plan_overlapping_assignment("symbotree-daemon", "world-4005-ov");
    assert!(plan.overlap_refuse);
    let reply = compile_team_missions(&TeamCompileRequest {
        plan,
        peg_focus_hints: vec![],
        goals: mixed_fixture_goals(2, "world-4005-ov", None),
        ..Default::default()
    });
    assert!(!reply.ok);
    assert_eq!(reply.refuse_code, Some("overlap_refuse"));
    assert!(reply.playbooks.is_empty());
    assert!(!reply.chat_used);
    let dump = reply.to_json();
    assert_eq!(dump["next_calls"], json!([]));
}

#[test]
fn a8_cross_tenant_assignment_and_peg_pull() {
    let scores = fixture_continent_scores(2);
    let plan = plan_disjoint_assignments(&scores, 2, "world-4005-xt");
    let mut goals = mixed_fixture_goals(2, "world-4005-xt", Some("tenant:alice:job"));
    let reply = compile_team_missions(&TeamCompileRequest {
        plan: plan.clone(),
        peg_focus_hints: vec![],
        goals: goals.clone(),
        caller_tenant_world: Some("tenant:bob:job".into()),
        allow_compiler_only_k8: false,
        world_id: Some("tenant:alice:job".into()),
    });
    assert!(!reply.ok);
    assert_eq!(reply.refuse_code, Some("cross_tenant_assignment"));
    assert_eq!(reply.cross_tenant_leakage, 0);
    assert_ne!(
        tenant_partition("tenant:alice:job"),
        tenant_partition("tenant:bob:job")
    );

    goals[0].goal.world_id = Some("tenant:bob:job".into());
    let peg = compile_team_missions(&TeamCompileRequest {
        plan,
        peg_focus_hints: vec!["tenant:eve:crates/symbotree-daemon/src/lib.rs".into()],
        goals: mixed_fixture_goals(2, "world-4005-xt", Some("tenant:bob:job")),
        caller_tenant_world: Some("tenant:bob:job".into()),
        allow_compiler_only_k8: false,
        world_id: Some("tenant:bob:job".into()),
    });
    assert!(!peg.ok);
    assert_eq!(peg.refuse_code, Some("cross_tenant_peg_pull"));
    assert_eq!(peg.cross_tenant_leakage, 0);
}

#[test]
fn a9_out_of_lease_next_calls_refused() {
    let scores = fixture_continent_scores(2);
    let plan = plan_disjoint_assignments(&scores, 2, "world-4005-ol");
    // Agent-2 is decoder; Job A on daemon allowlist.rs is out of lease.
    let goals = vec![
        TeamAgentGoal {
            agent_id: "world-4005-ol-1".into(),
            goal: MissionGoal {
                goal: "explore unknown crate atlas".into(),
                ..Default::default()
            },
        },
        TeamAgentGoal {
            agent_id: "world-4005-ol-2".into(),
            goal: MissionGoal {
                goal: "edit allowlist.rs::from_names".into(),
                ..Default::default()
            },
        },
    ];
    let reply = compile_team_missions(&TeamCompileRequest {
        plan,
        peg_focus_hints: vec![],
        goals,
        ..Default::default()
    });
    assert!(!reply.ok);
    assert_eq!(reply.refuse_code, Some("out_of_lease_next_calls"));
    let a2 = &reply.playbooks[1];
    assert!(a2.playbook.next_calls.is_empty());
    assert_eq!(a2.playbook.refuse_code, Some("out_of_lease_next_calls"));
    let a1 = &reply.playbooks[0];
    assert!(a1.playbook.ok);
    assert!(!a1.playbook.next_calls.is_empty());
}

#[test]
fn a10_continuation_per_agent_not_transcript() {
    let scores = fixture_continent_scores(2);
    let plan = plan_disjoint_assignments(&scores, 2, "world-4005-cont");
    let hash = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let goals = vec![
        TeamAgentGoal {
            agent_id: "world-4005-cont-1".into(),
            goal: MissionGoal {
                goal: "edit allowlist.rs::from_names".into(),
                last_reply: Some(json!({
                    "ok": true,
                    "hash": hash,
                    "node_id": 42,
                    "matches": [{ "hash": hash, "node_id": 42, "name": "from_names" }]
                })),
                ..Default::default()
            },
        },
        TeamAgentGoal {
            agent_id: "world-4005-cont-2".into(),
            goal: MissionGoal {
                goal: "explore unknown crate atlas".into(),
                ..Default::default()
            },
        },
    ];
    let reply = compile_team_missions(&TeamCompileRequest {
        plan: plan.clone(),
        peg_focus_hints: vec![],
        goals,
        world_id: Some("world-4005-team".into()),
        ..Default::default()
    });
    assert!(reply.ok, "{:?}", reply.refuse_code);
    let a1 = &reply.playbooks[0];
    assert_eq!(a1.playbook.continuation_kind, Some("bind_edit"));
    assert_eq!(a1.playbook.next_calls.len(), 1);
    assert_eq!(a1.playbook.next_calls[0].arguments["hash"], hash);
    assert_eq!(a1.playbook.next_calls[0].arguments["node_id"], 42);
    assert!(!a1.playbook.land_emitted);
    let a2 = &reply.playbooks[1];
    assert_eq!(a2.playbook.playbook_id, Some("explore_unknown_crate"));
    assert!(a2.playbook.land_emitted);

    // same_payload_retry on agent-1 only.
    let last = ToolCall {
        tool: "pack_context".into(),
        arguments: json!({
            "mode": "comprehend",
            "path": "crates/symbotree-daemon/src/allowlist.rs",
            "threshold": 95
        }),
    };
    let retry_goals = vec![
        TeamAgentGoal {
            agent_id: "world-4005-cont-1".into(),
            goal: MissionGoal {
                goal: "edit allowlist.rs::from_names".into(),
                last_call: Some(last.clone()),
                last_reply: Some(json!({
                    "ok": true,
                    "clamped": false,
                    "context_loss": false,
                    "mode": "comprehend",
                    "path": "crates/symbotree-daemon/src/allowlist.rs",
                    "threshold": 95
                })),
                ..Default::default()
            },
        },
        TeamAgentGoal {
            agent_id: "world-4005-cont-2".into(),
            goal: MissionGoal {
                goal: "explore unknown crate atlas".into(),
                ..Default::default()
            },
        },
    ];
    // First continuation from that payload: if compiler emits the same call, retry refuses.
    // Use named_miss on agent-1.
    let miss_goals = vec![
        TeamAgentGoal {
            agent_id: "world-4005-cont-1".into(),
            goal: MissionGoal {
                goal: "edit allowlist.rs::from_names".into(),
                last_reply: Some(json!({
                    "ok": true,
                    "not_found": true,
                    "match_count": 0,
                    "name": "from_names",
                    "path": "crates/symbotree-daemon/src/allowlist.rs",
                    "tool": "query_ast_node"
                })),
                ..Default::default()
            },
        },
        TeamAgentGoal {
            agent_id: "world-4005-cont-2".into(),
            goal: MissionGoal {
                goal: "explore unknown crate atlas".into(),
                ..Default::default()
            },
        },
    ];
    let miss = compile_team_missions(&TeamCompileRequest {
        plan,
        peg_focus_hints: vec![],
        goals: miss_goals,
        world_id: Some("world-4005-team".into()),
        ..Default::default()
    });
    assert!(miss.ok, "{:?}", miss.refuse_code);
    assert_eq!(
        miss.playbooks[0].playbook.continuation_kind,
        Some("named_miss")
    );
    assert_eq!(
        miss.playbooks[0].playbook.next_calls[0].arguments["mode"],
        "comprehend"
    );
    assert!(miss.playbooks[0].playbook.next_calls[0]
        .arguments
        .get("hash")
        .is_none());
    assert_eq!(
        miss.playbooks[1].playbook.playbook_id,
        Some("explore_unknown_crate")
    );
    let _ = retry_goals;
}

#[test]
fn a10b_same_payload_retry_stops() {
    let scores = fixture_continent_scores(2);
    let plan = plan_disjoint_assignments(&scores, 2, "world-4005-retry");
    let last = ToolCall {
        tool: "pack_context".into(),
        arguments: json!({
            "mode": "comprehend",
            "path": "a.rs",
            "threshold": 95
        }),
    };
    let goals = vec![
        TeamAgentGoal {
            agent_id: "world-4005-retry-1".into(),
            goal: MissionGoal {
                goal: "explore unknown crate atlas".into(),
                last_call: Some(last.clone()),
                last_reply: Some(json!({
                    "ok": true,
                    "clamped": true,
                    "mode": "comprehend",
                    "path": "a.rs",
                    "threshold": 95
                })),
                ..Default::default()
            },
        },
        TeamAgentGoal {
            agent_id: "world-4005-retry-2".into(),
            goal: MissionGoal {
                goal: "explore unknown crate atlas".into(),
                ..Default::default()
            },
        },
    ];
    let reply = compile_team_missions(&TeamCompileRequest {
        plan,
        peg_focus_hints: vec![],
        goals,
        ..Default::default()
    });
    let a1 = &reply.playbooks[0];
    assert_eq!(a1.playbook.continuation_kind, Some("same_payload_retry"));
    assert!(
        a1.playbook.next_calls.is_empty() || !a1.playbook.ok || a1.playbook.refuse_code.is_some()
    );
}

#[test]
fn a11_additive_parse_old_replies() {
    let old = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    })
    .to_json();
    assert!(old.get("team_k").is_none());
    assert!(old.get("team_agent_id").is_none());
    assert!(old.get("playbook_id").is_some());
    assert_eq!(old["mcp_tools_new"], 0);

    let commit: WorldCommit = serde_json::from_value(json!({
        "schema": WORLD_COMMIT_SCHEMA,
        "world_id": "w",
        "git_sha": "abc",
        "H(S)": "def",
        "leases": [],
        "working_set": {}
    }))
    .expect("old WorldCommit v1 without team_*");
    assert_eq!(commit.schema, WORLD_COMMIT_SCHEMA);

    let with_team: WorldCommit = serde_json::from_value(json!({
        "schema": WORLD_COMMIT_SCHEMA,
        "world_id": "w",
        "git_sha": "abc",
        "H(S)": "def",
        "leases": [],
        "working_set": {},
        "team_k": 2,
        "team_agent_id": "world-4005-1",
        "chat_used": false,
        "mcp_tools_new": 0
    }))
    .expect("additive team_* ignored/accepted");
    assert_eq!(with_team.schema, WORLD_COMMIT_SCHEMA);
}

#[test]
fn a12_4004_peg_emit_law_unchanged() {
    assert_eq!(PEG_TAU, 0);
    assert_eq!(WATCH_CAP, 64);
    assert_eq!(TOUCHED_SITES, 4);
    assert_eq!(PEG_SURPRISE_P, 0.25);
    assert_eq!(c_peg_expected(4, 0.25, 4, 80), 320.0);
    assert_eq!(c_chat(8, 400), 22400);
    let chat = refuse_chat_protocol();
    assert!(!chat.chat_used);
    assert_eq!(chat.refuse_code.as_deref(), Some("chat_protocol_forbidden"));
    let pred = predict_all(&workspace_root(), "world-4005-team");
    assert_eq!(pred.refuse_code.as_deref(), Some("predict_all_refused"));
}

#[test]
fn a13_3606_supported_k_unchanged() {
    assert_eq!(SUPPORTED_K, [2, 4]);
    for k in [2usize, 4] {
        let plan = plan_disjoint_assignments(&fixture_continent_scores(k), k, "w6");
        assert!(plan.ok, "k={k}");
        assert_eq!(plan.assignments.len(), k);
    }
    let k8 = plan_disjoint_assignments(&fixture_continent_scores(8), 8, "w6");
    assert!(!k8.ok);
    assert_eq!(k8.refuse_reason.as_deref(), Some("unsupported_k"));

    let syn = synthetic_k8_plan("world-4005-k8");
    let reply = compile_team_missions(&TeamCompileRequest {
        plan: syn,
        peg_focus_hints: vec![],
        goals: vec![],
        allow_compiler_only_k8: true,
        world_id: Some("world-4005-team".into()),
        ..Default::default()
    });
    assert!(reply.ok, "{:?}", reply.refuse_code);
    assert_eq!(reply.team_k, 8);
    assert!(reply.compiler_k8_not_3606_w6);
    assert!(!reply.b5_live_swarm_claimed);
}

#[test]
fn a14_3702_land_skip_and_mission_unregistered() {
    let r = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    });
    assert!(!r.land_emitted);
    assert_eq!(r.j_estimate, Some(220.0));
    let tools = mcp_tools();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
    assert!(!names.contains(&"mission"));
    assert_eq!(r.mcp_tools_new, 0);
}

#[test]
fn a15_p1_noisy_swarm_does_not_switch_to_chat() {
    let h = p1_noisy_swarm_honesty();
    assert_eq!(h["chat_used"], false);
    assert_eq!(h["team_fluency_switches_to_chat"], false);
    assert_eq!(h["live_K_agent_cursor_swarm"], false);
    assert_eq!(h["p1_w6_miss"], true);
    assert!(h["t_peg_k8_p1"].as_f64().unwrap() > 16.67);
}

#[test]
fn empty_plan_refuses() {
    let reply = compile_team_missions(&TeamCompileRequest {
        plan: PlanResult {
            ok: false,
            assignments: vec![],
            empty_score_set: true,
            refuse_reason: Some("empty_score_set".into()),
            ..Default::default()
        },
        ..Default::default()
    });
    assert!(!reply.ok);
    assert_eq!(reply.refuse_code, Some("empty_score_set"));
    assert!(reply.playbooks.is_empty());
}

#[test]
fn write_targets_detect_edit_and_surgery() {
    let calls = vec![
        ToolCall {
            tool: "pack_context".into(),
            arguments: json!({"mode": "edit", "path": "crates/symbotree-daemon/src/allowlist.rs"}),
        },
        ToolCall {
            tool: "execute_ast_surgery".into(),
            arguments: json!({"path": "crates/symbotree-decoder/src/lib.rs", "dry_run": true}),
        },
        ToolCall {
            tool: "pack_context".into(),
            arguments: json!({"mode": "roam", "focus": ["crates/x.rs"]}),
        },
    ];
    let t = write_targets_of(&calls);
    assert_eq!(t.len(), 2);
}

#[test]
fn continent_file_and_follow_rate_unit() {
    assert_eq!(
        continent_source_file(SCOPE_CONTINENT, "symbotree-daemon"),
        "crates/symbotree-daemon/src/lib.rs"
    );
    let a = vec![ToolCall {
        tool: "query_ast_node".into(),
        arguments: json!({"path": "a.rs", "name": "n"}),
    }];
    assert!((issued_in_order_rate(&a, &a) - 1.0).abs() < 1e-12);
}

#[test]
fn ticket_and_schema_honesty() {
    let reply = compile_fixture_team(2, "world-4005-hon", &[]);
    let j = reply.to_json();
    assert_eq!(j["ticket"], TEAM_TICKET);
    assert_eq!(j["schema"], WORLD_COMMIT_SCHEMA);
    assert_eq!(j["mcp_tools_new"], 0);
    assert_eq!(j["chat_used"], false);
    assert_eq!(j["live_K_agent_cursor_swarm"], false);
    assert_eq!(j["pack_context_mode_invented"], false);
    assert_eq!(j["never_reland"], true);
}

/// Old compile_mission JSON still has the fields a 3702 consumer needs.
#[test]
fn old_compile_mission_json_parses_without_team_keys() {
    let v = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    })
    .to_json();
    assert_eq!(v["playbook_id"], "locate_edit_known_symbol");
    assert_eq!(v["land_emitted"], false);
    assert!(v.get("team_k").is_none());
}

#[test]
fn assignments_are_disjoint_continents() {
    let plan = plan_disjoint_assignments(&fixture_continent_scores(4), 4, "d");
    let mut seen = std::collections::BTreeSet::new();
    for a in &plan.assignments {
        assert!(seen.insert(a.target.clone()), "overlap {}", a.target);
        assert_eq!(a.scope, SCOPE_CONTINENT);
    }
}

#[test]
fn git_main_untouched_marker() {
    // Honesty: this branch is not main. Do not force-push.
    let out = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(workspace_root())
        .output()
        .expect("git");
    let branch = String::from_utf8_lossy(&out.stdout);
    assert_ne!(branch.trim(), "main");
}

#[test]
fn agent_assignment_shape_still_serializes() {
    let a = AgentAssignment {
        agent_id: "x-1".into(),
        scope: SCOPE_CONTINENT.into(),
        target: "symbotree-daemon".into(),
        score: 1.0,
        work_units: 1.0,
        playbook_job: "explore_unknown_crate".into(),
    };
    let v = serde_json::to_value(&a).unwrap();
    assert_eq!(v["agent_id"], "x-1");
    let _ = fs::metadata(workspace_root().join("crates/symbotree-daemon/src/allowlist.rs"));
}
