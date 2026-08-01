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

/// CACHE-202: `hash` populates the cache, then `diff` reports nothing for a
/// formatting-only rewrite of the same file and pinpoints a real edit.
#[test]
fn diff_reports_only_genuinely_changed_subtrees() {
    let root = workspace_root();
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("cache.db");
    let file = dir.path().join("file_A.cpp");
    std::fs::copy(root.join("samples/diff/file_A.cpp"), &file).unwrap();

    let mut hash = Command::cargo_bin("symbotree").unwrap();
    hash.args([
        "--cache",
        db.to_str().unwrap(),
        "hash",
        file.to_str().unwrap(),
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("\"content_root_hash\""));

    // Formatting-only rewrite: zero changed subtrees.
    std::fs::copy(root.join("samples/diff/file_A_modified.cpp"), &file).unwrap();
    let mut clean = Command::cargo_bin("symbotree").unwrap();
    clean
        .args([
            "--cache",
            db.to_str().unwrap(),
            "diff",
            "--refresh",
            file.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"changed_files\": 0"))
        .stdout(predicate::str::contains("\"unchanged\": true"));

    // Real edit: exactly one changed subtree.
    let edited = std::fs::read_to_string(&file)
        .unwrap()
        .replace("return 1;", "return 7;");
    std::fs::write(&file, edited).unwrap();
    let mut dirty = Command::cargo_bin("symbotree").unwrap();
    dirty
        .args([
            "--cache",
            db.to_str().unwrap(),
            "diff",
            file.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"changed_files\": 1"))
        .stdout(predicate::str::contains("\"changed_subtrees\": 1"))
        .stdout(predicate::str::contains("\"change\": \"modified\""));

    // The same edit is invisible to a structure-only comparison.
    let mut structural = Command::cargo_bin("symbotree").unwrap();
    structural
        .args([
            "--cache",
            db.to_str().unwrap(),
            "diff",
            "--structural",
            file.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"changed_files\": 0"));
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
