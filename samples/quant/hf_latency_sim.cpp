// QUANT-904 high-frequency latency simulation fixture.
// Signal generation → risk_check → order_execute (TTFT-equivalent path).
// bpftime probes attach to these AST nodes and map latency to H_node.

#include <vector>

std::vector<int> moving_average_crossover(
    const std::vector<double>& prices,
    int short_window,
    int long_window
) {
    std::vector<int> signal;
    signal.reserve(prices.size());
    for (std::size_t idx = 0; idx < prices.size(); ++idx) {
        double ma_short = 0.0;
        double ma_long = 0.0;
        if (idx + 1 >= static_cast<std::size_t>(short_window)) {
            for (int i = 0; i < short_window; ++i) {
                ma_short += prices[idx - static_cast<std::size_t>(i)];
            }
            ma_short /= static_cast<double>(short_window);
        }
        if (idx + 1 >= static_cast<std::size_t>(long_window)) {
            for (int i = 0; i < long_window; ++i) {
                ma_long += prices[idx - static_cast<std::size_t>(i)];
            }
            ma_long /= static_cast<double>(long_window);
        }
        signal.push_back(ma_short > ma_long ? 1 : -1);
    }
    return signal;
}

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
