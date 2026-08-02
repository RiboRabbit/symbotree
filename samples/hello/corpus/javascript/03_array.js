function unique(items) {
  const seen = new Set();
  return items.filter((item) => {
    if (seen.has(item)) return false; // skip duplicates
    seen.add(item);
    return true;
  });
}
