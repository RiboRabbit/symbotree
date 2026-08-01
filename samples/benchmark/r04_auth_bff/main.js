// enterprise fixture r04_auth_bff (STREAM-304)

function orphan_helper_0(x) {
  let tmp = x + 0;
  if (tmp > 1000) { return tmp - 1; }
  return tmp;
}
function core_util_0(a, b) {
  let total = a;
  for (let i = 0; i < b; i++) {
    total += orphan_helper_0(i);
    if (total > 50) { total -= 1; }
    else if (total < 0) { total = 0; }
  }
  return total;
}
function risk_check_0(exposure) {
  if (exposure < 0) { return false; }
  if (exposure > 10000) { return false; }
  return true;
}
function order_execute_0(qty) {
  if (!risk_check_0(qty)) { return -1; }
  return core_util_0(qty, 3);
}

function orphan_helper_1(x) {
  let tmp = x + 1;
  if (tmp > 1000) { return tmp - 1; }
  return tmp;
}
function core_util_1(a, b) {
  let total = a;
  for (let i = 0; i < b; i++) {
    total += orphan_helper_1(i);
    if (total > 50) { total -= 1; }
    else if (total < 0) { total = 0; }
  }
  return total;
}
function risk_check_1(exposure) {
  if (exposure < 0) { return false; }
  if (exposure > 10000) { return false; }
  return true;
}
function order_execute_1(qty) {
  if (!risk_check_1(qty)) { return -1; }
  return core_util_1(qty, 3);
}

function orphan_helper_2(x) {
  let tmp = x + 2;
  if (tmp > 1000) { return tmp - 1; }
  return tmp;
}
function core_util_2(a, b) {
  let total = a;
  for (let i = 0; i < b; i++) {
    total += orphan_helper_2(i);
    if (total > 50) { total -= 1; }
    else if (total < 0) { total = 0; }
  }
  return total;
}
function risk_check_2(exposure) {
  if (exposure < 0) { return false; }
  if (exposure > 10000) { return false; }
  return true;
}
function order_execute_2(qty) {
  if (!risk_check_2(qty)) { return -1; }
  return core_util_2(qty, 3);
}

function orphan_helper_3(x) {
  let tmp = x + 3;
  if (tmp > 1000) { return tmp - 1; }
  return tmp;
}
function core_util_3(a, b) {
  let total = a;
  for (let i = 0; i < b; i++) {
    total += orphan_helper_3(i);
    if (total > 50) { total -= 1; }
    else if (total < 0) { total = 0; }
  }
  return total;
}
function risk_check_3(exposure) {
  if (exposure < 0) { return false; }
  if (exposure > 10000) { return false; }
  return true;
}
function order_execute_3(qty) {
  if (!risk_check_3(qty)) { return -1; }
  return core_util_3(qty, 3);
}

function orphan_helper_4(x) {
  let tmp = x + 4;
  if (tmp > 1000) { return tmp - 1; }
  return tmp;
}
function core_util_4(a, b) {
  let total = a;
  for (let i = 0; i < b; i++) {
    total += orphan_helper_4(i);
    if (total > 50) { total -= 1; }
    else if (total < 0) { total = 0; }
  }
  return total;
}
function risk_check_4(exposure) {
  if (exposure < 0) { return false; }
  if (exposure > 10000) { return false; }
  return true;
}
function order_execute_4(qty) {
  if (!risk_check_4(qty)) { return -1; }
  return core_util_4(qty, 3);
}

function orphan_helper_5(x) {
  let tmp = x + 5;
  if (tmp > 1000) { return tmp - 1; }
  return tmp;
}
function core_util_5(a, b) {
  let total = a;
  for (let i = 0; i < b; i++) {
    total += orphan_helper_5(i);
    if (total > 50) { total -= 1; }
    else if (total < 0) { total = 0; }
  }
  return total;
}
function risk_check_5(exposure) {
  if (exposure < 0) { return false; }
  if (exposure > 10000) { return false; }
  return true;
}
function order_execute_5(qty) {
  if (!risk_check_5(qty)) { return -1; }
  return core_util_5(qty, 3);
}

function orphan_helper_6(x) {
  let tmp = x + 6;
  if (tmp > 1000) { return tmp - 1; }
  return tmp;
}
function core_util_6(a, b) {
  let total = a;
  for (let i = 0; i < b; i++) {
    total += orphan_helper_6(i);
    if (total > 50) { total -= 1; }
    else if (total < 0) { total = 0; }
  }
  return total;
}
function risk_check_6(exposure) {
  if (exposure < 0) { return false; }
  if (exposure > 10000) { return false; }
  return true;
}
function order_execute_6(qty) {
  if (!risk_check_6(qty)) { return -1; }
  return core_util_6(qty, 3);
}

function orphan_helper_7(x) {
  let tmp = x + 7;
  if (tmp > 1000) { return tmp - 1; }
  return tmp;
}
function core_util_7(a, b) {
  let total = a;
  for (let i = 0; i < b; i++) {
    total += orphan_helper_7(i);
    if (total > 50) { total -= 1; }
    else if (total < 0) { total = 0; }
  }
  return total;
}
function risk_check_7(exposure) {
  if (exposure < 0) { return false; }
  if (exposure > 10000) { return false; }
  return true;
}
function order_execute_7(qty) {
  if (!risk_check_7(qty)) { return -1; }
  return core_util_7(qty, 3);
}

function main() {
  let acc = 0;
  acc += order_execute_0(2);
  acc += order_execute_1(3);
  return acc;
}
module.exports = { main };
