//! Decoder admission gate (DECODER-501).
//!
//! ENGINE-402/403 must approve a SurgeryIntent batch before the Local AST
//! Surgery Decoder may mutate source. This module enforces that invariant
//! without reworking SMT / BMC logic.

use serde::{Deserialize, Serialize};
use symbotree_core::SurgeryIntent;
use symbotree_engine::{GateVerdict, GatekeepingReport};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AdmissionError {
    #[error(
        "decoder admission denied: SMT verdict={verdict}, decoder_admitted={decoder_admitted}"
    )]
    Denied {
        verdict: String,
        decoder_admitted: bool,
    },
    #[error("decoder admission denied: approved intent list is empty")]
    EmptyApproved,
}

/// Snapshot of the admission decision consumed by the decoder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdmissionGate {
    pub admitted: bool,
    pub verdict: String,
    pub approved_count: usize,
    pub rejected_count: usize,
}

impl AdmissionGate {
    pub fn from_report(report: &GatekeepingReport) -> Self {
        Self {
            admitted: report.decoder_admitted && matches!(report.verdict, GateVerdict::Approved),
            verdict: format!("{:?}", report.verdict).to_ascii_lowercase(),
            approved_count: report.approved_intents.len(),
            rejected_count: report.rejected_intents.len(),
        }
    }
}

/// Return SMT-approved intents only when the decoder is admitted.
pub fn admit_approved_intents(
    report: &GatekeepingReport,
) -> Result<Vec<SurgeryIntent>, AdmissionError> {
    let gate = AdmissionGate::from_report(report);
    if !gate.admitted {
        return Err(AdmissionError::Denied {
            verdict: gate.verdict,
            decoder_admitted: report.decoder_admitted,
        });
    }
    if report.approved_intents.is_empty() {
        return Err(AdmissionError::EmptyApproved);
    }
    Ok(report.approved_intents.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::{NodeHash, SurgeryOp};
    use symbotree_engine::GateVerdict;

    fn sample_intent() -> SurgeryIntent {
        SurgeryIntent {
            target_hash: NodeHash::from_bytes(b"target"),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "test".into(),
        }
    }

    #[test]
    fn admits_approved_batch() {
        let mut report = GatekeepingReport::poisoned();
        report.verdict = GateVerdict::Approved;
        report.decoder_admitted = true;
        report.approved_intents = vec![sample_intent()];
        report.rejected_intents = vec![];
        let intents = admit_approved_intents(&report).unwrap();
        assert_eq!(intents.len(), 1);
    }

    #[test]
    fn rejects_unapproved_batch() {
        let mut report = GatekeepingReport::poisoned();
        report.verdict = GateVerdict::Rejected;
        report.decoder_admitted = false;
        report.rejected_intents = vec![sample_intent()];
        assert!(admit_approved_intents(&report).is_err());
    }
}
