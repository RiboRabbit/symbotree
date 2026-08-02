fn sum_evens(items: &[i32]) -> i32 {
    items.iter().copied().filter(|n| n % 2 == 0).sum()
}
