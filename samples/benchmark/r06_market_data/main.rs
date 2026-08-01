// enterprise fixture r06_market_data (STREAM-304)

fn orphan_helper_0(x: i32) -> i32 {
    let mut tmp = x + 0;
    if tmp > 1000 { return tmp - 1; }
    tmp
}
fn core_util_0(a: i32, b: i32) -> i32 {
    let mut total = a;
    for i in 0..b {
        total += orphan_helper_0(i);
        if total > 50 { total -= 1; }
        else if total < 0 { total = 0; }
    }
    total
}
fn risk_check_0(exposure: i32) -> bool {
    if exposure < 0 { return false; }
    if exposure > 10000 { return false; }
    true
}
fn order_execute_0(qty: i32) -> i32 {
    if !risk_check_0(qty) { return -1; }
    core_util_0(qty, 3)
}

fn orphan_helper_1(x: i32) -> i32 {
    let mut tmp = x + 1;
    if tmp > 1000 { return tmp - 1; }
    tmp
}
fn core_util_1(a: i32, b: i32) -> i32 {
    let mut total = a;
    for i in 0..b {
        total += orphan_helper_1(i);
        if total > 50 { total -= 1; }
        else if total < 0 { total = 0; }
    }
    total
}
fn risk_check_1(exposure: i32) -> bool {
    if exposure < 0 { return false; }
    if exposure > 10000 { return false; }
    true
}
fn order_execute_1(qty: i32) -> i32 {
    if !risk_check_1(qty) { return -1; }
    core_util_1(qty, 3)
}

fn orphan_helper_2(x: i32) -> i32 {
    let mut tmp = x + 2;
    if tmp > 1000 { return tmp - 1; }
    tmp
}
fn core_util_2(a: i32, b: i32) -> i32 {
    let mut total = a;
    for i in 0..b {
        total += orphan_helper_2(i);
        if total > 50 { total -= 1; }
        else if total < 0 { total = 0; }
    }
    total
}
fn risk_check_2(exposure: i32) -> bool {
    if exposure < 0 { return false; }
    if exposure > 10000 { return false; }
    true
}
fn order_execute_2(qty: i32) -> i32 {
    if !risk_check_2(qty) { return -1; }
    core_util_2(qty, 3)
}

fn orphan_helper_3(x: i32) -> i32 {
    let mut tmp = x + 3;
    if tmp > 1000 { return tmp - 1; }
    tmp
}
fn core_util_3(a: i32, b: i32) -> i32 {
    let mut total = a;
    for i in 0..b {
        total += orphan_helper_3(i);
        if total > 50 { total -= 1; }
        else if total < 0 { total = 0; }
    }
    total
}
fn risk_check_3(exposure: i32) -> bool {
    if exposure < 0 { return false; }
    if exposure > 10000 { return false; }
    true
}
fn order_execute_3(qty: i32) -> i32 {
    if !risk_check_3(qty) { return -1; }
    core_util_3(qty, 3)
}

fn orphan_helper_4(x: i32) -> i32 {
    let mut tmp = x + 4;
    if tmp > 1000 { return tmp - 1; }
    tmp
}
fn core_util_4(a: i32, b: i32) -> i32 {
    let mut total = a;
    for i in 0..b {
        total += orphan_helper_4(i);
        if total > 50 { total -= 1; }
        else if total < 0 { total = 0; }
    }
    total
}
fn risk_check_4(exposure: i32) -> bool {
    if exposure < 0 { return false; }
    if exposure > 10000 { return false; }
    true
}
fn order_execute_4(qty: i32) -> i32 {
    if !risk_check_4(qty) { return -1; }
    core_util_4(qty, 3)
}

fn orphan_helper_5(x: i32) -> i32 {
    let mut tmp = x + 5;
    if tmp > 1000 { return tmp - 1; }
    tmp
}
fn core_util_5(a: i32, b: i32) -> i32 {
    let mut total = a;
    for i in 0..b {
        total += orphan_helper_5(i);
        if total > 50 { total -= 1; }
        else if total < 0 { total = 0; }
    }
    total
}
fn risk_check_5(exposure: i32) -> bool {
    if exposure < 0 { return false; }
    if exposure > 10000 { return false; }
    true
}
fn order_execute_5(qty: i32) -> i32 {
    if !risk_check_5(qty) { return -1; }
    core_util_5(qty, 3)
}

fn orphan_helper_6(x: i32) -> i32 {
    let mut tmp = x + 6;
    if tmp > 1000 { return tmp - 1; }
    tmp
}
fn core_util_6(a: i32, b: i32) -> i32 {
    let mut total = a;
    for i in 0..b {
        total += orphan_helper_6(i);
        if total > 50 { total -= 1; }
        else if total < 0 { total = 0; }
    }
    total
}
fn risk_check_6(exposure: i32) -> bool {
    if exposure < 0 { return false; }
    if exposure > 10000 { return false; }
    true
}
fn order_execute_6(qty: i32) -> i32 {
    if !risk_check_6(qty) { return -1; }
    core_util_6(qty, 3)
}

fn orphan_helper_7(x: i32) -> i32 {
    let mut tmp = x + 7;
    if tmp > 1000 { return tmp - 1; }
    tmp
}
fn core_util_7(a: i32, b: i32) -> i32 {
    let mut total = a;
    for i in 0..b {
        total += orphan_helper_7(i);
        if total > 50 { total -= 1; }
        else if total < 0 { total = 0; }
    }
    total
}
fn risk_check_7(exposure: i32) -> bool {
    if exposure < 0 { return false; }
    if exposure > 10000 { return false; }
    true
}
fn order_execute_7(qty: i32) -> i32 {
    if !risk_check_7(qty) { return -1; }
    core_util_7(qty, 3)
}

fn main() {
    let mut acc = 0;
    acc += order_execute_0(2);
    acc += order_execute_1(3);
    std::process::exit(acc);
}
