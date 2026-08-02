// BOOTSTRAP-702 fixture: intentionally inefficient sorting loop injected into
// a Symbotree parser-adjacent hot path (AST node-offset ordering).
// The Stage 2 PGO / Pareto self-optimization loop must detect this bottleneck
// and rewrite it into an optimized native module (≥15% latency improvement).

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <vector>

// Parser-internal helper: sort AST node start offsets before cache upsert.
// Deliberately uses quadratic bubble sort to create a measurable PGO hotspot.
void parse_sort_node_offsets(std::vector<std::uint32_t>& offsets) {
    const std::size_t n = offsets.size();
    for (std::size_t i = 0; i < n; ++i) {
        for (std::size_t j = 0; j + 1 < n - i; ++j) {
            if (offsets[j] > offsets[j + 1]) {
                const std::uint32_t tmp = offsets[j];
                offsets[j] = offsets[j + 1];
                offsets[j + 1] = tmp;
            }
        }
    }
}

// Companion caching helper kept for host-parse / stream symbol recovery.
std::size_t cache_count_sorted_offsets(const std::vector<std::uint32_t>& offsets) {
    return offsets.size();
}
