const PROTOCOL = "1.0";

function defaults() {
  return { retries: 3, timeoutMs: 1500 };
}

module.exports = { PROTOCOL, defaults };
