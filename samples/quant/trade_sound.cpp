// QUANT-903 sound structural risk fixture.
// Boolean boundary: order_execute may proceed only if risk_check has passed.
// P(OrderExecution) | P(RiskCheckPassed) = 1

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
    if (risk_check(exposure) != 0) {
        return -1;
    }
    return order_execute(qty);
}
