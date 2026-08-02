fun unique(items: List<String>): List<String> {
    val seen = mutableSetOf<String>()
    val out = mutableListOf<String>()
    for (item in items) {
        if (seen.add(item)) { // first wins
            out.add(item)
        }
    }
    return out
}
