//! Capability-based Local ↔ Cloud LLM routing (ENGINE-401).
//!
//! The router toggles between Local LLMs (Llama-3 / Mistral class) and Cloud
//! LLMs (GPT-4o / Claude class) from dynamic [`CapabilityRequirements`]. It
//! never chooses a backend that would regenerate raw syntax — only structural
//! intent interpreters are admitted.

use crate::backend::{
    BackendKind, CapabilityRequirements, CloudLlmBackend, IntentBackend, LocalLlmBackend,
    MockBackend,
};
use crate::vram::VRAM_SOFT_TARGET_BYTES;
use serde::{Deserialize, Serialize};

/// Explicit routing policy knobs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouterConfig {
    /// Force a backend regardless of capabilities (`None` = automatic).
    pub force: Option<BackendKind>,
    /// Prefer local when VRAM headroom is adequate.
    pub prefer_local: bool,
    /// Local context-token soft limit before escalating to cloud.
    pub local_context_limit: u32,
}

impl Default for RouterConfig {
    fn default() -> Self {
        Self {
            force: None,
            prefer_local: true,
            local_context_limit: 8192,
        }
    }
}

/// Decision record returned alongside the selected backend kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingDecision {
    pub selected: BackendKind,
    pub reason: String,
}

/// Route to Local / Cloud / Mock from capability requirements.
pub fn route(reqs: &CapabilityRequirements, config: &RouterConfig) -> RoutingDecision {
    if let Some(force) = config.force {
        return RoutingDecision {
            selected: force,
            reason: format!("forced backend {force:?}"),
        };
    }

    if reqs.require_local {
        return RoutingDecision {
            selected: BackendKind::Local,
            reason: "capability requires local-only processing".into(),
        };
    }

    if reqs.needs_large_context || reqs.context_tokens > config.local_context_limit {
        return RoutingDecision {
            selected: BackendKind::Cloud,
            reason: format!(
                "context_tokens={} exceeds local limit {}",
                reqs.context_tokens, config.local_context_limit
            ),
        };
    }

    if let Some(vram) = reqs.local_vram_bytes {
        if vram < VRAM_SOFT_TARGET_BYTES / 2 {
            return RoutingDecision {
                selected: BackendKind::Cloud,
                reason: format!("local VRAM {vram} below half soft target; escalate to cloud"),
            };
        }
    }

    if config.prefer_local {
        RoutingDecision {
            selected: BackendKind::Local,
            reason: "prefer local LLM within VRAM / context envelope".into(),
        }
    } else if reqs.needs_structured_tools {
        RoutingDecision {
            selected: BackendKind::Cloud,
            reason: "structured tool output preferred on cloud".into(),
        }
    } else {
        RoutingDecision {
            selected: BackendKind::Mock,
            reason: "no preference matched; deterministic mock".into(),
        }
    }
}

/// Owned backend instances selected by the router.
pub enum RoutedBackend {
    Mock(MockBackend),
    Local(LocalLlmBackend),
    Cloud(CloudLlmBackend),
}

impl RoutedBackend {
    pub fn kind(&self) -> BackendKind {
        match self {
            Self::Mock(b) => b.kind(),
            Self::Local(b) => b.kind(),
            Self::Cloud(b) => b.kind(),
        }
    }

    pub fn actual_kind(&self) -> BackendKind {
        self.as_intent_backend().actual_kind()
    }

    pub fn as_intent_backend(&self) -> &dyn IntentBackend {
        match self {
            Self::Mock(b) => b,
            Self::Local(b) => b,
            Self::Cloud(b) => b,
        }
    }
}

/// Build the concrete backend for a routing decision.
///
/// Local/Cloud backends fall back to their internal mock path when the
/// runtime/credentials are absent, keeping CI offline-deterministic.
pub fn materialize(decision: &RoutingDecision) -> RoutedBackend {
    match decision.selected {
        BackendKind::Mock => RoutedBackend::Mock(MockBackend),
        BackendKind::Local => RoutedBackend::Local(LocalLlmBackend::default()),
        BackendKind::Cloud => RoutedBackend::Cloud(CloudLlmBackend::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_context_routes_to_cloud() {
        let reqs = CapabilityRequirements {
            context_tokens: 32_000,
            needs_large_context: true,
            ..Default::default()
        };
        let decision = route(&reqs, &RouterConfig::default());
        assert_eq!(decision.selected, BackendKind::Cloud);
    }

    #[test]
    fn require_local_wins() {
        let reqs = CapabilityRequirements {
            require_local: true,
            needs_large_context: true,
            ..Default::default()
        };
        let decision = route(&reqs, &RouterConfig::default());
        assert_eq!(decision.selected, BackendKind::Local);
    }

    #[test]
    fn materialized_local_reports_mock_actual() {
        let decision = route(
            &CapabilityRequirements {
                context_tokens: 1024,
                require_local: true,
                needs_large_context: false,
                needs_structured_tools: false,
                local_vram_bytes: None,
            },
            &RouterConfig::default(),
        );
        let backend = materialize(&decision);
        assert_eq!(backend.kind(), BackendKind::Local);
        assert_eq!(backend.actual_kind(), BackendKind::Mock);
    }

    #[test]
    fn force_mock() {
        let decision = route(
            &CapabilityRequirements::default(),
            &RouterConfig {
                force: Some(BackendKind::Mock),
                ..Default::default()
            },
        );
        assert_eq!(decision.selected, BackendKind::Mock);
    }
}
