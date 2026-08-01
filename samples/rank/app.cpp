// STREAM-302 centrality fixture: main drives core_util; orphan_helper is unused.
int orphan_helper(int x) {
    return x + 1;
}

int core_util(int x) {
    if (x > 0) {
        return x * 2;
    }
    return 0;
}

int main() {
    int a = core_util(1);
    int b = core_util(a);
    if (b > 0) {
        return core_util(b);
    }
    return core_util(0);
}
