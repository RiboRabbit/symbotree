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
