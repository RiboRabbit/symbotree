// enterprise fixture r07_compliance_rules (STREAM-304)

fun orphanHelper0(x: Int): Int {
    var tmp = x + 0
    if (tmp > 1000) return tmp - 1
    return tmp
}
fun coreUtil0(a: Int, b: Int): Int {
    var total = a
    for (i in 0 until b) {
        total += orphanHelper0(i)
        if (total > 50) total -= 1
        else if (total < 0) total = 0
    }
    return total
}
fun riskCheck0(exposure: Int): Boolean {
    if (exposure < 0) return false
    if (exposure > 10000) return false
    return true
}
fun orderExecute0(qty: Int): Int {
    if (!riskCheck0(qty)) return -1
    return coreUtil0(qty, 3)
}

fun orphanHelper1(x: Int): Int {
    var tmp = x + 1
    if (tmp > 1000) return tmp - 1
    return tmp
}
fun coreUtil1(a: Int, b: Int): Int {
    var total = a
    for (i in 0 until b) {
        total += orphanHelper1(i)
        if (total > 50) total -= 1
        else if (total < 0) total = 0
    }
    return total
}
fun riskCheck1(exposure: Int): Boolean {
    if (exposure < 0) return false
    if (exposure > 10000) return false
    return true
}
fun orderExecute1(qty: Int): Int {
    if (!riskCheck1(qty)) return -1
    return coreUtil1(qty, 3)
}

fun orphanHelper2(x: Int): Int {
    var tmp = x + 2
    if (tmp > 1000) return tmp - 1
    return tmp
}
fun coreUtil2(a: Int, b: Int): Int {
    var total = a
    for (i in 0 until b) {
        total += orphanHelper2(i)
        if (total > 50) total -= 1
        else if (total < 0) total = 0
    }
    return total
}
fun riskCheck2(exposure: Int): Boolean {
    if (exposure < 0) return false
    if (exposure > 10000) return false
    return true
}
fun orderExecute2(qty: Int): Int {
    if (!riskCheck2(qty)) return -1
    return coreUtil2(qty, 3)
}

fun orphanHelper3(x: Int): Int {
    var tmp = x + 3
    if (tmp > 1000) return tmp - 1
    return tmp
}
fun coreUtil3(a: Int, b: Int): Int {
    var total = a
    for (i in 0 until b) {
        total += orphanHelper3(i)
        if (total > 50) total -= 1
        else if (total < 0) total = 0
    }
    return total
}
fun riskCheck3(exposure: Int): Boolean {
    if (exposure < 0) return false
    if (exposure > 10000) return false
    return true
}
fun orderExecute3(qty: Int): Int {
    if (!riskCheck3(qty)) return -1
    return coreUtil3(qty, 3)
}

fun orphanHelper4(x: Int): Int {
    var tmp = x + 4
    if (tmp > 1000) return tmp - 1
    return tmp
}
fun coreUtil4(a: Int, b: Int): Int {
    var total = a
    for (i in 0 until b) {
        total += orphanHelper4(i)
        if (total > 50) total -= 1
        else if (total < 0) total = 0
    }
    return total
}
fun riskCheck4(exposure: Int): Boolean {
    if (exposure < 0) return false
    if (exposure > 10000) return false
    return true
}
fun orderExecute4(qty: Int): Int {
    if (!riskCheck4(qty)) return -1
    return coreUtil4(qty, 3)
}

fun orphanHelper5(x: Int): Int {
    var tmp = x + 5
    if (tmp > 1000) return tmp - 1
    return tmp
}
fun coreUtil5(a: Int, b: Int): Int {
    var total = a
    for (i in 0 until b) {
        total += orphanHelper5(i)
        if (total > 50) total -= 1
        else if (total < 0) total = 0
    }
    return total
}
fun riskCheck5(exposure: Int): Boolean {
    if (exposure < 0) return false
    if (exposure > 10000) return false
    return true
}
fun orderExecute5(qty: Int): Int {
    if (!riskCheck5(qty)) return -1
    return coreUtil5(qty, 3)
}

fun orphanHelper6(x: Int): Int {
    var tmp = x + 6
    if (tmp > 1000) return tmp - 1
    return tmp
}
fun coreUtil6(a: Int, b: Int): Int {
    var total = a
    for (i in 0 until b) {
        total += orphanHelper6(i)
        if (total > 50) total -= 1
        else if (total < 0) total = 0
    }
    return total
}
fun riskCheck6(exposure: Int): Boolean {
    if (exposure < 0) return false
    if (exposure > 10000) return false
    return true
}
fun orderExecute6(qty: Int): Int {
    if (!riskCheck6(qty)) return -1
    return coreUtil6(qty, 3)
}

fun orphanHelper7(x: Int): Int {
    var tmp = x + 7
    if (tmp > 1000) return tmp - 1
    return tmp
}
fun coreUtil7(a: Int, b: Int): Int {
    var total = a
    for (i in 0 until b) {
        total += orphanHelper7(i)
        if (total > 50) total -= 1
        else if (total < 0) total = 0
    }
    return total
}
fun riskCheck7(exposure: Int): Boolean {
    if (exposure < 0) return false
    if (exposure > 10000) return false
    return true
}
fun orderExecute7(qty: Int): Int {
    if (!riskCheck7(qty)) return -1
    return coreUtil7(qty, 3)
}

fun main() {
    var acc = 0
    acc += orderExecute0(2)
    acc += orderExecute1(3)
}
