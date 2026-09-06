use assert_cmd::Command;
use predicates::str::contains;
use tempfile::tempdir;

fn bin() -> Command {
    Command::cargo_bin("symbotree-toolset").expect("symbotree-toolset bin")
}

#[test]
fn list_prints_ui_and_mcp_tools_new_zero() {
    bin()
        .arg("list")
        .assert()
        .success()
        .stdout(contains("\"id\": \"ui\""))
        .stdout(contains("\"id\": \"dev\""))
        .stdout(contains("\"mcp_tools_new\": 0"))
        .stdout(contains("pack_context"))
        .stdout(contains("compose"))
        .stdout(contains("advise"));
}

#[test]
fn compile_greenfield_has_no_new_mcp_tool() {
    bin()
        .args([
            "compile",
            "--app",
            "ui",
            "--goal",
            "compose a nocturne landing page",
        ])
        .assert()
        .success()
        .stdout(contains("\"mcp_tools_new\": 0"))
        .stdout(contains("\"tool\": \"compose\""));
}

#[test]
fn invoke_compose_writes_html() {
    let dir = tempdir().unwrap();
    let out = dir.path().join("page.html");
    bin()
        .args([
            "invoke",
            "--app",
            "ui",
            "--tool",
            "compose",
            "--brief",
            "nocturne landing called \"Still room\" for North Room",
            "--out",
        ])
        .arg(&out)
        .assert()
        .success()
        .stdout(contains("Still room"));
    let html = std::fs::read_to_string(&out).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("--bg"));
}

#[test]
fn invoke_recipe_names_wow_and_atlas() {
    bin()
        .args([
            "invoke",
            "--app",
            "ui",
            "--tool",
            "recipe",
            "--brief",
            "glacier product called \"Packed stream\"",
        ])
        .assert()
        .success()
        .stdout(contains("\"wow\""))
        .stdout(contains("higgsfield-websites"))
        .stdout(contains("\"mcp_tools_new\": 0"));
}

#[test]
fn invoke_critique_scores_composed_page() {
    bin()
        .args([
            "invoke",
            "--app",
            "ui",
            "--tool",
            "critique",
            "--brief",
            "linen editorial called \"Harbour notes\"",
        ])
        .assert()
        .success()
        .stdout(contains("\"name\": \"hierarchy\""));
}

#[test]
fn advise_ranks_named_technique_and_stays_mcp_frozen() {
    bin()
        .args([
            "advise",
            "--goal",
            "timeouts and retries: add a circuit breaker to the payment client",
        ])
        .assert()
        .success()
        .stdout(contains("\"title\": \"Circuit Breaker\""))
        .stdout(contains("\"mcp_tools_new\": 0"))
        .stdout(contains("\"intent\": \"scale\""));
}

#[test]
fn invoke_dev_match_finds_singleton() {
    bin()
        .args([
            "invoke",
            "--app",
            "dev",
            "--tool",
            "match",
            "--brief",
            "Singleton",
        ])
        .assert()
        .success()
        .stdout(contains("\"title\": \"Singleton\""))
        .stdout(contains("\"mcp_tools_new\": 0"));
}

#[test]
fn compile_dev_packs_named_source() {
    bin()
        .args([
            "compile",
            "--app",
            "dev",
            "--goal",
            "fix sql injection in crates/symbotree-daemon/src/platform.rs",
        ])
        .assert()
        .success()
        .stdout(contains("\"tool\": \"advise\""))
        .stdout(contains("\"tool\": \"pack_context\""))
        .stdout(contains("\"mcp_tools_new\": 0"));
}
