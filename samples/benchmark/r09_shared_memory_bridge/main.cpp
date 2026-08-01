// enterprise fixture r09_shared_memory_bridge (STREAM-304)

int orphan_helper_0(int x) {
    int tmp = x + 0;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
}
int core_util_0(int a, int b) {
    int total = a;
    for (int i = 0; i < b; ++i) {
        total += orphan_helper_0(i);
        if (total > 50) { total -= 1; }
        else if (total < 0) { total = 0; }
    }
    return total;
}
int risk_check_0(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
}
int order_execute_0(int qty) {
    if (!risk_check_0(qty)) { return -1; }
    return core_util_0(qty, 3);
}

int orphan_helper_1(int x) {
    int tmp = x + 1;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
}
int core_util_1(int a, int b) {
    int total = a;
    for (int i = 0; i < b; ++i) {
        total += orphan_helper_1(i);
        if (total > 50) { total -= 1; }
        else if (total < 0) { total = 0; }
    }
    return total;
}
int risk_check_1(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
}
int order_execute_1(int qty) {
    if (!risk_check_1(qty)) { return -1; }
    return core_util_1(qty, 3);
}

int orphan_helper_2(int x) {
    int tmp = x + 2;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
}
int core_util_2(int a, int b) {
    int total = a;
    for (int i = 0; i < b; ++i) {
        total += orphan_helper_2(i);
        if (total > 50) { total -= 1; }
        else if (total < 0) { total = 0; }
    }
    return total;
}
int risk_check_2(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
}
int order_execute_2(int qty) {
    if (!risk_check_2(qty)) { return -1; }
    return core_util_2(qty, 3);
}

int orphan_helper_3(int x) {
    int tmp = x + 3;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
}
int core_util_3(int a, int b) {
    int total = a;
    for (int i = 0; i < b; ++i) {
        total += orphan_helper_3(i);
        if (total > 50) { total -= 1; }
        else if (total < 0) { total = 0; }
    }
    return total;
}
int risk_check_3(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
}
int order_execute_3(int qty) {
    if (!risk_check_3(qty)) { return -1; }
    return core_util_3(qty, 3);
}

int orphan_helper_4(int x) {
    int tmp = x + 4;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
}
int core_util_4(int a, int b) {
    int total = a;
    for (int i = 0; i < b; ++i) {
        total += orphan_helper_4(i);
        if (total > 50) { total -= 1; }
        else if (total < 0) { total = 0; }
    }
    return total;
}
int risk_check_4(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
}
int order_execute_4(int qty) {
    if (!risk_check_4(qty)) { return -1; }
    return core_util_4(qty, 3);
}

int orphan_helper_5(int x) {
    int tmp = x + 5;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
}
int core_util_5(int a, int b) {
    int total = a;
    for (int i = 0; i < b; ++i) {
        total += orphan_helper_5(i);
        if (total > 50) { total -= 1; }
        else if (total < 0) { total = 0; }
    }
    return total;
}
int risk_check_5(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
}
int order_execute_5(int qty) {
    if (!risk_check_5(qty)) { return -1; }
    return core_util_5(qty, 3);
}

int orphan_helper_6(int x) {
    int tmp = x + 6;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
}
int core_util_6(int a, int b) {
    int total = a;
    for (int i = 0; i < b; ++i) {
        total += orphan_helper_6(i);
        if (total > 50) { total -= 1; }
        else if (total < 0) { total = 0; }
    }
    return total;
}
int risk_check_6(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
}
int order_execute_6(int qty) {
    if (!risk_check_6(qty)) { return -1; }
    return core_util_6(qty, 3);
}

int orphan_helper_7(int x) {
    int tmp = x + 7;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
}
int core_util_7(int a, int b) {
    int total = a;
    for (int i = 0; i < b; ++i) {
        total += orphan_helper_7(i);
        if (total > 50) { total -= 1; }
        else if (total < 0) { total = 0; }
    }
    return total;
}
int risk_check_7(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
}
int order_execute_7(int qty) {
    if (!risk_check_7(qty)) { return -1; }
    return core_util_7(qty, 3);
}

int main(void) {
    int acc = 0;
    acc += order_execute_0(2);
    acc += order_execute_1(3);
    return acc;
}
