//! Scenario catalog loaded from `tests/benchmarks/scenarios/manifest.json`.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// DoD: harness must contain exactly 50 multi-language scenarios.
pub const SCENARIO_COUNT: usize = 50;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioCategory {
    VulnerabilityPatching,
    CodeRefactoring,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioLanguage {
    Python,
    Cpp,
    Go,
}

impl ScenarioLanguage {
    pub fn as_core(self) -> symbotree_core::Language {
        match self {
            Self::Python => symbotree_core::Language::Python,
            Self::Cpp => symbotree_core::Language::Cpp,
            Self::Go => symbotree_core::Language::Go,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Scenario {
    pub id: String,
    pub category: ScenarioCategory,
    pub language: ScenarioLanguage,
    pub path: String,
    pub target_name: String,
    pub replacement_kind: String,
    #[serde(default)]
    pub expect_contains: Vec<String>,
    #[serde(default)]
    pub forbid_contains: Vec<String>,
    #[serde(default)]
    pub compile: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScenarioManifest {
    pub ticket: String,
    pub title: String,
    pub scenario_count: usize,
    pub scenarios: Vec<Scenario>,
}

/// Resolve the scenarios directory relative to this crate (`CARGO_MANIFEST_DIR`).
pub fn scenarios_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scenarios")
}

pub fn load_manifest() -> Result<ScenarioManifest> {
    load_manifest_from(&scenarios_dir())
}

pub fn load_manifest_from(dir: &Path) -> Result<ScenarioManifest> {
    let path = dir.join("manifest.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("read scenario manifest {}", path.display()))?;
    let manifest: ScenarioManifest =
        serde_json::from_str(&text).context("parse scenario manifest JSON")?;
    if manifest.scenarios.len() != SCENARIO_COUNT {
        bail!(
            "QA-1202 requires exactly {SCENARIO_COUNT} scenarios, found {}",
            manifest.scenarios.len()
        );
    }
    if manifest.scenario_count != SCENARIO_COUNT {
        bail!(
            "manifest scenario_count={} does not match DoD {SCENARIO_COUNT}",
            manifest.scenario_count
        );
    }
    for scenario in &manifest.scenarios {
        let file = dir.join(&scenario.path);
        if !file.is_file() {
            bail!(
                "scenario {} missing source file {}",
                scenario.id,
                file.display()
            );
        }
    }
    Ok(manifest)
}

impl Scenario {
    pub fn source_path(&self) -> PathBuf {
        scenarios_dir().join(&self.path)
    }

    pub fn read_source(&self) -> Result<String> {
        std::fs::read_to_string(self.source_path())
            .with_context(|| format!("read scenario source {}", self.path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_has_exactly_fifty_polyglot_scenarios() {
        let manifest = load_manifest().unwrap();
        assert_eq!(manifest.ticket, "QA-1202");
        assert_eq!(manifest.scenarios.len(), 50);
        let mut langs = std::collections::BTreeSet::new();
        let mut cats = std::collections::BTreeSet::new();
        for s in &manifest.scenarios {
            langs.insert(format!("{:?}", s.language));
            cats.insert(format!("{:?}", s.category));
        }
        assert!(langs.contains("Python"));
        assert!(langs.contains("Cpp"));
        assert!(langs.contains("Go"));
        assert!(cats.contains("VulnerabilityPatching"));
        assert!(cats.contains("CodeRefactoring"));
    }
}
