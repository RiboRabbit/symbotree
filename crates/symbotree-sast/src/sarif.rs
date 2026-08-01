//! SARIF 2.1.0 emission for GitHub code-scanning PR annotations.

use crate::rules::default_rules;
use crate::scan::SastFinding;
use serde_json::{json, Value};

/// SARIF version string.
pub const SARIF_VERSION: &str = "2.1.0";

/// Official SARIF 2.1.0 schema URI consumed by `github/codeql-action/upload-sarif`.
pub const SARIF_SCHEMA_URI: &str =
    "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json";

/// Convert findings into a SARIF 2.1.0 document.
pub fn findings_to_sarif(findings: &[SastFinding]) -> Value {
    let rules: Vec<Value> = default_rules()
        .iter()
        .map(|rule| {
            json!({
                "id": rule.id,
                "name": rule.name,
                "shortDescription": { "text": rule.short_description },
                "defaultConfiguration": {
                    "level": rule.severity.as_sarif_level(),
                },
                "properties": {
                    "tags": ["security", "sast", "symbotree", "ci-1003"],
                },
            })
        })
        .collect();

    let results: Vec<Value> = findings
        .iter()
        .map(|finding| {
            // GitHub SARIF annotations are 1-based; AstNode rows are 0-based.
            let start_line = finding.start_row.saturating_add(1);
            let end_line = finding.end_row.saturating_add(1);
            let start_column = finding.start_column.saturating_add(1);
            let end_column = finding.end_column.saturating_add(1);
            json!({
                "ruleId": finding.rule_id,
                "level": finding.severity.as_sarif_level(),
                "message": { "text": finding.message },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": {
                            "uri": finding.path,
                            "uriBaseId": "%SRCROOT%",
                        },
                        "region": {
                            "startLine": start_line,
                            "startColumn": start_column,
                            "endLine": end_line,
                            "endColumn": end_column,
                        },
                    }
                }],
                "partialFingerprints": {
                    "primaryLocationLineHash": format!(
                        "{}:{}:{}",
                        finding.node_hash.as_str(),
                        finding.node_id,
                        finding.matched_name
                    ),
                },
                "properties": {
                    "nodeId": finding.node_id,
                    "nodeHash": finding.node_hash.as_str(),
                    "matchedName": finding.matched_name,
                    "changeKind": finding.change_kind,
                    "changedSubtreeRootId": finding.changed_subtree_root_id,
                },
            })
        })
        .collect();

    json!({
        "$schema": SARIF_SCHEMA_URI,
        "version": SARIF_VERSION,
        "runs": [{
            "tool": {
                "driver": {
                    "name": "symbotree-sast",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": "https://github.com/RiboRabbit/symbotree",
                    "rules": rules,
                }
            },
            "results": results,
            "columnKind": "utf16CodeUnits",
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Severity;
    use crate::scan::SastFinding;
    use symbotree_core::NodeHash;

    #[test]
    fn sarif_targets_offending_line() {
        let finding = SastFinding {
            rule_id: "cmd-injection".into(),
            severity: Severity::Error,
            message: "test".into(),
            path: "samples/sast/unsafe_exec.c".into(),
            matched_name: "system".into(),
            node_id: 42,
            node_hash: NodeHash("abc".into()),
            start_byte: 10,
            end_byte: 20,
            start_row: 11,
            start_column: 4,
            end_row: 11,
            end_column: 24,
            change_kind: "modified".into(),
            changed_subtree_root_id: Some(7),
        };
        let doc = findings_to_sarif(&[finding]);
        assert_eq!(doc["version"], SARIF_VERSION);
        let region = &doc["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["region"];
        assert_eq!(region["startLine"], 12);
        assert_eq!(region["startColumn"], 5);
        assert_eq!(
            doc["runs"][0]["results"][0]["ruleId"],
            "cmd-injection"
        );
    }
}
