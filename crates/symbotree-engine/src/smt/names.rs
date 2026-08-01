//! Structural predicate name classifiers for ENGINE-402 gatekeeping.
//!
//! Risk-check detection reuses STREAM-303's [`is_risk_check_name`]. Order /
//! trade execution names are classified here so Boolean atoms can be bound
//! to Semantic Anchor markers without widening STREAM's public API.

use symbotree_stream::is_risk_check_name;

/// True when `name` denotes a pre-trade / structural risk-check boundary.
#[inline]
pub fn is_risk_boundary_name(name: &str) -> bool {
    is_risk_check_name(name)
}

/// True when `name` denotes an order / trade execution call site.
///
/// Used to encode the docx invariant
/// `P(OrderExecution) | P(RiskCheckPassed) = 1`
/// (equivalently: OrderExecution ⇒ RiskCheckPassed).
pub fn is_order_execution_name(name: &str) -> bool {
    let base = callee_basename(name);
    let lower = base.to_ascii_lowercase();
    matches!(
        base,
        "order_execute"
            | "OrderExecute"
            | "execute_order"
            | "ExecuteOrder"
            | "place_order"
            | "PlaceOrder"
            | "trade_execute"
            | "TradeExecute"
            | "execute_trade"
            | "ExecuteTrade"
            | "submit_order"
            | "SubmitOrder"
            | "send_order"
            | "SendOrder"
            | "OrderExecution"
    ) || lower.contains("order_execute")
        || lower.contains("execute_order")
        || lower.contains("trade_execute")
        || lower.ends_with("_order_exec")
        || lower == "orderexecution"
}

fn callee_basename(name: &str) -> &str {
    name.rsplit("::")
        .next()
        .unwrap_or(name)
        .rsplit('.')
        .next()
        .unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_risk_and_order_names() {
        assert!(is_risk_boundary_name("risk_check"));
        assert!(is_risk_boundary_name("validate_risk"));
        assert!(!is_risk_boundary_name("main"));

        assert!(is_order_execution_name("order_execute"));
        assert!(is_order_execution_name("OrderExecution"));
        assert!(is_order_execution_name("place_order"));
        assert!(is_order_execution_name("ns::trade_execute"));
        assert!(!is_order_execution_name("risk_check"));
        assert!(!is_order_execution_name("malloc"));
    }
}
