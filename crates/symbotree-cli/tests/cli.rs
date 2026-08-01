use assert_cmd::Command;
use predicates::prelude::*;
use std::io::Write;
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn help_lists_subcommands() {
    let mut cmd = Command::cargo_bin("symbotree").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("parse"))
        .stdout(predicate::str::contains("hash"));
}

#[test]
fn parse_python_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sample.py");
    let mut f = std::fs::File::create(&file).unwrap();
    writeln!(f, "def hello():\n    return 1").unwrap();

    let mut cmd = Command::cargo_bin("symbotree").unwrap();
    cmd.args(["parse", file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("function_definition"));
}

#[test]
fn parse_polyglot_sample_fixtures() {
    let fixtures = [
        ("samples/hello/hello.py", "module"),
        ("samples/hello/hello.rs", "source_file"),
        ("samples/hello/hello.js", "program"),
        ("samples/hello/hello.cpp", "translation_unit"),
        ("samples/hello/hello.go", "source_file"),
        ("samples/hello/Hello.java", "program"),
        ("samples/hello/hello.kt", "source_file"),
        ("samples/hello/hello.xml", "document"),
        ("samples/hello/query.sql", "program"),
        ("samples/cpp-macros/nested_ifdef.hpp", "translation_unit"),
        ("samples/cpp-macros/header_guard.h", "translation_unit"),
        ("samples/cpp-macros/defines_and_if.cpp", "translation_unit"),
    ];

    for (relative, expected_root) in fixtures {
        let path = workspace_root().join(relative);
        let mut cmd = Command::cargo_bin("symbotree").unwrap();
        cmd.args(["parse", path.to_str().unwrap()])
            .assert()
            .success()
            .stdout(predicate::str::contains(expected_root))
            .stdout(predicate::str::contains("\"node_count\""));
    }
}

#[test]
fn parse_batch_reports_worker_pool_results() {
    let root = workspace_root();
    let files = [
        "samples/hello/hello.py",
        "samples/hello/hello.rs",
        "samples/hello/hello.cpp",
        "samples/cpp-macros/nested_ifdef.hpp",
    ]
    .map(|relative| root.join(relative));

    let mut cmd = Command::cargo_bin("symbotree").unwrap();
    cmd.arg("parse-batch")
        .arg("--threads")
        .arg("4")
        .args(files.iter().map(|p| p.to_str().unwrap()))
        .assert()
        .success()
        .stdout(predicate::str::contains("\"succeeded\": 4"))
        .stdout(predicate::str::contains("\"threads\": 4"))
        .stdout(predicate::str::contains("\"language\": \"python\""))
        .stdout(predicate::str::contains("\"language\": \"cpp\""));
}

#[test]
fn parse_batch_matches_single_file_parse_hashes() {
    let root = workspace_root();
    let file = root.join("samples/hello/hello.py");

    let mut single = Command::cargo_bin("symbotree").unwrap();
    let single_output = single
        .args(["parse", file.to_str().unwrap()])
        .output()
        .unwrap();
    let single_json: serde_json::Value = serde_json::from_slice(&single_output.stdout).unwrap();
    let expected_hash = single_json["root"]["hash"].as_str().unwrap();

    let mut batch = Command::cargo_bin("symbotree").unwrap();
    batch
        .args(["parse-batch", file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains(expected_hash));
}

#[test]
fn parse_batch_reports_failures_without_aborting_siblings() {
    let root = workspace_root();
    let good = root.join("samples/hello/hello.py");

    let mut cmd = Command::cargo_bin("symbotree").unwrap();
    cmd.args([
        "parse-batch",
        "/nonexistent/does-not-exist.py",
        good.to_str().unwrap(),
    ])
    .assert()
    .failure()
    .stdout(predicate::str::contains("\"succeeded\": 1"))
    .stdout(predicate::str::contains("\"ok\": false"))
    .stdout(predicate::str::contains("\"ok\": true"));
}

#[test]
fn doctor_reports_components() {
    let mut cmd = Command::cargo_bin("symbotree").unwrap();
    cmd.arg("doctor")
        .assert()
        .success()
        .stdout(predicate::str::contains("symbotree"))
        .stdout(predicate::str::contains("langgraph"))
        .stdout(predicate::str::contains("kotlin"))
        .stdout(predicate::str::contains("sql"));
}
