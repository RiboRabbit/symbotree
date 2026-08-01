# Instrumentation fixtures

| File | Ticket | Purpose |
|------|--------|---------|
| `risk_sites.cpp` | INSTRUMENT-601 | Native high-risk AST sites (alloc / SQL / crypto) for selective bpftime attach |
| `GcHeavyApp.java` | INSTRUMENT-603 | Spring Boot-style Java fixture with high-frequency GC pressure; USDT NOP anchors |
| `gc_heavy_app.js` | INSTRUMENT-603 | Node.js / V8 JIT fixture with GC churn; USDT NOP anchors |
