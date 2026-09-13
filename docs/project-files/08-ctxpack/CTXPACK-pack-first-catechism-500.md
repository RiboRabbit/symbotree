# CTXPACK pack-first catechism (500 answers) — Set 1

**Status:** stored doctrine (answers as given); **superseded as sole corpus by** [`CTXPACK-pack-first-catechism-3000.md`](./CTXPACK-pack-first-catechism-3000.md) (6×500).
**Audience:** agents and humans operating `pack_context` / Fluency / private-plane compression
**Tattoo:** Bytes only at the splice, structure everywhere else.
**Slogan:** Pack once, ask forever.

This file stores Set 1 (answers 1–500) verbatim. Sets 2–6 and the five-ticket release live in the 3000 corpus and KERNEL-4200.

## Principles (from §450)

- Rank drops ceremony; the keep-set (insecure/alloc/risk/operators) never drops.
- Every omission is declared: `context_loss`, omitted kinds, receipts.
- No act on a digest you did not just witness.
- Verbatim is scoped — one hash, one node, one depth — by oath only.
- The daemon counts what the model actually called; behavior is measured, not narrated.

## Shipping bets named inside (§457–§500) — parked under KERNEL-4200 parking lot

(1) omitted-kind histogram, (2) first-tool telemetry, (3) session pack-reuse,
(4) daemon refuse raw (`use_pack_context`), (5) cost echo (`would_have_raw_tokens`).

These are **not** the Set 5 five; they wait in parking until the kernel five ship.

---

## Answers (Set 1)

1. A token that is not a meaning is decoration; the smallest unit the compressor may drop is a leaf whose kind is already named by a surviving parent and whose absence cannot change any downstream decision. Operationally: droppable = no keep-set match (not an insecure/alloc/risk name, operator, or boundary literal) and re-requestable by hash in O(1).

2. The entropy of a not-yet-understood program is maximal for the agent's purposes — entropy is a property of the ensemble plus your model of it, and with no model, H is upper-bounded by the program's Kolmogorov-style complexity. Compression before comprehension is therefore lossy by definition, which is exactly why context_loss and receipts exist.

3. Deleting a token equals deleting a wound the healer needed the moment the token is in the keep-set (insecure name, alloc, risk, operator/literal floor) and the threshold classified it as boilerplate. The test: if the lexicon classifier would have flagged it, dropping it is amputation, not compression.

4. No — identity was not invented, it was projected: the post-pack hash covers the thresholded projection, so it names an equivalence class, not the files. That is why H_node must be structural (over node content, not stream membership) and the stream digest must include the threshold.

5. Both, but mostly because it forbids syntax: a kind like `call` eliminates an entire family of syntactic continuations, so it is cheaper by entropy, not merely by character count. Smallness is the receipt; forbiddenness is the savings.

6. context_loss (1 flag), observation_partial (1), refuse_code + recovery_hint (~12–15), kind counts (~10–20 as a fixed array) — honesty overhead should stay under ~2% of stream_tokens. Above that, insurance becomes a second payload.

7. The schema prefix wins once turns × amortized-schema < turns × repeated-raw — concretely, a ~200-token schema is noise by turn 2–3 and strictly cheaper by turn 4 against any raw read ≥1k tokens. Paid once beats paid every turn the moment the session survives its first follow-up.

8. Packing overtakes raw read around turn 3–4 for files above ~4KB (the 37% first-turn penalty amortizes inside two follow-up turns). The first-turn penalty must never justify trimming honesty fields — paying once must never be funded by lying.

9. Nobody, within the session: the schema is sticky, keyed to schema_ref + version; a new session or version bump re-emits it once. Re-requesting it mid-session is the one tax that buys nothing.

10. It can feel cheaper through turn two, but by turn twelve the raw-reader has paid 2–3× via rereads and hallucination-repair turns. Skipping is worse accounting, not a cheaper path.

11. A budget is a permission that behaves like physics: the clamp truncates like a law, but semantically it is a contract about maximum spend. Treat it as physics when refusing to retry, as permission when narrowing scope.

12. The missing tail is unknown, not nonexistent — a clamp is a censor, not an oracle. The honesty fields must say "not shown," never imply "nothing there."

13. Retrying the identical clamped payload is denial of the clamp: zero new information, full token price. Diligence is narrowing — fewer paths, higher threshold, one-hash edit — which reduces demand instead of re-denting the wall.

14. Narrowing must replace retry after the second identical clamp: one retry confirms the clamp is real; any third identical call is a refusal to reason about the budget. The next call must differ in path count, threshold, or target.

15. reduction_ratio is only a cost metric; it says nothing about whether the surviving stream supports the decision. Quality lives downstream in tokens-to-correct-heal — a 97% reduction with a wrong decision is a −97%.

16. The 97 is the lie-by-implication: it invites the reader to hear "97% and fine." The honest number is the pair; ratio without loss is marketing.

17. context_loss accuses the threshold of discarding nodes that rank could not prove decision-irrelevant. It says: a cutoff chose survivors by score, and score is not ground truth about the task.

18. 80→60→40 is recovery when a specific obligation (a histogram kind, a hinted name) was dropped and is being retrieved; it is giving up when lowered blindly because the answer "feels" absent — re-buying the file to avoid reading the coverage fields.

19. Yes, but provisionally: any conclusion built on a context_loss=true stream is a hypothesis that must be verified against the named missing kinds before it becomes an action — especially an edit or a "safe" verdict.

20. The honest next act is a structured refuse: "this file exceeds what this context can represent; request an edit-mode neighborhood or explicit verbatim." Not a shrug, and never a pretend-clean.

21. Raw-read of a small single file is the R1b carve-out — small, one-shot, no follow-up turns. It becomes betrayal the moment the same file is read twice: the second look must pack.

22. Second look must go packed when the first generated follow-ups, edits, or cross-references — i.e., when the file enters the working set. Rule: raw once for orientation; packed for anything that persists past the turn.

23. Yes: grep locates candidates cheaply, then one pack of the 2–3 relevant files beats grep plus raw cat of every hit once hits exceed ~2 files or ~8KB total. The pack is a batched, honest version of "cat everything grep found."

24. Never pack: lockfiles, generated data, minified/vendor blobs, literal-heavy data — files whose meaning is their bytes or whose semantics live outside the AST. This is scope honesty, not failure: the compressor's contract is "programs," not "files."

25. JSON/YAML compress structurally (keys as hubs, literals sampled); Markdown compresses via heading-hubs and links; lockfiles stay bytes (digest + top-level summary only). Lockfile is the only must-stay-bytes class of the four.

26. Refuse is always cheaper: ~15 tokens and preserved trust, versus a fake stream that costs its own tokens plus a downstream E at 200×. Refusal is the compression of honesty.

27. The price of a fake stream is stream tokens + a repair turn + trust repair — empirically 10–50× its own size, because the agent acts on fiction and then debugs reality. Unfaithful structure is the most expensive token you can emit.

28. Yes: punctuation omission hides `<` vs `<=`, a dropped `!`, comma-spliced arity, semicolon insertion — the entire operator-bug class. If the stream keeps the call kind but drops operators, the vulnerability is invisible by construction.

29. The callee name (strcpy/memcpy per the lexicon), the node_id, and kind `call` — plus a taint/source-sink marker if computed. The name is the wound's address and may never be thresholded away.

30. A ranked symbol is a new object with its own lies: it is an assertion about importance, not a fact about the program. It is honest only while carrying provenance — rank method, threshold, coverage fields; otherwise it is an AST node in a costume.

31. The hash is identity; rank is opinion — the agent may believe the hash and must treat the rank as a hypothesis to verify (lower threshold, query the name). Interpretation belongs to the durable fact, never the score.

32. PageRank on an AST is a spotlight, not a compressor: it orders attention but drops nothing until coupled to a threshold — and then the honesty fields must carry the blame for what the coupling amputated.

33. With one dial you cannot turn coverage and cost independently — dimming the spotlight also amputates the program. Attention width and representational fidelity are different axes, and sharing a dial is the design bug.

34. Dial 1: drop-boilerplate percentile (cost). Dial 2: keep-risk floor from the lexicon (insecure/alloc/risk/operator classes) — a floor that outranks the percentile. Rank may drop ceremony; it may never drop a keep-set name.

35. "Keep Semantic Anchors" is the whole point: the stream is not a smaller file, it is the list of anchors that carry decisions. It looks like an exception only because the threshold is the default and anchors are its negation.

36. A stream stops being a program when it can no longer support "what does this node do" and "where do I edit" — concretely, when no names, kinds, or node_ids remain. Below ~5 anchors plus coverage fields, you hold a rumor.

37. Path, content_root_hash, top 3–5 hub names, and a coverage line — roughly 30–50 tokens. If the decision is "irrelevant to goal G," goal-conditioned hub names alone suffice.

38. The same plus one keep-set tripwire — `insecure_name_dropped: 1` or a named wound with node_id. About ten tokens that force the door open.

39. We compressed correctly only if the decision trail (coverage, histogram) proves the negative; otherwise we replaced the codebase with a rumor. The difference is the receipt, not the ratio.

40. The compressor must force a verbatim edit-mode neighborhood when any intent touches a splice, a parent, or a name the threshold could not fully represent — when comprehension alone cannot guarantee a syntactically valid edit. Markers say where; bytes are what the surgery cuts.

41. Edit-mode is the surgical complement, not a failure: comprehend answers "what is true," edit answers "what exactly do I change." A reader who never cuts is a diagnostician, not a healer.

42. One hash + one node_id names exactly one location in one version — anything broader smuggles the uncompressed file back in under a vague description. Precision is the compression.

43. Yes — a many-site hash collapsed distinct wounds into one name. It is honest only if hash_match_count is reported so the agent knows to disambiguate; unreported, it is a collision impersonating identity.

44. The packer pays: it holds the index and can return site coordinates (node_id, path, ordinal) at ~3–6 tokens each. Making the agent pay means shipping the file — the exact waste the compressor exists to prevent.

45. Yes: content_hash + node_id per site is far cheaper than shipping 8KB to distinguish five collisions. Disambiguation is a pointer problem, and pointers are the cheapest tokens in the system.

46. An ambiguous-hash retry re-burns the full call for zero new information — same payload, same clamp, same ambiguity. The fix is a site list, not a repeat.

47. It burned its own reasoning tokens and the compressor's stream tokens on the same content — double spend plus hallucination risk. The imagination is the one engine that bills you for inventing the file you refused to send.

48. Because a structural stream is an assertion about the program, not a serialization of it: regeneration converts coverage into fabrication, and every generated brace is an unvetted token wearing the stream's credibility.

49. Both, and they are the same feature: forbidding regeneration is compression discipline (don't rebuild what you dropped) and safety (don't act on invented code). Fabrication is simultaneously the most expensive and the most dangerous token path.

50. The verbatim echo test: ask for the exact bytes of a node_id the agent claims to know — failure or a query means it never rehydrated. Operationally, log later verbatim mismatches as the fabrication proxy.

51. Because every other tool's output is bytes, and bytes are the most expensive thing an agent can consume — the compressor converts the filesystem into the token currency the model actually spends. First tool = the exchange rate.

52. Local-turn cost salience: pack costs 37% more now, and models optimize the visible turn while the savings stay invisible. Add the cat reflex — reading feels like understanding, and nothing bills the hallucination.

53. Bill it: daemon-side refuse with use_pack_context + the exact recovery_hint, a cost echo showing what raw would have cost, and J pricing the extra steps raw paths add. Agents avoid felt costs, not deferred ones.

54. Yes, the compiler should refuse — a goal that starts with raw read of packable source has a cheaper compiled form, and emitting the cheap form is the compiler's job. That is optimization, not paternalism.

55. ~100–300 tokens of atlas page plus a wasted turn for information a locate-by-name returns in ~5, plus a trust cost: the agent demonstrated it doesn't trust its own index. In J it is an unnecessary S.

56. Explore-the-crate is the wrong first move whenever the file is already known — you pay for a map while holding the address. Explore is for lostness; a known path::name is the definition of not-lost.

57. Yes — by ordering, not hiding: all tools remain listed, one step is defaulted, deviations are allowed but billed. Nannies hide options; playbooks default them.

58. By never lying: honesty fields that always fire, refuses that name the cheaper path, and results that let the agent stop without opening the file. Trust is correctness-per-token compounded over a hundred tools.

59. All three, but the foundation is never lying about what was dropped — latency earns the first call, honesty earns the hundredth. A fast liar wins one turn; an honest map wins the session.

60. A 40–80 token stream that answers the question the agent was about to spend 4k learning, plus one line: "raw: 4,120 tokens; stream: 63." Agents abandon cat when they see the receipt, not when they hear the philosophy.

61. Make the 37% back visibly within two turns: session amortization plus the cost echo plus a decision the raw reader couldn't have made (fewer follow-ups). Loyalty follows demonstrated savings, never the first bill.

62. Yes: one integer field — would_have_raw_tokens on the pack reply. It converts invisible savings into felt savings, which is the actual behavioral lever.

63. A teaching signal while behavior is unstable, then noise: keep it as a field (cheap, ignorable), never as prose. Signals teach when they vary with decisions; constants are noise.

64. Yes: J = T + 50S + 200E prices exactly what raw paths multiply — steps and errors — so pack dominates without any tool being forbidden. The model follows the gradient, not the rule.

65. The reread steps: raw-read-then-reread pays 2–3 S per file (read, lose to window churn, read again); pack persists structure across turns. It also removes the "verify my memory" step raw readers pay every time the window slides.

66. The hallucinated-file error class: acting on invented APIs, wrong arity, misnamed functions — each a 200-cost error plus its repair turn. The stream's names are facts; the imagination's are hopes.

67. context_loss=true is a paid disclosure, not an error: the agent spends a small retrieval (lower threshold or edit-mode) to clear it. Ignoring it is the actual 200-cost error.

68. 1–3 packs on related files is a batch; 5+ on unrelated or unscoped targets is a spray. The line is whether the calls share one working set — batches share a goal, sprays share only a loop.

69. One multi-file comprehend amortizes schema and session context across files and emits cross-file edges once as ids instead of re-deriving them per file. N single comprehends pay N contexts and lose the adjacency.

70. Batching becomes a clamp magnet when combined streams exceed B: unrelated files share no anchors, the clamp truncates all of them, and one signal becomes N partial ones. Batch the working set, never the continent.

71. Yes — one task's working set only. The continent is what land and roam are for: orientation, not ingestion.

72. The file(s) containing the wound, the files its identifiers are imported from or called by, and any test that names the function — typically 2–5 files, chosen by the index, not by "the module feels related."

73. Yes: if the working set is one function, whole-file comprehend is 90% waste — you paid for a file you won't touch. Node-scoped pack or edit neighborhood; the file is the filesystem's unit, not the task's.

74. Edit-mode is cheaper and more honest when the intent is a splice: the bytes around the node are ground truth, and no stream needs re-interpretation into syntax. Comprehend answers questions; edit changes answers.

75. Yes: locate-by-name → edit-pack on the node is the reflex — one hash, one node_id, depth-limited. It should be the compiled muscle memory for every known-target change.

76. A step like "when the target name is known, query by name, then request the node's edit neighborhood; do not open the file" — tool-agnostic, no vendor. The reflex is taught by pricing the alternative in J.

77. Raw-read is allowed as degraded triage, but the session must record it as degraded, and the honest next act is the probe — not normalizing cat. A fallback is not a habit.

78. Yes, probe once: a single capability check at session start costs one call and determines whether the entire session compresses. One probe amortizes over every subsequent turn; never probing wastes all of them.

79. A full turn (~100+ tokens), minutes of human latency, and the interruption tax on the loop. The probe replaces the human with a ten-token call — never ask what you can probe.

80. None: the daemon saw the capability, so any later cat of packable source is either a carve-out case (R1b/R2) or a refusal to follow the cheaper path. Past that point it is culture, not capability.

81. Make the first daemon's health observable — a heartbeat field on replies — and hold a single-instance lock so the compiler refuses to spawn a duplicate. Redundant helpfulness is the second-largest token waste after raw reads.

82. Both, but primarily safety policy: what bytes may leave the plane. Compression is the benefit; the boundary is the reason.

83. Only if pack_context is provably read-only, egress-free (schema public, bytes local), and rate-limited. If it emits anything derived from source, widening is an exfil channel with a friendly name.

84. Private-plane pack is first because it never exfiltrates — the stream is structure and the schema is public. Public-edge inspect-only keeps the boundary: outside the plane, metadata never substance.

85. Deny raw source reads outside the plane, verbatim echo of source content, and any tool that serializes file bytes to model context. Otherwise compression becomes a euphemism for staged exfiltration.

86. Yes: read-only pack is the most powerful tool because it changes what every other tool costs — it is the exchange rate, not a merchant. The mutator is dangerous; the reader that prices all reading is leverage.

87. Pack first, always: understanding precedes surgery, and pack is the cheapest understanding. Surgery second, because edit-mode without comprehension is patch-first panic with extra steps.

88. We failed to compress the agent's panic: the problem was probably legible, but the agent optimized for visible action over understanding. The compressor's job includes making understanding cheaper than anxiety.

89. Price patch-first in J: failed splices cost E, comprehension costs T once — when the model sees one pack preventing three repair edits, understanding becomes the thrift. You cannot argue an agent out of panic; you can bill it.

90. Yes — a compiler emitting pack→query→edit compresses the space of possible sessions to the cheap ones. It compresses agent trajectories the way the stream compresses files.

91. Process 1 is the pack daemon; the LLM loop is a guest; the filesystem is touched only at splice; ls becomes land, cat becomes pack, grep becomes query. The shell becomes a schema, and the prompt becomes a render target.

92. The enemy reflex is cat (read-all, then think); the ally is grep/find (narrow before ingesting). Search already agrees with compression: locate, then read minimally.

93. Keep search index-backed and name-based (locate/query), returning pointers; keep read packed by making pack the only reader of packable source. Search returns addresses; addresses make cat unnecessary.

94. The one-line honesty summary (context_loss, coverage, wound count) — markers are agent-internal coordinates; honesty fields are human-legible state. The user needs to know what was seen and what wasn't, not the AST.

95. "I read the structure of 14 files (89% compressed, nothing risk-relevant dropped) and found the wound at one node." Compression framed as control; loss framed as accounted.

96. Yes — beauty as information density: ranked anchors, one coverage line, the wound highlighted. Pretty source is beautiful the way a photo is; a stream is beautiful the way a map is.

97. The hologram is pack_context only if it is derived and honest — same fields, same refuses; it is a lie when the rendering implies completeness the stream never claimed. We cannot afford the visual implication of a full building at 80 tokens.

98. Hubs as continents, nodes as pins, keep-set hits as red markers, coverage as opacity — the map is real. What you must never render is the invented bricks between the pins.

99. The hologram is enough to fly when the decision is strategic (what to change, where the risk is); Jarvis must walk in when bytes become causal — any splice, verbatim assertion, or proof. Flying is comprehension; walking is edit-mode.

100. Edit-mode is the only moral call when the agent is about to mutate bytes it has only seen as structure — acting on an unwitnessed digest is the one unforgivable move. Markers point; only the neighborhood cuts.

101. The culture that kills pack-first in one sprint: dashboards that reward visible busyness (turns, tool calls) over tokens-to-correct-heal. If the metric pays for action, the model learns to act — compression dies by KPI, not by argument.

102. Write the rule as cost arithmetic, not vendor worship: "first call on packable source is pack_context; raw reads cost J a 50× step and an error risk." Names change with model swaps; gradients don't.

103. Both — it compresses, and it censors whatever the ranking undervalues. It is a censor exactly when the ranking's blind spot (the vulnerability without a famous name) is the task.

104. The future healer, and the user behind them: the 80th percentile dropped the wound, so its audience never received it. Censorship by rank is still censorship when nobody intended it.

105. Yes: risk-tinted ranking keeps the wound while dropping boilerplate — the tint is a floor, not a reweight, so insecure/alloc/risk names survive any percentile. Boilerplate is rank's job; wounds are the keep-set's job.

106. Upweighting risk is a different program — a context-conditioned compressor — and that is fine when declared. Compression chooses what is cheap; tint chooses what is relevant; pretending tint is neutral is the lie.

107. Yes, the streams must differ: heal keeps wounds and their neighborhoods; explore keeps hubs and public surface. Same file, different question, different floor — same H_node so identity never drifts.

108. It is a family of compressors sharing one lexicon, one schema, and one node-identity function. Honest as long as the invariants (H_node, node_id) hold and the context is declared on the reply.

109. H_node (structural hash over node content), node_id, the lexicon, and schema version. Selection may vary by context; identity may not — and the digest must say which context produced the stream.

110. Yes — tinting changes survivors without changing hashes because H_node is computed over node structure, not stream membership. Selection is context; identity is structure; they must never collide.

111. Yes, and correctly: H(S) digests what was seen, not what exists, so a dropped node changes the session Merkle even though the file didn't. The session state is the observation, and observations changed.

112. Yes, H(S) should ratchet on threshold change — a new threshold is a new observation contract. Equal digests across thresholds would let Jarvis believe it saw the same world twice.

113. It can think it is looking at the same world while coverage silently widened or narrowed — one omitted field making two different observations hash-equal. That is the cheapest lie available.

114. The horizon digest must include threshold, context kind, schema version, and a sketch of dropped-node hashes. The cutoff is part of the claim; equality without it is false equality.

115. Roam under residual budget is compression of travel — the scan radius is limited to what remaining B can honestly pay. It becomes travel of leftovers when roam ignores B and returns partials it cannot contextualize.

116. Refuse is cheaper: a continent pack clamps, fragments, and burns honesty fields on coverage instead of content. The refuse names the hub and the needed narrowing — 15 tokens versus a truncated atlas.

117. Yes — land that dumps a crate root is ls -R in a structured costume. Land should return the hub, a top-level map, and the budget implication, never the inventory.

118. Hub path, hub role (one kind), 3–5 child hub names, and a size/coverage estimate — under ~100 tokens. Enough to choose a direction without owning the atlas.

119. It is compression of choice: land returned a ranked pointer instead of content, and the next call is pointer-following. Deliberation reduced to one field the model didn't have to agonize over.

120. Land failed to orient: its success metric is that the next call is small, and a triggered dump means the land page was decorative. If land doesn't narrow, land is just a dump with a schema.

121. Yes: quest under security context lets tinting compress attention — the quest visits only files whose names/kinds intersect the keep-set lexicon. The obligation drives the filter; attention follows the tint.

122. A structural Δ is cheaper because evolve reuses the previous horizon digest and emits only moved/added/dropped nodes with coordinates. No re-orientation, no re-schema, no re-ranking of the unchanged 99%.

123. Full re-land is honest when identity itself is suspect: a massive tip change, a rotated world_id, or a digest that fails to verify. When you cannot prove continuity, deltas are fiction and the full page is the truth.

124. Merge saves the intersection: each peer sends its digest and unique nodes, and the merge emits one horizon with per-peer deltas. Neither side re-describes shared structure.

125. CRDT merge of plastic weights is compression of disagreement: peers keep local weights, the merge keeps the join, and the dispute remains representable without converging opinions. You compress the argument, not the arguers.

126. Fail-closed plasticity compresses learning to zero only if fail-closed means "never learn." Done right it freezes on dispute and learns on agreement — compression of noise, retention of signal.

127. The compressor must never rewrite maturity pins because pins are the ground truth compression is measured against — rewriting them to save tokens is grading your own homework. Calibration is not a payload.

128. Corruption, not compression: compression is loss with a receipt; this is loss with a rewrite. The difference is disclosure, and it is the whole difference.

129. A Cal gate decides whether a learned change — which would alter all future streams — may take effect. Gating the calibration is gating the compressor's future self; that is exactly its relation to compression.

130. You cannot compress a proof — every token of a proof is load-bearing for its claim. We threshold the program the proof is about because the program is evidence, not demonstration: the neighborhood is chosen, the proof itself is not compressed.

131. BMC on a localized neighborhood compresses the obligation: it bounds the property to a window and proves the window. The claim becomes "safe within depth d" — smaller, and honest if declared.

132. It can say "safe here" while the wound lives in the interplay — a proof about a fragment is not a proof about the program. The lie is scope laundering: local validity presented as global safety.

133. Time-budgeting is a temporal compressor: it drops the unexplored remainder of the search within budget. What it drops is patience — unexplored depths and bounds that must be itemized, not silently omitted.

134. The report must state what was not shown: unexplored depth, unrolled bounds, unknown cases. A timeout without its blind-spot statement compresses patience into denial.

135. Packed prefill is a compression of waiting when the speedup comes from fewer tokens entering the cache — TTFT drops with stream size and the wait itself shrank. If the speedup comes from cache locality, it is a side effect.

136. Both, but the durable reason is the token count; cache effects are situational. Build the case on tokens; enjoy the latency as interest.

137. Yes — hardware ceilings are physical budgets, another clamp that can force smaller streams than fidelity wants. The honest response is identical: report observation_partial; never dress truncation as relevance.

138. VRAM eviction is amnesia, not compression: nothing ranked it, nothing receipted it, and the order is LRU. Compression is chosen loss with a certificate — the stream must never inherit amnesia's silence.

139. Compress the KV cache by pinning the focus hash and schema and evicting raw token spans first — structure survives, decoration decays. Never evict the focus hash: it is the session's identity anchor.

140. Pin-focus is the anti-compressor we still need: it refuses to drop the one thing everything else refers to. Eviction optimizes average cost; pinning optimizes worst-case coherence — the session disintegrates without both.

141. With a 24 GiB ceiling on a 4 KB page, you are compressing attention, not memory — the page is trivial and the context it would occupy is the commodity. The ceiling prices window share.

142. No: free tokens are an accounting illusion — every token carries latency and quality cost. Soaks get a relaxed J, never a zeroed one, or they train habits that fail on the product path.

143. Only if its goal is orthogonal to context fidelity (loop-stability measurement). If it reads packable source, it packs — otherwise its measurements don't transfer to product reality.

144. The model's head: CLI and MCP at least have a compression option, while the head re-imagines dropped source with zero tooling and zero measurement. It is the largest unpriced sink.

145. Yes — internal regeneration has no honesty fields, no receipts, and is billed in attention rather than tool calls. Everything else in the pipeline we can at least measure.

146. Via proxies: verbatim-mismatch errors downstream, or the echo test on un-witnessed nodes. Directly you cannot; inferentially, fabrication leaves fingerprints in wrong names and wrong arity.

147. The proxy: downstream repair turns attributable to hallucinated content — errors per goal where the agent asserts facts present in no stream. An autopsy metric, but the honest one.

148. Yes — failed compression: the goal was tokens-to-correct-decision, not tokens-emitted. A stream that exports its cost to the imagination is leakage, not savings.

149. The test: present the stream, then ask for specifics it did not provide (names, arity, constants); confident invention on un-given specifics means the stream is too thin. It measures the calibration of silence, not just size.

150. Yes — an over-thin stream offloads missing structure to hallucination, which costs repair turns at 200× plus trust. The cheap stream that causes fiction is the most expensive artifact in the system.

151. The Pareto front sits between stream_tokens and downstream hallucination tokens, found empirically per task type: near full anchor coverage for comprehension, near hub-only for orientation. It moves with model generations — re-measure, don't memorialize.

152. Jointly owned, but the tiebreaker is the daemon clamp: ranking proposes, the clamp disposes within B, the playbook sets the default posture. Disagreement resolves at the layer closest to the tokens.

153. The daemon breaks ties because it alone holds ground truth on B and the honesty fields. A tiebreak in the model's favor is a tiebreak in the imagination's favor.

154. A bug that lives only in droppable tokens: a typo'd identifier in a doc comment, a misleading TODO, wrong log text — semantic noise in decoration. Real, but the honest answer is receipts, not retention.

155. A bug that lives only in kept structure: an inverted conditional, `<` vs `<=`, a missing null-check — pure structure with no famous name. These survive every name filter, which is why kinds and operators need a fidelity floor.

156. Symbotree is for the structural class — kinds, control flow, and adjacency survive the threshold. The text class stays an R1b raw-read carve-out, because meaning-as-text is exactly what the stream refuses to assert.

157. It is a literal in the loop bound: the threshold sees a number, not a wound. Without a keep-rule for boundary literals on compare/loop kinds, it is treated as data — a blind spot the histogram cannot fix; the operator floor must.

158. Because their entropy lives in literals the ranking cannot distinguish: every value looks low-structure, so the threshold drops nearly everything and coverage fires immediately. Honest, and correct — these files are their bytes.

159. Do not pack them: R1b in perpetuity — a digest plus a sample is the honest stream, and the rest is bytes on demand. Compressing data literals is pretending to understand noise.

160. Both win at different layers: the compressor keeps the shape — literal:sql typed as a sink, with hash and query head — and drops the bytes. The wound is the shape; the string is evidence: keep the address, not the essay.

161. Classify, don't ship: node kind literal:sql with the sink marker, the string's hash, and the first ~12 tokens of the query head. The locator survives; the payload waits for edit-mode.

162. If masking destroys the name, it erases the only locator — Jarvis can no longer re-find, re-query, or edit the node. Masking must preserve addressability: the shape of the coordinate, not the content.

163. Via node_id, structural position, and a deterministic masked alias (#CRED_*) derived from the hash — the alias must be queryable. NULL with no alias is navigation erased.

164. It is compression of risk done right and corruption of navigability done wrong: compress what the secret reveals, preserve what locates it. The lazy mask picks one; the correct mask is both.

165. A masked name must remain queryable whenever the task is an edit or a proof about that node: alias → node_id → edit neighborhood. Names are for reading; aliases are for pointing; pointing is always allowed.

166. Yes — #CRED_* is a compressed name that is still a name: a pointer with a kind. It names the slot, not the secret, and pointing is the function a name serves in the stream.

167. A total-failure leak: one secret field breach voids the whole privacy promise, and unlike source, secrets are not "retrieved later" — they are stolen. The cost is unbounded; the budget does not apply.

168. No — "structural" is not a permission slip for content. A password is a secret first and a node second; the stream's contract for secrets is alias-only, always.

169. By construction: secret detection runs in the parse/extract stage before ranking, secrets never enter the ranked set, and the schema has no field that can carry raw literal bytes for classified kinds. Safety as a type invariant, not a filter stage.

170. Then it already consumed percentile budget — it displaced a legitimate anchor and paid pre-threshold compute. Worse, it was briefly a candidate survivor: the pipeline's transient state is part of its safety surface.

171. Yes: drop or alias secrets before ranking so they never consume the percentile. Ranking is a competition; secrets shouldn't compete — they should be disqualified at the door.

172. Keep it: a comment whose kind intersects the risk lexicon (WARN, security TODO, deprecated-unsafe) is an anchor, not decoration. The keep-set includes risk-bearing comments.

173. Yes, anti-compression of signal: filling the page with the least structural content inverts the value order. Comments are metadata; ranking them above declarations is noise wearing priority.

174. It is compression of the index: declarations are the table of contents — the natural entry per path. A path-only page of declarations is a real map; a page of paths alone is a truncated ls.

175. An index dump is exactly the failure mode of uncompressed listing: when the tool can't decide what matters, it emits everything. Compression is a decision; dumps are the absence of one.

176. Yes — it is honesty that the locate failed to converge and the tool refused to launder a miss into a listing. "I couldn't find it," not "maybe it's in here somewhere."

177. The dump plus the follow-up query it was supposed to replace: 2–4 turns and several hundred tokens. A named-miss query costs ~5–15 tokens and returns not_found plus a hint.

178. Cheaper because it is a fact — the guess costs invention tokens plus a probable error turn. A cheap "no" beats an expensive "maybe."

179. Yes: editing a node you never located is surgery on a phantom. The refuse is a safety fence, not compression paternalism.

180. Yes — twelve words naming the next legal action are a playbook compressed to a pointer. Hints are verbs, not paragraphs, and that is exactly what compression is for.

181. When it re-explains the system instead of naming the next move: the moment it is prose, it is a second payload. A hint larger than the body it saves is the failure it warns about.

182. Because the refuse's content is the honest state — rewriting it to fit B compresses away the only useful information in the failure. A truncated refuse is a lie about a failure.

183. You compressed away the refusal's reason, and the reason was the next action. Twenty tokens saved, one turn spent.

184. PackAvoid on a structured error routes around the one reply that told the truth, toward tools that waste without refusing. Avoiding the honest tool is a tax on honesty itself — the most expensive "savings" available.

185. refuse_codes compress a stack trace into one code plus a recovery_hint: the trace is for developers, the code is for agents. ~50–200 tokens of unactionable prose become one actionable verb.

186. For machine consumers, forever — provided the encyclopedia is versioned in the schema. Prose is for humans and ambiguity; codes are for agents and action.

187. Whenever the failure class determines the next action — which is most agent loops: the code says what failed, the hint says the legal move, the model supplies only the decision. The paragraph was never load-bearing.

188. Yes, keep it: the 80-token Δ law forces features to pay their own way inside the stream's economics. Features needing 400 tokens of schema need a product justification, not a compression one.

189. It should exist only as a lazy, opt-in schema_ref — never in the default prefix. Modes that tax every session to serve few sessions are regressions wearing features.

190. Saturation arrives when the combined prefix approaches ~20% of median stream_tokens — roughly 8–10 well-chosen modes. Past that, you ship ceremony and undo your own savings.

191. Probe — it is a capability check emitting no content. All the others compress something: content, neighborhood, orientation, radius, transit, attention, delta, or disagreement.

192. Most compressed: evolve (a delta is the smallest honest representation of change). Most honest: edit — bytes, verbatim, witnessed, zero interpretive distance between claim and content.

193. A tenth mode helps only if it names a verb agents actually need (attest, for proofs); otherwise it teaches wandering — every mode is a temptation to explore syntax instead of deciding. Default: no.

194. The missing mode is "recall": I already know this node — one hash + digest, a staleness check, and a delta-or-same answer in O(1). Known-ness compressed to an idempotent check.

195. query_ast_node is the blade — it returns the minimal node for a question — and pack is the handle, where ranking and honesty live. Neither works alone: the real compressor is the pair.

196. Because pack returns an asset (a map enabling many future cheap queries) while locate returns a transaction (one answer); planning instinct prefers assets. Also, pack's first reply is rich, and richness reads as competence.

197. Yes: query by name to confirm existence, then pack the node or neighborhood — never pack-the-world. Confirm, then comprehend: grep-then-read-the-function, in tool form.

198. Compile it: the playbook emits the sequence for any goal naming a target, J prices deviation, and daemon refuses make the alternative expensive. Reflex is trained by cost asymmetry, repeated.

199. A skill file is not enough — models skim under pressure. The compiler must emit pack-first into the actual plan; the skill is documentation, the compiled plan is behavior.

200. The compiler wastes fewer tokens: it is deterministic and checked, while skill-following is re-negotiated every session. Fix the disagreement at the source — make the skill a rendering of the compiler's rule — and the waste is zero.

201. Yes, if one is compiled (the plan) and one is fallback (the skill): the skill only fires when the plan is absent. Layered defaults, not parallel commands.

202. Belt-and-suspenders against a skippy model: the cost is one extra line in the prompt, the benefit is coverage when attention drops a line under long context. Cheap insurance for the known failure mode.

203. Daemon-side first-tool counters per session (first_tool=pack_context share) joined with tokens-per-goal. What the daemon logs is ground truth; what the model claims is narrative.

204. Then we are preaching: behavior change without measurement is vibes with a roadmap. The counter is a day of work and converts culture into a metric.

205. Obligation-conditioned compression: keep exactly what the current obligation references — the stream as the answer to "what does this task need," not a global cutoff. A compressor that is not a cutoff is a query.

206. Yes, if the learned set is constrained to drop only nodes the lexicon-classifier marks droppable, with every drop carrying a reason code from a closed set. Learning chooses among licensed drops, never among all nodes: auditable by construction.

207. Define context_loss structurally — true iff any node outside the licensed-droppable set was omitted — independent of who decided. The learned set changes survivors, never the definition of loss.

208. Calibration for a token stream means: when the stream claims coverage, coverage is empirically sufficient for the downstream task. Measured as the gap between claimed loss and actual decision failures — the stream's confidence should match the model's success on it.

209. Only relative to a definition: no keep-set match, no obligation reference, decoration kind — provable against the lexicon, not absolutely. The certificate is that proof: hash + kind + rule-id.

210. The receipt: hash, kind, reason code — Jarvis asks for it back by hash in O(1), with no context re-establishment. The dropped node stays one pointer away forever.

211. It is anti-compression that enables trust: overhead spent to make loss auditable is what makes loss compressible at all. Same trade as honesty fields — insurance that buys the right to compress.

212. hash (~8–11 tokens) + kind (1–2) + reason (1) — call it 12–15. Above that, receipts become a shadow file.

213. Yes — an uncompressed index of everything dropped is a second file. Keep receipts to top-k risk-relevant drops plus a histogram of the rest: the shadow must stay a sketch, not a twin.

214. A Bloom filter of dropped hashes is a compressor with a declared lying rate: "maybe dropped" where the receipt says "dropped." A liar with a published error floor — usable for triage, never for a safe verdict.

215. When a positive ("possibly dropped") is resolved as "dropped, irrelevant" and never re-checked: the miss is a decision, not the filter. Bloom positives on keep-set kinds must escalate to a real query, never resolve to ignore.

216. Yes — a kind-sketch ("40 calls, 12 assignments, 3 literals") answers "what kind of thing am I missing," which is the question that decides threshold changes. Identities are what receipts are for.

217. Yes: the kind-histogram of the omitted remainder turns context_loss from a flag into a diagnosis. It is the missing coverage field.

218. Enough to refuse a clean bill: "I saw part, and the unseen part includes N calls." A clean verdict requires full coverage or an empty risk-relevant histogram.

219. A histogram showing omitted calls at the wound's kind would have prevented declaring a thresholded file safe — "omitted: 14 calls" is a refusable state. Only the empty histogram is compatible with "safe."

220. Emit adjacency by integer id — node_id → [callee_ids] — no edges-as-text, no repeated names. The call graph is the one structure cheaper than its text rendering and more useful than any single node.

221. Yes — adjacency-as-ids is STREAM-305-class: the first field encoding relations rather than members. Edges are the difference between a bag of anchors and a program's shape.

222. Because ids require an id-table contract and the 304 schema had no slot for relations — the stream was member-list shaped. Cheap or not, edges need a schema slot and a stable id promise first.

223. ~1–2 tokens per edge: 30–60 edges cost 50–120 tokens versus a second pack call at ~100–300 plus a turn. Edges pay for themselves the first time the agent asks "who calls this."

224. Control-flow operators and their boundary literals — comparisons, guards, loop bounds: the structural wounds with no famous name. Insecure names, alloc, risk, operators: the four classes.

225. Give operators kinds and boundary literals a fidelity floor: `<` vs `<=` is a kind distinction, not a name. The lexicon must admit non-name anchors or the shallow-but-deadly class vanishes.

226. `src:node_id(kind=input)`, `flow:edge_id(taint=+)`, `sink:node_id(kind=call,name=strcpy)` — ids, kinds, one bit. No source, no prose, full provenance.

227. It compresses a whole analysis into one field — if the analysis ran. The bit is honest only as "flag: computed," never "flag: asserted."

228. When no analysis ran — fabricated provenance. A bit implying a dataflow engine that never executed is worse than no bit: it forecloses the question.

229. Empty taint is the field absent, or `taint: null` with an analysis: not_run marker — never `taint: false`. False is a result; absent is a fact about the pipeline.

230. Kind is enough when the task is structural ("how many calls at depth 2") and identity doesn't matter. The moment the task is edit, proof, or reference, the name is the only field that matters.

231. Edit targets, lexicon hits, user-quoted identifiers, cross-file references. Kind answers "what is it"; name answers "which one" — and "which one" is the surgical question.

232. Depth-0 bugs: wrong initialization order, bad exports, module-level side effects — the program's face, wounded structurally rather than locally. Depth compresses nesting and leaves the wiring visible.

233. Yes, if the strcpy sits at low depth — common in wrappers. Depth-cut is safe only for decoration-only depths; check the histogram before trusting any cut.

234. If the strcpy is deep, depth-cut is anti-security: wrappers and callbacks are exactly where C hides its copies. Depth must never hard-cut the keep-set — depth filters decoration, never wounds.

235. They are a pile of special cases unless generated from one schema: kinds × lexicon per language, table-driven. A table is a compressor of special cases; code-per-language is their explosion.

236. The minority language's wounds, by construction: shared lists drop pointer arithmetic or eval, whichever the list wasn't written for. One list for both languages systematically blinds one of them.

237. Add a table entry — kinds, lexicon terms, risk classifiers — behind the same schema, addressed by language id: no new mode, no schema paragraph, one plugin blob. The schema points; the plugin fills.

238. Ship the plugin out-of-band in a versioned registry; the stream references it by `lexicon_ref: lang#c` and the daemon resolves. The static prefix stays constant; capability grows by pointer.

239. In the versioned extension namespace: x-* fields or schema_ref'd extension schemas, negotiated once per session. The prefix is frozen; novelty pays rent in a lazy schema, never the default one.

240. Yes — v2 declares a delta schema ("v1 + these fields") and emits only the delta once. Compatibility by reference, not repetition.

241. Break the schema only to subtract: when a field is provably unused and its removal funds a structural improvement (prose → codes). Never break to add; break to remove.

242. Per-node rank scores in full precision — order already conveys rank, and the number spends 3–5 tokens per node decorating it. The model doesn't calibrate to it; kill it.

243. omitted_kind_counts — it answers "should I lower the threshold" inside the same reply that raised the doubt. One field replaces a turn.

244. Playbook compression, not puppetry, while it is a pointer ("edit neighborhood suggested at node N") rather than an instruction. Hints advise; compilers command; the model still decides.

245. We compressed the agent's deliberation, not its mind: the stream may rank next actions but never pre-commit them. As long as one genuine decision remains — whether to act — Jarvis is an agent.

246. Up to the point where its choices become deterministic given the stream — then it is a script with an LLM attached. Keep the act-decision uncompressed; everything before it is fair game.

247. The hippocampus stores digests, node_ids, last-pack parameters, staleness state, receipts; it only points to content — bytes, names, neighborhoods — which live on the plane and are fetched by address. It indexes; the cortex interprets; nothing duplicates.

248. Yes — the SQLite cache is the compressed past: structure and digests held so the session doesn't re-pay parse and rank costs. Memory of form, not of meaning; the cortex re-derives meaning per task.

249. It compresses both: the parse already happened, the answer is an index hit, and the reply is a pointer instead of a re-derivation. Latency and tokens are the same currency at the cache boundary.

250. When the file changed on disk: the cache asserts a world the plane no longer contains. content_root_hash mismatch is the polygraph — trust the cache only through a current digest check.

251. One hash comparison, no parse, no tokens — the staleness oracle for every warm-path decision. "Are you still looking at this file?" at the cheapest possible price.

252. Yes, if threshold and context also match — the (digest, threshold, context) triple licenses reuse. Digest alone proves staleness-freedom, not equivalence of observation.

253. When the triple matches, reuse is a cache hit at ~zero tokens versus a full re-emission. Reuse is compression of the compressor's own work.

254. When threshold or context changed: same file, different question, different survivors. The cache key must be the full observation contract, never just content.

255. Sticky world_id compresses identity across a job — one id for "this repo at this tip," reused instead of re-established. If it rotates mid-job, every call re-verifies and the session pays an identity tax (plus a schema re-emit if session binding was naive).

256. A tax on nothing: the schema is version-keyed, not session-keyed. Rotating ids that re-emit the schema is a design bug — schema_ref keyed to version makes rotation cost one pointer, not one prefix.

257. Price it: J penalizes a mid-goal session_id rotation as a step that returns nothing new. The bill teaches the boundary.

258. Because a clamped land is a truncated map where coverage fields crowd out content — the agent learns only "something exists." The refuse names the needed budget and the narrowing: a real answer, not a silhouette.

259. Yes — a floor budget compresses the family {clamp, fragment, misread-partial, retry} into one code. One honest refusal replaces four expensive mistakes.

260. They thought B meant "be brief" — a style knob. B is physics: an emission ceiling; under it, the only honest behavior is refusal, not brevity.

261. Make the clamp's refuse uniform and mechanical — every under-budget request returns the same code with the arithmetic (need ≥ 3600, offered 20). Consistent consequences teach physics; negotiable ones teach style.

262. Chest-light: glanceable, load-bearing, one field per reply. Clutter only if rendered as prose; as a field, it is instrumentation.

263. Both: Jarvis reads B to plan; the human sees it to understand why the agent narrowed instead of retried. B is a shared contract — hiding it from either side makes the other's behavior look arbitrary.

264. The human is the uncompressed one, paying in attention what the agent saves in tokens. The split is legitimate; the invariant that keeps it honest is the shared node_id.

265. A feature — each consumer gets native fidelity — and the human pays in cognitive load translating between pretty source and markers. node_id is the Rosetta stone; without it, the two views are two different files.

266. Yes: markers rendered as portals — hover a marker, see the underlying node's pretty slice. Humans accept markers when markers are doorways to source, not walls against it.

267. Engineers who live in outlines accept markers; most demand pretty source for reading and accept markers for pointing. The design that survives: markers as the shared address space, source as the human's render — savings live in the agent channel, so they never need to be undone.

268. node_id + content_hash equality: both sides resolve every click, jump, and highlight to the same node in the same version. That invariant is what makes two views one file.

269. Enough if stable and versioned — the human's click and the agent's splice name the same integer. Add content_hash when the file may have moved; the pair is the minimum honest coordinate.

270. Yes: the human's navigation becomes the agent's context, pre-compressed and shared. The IDE stops being a source viewer with an AI sidecar and becomes a shared cockpit.

271. One call: query by lexicon (risk/alloc kinds) over the packed index, returning ranked names + node_ids. One intention, one tool call, zero file reads.

272. The intent router maps "open/show/see" on a packable path to pack_context(comprehend) with a verbatim offer. The user's word stays "open"; the system's act is packed.

273. Right-sized once — it teaches that the R2 oath exists. Every time is nagging; remember per-user that they know, and the intercept goes quiet.

274. Yes — "show me the code" is the explicit R2 permission, and the agent honors it immediately and locally. The human's oath outranks the compressor's default.

275. Keep it: educating users away from ever seeing bytes turns a discipline into a cult. Markers by default, bytes by oath — remove the oath and the default loses its legitimacy.

276. Then we are a cult of markers — belief without an escape hatch. People accept structure-first precisely because verbatim remains one honest sentence away.

277. Markers by default, bytes by oath — and the oath stays cheap (one hash, one node, one depth) precisely so it remains a vow, not a pilgrimage.

278. The daemon administers the oath: it validates that every verbatim request is scoped (hash + node + depth), refuses broader asks on packable files, and logs the grant. The model proposes; the daemon administers.

279. Yes — execute_ast_surgery as the sole mutator keeps pack read-only, which is what makes pack safe to call first, always, without deliberation. One writer, many readers: the plane stays sane and the trust boundary stays sharp.

280. Utopia with documented exceptions: token economics get the default, and the raw-forever power user retains R1b/R2. Unusable would be gating the human too — we never gate the human.

281. pack_context (what it is), query/locate (where it is), scan (what changed). Together they form the complete read ontology; the only remaining open is the splice.

282. Yes — comprehension, targeted retrieval, and change detection cover every read reason. The only reason left to open a file is cutting it, and that is edit-mode, not cat.

283. Scan emits the delta — moved/added/dropped nodes — at digest-level cost, matching the shape of the question. Change is differential; full packs are integral; scan is the honest primitive.

284. One stamp prevents a whole class of no-op repair sessions: the healer doesn't re-run on a cache-warm event that touched no bytes. A field prevents a false-heal cycle.

285. A full comprehend + edit + verify cycle on unchanged content: easily 1–3k tokens and a wasted turn per false trigger. The stamp costs one field.

286. Run N paired sessions with and without the stamp on identical change streams, counting tokens-to-verified-goal — one variable, same goals. Paired runs, not anecdotes.

287. Yes — tokens-per-goal with/without pack on identical goal sets is the causal number; every other metric is its proxy. That table is the only conversion chart that matters.

288. Around n ≥ 30–50 goals per arm across ≥ 3 task types — enough to beat session variance, small enough to run in a week. Below that, it's a blog post with a table.

289. Median tokens-to-correct-heal cut ≥ 40–60% at equal success rate, on their repo, with a one-liner to reproduce. Skeptics convert on their own data.

290. It is the slogan if it holds on hostile repos; the bigger one adds "and two fewer wrong heals." Savings plus correctness beats savings alone.

291. "Pack once, ask forever."

292. Four words — and if a slogan cannot fit inside a recovery_hint, it cannot do behavioral work in this system. Slogans must fit the channel they steer.

293. "Read structure first, bytes only when you cut."

294. "Just open the file, it's faster this once." — the local-turn fallacy in imperative form; know it on sight.

295. The rule: "no raw read of packable source without a carve-out code; the daemon refuses and returns the pack call." The thought dies when the tool call does.

296. Fine-tuning can bias pack-first, but it is the wrong layer: weights drift with every model swap and the habit evaporates with the version. Playbooks and allowlists survive swaps — tune the scaffolding, not the soul.

297. Playbooks: external, versioned, daemon-enforced. Weights forget on every upgrade, which is why the compression of behavior must live outside the weights.

298. Because Fluency encodes the senior's defaults — structure-first, narrow-then-deep, refuse-when-clamped — into a small ruleset any model executes. Culture at prompt-scale is culture at swap-safe scale.

299. Query/locate by name to confirm the target exists, then pack the node's neighborhood — grep, then read the function. The senior reflex in two calls.

300. Land-then-roam is a token fire whenever the target is known: atlas-orientation costs for information a name query returns in ~10 tokens. The second pattern is for lostness; a known path::name is not lostness.

301. ~100–300 tokens of atlas page plus a wasted turn, and a trust cost — the agent demonstrated it doesn't trust its own index. In J, an unnecessary S; in culture, a bad example.

302. Charge a step for any land whose target was already resolvable by locate — the compiler marks it redundant-step. Visible redundancy is correctable redundancy.

303. Yes, as a fence, not a derivation: it prices the externality (raw reads cause rereads and hallucination) that T/S/E don't capture. Fences are allowed to be slightly unfair; that is how herds move.

304. Mostly double counting — the raw path's extra steps are already billed. Keep the term only while measured first-tool share is below target; it is scaffolding, retired when culture holds.

305. Governance: you are not measuring the cost, you are pricing the behavior toward extinction. Say so out loud — a tax with a sunset clause, not a term with a derivation.

306. Only the party that owns tokens-per-goal — the playbook owner — may change the default, and every change ships with a measurement plan. Not the vendor, not the repo, not vibes.

307. Yes, via an explicit, logged, session-scoped flag — a visible, temporary exception. Culture survives exceptions that are declared; it dies from exceptions that are silent.

308. Yes — one bit, defined as "the keep-set found a hit," a disjunction over the lexicon. One bit, one claim, computable without comprehension.

309. You proved the absence of lexicon hits — a search result, not safety: wound classes without famous names remain unpinned. The bit is a tripwire, not a certificate.

310. Yes, if your SAST is a lexicon — one bit is its floor. Below it is nothing; above it are kinds, edges, taint, proofs.

311. Rank is a monotone smoothing over graph position; "needs a healer" can live in a single low-rank leaf (one strcpy in a corner). Information-theoretically, you cannot extract a sparse disjunctive alarm from a smoothed score — rank washes out exactly the signals alarms need.

312. Still Symbotree if the oracle is computable from the index — lexicon hit + taint + goal match — with reason codes: a query, not a mystic. The moment it cannot explain its choice, it is a fortune-teller with an API.

313. An unexplainable oracle compressed the engine into a mystic — unauditable, wrongly refusing, unimprovable. Refuse mystics; keep oracles with reasons.

314. Names (lexicon), taint (dataflow), and the user goal (intent) — all indexes, all emitting reasons. That is the whole honest oracle stack.

315. The goal acts as a filter on the index: "fix strcpy" selects strcpy-bearing files before any content is read. Goal → query → file list — the search problem the index already solves.

316. A query, not a miracle: goal terms map to lexicon kinds, the index returns the bearing files, packing selects exactly those. The "miracle" is an index that was always there.

317. Through the name/kind index (locate by lexicon), never through content scan. The index is the compression of search; files are touched only after the filter.

318. The name index is the compression of search: search's output is pointers, and pointers are the cheapest tokens in the system. Names, kinds, paths — no bytes.

319. The entire parse-everything pass: minutes of parse and thousands of emitted listing tokens versus a handful of pointer replies. The multiplier compounds per query.

320. Then the savings are a lie with a timestamp — hits point at dead nodes, misses hide live wounds. The fix is honesty about lag, not the elimination of lag.

321. Yes — same problem, same solution: declare the digest the index was built at, compare to current tip, refuse or re-verify on mismatch. A stale index claiming currency is a hallucinated map.

322. Yes, when the hash is preserved and only the path changed: one field (prev_path → path) plus the digest. The patch is only needed when content changed, and that is the delta's job.

323. `moved_from: path` on the node — same content_hash, new coordinate. One field, one fact, no patch.

324. Jarvis packs the old path and heals air: the edit fails or lands wrong, a whole failed cycle at the 200-cost error class. A three-token omission pricing an entire wrong surgery.

325. Keep it always: the cheapest stable address for humans and tools, with moves as one delta field. Identity is the hash; location is the path; both are load-bearing.

326. Mostly a feature — shape is navigation, and navigation is the shared currency. It becomes a secret when paths encode sensitive content (customer names, internal codenames); then path masking is policy, applied before emission.

327. Only if identity is carried by content_hash + node_id — but apply must re-attach coordinates, so the path was deferred, never absent. Defer, never omit: application requires an address.

328. The world coordinate (file + node_id) — durable, machine-stable; paths are the human-renderable layer. The pair is the wound's true name.

329. They encode scale (continent), role (hub), and precision (locus) — replacing a stack of listings that answers none of those directly. Three words carrying three decisions.

330. When the words stop predicting costs — when "land the continent" doesn't bound the page or "hub" doesn't actually rank entries. Vocabulary is compression only while arithmetic backs it.

331. Teach, don't translate: the translation layer pays tokens every call; the teaching layer pays once. A crutch with a subscription fee versus a one-time lesson.

332. The teaching layer is the compressor — one schema, learned once, amortized forever. Translation is an uncompressed shim re-rendering structure into path-speak per turn.

333. The ecosystem: the vocabulary becomes infrastructure every repo's stream shares. Teaching one model compresses one repo; teaching the grammar compresses every session that will ever run.

334. Ambitious but correct — vocabularies only create value when shared, and the bytes stay private regardless. The risk is governance (who evolves it), not ambition.

335. Kinds (call/decl/literal/op), node_id + hash, path, threshold/context fields, refuse codes — roughly 40–60 tokens of schema. The minimum viable grammar of pointing.

336. What breaks: anyone can emit fake streams at agents (schema trust), every consumer couples to the version (migration politics), and your differentiator shifts from format to engine. All three are survivable with signed packers and versioned schemas — and the break is worth it.

337. Stay private: the ranking weights, lexicon internals tied to your analysis, and any repo-shape-derived emission policy. The standard must carry nothing whose leakage is a channel.

338. Yes — public grammar, private utterances: schema is interface, packing is local compute, bytes never transit. That split is the entire design.

339. Yes — that is the treaty: public schema, local bytes.

340. "The stream's grammar is public and versioned. Source bytes never leave the plane; the model receives structure, addresses, and honesty fields. Verbatim bytes cross only at the splice, scoped to one hash, one node, one depth. Every omission is declared, or the stream is void."

341. Three signatories: the model vendor (consumes the standard), the repo/daemon operator (emits faithfully), and the human (owns the carve-outs). One grammar, three parties.

342. Even unsigned, it compresses the argument "what may the model see" from a per-session negotiation into a standing default. Unsigned treaties still set defaults; they just lack enforcement.

343. We stop having the per-file, per-vendor, per-panic argument about what the model is "allowed to see." The argument shrinks from first principles to exceptions — a much smaller argument.

344. It makes paste the treaty's defined violation with a defined alternative — pack once, splice at edit. Paste becomes not-wrong-but-embarrassing: the strongest social state.

345. Pack.

346. The word: pack. Retire: dump, paste, full-source.

347. Instead: pack, locate, splice — point, find, cut.

348. Almost complete: read, search, change — but it has no verb for being lost.

349. Land — orient me. (Lost is an orientation deficit, and orientation is the missing verb.)

350. Yes — land (lost), roam (lost-nearby), travel (lost-between) are three scales of disorientation with three cheap answers. Add a fourth and being lost becomes a genre.

351. Yes: look (query/roam/comprehend) and move (land/travel) — nuance lost, schema saved, and evolve/merge survive as change-management, not navigation. Two verbs cover every honest disorientation.

352. Probe folds into look (it is a capability check, not a verb), quest becomes a parameterized look, roam a bounded look, land and travel collapse into move with a radius. The schema shrinks by four.

353. Accept the deaths of probe and quest-as-mode — one is a field, the other a parameterized query. Their nouns survive as flags, which is where they belonged.

354. Edit-mode — the only byte-honest act and the splice's ground. Kill it and the treaty loses its third sentence.

355. Because it is the only mode where the stream's claims touch verifiable bytes: every other mode is an interpretation, edit-mode is a commitment. Compress everything except the moment of truth.

356. Yes — that is the thesis: structure for comprehension, bytes for commitment, and the boundary between them is the product. Next-level Symbotree in one clause.

357. "Bytes only at the splice, structure everywhere else."

358. Not every heal — diagnosis heals from markers (naming the wound, proving the fix shape) — but every applied heal is: the splice is where healing becomes real. Understand in structure; heal in bytes.

359. Scope the window to the obligation: one hash, one node, one depth, plus the parent chain syntax validity requires. The window's size is the edit's need, never the file's size.

360. depth=2 is a crime when the intent touches one node and its immediate context — the extra ring pays for syntax it won't touch. Justified only when validity depends on the parent's siblings (reordering, multi-statement insert).

361. depth=0 is too small when the node is not syntactically self-contained — an expression without its statement, a parameter without its function. The floor is the smallest self-contained unit containing the node.

362. Under-packed the neighborhood: the obligation's syntactic requirements weren't encoded in the window request. Fix the depth heuristic or the intent's declared needs — not the whole policy.

363. Pack the LCA's neighborhood covering both nodes: one verbatim window, two edits, one write, atomicity for free. Two surgeries pay two of everything and risk interleaving.

364. Cheaper: one LCA window, one surgery call, one digest update, one honesty envelope. Plus atomicity, which two writes can never promise.

365. The fallback that re-reads the whole file to place an install a scoped neighborhood would have located — robustness in name, compression failure in fact. Fallback must widen the window, not abandon scoping.

366. Acceptable below the R1b line — a small file is already one window. Above it, never whole-file edit: LCA windows only.

367. Roughly where the file exceeds one edit window's worth of useful context: ~200 lines (~2–3k tokens) packable-for-edit; 8k lines never. Practical line: ~2000–2500 verbatim tokens — R1b's boundary.

368. Still right: model context prices fell, but attention dilution and reread turns didn't. If anything, bigger contexts make discipline more valuable, not less.

369. Tighten honesty: the E-class failures (hallucination, wrong heals) didn't get cheaper with tokens. Loose compression at scale is more total waste even at lower unit price.

370. Pave the path of least resistance: daemon pack-only makes the default mechanically cheaper, cost echo and first-tool counters make deviation visible. Culture follows pavement, not sermons.

371. Compression as ethics: the model should hold the least information sufficient for the act — data minimization applied to attention. Thrift saves money; ethics is why the discipline holds when money is no object.

372. Agree, and cut nothing: minimal-necessary-reading is the confidentiality discipline of context. Carve-outs exist for acts (splice), not convenience.

373. Yes — deeper than cost: the default read path that respects minimization is the one a serious user can hand their repo to. Privacy is the wedge; tokens are the receipt.

374. "Your source stays on the plane; the model sees structure."

375. Enough to start, not to close — append the honesty clause: "and it sees only what the task needs." Minimization plus disclosure; minimization alone sounds like hiding.

376. The enterprise that cannot ship source to a vendor — banks, healthcare, anything under IP or data-residency regimes where paste-the-file is a compliance incident. They already want this; they've just never had the verb.

377. The review-by-reading enterprise: sell them the stream plus a human render (IDE markers) and a hash trail for auditors. The stream with a rendering beats the dump for them too — they just have to see it once.

378. Delight, if the next clause is "and here is the receipt" — drop with declaration is control. Panic only when the drop is discovered rather than disclosed; the histogram is the difference.

379. "89% of the file never left your plane; the model received a hash-indexed skeleton, and every omission is counted by kind." Minimization + accounting + one-oath recovery = control.

380. context_loss flags, omitted kind histograms, refuse codes, the hash trail, and the sealed edit transcript for the touched node. Drop-ratio without those is negligence-shaped; with them, it is a control.

381. Yes: digests, node_ids, kinds, coverage fields, and edit transcripts hash-reference the bytes without containing them. The audit trail is the receipts; the source stays put.

382. For many regulators, yes — it is more structure than most logs have. Where it isn't, the gap is reproduction: they want to re-derive the decision, not read the file.

383. The threshold, the ranking reason codes, and the exact stream bytes per call — enough to replay the observation without the source. Replayability without source is the regulator's actual ask.

384. The sealed edit-mode transcript for the changed node — verbatim in, verbatim out, one hash pair — is the audit carve-out. The only place bytes appear is exactly where the law wants them.

385. Yes — edit-mode's destiny unifies compression and law: both demand minimal, scoped, witnessed bytes, and the splice is the shared ceremony. One institution, one boundary.

386. One hash at the center; heal reads it (stream view), pack emits it (structure view), audit verifies it (legal view) — three projections of one content_root_hash, and the node it names is the shared key. The triangle closes at the splice, where all three witness the same bytes.

387. If the hash is the primary key, the file is a cache — a rendering of content at a coordinate, reproducible and replaceable. Files become an implementation detail of hashing.

388. Exactly far enough: within the system, yes — but compilers consume bytes, so the rendering stays load-bearing at the edges. Too far is claiming bytes don't matter; far enough is: they matter only where they are consumed.

389. At the splice (edit-mode verbatim windows) and the compiler/build plane — never in the prompt, never in the model's context as source. Structure spans everything between those two points.

390. The law: "Bytes live at the splice and the compiler, never in the prompt."

391. What breaks it: cat/read_file of packable source into context; user paste; grep shipping whole source lines; stack traces embedding snippets; and the model regenerating source from memory. The common denominator is unpriced convenience at the read boundary.

392. Those five; the one closable this month is cat — daemon-enforceable with a single refuse predicate. It is the only break whose fix touches no product surface but the tool gate.

393. ENGINE — the gate is the fix, CTXPACK supplies the pack the gate points to, Fluency habituates it. If one owner: ENGINE, because the predicate is the change.

394. Yes: behavior is the largest token lever and follow-rate is its uptime. Tokens-per-goal is the outcome; follow-rate is the leading indicator.

395. Yes, and visibly: follow-rate drops correlate with tokens-per-goal rising in the same sessions as rereads and repairs return. The dashboard pairs them so the correlation is one glance.

396. The Jarvis health chart: follow-rate (x) versus tokens-per-goal (y); health is the frontier, not either axis. One point per week per model version makes drift unmistakable.

397. First-tool share for pack_context below threshold (e.g., < 0.8) sustained over N sessions — "agents are cat-ing again" as a number, not a feeling.

398. Meta is allowed when it saves tokens: one packed counterfactual is the cheapest remediation, demonstrating the alternative in the offender's own goal. Too meta would be prose; a packed example is the fix in the system's native medium.

399. Refuse to guess: the plausible order is large — raw reads plausibly dominate avoidable context spend on code tasks — but a guess becomes a roadmap, and roadmaps built on vibes fail audits. Estimate is liability; measure.

400. One week, instrumented: first-tool, tokens-per-goal, follow-rate counters on a fixed goal suite; one arm pack-enforced, one arm default, N ≥ 50 goals per arm. Two arms, three counters, one table.

401. The daemon increments first_tool=pack_context iff the first content-bearing tool call of the session was pack; per-session counters join to tokens-per-goal. The counter lives where the truth lives.

402. Because the daemon observes the call while the model observes its intentions — and we are measuring calls. Self-report measures narrative; the log measures behavior.

403. Not unfair, just strict: the model isn't lying, it is reporting a self-model that diverges from its behavior. Strictness toward behavior is the entire point of instrumentation.

404. One counter replaces any amount of self-narrative — don't ask, observe. Enough for evolution almost: the log gives the gradient's sign, but evolution needs the loss (tokens-to-correct-heal) joined to the behavior — tool log plus outcome journal.

405. The gradient of compression is tokens-to-correct-heal per session: minimize it and every behavior — pack-first, narrow, refuse, splice-small — gets a direction. Not tokens-to-reply; replies are cheap and correct heals are the product.

406. Agree: tokens-to-correct-heal, because a cheap wrong heal is maximally expensive downstream and must be counted at the point of correction. The gradient must land on the failure, not the turn.

407. Forbid it structurally: EmptyIntents/no_supported_match refuses instead of invented results, and every heal requires an edit-mode confirmation at a witnessed digest. Wrongness is priced out by refusing to fabricate.

408. Still true: the system returns nothing rather than invent a secure_node — the prohibition lives in the refuse codes. Refusal is the fence that makes cheapness safe.

409. The compression version of invented secure_node is invented markers: a stream that looks rich — kinds, ids, echoing hashes — but is fiction. Structure-shaped hallucination dressed as a tool result.

410. Fabrication breaks referential integrity: check that every node_id resolves, every content_hash echo matches the daemon's, every adjacency id exists. A stream is a graph, and lies orphan nodes.

411. hash_match_count, content_hash echo, node_id echo are strong but passive — they catch lies only when the agent verifies. Enough for honest agents; not for the adversarial case.

412. The sixth lie detector: a daemon-issued stream digest — a signature over the emitted fields — so any field the model later attributes to the stream can be checked against what was actually emitted. Provenance by signature: the stream authenticates itself.

413. That (the signature), but the histogram ships first: omitted_kind_histogram + context_loss is the coverage lie-detector at ~10 tokens, no schema surgery. The signature waits for the next schema version.

414. Ship: it is the cheapest honesty upgrade in the backlog and it directly steers threshold decisions. The signature idea can wait; coverage honesty cannot.

415. Process 1 is the pack daemon; the LLM loop is a guest. The compressor holds the world model; the model renders decisions — the daemon owns the plane, the model rents attention.

416. It inverts the industry: prompt-first treats the model as platform and tools as peripherals; structure-first treats the plane as platform and the model as consumer. Yes, an inversion — and the one that scales, because structure persists while prompts evaporate.

417. Both, by consumer: structure-first for the agent channel (tools, context), prompt-first for the human channel (chat, explanation). One plane, two renderings.

418. Cursor must hide raw file contents from the model by default — the allowlist is the hiding. The human's view is untouched; what the model ingests is structure.

419. Possible, because the tool allowlist is the real UI: the model simply lacks a tool that returns packable source. The mechanism already exists; only the default is new.

420. Yes — policy-as-product-surface: every capability question ("what can it see") becomes a configuration, not a promise. That is the next-level move.

421. Ship behind a flag — it will scare users until they see their own cost chart. Scare, flag, default is the adoption curve, and the flag is where trust gets built.

422. Yes: scare (announce the philosophy), ship behind a flag (let the brave measure), default (when their own numbers convince them). Every trust feature adopts in that order.

423. "Structure mode" — capability-framed, short, matching the treaty's noun. Anything with "blind," "restricted," or "safe" is loss-framed and adopts the enemy's language.

424. SYMBOTREE_READ=pack is boring in the good way, but "structure mode" is better: it names the capability, not the mechanism. Print "structure mode: on."

425. Print "structure mode." "Blind mode" is the enemy's name for our feature — never adopt the opposition's framing.

426. Full parse, cache warm, one land (hub + 3–5 sub-hubs), one comprehend of the primary hub — under ~500 tokens. Enough wow: the agent answers "what is this project" correctly without opening a single file.

427. Enough — and never wow with a full-source dump in the demo. Wow with the decision made without the file, not with volume.

428. Not wow with: dumps, token counts alone, speed alone — the old religion's virtues. Wow with the decision.

429. Because humans trust text: showing source feels like proof. The counter-demo is the side-by-side decision — film the decision, not the text.

430. Make markers clickable portals: hover a marker, see the node's pretty slice. Humans like anything that resolves to source on demand; they hate being locked out of it.

431. Two screens, one question, same correct answer, two receipts: 8k raw tokens versus 80 stream tokens. Decision parity at 1% of the cost is the whole pitch in one shot.

432. The star is the decision: "this is strcpy, here is the intent, I did not need the file." Decision parity at 1% of cost is the product.

433. Star the strcpy moment: the stream shows name, kind, neighborhood; the agent names the wound and fix shape; the file never opens. That is the hero shot.

434. Star honesty as the recovery arc: context_loss fires, the threshold lowers, the wound becomes visible — the system that admits blindness and cures itself on screen.

435. Yes, and increasingly the most sellable property in the market — restraint sells to everyone burned by a confident agent. Star the refusal: "I did not invent a repair."

436. The burned-by-bold-agents cohort: banks, hospitals, kernels — anywhere a wrong-but-confident edit costs real money or life. They come for the tokens and stay for the refusal discipline.

437. "The model never received your source" — minimization as a guarantee rather than a preference.

438. Not fully — any raw read breaks it, so today it is a discipline enforced by allowlist and audit, not a property. The honest answer: keepable only with the daemon gate.

439. Harden with the daemon: pack-only enforcement for listed languages, verbatim only via the scoped oath, audit alarms on any raw source in the tool log. Discipline becomes physics when the daemon refuses.

440. Next-level, not hostile: the human retains raw via IDE; the model's channel is gated. Hostility would be gating the human too — never gate the human.

441. Pack-only for the model, raw for the human — the split is the product. The human's channel is eyes; the model's channel is structure; both point at the same node_ids.

442. The sync bug that kills it: human edits, cache stale, stream lies — the model acts on a world that no longer exists. One failure mode turns the feature into a liability.

443. The cheapest detect: content_root_hash mismatch at every pack and apply — one hash compare, one line: "file changed, re-pack." No watchers, no events, verification at the boundary.

444. Enough only because apply also refuses on stale hash — detection without enforcement is decoration. The one-liner plus the hard refuse at surgery closes the loop.

445. Unify them: stale-hash refuse at pack and stale-hash refuse at apply are the same law — no act on an unwitnessed digest — one predicate, two call sites, one refuse code. Zero divergence, zero gap for lies.

446. The one law: "no act on a digest you did not just witness" — pack, apply, and audit all call the same check. Unification eliminates the seam where staleness breeds fiction.

447. Tattoo-worthy, but two tattoos is a cult — keep one. The digest law is a lemma of the splice law.

448. Keep: "bytes only at the splice, structure everywhere else."

449. The kept tattoo: "Bytes only at the splice, structure everywhere else." Everything else is a lemma.

450. • Rank drops ceremony; the keep-set (insecure/alloc/risk/operators) never drops.
• Every omission is declared: context_loss, omitted kinds, receipts.
• No act on a digest you did not just witness.
• Verbatim is scoped — one hash, one node, one depth — by oath only.
• The daemon counts what the model actually called; behavior is measured, not narrated.

451. Yes — a README that survives pack is written to be indexed: headings as hubs, one claim per section. If the README can't pack, the doctrine can't spread.

452. Yes: the code got structure and the docs stayed prose — documentation is the uncompressed leftover. Doc-streaming is the next frontier after source.

453. Yes — the hierarchy is the AST: sections are nodes, links are edges; ship the TOC plus risk-bearing paragraphs, not the essays. Same compressor, different tree.

454. Ticket id, status, one-line aim, and a touched-area pointer (file/hub name) — enough to route, not enough to drown. The narrative is fetched at implementation time, scoped to the chosen ticket.

455. Agree: routing information, not narrative. Ids, status, one-line aim — the compressed ticket is a pointer with a state.

456. Yes — a decision compressed to its durable residue (what, why, constraint), which is what notes are for. The wrong compression would have been the transcript; the right one is the delta.

457. One epic: "Ship coverage honesty, first-tool telemetry, and the daemon read gate" — three bets, one theme, five answers each at most.

458. (1) omitted-kind histogram, (2) daemon first-tool counters, (3) session pack-reuse on digest+threshold+context, (4) daemon refuse of raw reads (use_pack_context), (5) cost echo (would_have_raw_tokens).

459. Bet 3: session pack-reuse on the same digest — a cache hit at ~zero tokens. Bet 4: daemon pack-only for models on listed languages — the gate. Bet 5: the cost echo / first-tool hologram — felt savings.

460. Bet 5 is the cost echo; the best J belongs to the gate (bet 4) — it converts every would-be raw read into a pack at near-zero marginal cost. It needs the histogram's honesty to be fair, so ship histogram first, gate second.

461. The single ticket without touching STREAM math: first-tool telemetry — counters in the daemon joined to tokens-per-goal. No schema change, no emission change, pure measurement.

462. The same: first-tool telemetry. Everything else touches the stream or the gate; measurement is the only bet free of stream risk.

463. First-tool telemetry — daemon-only, no STREAM math, and it is the prerequisite for every other bet's justification. Measurement first; the council ships nothing on faith.

464. Yes — it adds fields to the emission (schema slot, tally code, tests). It is cheap math, but it is math: be honest about which category each bet lives in.

465. Regret only if implemented as prose; as one integer field (would_have_raw_tokens) it amortizes to noise. Never ship the prose version.

466. raw_tokens exists; missing is the counterfactual — would_have_raw_session_cost, what the raw path would have cost by now. One integer, monotone, felt.

467. Not too cute if the name stays boring and the number stays loud: cuteness is a function of naming, not information. Keep the name dry.

468. Too preachy — it scolds per reply. Move it to the dashboard where scolding is aggregate and actionable.

469. Too fat as an unbounded map — pathological files (10k literals) turn it into the file's shadow. Bound it.

470. Omitted kind counts as a fixed array — top-5 + other_count: bounded, informative, silent when empty. A histogram with a budget, and the budget is the honesty.

471. Attack the map: unbounded keys, per-language explosion, schema drift, and the pathological file whose map becomes its twin. Fixed slots answer every objection except expressiveness — and expressiveness is not the job.

472. Better: six slots, expressive enough for the threshold decision, graceful degradation to "other." Ship shape: [{kind, n} × 5, other_n].

473. Yes — it answers "what am I not seeing" in one bounded line. The histogram with a budget is the next-level coverage honesty.

474. Yes: seeing `calls: 14` omitted versus `comments: 60` omitted is the entire threshold decision. The histogram is the threshold's steering wheel.

475. If not, then the per-keep-class count — `insecure_name_dropped: 2` — the lexicon-specific version. The histogram is general; the keep-class tally is decisive.

476. It makes lowering the threshold obvious — a keep-set breach, not a coverage question. Ship it alongside the histogram: general first, lexicon second.

477. It is only an analysis-stamped-as-fact if the classifier claims analysis. If is_insecure_name is a declared, versioned lexicon lookup, the count is a fact about the lexicon: "2 lexicon hits were dropped," not "2 vulnerabilities exist."

478. Still useful: the tally is the keep-set's mirror — the same functions, the same table, reporting their own leakage. No new analysis, no new claim.

479. They do iff both call the same functions (is_insecure_name, is_alloc_name, is_risk) — one table, two consumers. If they drift, the histogram speaks a language the keep-set doesn't.

480. By construction: a single shared module, a single version tag on the stream, and a CI test failing if keep-set and tally ever import different tables. One lexicon, enforced.

481. Enough — single-sourcing removes the only failure mode that matters: duplication. The tally is the keep-set reading its own ledger.

482. Python's eval needs its own table row (eval/exec/pickle.loads/__import__) — same function shape, different row, not a new lie. The lie would be forcing C names onto Python and reporting the silence as safety.

483. Scope: table per language (lang → kinds, name patterns, risk classifiers), one interface, one version, claiming only what it enumerates. This month: C's row — the compressor of SAST-into-stream is the table, not the code.

484. Yes: ship the tally for the lexicon we have — honest histogram, declared boundary, next language as a table row. Scope is the feature.

485. Every K_core kind × every language we claim to splice — the map of wound-names by language, public and versioned. That map is the SAST floor of the treaty.

486. Yes — the engine is replaceable, the map is the moat: every healed repo improves it, every model consumes it. The compounding asset is the vocabulary, not the code.

487. Yes, and the pitch and the mechanism are the same sentence: the map's value is only realized when agents read structure instead of bytes. Compression is the distribution; the map is the product.

488. The habit: models don't reach for pack first — capability exists (the daemon serves it), reflex doesn't (the weights default to cat). The gap is behavioral, not technical.

489. Necessary but not sufficient: playbooks give the default, the probe closes the Cloud-Agent capability gap, the counter makes adherence visible. Habit + capability + measurement is the triangle.

490. Still a gap for agents that can't probe (locked sandboxes) or won't (static configs). The residual gap is enforcement — only the daemon-side refuse converts capability into behavior.

491. The treaty is the close, but the residual gap is the paste box itself — the chat UI's loading dock for uncompressed source. The real close is a paste-to-pack interceptor in the chat layer.

492. The Cloud-Agent probe + pack-first playbook: it converts the largest population of daily agent runs with the least engineering. Every other gap needs a release; this one needs a config and a rule.

493. Conceded in part: playbooks are ignored under pressure (long context, competing instructions), so probe+playbook converts only the compliant 60–80% of runs. The unconverted remainder is where tokens burn — the daemon refuse is the necessary backstop, not the nice-to-have.

494. Sharp but correct — sharpness aimed only at the read path, with R1b/R2 and a recovery_hint intact. It is a fence, not a wall; too sharp only if it had no escape hatches.

495. use_pack_context — one code, paired with a recovery_hint containing the exact pack call to make. The hint is the teach moment.

496. Bossy, and bossy is what saves tokens; beautiful is what gets merged. Both: the refuse is bossy, the hint is polite — a command wearing a courtesy.

497. Scope the bossiness: refuse only when packable ∧ large ∧ not carve-out — then the bossy path is rare and obviously right, so it reads as care. Bossy everywhere is noise; bossy at the exact boundary is design.

498. `packable(language) AND size > 8KB AND NOT explicit_verbatim_request AND pack_context_available`.

499. That predicate binds: language in the packable set, size over 8KB, no verbatim oath, daemon confirms pack_context is up. Four conjunctions, no judgment calls left to the model — the gate is mechanical, which is why it is fair.

500. Ship it: one code, one hint, one line — the smallest change that converts the treaty from document into physics, closing break #1 (cat of packable source) this month. Everything else on the list is upstream or downstream of this gate.

