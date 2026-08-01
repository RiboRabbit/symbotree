// QA-1202 refactoring: host stub awaiting native C++ kernel
#include <vector>
double PandasPipeline_02(const std::vector<double>& rows) {
    // Placeholder pandas-bridge: sum via naive loop awaiting codegen port
    double total = 0.0;
    for (size_t i = 0; i < rows.size(); ++i) {
        total += rows[i];
    }
    return total;
}
int main() {
    std::vector<double> rows = {1.0, 2.0, 3.0};
    return PandasPipeline_02(rows) > 0.0 ? 0 : 1;
}
