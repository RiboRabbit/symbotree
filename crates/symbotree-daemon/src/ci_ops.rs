//! CIOPS-2602: GitHub Actions management MCP tools (`ci-ops` allowlist).
//!
//! **DISCONTINUED** with the cinf plane — do not extend. Live private-plane
//! MCP is tinf (`TINF-2500`). See `docs/project-files/10-ciops/DISCONTINUED.md`.
//!
//! Historical: private Tailscale / `cinf` sessions only. Never on public
//! `autonomy-edge`. Token + repo allowlist come from env / token-file — never
//! from tool args.

use crate::platform::PlatformError;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::Read;

const DEFAULT_API_BASE: &str = "https://api.github.com";
const DEFAULT_LOG_MAX_CHARS: usize = 24_000;
const USER_AGENT: &str = "symbotreed-ciops/0.1";

/// Resolve GitHub token: `SYMBOTREE_GITHUB_TOKEN` → `GITHUB_TOKEN` →
/// `SYMBOTREE_GITHUB_TOKEN_FILE` (file contents).
pub fn resolve_github_token() -> Result<String, PlatformError> {
    if let Ok(token) = std::env::var("SYMBOTREE_GITHUB_TOKEN") {
        let t = token.trim().to_string();
        if !t.is_empty() {
            return Ok(t);
        }
    }
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        let t = token.trim().to_string();
        if !t.is_empty() {
            return Ok(t);
        }
    }
    if let Ok(path) = std::env::var("SYMBOTREE_GITHUB_TOKEN_FILE") {
        let path = path.trim();
        if !path.is_empty() {
            let text = std::fs::read_to_string(path).map_err(|err| {
                PlatformError::Message(format!("read SYMBOTREE_GITHUB_TOKEN_FILE {path}: {err}"))
            })?;
            let t = text.trim().to_string();
            if !t.is_empty() {
                return Ok(t);
            }
        }
    }
    Err(PlatformError::Message(
        "GitHub token missing: set SYMBOTREE_GITHUB_TOKEN, GITHUB_TOKEN, or \
         SYMBOTREE_GITHUB_TOKEN_FILE"
            .into(),
    ))
}

/// CSV of `owner/name` from `SYMBOTREE_GITHUB_REPO_ALLOWLIST`.
pub fn resolve_repo_allowlist() -> Result<BTreeSet<String>, PlatformError> {
    let raw = std::env::var("SYMBOTREE_GITHUB_REPO_ALLOWLIST").map_err(|_| {
        PlatformError::Message(
            "SYMBOTREE_GITHUB_REPO_ALLOWLIST is required (CSV of owner/name)".into(),
        )
    })?;
    let set: BTreeSet<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if set.is_empty() {
        return Err(PlatformError::Message(
            "SYMBOTREE_GITHUB_REPO_ALLOWLIST is empty".into(),
        ));
    }
    for repo in &set {
        validate_repo_name(repo)?;
    }
    Ok(set)
}

pub fn validate_repo_name(repo: &str) -> Result<(), PlatformError> {
    let mut parts = repo.split('/');
    let owner = parts.next().unwrap_or("");
    let name = parts.next().unwrap_or("");
    if parts.next().is_some()
        || owner.is_empty()
        || name.is_empty()
        || !owner
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return Err(PlatformError::Message(format!(
            "repo must look like owner/name (got: {repo})"
        )));
    }
    Ok(())
}

pub fn assert_repo_allowed(repo: &str, allow: &BTreeSet<String>) -> Result<(), PlatformError> {
    validate_repo_name(repo)?;
    if !allow.contains(repo) {
        return Err(PlatformError::Message(format!(
            "repo {repo} is not in SYMBOTREE_GITHUB_REPO_ALLOWLIST"
        )));
    }
    Ok(())
}

fn api_base() -> String {
    std::env::var("SYMBOTREE_GITHUB_API_BASE")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_API_BASE.to_string())
}

struct GitHubCtx {
    token: String,
    allow: BTreeSet<String>,
    api_base: String,
}

impl GitHubCtx {
    fn from_env() -> Result<Self, PlatformError> {
        Ok(Self {
            token: resolve_github_token()?,
            allow: resolve_repo_allowlist()?,
            api_base: api_base(),
        })
    }

    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, PlatformError> {
        let url = format!("{}{}", self.api_base, path);
        let builder = ureq::request(method, &url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .set("Accept", "application/vnd.github+json")
            .set("User-Agent", USER_AGENT)
            .set("X-GitHub-Api-Version", "2022-11-28");
        let resp = match body {
            Some(b) => builder.send_json(b),
            None => builder.call(),
        };
        match resp {
            Ok(r) => {
                let status = r.status();
                let text = r.into_string().unwrap_or_default();
                if text.trim().is_empty() {
                    return Ok(json!({ "ok": true, "http_status": status }));
                }
                match serde_json::from_str::<Value>(&text) {
                    Ok(v) => Ok(v),
                    Err(_) => Ok(json!({
                        "ok": true,
                        "http_status": status,
                        "raw": redact_secrets(&text),
                    })),
                }
            }
            Err(ureq::Error::Status(code, r)) => {
                let text = r.into_string().unwrap_or_default();
                Err(PlatformError::Message(format!(
                    "GitHub API {method} {path} failed ({code}): {}",
                    redact_secrets(&text)
                )))
            }
            Err(err) => Err(PlatformError::Message(format!(
                "GitHub API {method} {path} transport error: {err}"
            ))),
        }
    }

    fn download_bytes(&self, path: &str) -> Result<Vec<u8>, PlatformError> {
        let url = format!("{}{}", self.api_base, path);
        let resp = ureq::get(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .set("Accept", "application/vnd.github+json")
            .set("User-Agent", USER_AGENT)
            .set("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(|err| match err {
                ureq::Error::Status(code, r) => {
                    let text = r.into_string().unwrap_or_default();
                    PlatformError::Message(format!(
                        "GitHub download {path} failed ({code}): {}",
                        redact_secrets(&text)
                    ))
                }
                other => PlatformError::Message(format!("GitHub download {path}: {other}")),
            })?;
        let mut buf = Vec::new();
        resp.into_reader()
            .take(2_000_000)
            .read_to_end(&mut buf)
            .map_err(|err| PlatformError::Message(format!("read download body: {err}")))?;
        Ok(buf)
    }
}

/// Redact common token shapes from log / error text.
pub fn redact_secrets(text: &str) -> String {
    let mut out = text.to_string();
    for prefix in ["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_"] {
        let mut search_from = 0;
        while let Some(rel) = out[search_from..].find(prefix) {
            let idx = search_from + rel;
            let end = out[idx..]
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .map(|i| idx + i)
                .unwrap_or(out.len());
            out.replace_range(idx..end, &format!("{prefix}***"));
            search_from = idx + prefix.len() + 3;
            if search_from >= out.len() {
                break;
            }
        }
    }
    // Bearer tokens in headers / logs.
    let mut search_from = 0;
    while let Some(rel) = out[search_from..].find("Bearer ") {
        let idx = search_from + rel;
        let start = idx + "Bearer ".len();
        let end = out[start..]
            .find(|c: char| c.is_whitespace() || c == '"' || c == '\'')
            .map(|i| start + i)
            .unwrap_or(out.len().min(start + 64));
        if end > start {
            out.replace_range(start..end, "***");
            search_from = start + 3;
        } else {
            search_from = start;
        }
        if search_from >= out.len() {
            break;
        }
    }
    out
}

fn extract_zip_text_excerpt(bytes: &[u8], max_chars: usize) -> Result<String, PlatformError> {
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|err| PlatformError::Message(format!("open actions log zip: {err}")))?;
    let mut combined = String::new();
    let mut names: Vec<String> = (0..archive.len())
        .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();
    names.sort();
    for name in names {
        if combined.len() >= max_chars {
            break;
        }
        let mut file = archive
            .by_name(&name)
            .map_err(|err| PlatformError::Message(format!("zip entry {name}: {err}")))?;
        let mut buf = String::new();
        file.read_to_string(&mut buf)
            .map_err(|err| PlatformError::Message(format!("read zip entry {name}: {err}")))?;
        combined.push_str(&format!("----- {name} -----\n"));
        combined.push_str(&buf);
        if !combined.ends_with('\n') {
            combined.push('\n');
        }
    }
    if combined.len() > max_chars {
        combined.truncate(max_chars);
        combined.push_str("\n…[truncated]…\n");
    }
    Ok(redact_secrets(&combined))
}

#[derive(Debug, Clone, Deserialize)]
pub struct DispatchWorkflowRequest {
    /// `owner/name`
    pub repo: String,
    /// Workflow file name or ID (e.g. `n1.yml`).
    pub workflow: String,
    #[serde(default)]
    pub r#ref: Option<String>,
    #[serde(default)]
    pub inputs: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListWorkflowRunsRequest {
    pub repo: String,
    #[serde(default)]
    pub workflow: Option<String>,
    #[serde(default)]
    pub per_page: Option<u32>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GetWorkflowRunRequest {
    pub repo: String,
    pub run_id: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GetWorkflowLogsRequest {
    pub repo: String,
    pub run_id: u64,
    #[serde(default)]
    pub max_chars: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CancelWorkflowRunRequest {
    pub repo: String,
    pub run_id: u64,
}

pub fn dispatch_workflow(req: DispatchWorkflowRequest) -> Result<Value, PlatformError> {
    let ctx = GitHubCtx::from_env()?;
    assert_repo_allowed(&req.repo, &ctx.allow)?;
    let workflow = req.workflow.trim();
    if workflow.is_empty() {
        return Err(PlatformError::Message("workflow is required".into()));
    }
    let git_ref = req
        .r#ref
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("main");
    let mut body = json!({ "ref": git_ref });
    if let Some(inputs) = req.inputs {
        body["inputs"] = inputs;
    }
    let path = format!(
        "/repos/{}/actions/workflows/{}/dispatches",
        req.repo,
        urlencoding_path(workflow)
    );
    // 204 No Content on success.
    match ctx.request("POST", &path, Some(body)) {
        Ok(_) => Ok(json!({
            "ok": true,
            "tool": "dispatch_workflow",
            "repo": req.repo,
            "workflow": workflow,
            "ref": git_ref,
            "message": "workflow_dispatch accepted (HTTP 204)"
        })),
        Err(PlatformError::Message(msg)) if msg.contains("(422)") => {
            Err(PlatformError::Message(format!(
                "{msg}; hint: target workflow must declare `on: workflow_dispatch` \
                 (push/pull_request alone cannot be started via dispatch_workflow)"
            )))
        }
        Err(err) => Err(err),
    }
}

pub fn list_workflow_runs(req: ListWorkflowRunsRequest) -> Result<Value, PlatformError> {
    let ctx = GitHubCtx::from_env()?;
    assert_repo_allowed(&req.repo, &ctx.allow)?;
    let per_page = req.per_page.unwrap_or(10).clamp(1, 100);
    let mut q = format!("?per_page={per_page}");
    if let Some(status) = req
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        q.push_str(&format!("&status={status}"));
    }
    if let Some(branch) = req
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        q.push_str(&format!("&branch={branch}"));
    }
    let path = if let Some(wf) = req
        .workflow
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        format!(
            "/repos/{}/actions/workflows/{}/runs{q}",
            req.repo,
            urlencoding_path(wf)
        )
    } else {
        format!("/repos/{}/actions/runs{q}", req.repo)
    };
    let data = ctx.request("GET", &path, None)?;
    let total = data.get("total_count").cloned().unwrap_or(json!(null));
    let runs = data
        .get("workflow_runs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|run| {
                    json!({
                        "id": run.get("id"),
                        "name": run.get("name"),
                        "display_title": run.get("display_title"),
                        "status": run.get("status"),
                        "conclusion": run.get("conclusion"),
                        "html_url": run.get("html_url"),
                        "head_branch": run.get("head_branch"),
                        "event": run.get("event"),
                        "created_at": run.get("created_at"),
                        "updated_at": run.get("updated_at"),
                        "path": run.get("path"),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(json!({
        "ok": true,
        "tool": "list_workflow_runs",
        "repo": req.repo,
        "total_count": total,
        "workflow_runs": runs,
    }))
}

pub fn get_workflow_run(req: GetWorkflowRunRequest) -> Result<Value, PlatformError> {
    let ctx = GitHubCtx::from_env()?;
    assert_repo_allowed(&req.repo, &ctx.allow)?;
    let path = format!("/repos/{}/actions/runs/{}", req.repo, req.run_id);
    let run = ctx.request("GET", &path, None)?;
    Ok(json!({
        "ok": true,
        "tool": "get_workflow_run",
        "repo": req.repo,
        "run_id": req.run_id,
        "run": {
            "id": run.get("id"),
            "name": run.get("name"),
            "display_title": run.get("display_title"),
            "status": run.get("status"),
            "conclusion": run.get("conclusion"),
            "html_url": run.get("html_url"),
            "head_branch": run.get("head_branch"),
            "head_sha": run.get("head_sha"),
            "event": run.get("event"),
            "path": run.get("path"),
            "created_at": run.get("created_at"),
            "updated_at": run.get("updated_at"),
            "run_attempt": run.get("run_attempt"),
        },
    }))
}

pub fn get_workflow_logs(req: GetWorkflowLogsRequest) -> Result<Value, PlatformError> {
    let ctx = GitHubCtx::from_env()?;
    assert_repo_allowed(&req.repo, &ctx.allow)?;
    let max_chars = req
        .max_chars
        .unwrap_or(DEFAULT_LOG_MAX_CHARS)
        .clamp(1_000, 100_000);

    let jobs_path = format!("/repos/{}/actions/runs/{}/jobs", req.repo, req.run_id);
    let jobs_raw = ctx.request("GET", &jobs_path, None)?;
    let jobs = jobs_raw
        .get("jobs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|job| {
                    let steps = job
                        .get("steps")
                        .and_then(|v| v.as_array())
                        .map(|steps| {
                            steps
                                .iter()
                                .map(|s| {
                                    json!({
                                        "name": s.get("name"),
                                        "status": s.get("status"),
                                        "conclusion": s.get("conclusion"),
                                        "number": s.get("number"),
                                    })
                                })
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    json!({
                        "id": job.get("id"),
                        "name": job.get("name"),
                        "status": job.get("status"),
                        "conclusion": job.get("conclusion"),
                        "html_url": job.get("html_url"),
                        "steps": steps,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let logs_path = format!("/repos/{}/actions/runs/{}/logs", req.repo, req.run_id);
    let (excerpt, logs_error) = match ctx.download_bytes(&logs_path) {
        Ok(bytes) => match extract_zip_text_excerpt(&bytes, max_chars) {
            Ok(text) => (Some(text), None),
            Err(err) => (None, Some(err.to_string())),
        },
        Err(err) => (None, Some(err.to_string())),
    };

    Ok(json!({
        "ok": true,
        "tool": "get_workflow_logs",
        "repo": req.repo,
        "run_id": req.run_id,
        "jobs": jobs,
        "log_excerpt": excerpt,
        "log_error": logs_error,
        "max_chars": max_chars,
    }))
}

pub fn cancel_workflow_run(req: CancelWorkflowRunRequest) -> Result<Value, PlatformError> {
    let ctx = GitHubCtx::from_env()?;
    assert_repo_allowed(&req.repo, &ctx.allow)?;
    let path = format!("/repos/{}/actions/runs/{}/cancel", req.repo, req.run_id);
    let _ = ctx.request("POST", &path, None)?;
    Ok(json!({
        "ok": true,
        "tool": "cancel_workflow_run",
        "repo": req.repo,
        "run_id": req.run_id,
        "message": "cancel requested"
    }))
}

fn urlencoding_path(segment: &str) -> String {
    // Workflow file names are simple; encode only what GitHub requires.
    segment
        .chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' => c.to_string(),
            other => format!("%{:02X}", other as u8),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;

    // Serialize env-mutating tests.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn validate_repo_name_accepts_owner_name() {
        assert!(validate_repo_name("RiboRabbit/cinf").is_ok());
        assert!(validate_repo_name("bad").is_err());
        assert!(validate_repo_name("a/b/c").is_err());
    }

    #[test]
    fn assert_repo_allowed_enforces_allowlist() {
        let allow = BTreeSet::from(["RiboRabbit/cinf".into(), "RiboRabbit/tinf".into()]);
        assert!(assert_repo_allowed("RiboRabbit/cinf", &allow).is_ok());
        assert!(assert_repo_allowed("RiboRabbit/symbotree", &allow).is_err());
    }

    #[test]
    fn redact_secrets_masks_pats() {
        let s = redact_secrets(
            "token=ghp_abcdefghijklmnopqrstuvwxyz012345 and Bearer abcdefghijklmnop",
        );
        assert!(!s.contains("ghp_abcdefghijklmnopqrstuvwxyz012345"));
        assert!(s.contains("ghp_***"));
        assert!(s.contains("Bearer ***"));
    }

    #[test]
    fn resolve_token_and_allowlist_from_env() {
        let _g = ENV_LOCK.lock().unwrap();
        std::env::set_var("SYMBOTREE_GITHUB_TOKEN", "test-token-value");
        std::env::set_var(
            "SYMBOTREE_GITHUB_REPO_ALLOWLIST",
            "RiboRabbit/cinf, RiboRabbit/tinf",
        );
        let token = resolve_github_token().unwrap();
        assert_eq!(token, "test-token-value");
        let allow = resolve_repo_allowlist().unwrap();
        assert!(allow.contains("RiboRabbit/cinf"));
        assert!(allow.contains("RiboRabbit/tinf"));
        std::env::remove_var("SYMBOTREE_GITHUB_TOKEN");
        std::env::remove_var("SYMBOTREE_GITHUB_REPO_ALLOWLIST");
    }

    #[test]
    fn resolve_token_from_file() {
        let _g = ENV_LOCK.lock().unwrap();
        std::env::remove_var("SYMBOTREE_GITHUB_TOKEN");
        std::env::remove_var("GITHUB_TOKEN");
        let dir = tempfile::tempdir().unwrap();
        let path: PathBuf = dir.path().join("gh.token");
        std::fs::write(&path, "file-token\n").unwrap();
        std::env::set_var(
            "SYMBOTREE_GITHUB_TOKEN_FILE",
            path.to_string_lossy().as_ref(),
        );
        assert_eq!(resolve_github_token().unwrap(), "file-token");
        std::env::remove_var("SYMBOTREE_GITHUB_TOKEN_FILE");
    }
}
