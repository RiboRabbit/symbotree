async function fetchLabel(url) {
  // Simulated async boundary.
  await Promise.resolve();
  return String(url).toUpperCase();
}
