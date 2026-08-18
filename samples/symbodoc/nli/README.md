# SymboDoc NLI pairs (SYMBODOC-3805)

Stub labeled pairs for the Hess gate. **Backend this turn: exact hash /
OpenAPI method-path lookup only.** Neural NLI (MiniLM / ONNX / etc.) is
not shipped and must not claim the ENGINE-403 50 ms SMT envelope.

FPR / FNR / ECE at \(T=1.5\) are **skipped** until a labeled neural eval
exists. Exact-hash mismatch ⇒ `unknown` (fail-closed); FPR on that
backend is 0 by construction.
