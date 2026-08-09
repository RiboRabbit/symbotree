// LIVE-0008 / INSTRUMENT-603: session-allowlisted Node.js JIT fixture.
// Mirrors samples/instrument/gc_heavy_app.js under `.symbotree/**` so
// inject_usdt_markers / attach_usdt_probes can reach a happy path without
// depending on samples/** (session write-deny) or opaque session-cache-miss.
// High-risk sites (allocateBuffer / executeSql / encryptBuffer) receive USDT
// NOP anchors via Local AST Surgery. Ordinary helpers must NOT.

'use strict';

const RETAIN = [];

function allocateBuffer(n) {
  const buf = Buffer.alloc(n);
  for (let i = 0; i < n; i++) {
    buf[i] = i & 0xff;
  }
  return buf;
}

function executeSql(query) {
  return query == null ? 0 : query.length;
}

function encryptBuffer(buf) {
  let acc = 0;
  for (let i = 0; i < buf.length; i++) {
    acc = (acc * 131 + buf[i]) & 0xff;
    buf[i] = acc;
  }
  return acc;
}

function utilHelper(x) {
  return x + 1;
}

function utilOther(x) {
  return x * 2;
}

/** Simulate GC-heavy request handling under V8 JIT. */
function handleRequest(burst) {
  let acc = 0;
  for (let i = 0; i < burst; i++) {
    const buf = allocateBuffer(4096);
    acc += executeSql('SELECT id FROM users WHERE id = ' + i);
    acc += encryptBuffer(buf);
    if ((i & 3) === 0) {
      RETAIN.push(buf);
    }
    if (RETAIN.length > 64) {
      RETAIN.splice(0, 32);
    }
    acc += utilHelper(i) + utilOther(i);
  }
  if (global.gc) {
    global.gc();
  }
  return acc;
}

function main() {
  const bursts = process.argv[2] ? parseInt(process.argv[2], 10) : 32;
  const result = handleRequest(bursts);
  console.log('gc_heavy_result=' + result + ' retained=' + RETAIN.length);
}

main();
