use assert_cmd::Command;
use predicates::prelude::*;
use std::io::Write;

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
fn doctor_reports_components() {
    let mut cmd = Command::cargo_bin("symbotree").unwrap();
    cmd.arg("doctor")
        .assert()
        .success()
        .stdout(predicate::str::contains("symbotree"))
        .stdout(predicate::str::contains("langgraph"));
}
