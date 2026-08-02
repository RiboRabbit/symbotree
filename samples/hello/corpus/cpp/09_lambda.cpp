// Count positives via a lambda.
#include <algorithm>
#include <vector>

int count_positive(std::vector<int> items) {
    return static_cast<int>(std::count_if(items.begin(), items.end(), [](int n) {
        return n > 0;
    }));
}
