# enterprise fixture r03_inventory_svc (STREAM-304)

def orphan_helper_0(x):
    tmp = x + 0
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_0(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_0(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_0(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_0(qty):
    if not risk_check_0(qty):
        return -1
    return core_util_0(qty, 3)


def orphan_helper_1(x):
    tmp = x + 1
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_1(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_1(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_1(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_1(qty):
    if not risk_check_1(qty):
        return -1
    return core_util_1(qty, 3)


def orphan_helper_2(x):
    tmp = x + 2
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_2(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_2(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_2(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_2(qty):
    if not risk_check_2(qty):
        return -1
    return core_util_2(qty, 3)


def orphan_helper_3(x):
    tmp = x + 3
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_3(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_3(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_3(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_3(qty):
    if not risk_check_3(qty):
        return -1
    return core_util_3(qty, 3)


def orphan_helper_4(x):
    tmp = x + 4
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_4(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_4(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_4(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_4(qty):
    if not risk_check_4(qty):
        return -1
    return core_util_4(qty, 3)


def orphan_helper_5(x):
    tmp = x + 5
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_5(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_5(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_5(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_5(qty):
    if not risk_check_5(qty):
        return -1
    return core_util_5(qty, 3)


def orphan_helper_6(x):
    tmp = x + 6
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_6(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_6(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_6(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_6(qty):
    if not risk_check_6(qty):
        return -1
    return core_util_6(qty, 3)


def orphan_helper_7(x):
    tmp = x + 7
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_7(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_7(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_7(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_7(qty):
    if not risk_check_7(qty):
        return -1
    return core_util_7(qty, 3)


def orphan_helper_8(x):
    tmp = x + 8
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_8(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_8(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_8(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_8(qty):
    if not risk_check_8(qty):
        return -1
    return core_util_8(qty, 3)


def orphan_helper_9(x):
    tmp = x + 9
    if tmp > 1000:
        return tmp - 1
    return tmp

def core_util_9(a, b):
    total = a
    for i in range(b):
        total += orphan_helper_9(i)
        if total > 50:
            total -= 1
        elif total < 0:
            total = 0
    return total

def risk_check_9(exposure):
    if exposure < 0:
        return False
    if exposure > 10000:
        return False
    return True

def order_execute_9(qty):
    if not risk_check_9(qty):
        return -1
    return core_util_9(qty, 3)


def main():
    acc = 0
    acc += order_execute_0(2)
    acc += order_execute_1(3)
    return acc

if __name__ == "__main__":
    raise SystemExit(main())
