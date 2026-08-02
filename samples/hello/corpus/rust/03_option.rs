fn first(items: &[i32]) -> Option<i32> {
    // Prefer the head element when present.
    items.first().copied()
}
