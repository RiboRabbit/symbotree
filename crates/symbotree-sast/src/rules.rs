//! AST pattern rules for unsafe / unsanitized call and function sites.

use serde::{Deserialize, Serialize};

/// Finding severity mapped into SARIF `level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Note,
}

impl Severity {
    pub fn as_sarif_level(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Note => "note",
        }
    }
}

/// One deterministic AST pattern rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SastRule {
    pub id: &'static str,
    pub name: &'static str,
    pub short_description: &'static str,
    pub severity: Severity,
    /// Exact identifier spellings (case-sensitive first, then lowercased).
    #[serde(skip_serializing)]
    pub names: &'static [&'static str],
}

/// Default CI-1003 rule table: unsafe string execution, classic C overflows,
/// command injection, eval/exec, and raw SQL concatenation helpers.
///
/// SECURITY-801 network/disk sinks live in [`supply_chain_rules`] so CI-1003
/// differential SAST behaviour stays unchanged.
pub fn default_rules() -> &'static [SastRule] {
    &DEFAULT_RULES
}

/// CI-1003 rules plus supply-chain network egress / disk-access sinks.
pub fn supply_chain_rules() -> &'static [SastRule] {
    &SUPPLY_CHAIN_RULES
}

/// Rule ids that constitute supply-chain attack surfaces when newly introduced
/// by a dependency version bump (SECURITY-801).
pub fn supply_chain_rule_ids() -> &'static [&'static str] {
    &[
        "cmd-injection",
        "eval-exec",
        "raw-sql",
        "network-egress",
        "disk-access",
    ]
}

/// True when `rule_id` is a SECURITY-801 supply-chain sink category.
pub fn is_supply_chain_rule(rule_id: &str) -> bool {
    supply_chain_rule_ids().contains(&rule_id)
}

const DEFAULT_RULES: [SastRule; 6] = [
    SastRule {
        id: "unsafe-strcpy",
        name: "Unsafe string copy",
        short_description: "Use of strcpy/strcat/gets without bounds checking",
        severity: Severity::Error,
        names: &["strcpy", "strcat", "gets", "strncpy"],
    },
    SastRule {
        id: "unsafe-sprintf",
        name: "Unsafe sprintf formatting",
        short_description: "Use of sprintf/vsprintf that can overflow the destination buffer",
        severity: Severity::Error,
        names: &["sprintf", "vsprintf"],
    },
    SastRule {
        id: "cmd-injection",
        name: "Command injection / unsafe string execution",
        short_description: "Unsanitized string passed to a process-execution API",
        severity: Severity::Error,
        names: &[
            "system", "popen", "exec", "execl", "execv", "execlp", "execvp", "execve",
        ],
    },
    SastRule {
        id: "eval-exec",
        name: "Dynamic code evaluation",
        short_description: "Runtime evaluation of attacker-controlled strings",
        severity: Severity::Error,
        names: &["eval", "exec"],
    },
    SastRule {
        id: "raw-sql",
        name: "Unsanitized SQL construction",
        short_description: "Raw SQL execution / concatenation over unsanitized inputs",
        severity: Severity::Error,
        names: &[
            "RawSQLExecution",
            "execute_sql",
            "sqlite3_exec",
            "PQexec",
            "mysql_query",
        ],
    },
    SastRule {
        id: "unsanitized-copy",
        name: "Unsanitized user-buffer copy",
        short_description: "User-controlled buffer copied without sanitization",
        severity: Severity::Error,
        names: &["copy_user", "unsafe_copy", "memcpy"],
    },
];

const SUPPLY_CHAIN_RULES: [SastRule; 8] = [
    SastRule {
        id: "unsafe-strcpy",
        name: "Unsafe string copy",
        short_description: "Use of strcpy/strcat/gets without bounds checking",
        severity: Severity::Error,
        names: &["strcpy", "strcat", "gets", "strncpy"],
    },
    SastRule {
        id: "unsafe-sprintf",
        name: "Unsafe sprintf formatting",
        short_description: "Use of sprintf/vsprintf that can overflow the destination buffer",
        severity: Severity::Error,
        names: &["sprintf", "vsprintf"],
    },
    SastRule {
        id: "cmd-injection",
        name: "Command injection / unsafe string execution",
        short_description: "Unsanitized string passed to a process-execution API",
        severity: Severity::Error,
        names: &[
            "system", "popen", "exec", "execl", "execv", "execlp", "execvp", "execve",
        ],
    },
    SastRule {
        id: "eval-exec",
        name: "Dynamic code evaluation",
        short_description: "Runtime evaluation of attacker-controlled strings",
        severity: Severity::Error,
        names: &["eval", "exec"],
    },
    SastRule {
        id: "raw-sql",
        name: "Unsanitized SQL construction",
        short_description: "Raw SQL execution / concatenation over unsanitized inputs",
        severity: Severity::Error,
        names: &[
            "RawSQLExecution",
            "execute_sql",
            "sqlite3_exec",
            "PQexec",
            "mysql_query",
        ],
    },
    SastRule {
        id: "unsanitized-copy",
        name: "Unsanitized user-buffer copy",
        short_description: "User-controlled buffer copied without sanitization",
        severity: Severity::Error,
        names: &["copy_user", "unsafe_copy", "memcpy"],
    },
    SastRule {
        id: "network-egress",
        name: "Outbound network / socket access",
        short_description: "New outbound network socket or HTTP client capability",
        severity: Severity::Error,
        names: &[
            "socket",
            "connect",
            "sendto",
            "recvfrom",
            "curl_easy_perform",
            "curl_easy_init",
            "getaddrinfo",
            "URLSession",
            "http_get",
            "http_post",
            "requests",
            "urlopen",
        ],
    },
    SastRule {
        id: "disk-access",
        name: "Sensitive disk / filesystem write",
        short_description: "New filesystem write or truncate capability",
        severity: Severity::Error,
        names: &[
            "fopen",
            "open",
            "creat",
            "truncate",
            "fwrite",
            "write_file",
            "std_fs_write",
            "File_create",
        ],
    },
];

/// Return the first matching rule for a callee / function identifier.
pub fn match_rule<'a>(name: &str, rules: &'a [SastRule]) -> Option<&'a SastRule> {
    let base = callee_basename(name);
    let lower = base.to_ascii_lowercase();
    for rule in rules {
        for candidate in rule.names {
            if base == *candidate || lower == candidate.to_ascii_lowercase() {
                return Some(rule);
            }
        }
    }
    None
}

fn callee_basename(name: &str) -> &str {
    let after_colon = name.rsplit("::").next().unwrap_or(name);
    after_colon.rsplit('.').next().unwrap_or(after_colon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_system_command_injection() {
        let rule = match_rule("system", default_rules()).unwrap();
        assert_eq!(rule.id, "cmd-injection");
    }

    #[test]
    fn matches_strcpy_and_raw_sql() {
        assert_eq!(
            match_rule("strcpy", default_rules()).unwrap().id,
            "unsafe-strcpy"
        );
        assert_eq!(
            match_rule("RawSQLExecution", default_rules()).unwrap().id,
            "raw-sql"
        );
    }

    #[test]
    fn ignores_benign_helpers() {
        assert!(match_rule("accumulate", default_rules()).is_none());
        assert!(match_rule("describe", default_rules()).is_none());
    }

    #[test]
    fn supply_chain_rules_cover_network_and_disk() {
        assert!(match_rule("socket", default_rules()).is_none());
        assert_eq!(
            match_rule("socket", supply_chain_rules()).unwrap().id,
            "network-egress"
        );
        assert_eq!(
            match_rule("fopen", supply_chain_rules()).unwrap().id,
            "disk-access"
        );
        assert!(is_supply_chain_rule("network-egress"));
    }
}
