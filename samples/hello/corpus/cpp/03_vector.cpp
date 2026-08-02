#include <vector>

int sum(const std::vector<int>& items) {
    int total = 0;
    for (int value : items) {
        total += value; // accumulate
    }
    return total;
}
