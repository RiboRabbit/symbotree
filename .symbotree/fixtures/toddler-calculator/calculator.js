#!/usr/bin/env node
/**
 * Toddler Calculator — simple + - * / toy for Symbotree tool walkthrough.
 */

function add(a, b) {
  return a + b;
}

function subtract(a, b) {
  return a - b;
}

function multiply(a, b) {
  return a * b;
}

function divide(a, b) {
  // Symbotree-style safety: refuse the scary "divide by zero" boom.
  if (b === 0) {
    throw new Error("cannot divide by zero");
  }
  return a / b;
}

function calculate(op, left, right) {
  if (op === "+") {
    return add(left, right);
  }
  if (op === "-") {
    return subtract(left, right);
  }
  if (op === "*") {
    return multiply(left, right);
  }
  if (op === "/") {
    return divide(left, right);
  }
  throw new Error("unknown op: " + op);
}

function main(argv) {
  const args = argv.slice(2);
  if (args.length !== 3) {
    console.error("usage: calculator.js <number> <+|-|*|/> <number>");
    process.exit(2);
  }
  const left = Number(args[0]);
  const op = args[1];
  const right = Number(args[2]);
  if (Number.isNaN(left) || Number.isNaN(right)) {
    console.error("numbers only, please");
    process.exit(2);
  }
  const result = calculate(op, left, right);
  console.log(String(result));
}

if (require.main === module) {
  main(process.argv);
}

module.exports = { add, subtract, multiply, divide, calculate };
