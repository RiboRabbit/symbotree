function counter(start) {
  let value = start;
  return () => {
    value += 1;
    return value;
  };
}
