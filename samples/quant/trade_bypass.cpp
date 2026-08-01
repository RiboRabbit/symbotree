// QUANT-903 flawed fixture: exception branch bypasses pre-trade risk check.
// Z3 BMC must flag P(OrderExecution)|P(RiskCheckPassed) != 1 and block emission.

int risk_check(int exposure) {
    if (exposure < 0) {
        return -1;
    }
    return 0;
}

int order_execute(int qty) {
    return qty;
}

int quant_trade_entry(int exposure, int qty) {
    try {
        if (risk_check(exposure) != 0) {
            throw 1;
        }
        return order_execute(qty);
    } catch (...) {
        // Injected flaw: order execution without RiskCheckPassed on this path
        return order_execute(qty);
    }
}
