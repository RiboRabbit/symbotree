# Pack-first catechism — 3000 answers (6×500)

**Status:** stored doctrine (answers as given)
**Source:** user Answer sheet (2026-09-13)
**Tattoo:** Bytes only at the splice, structure everywhere else.
**Slogan:** Pack once, ask forever.
**Release discipline (Set 5 §496):** exactly five tickets — `one_parse_per_epoch`, `bound_path_private`, `public_bin_no_mutator`, `error_id_table_20`, `digest_id_required`. All else → parking or red grep.

> Catechism, not implementation. Shipping work lives in KERNEL-4200 (Phase 52).

---

## Set 1 — Pack-first physics (what may we drop)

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


## Set 2 — Save-skip, tally, winter kit

1. A node — the changed node with its hash, plus the structure-same bit for the rest. A pure delta with no node address is a rumor; a delta that claims coverage it didn't check is a lie.

2. Yes: version the stream by its recipe — digest + threshold + context + schema_ref — and the recipe re-derives the dish on demand. Git versions content; Symbotree versions observations, and the blob never ships.

3. "Unchanged" costs one bit; packing the same file again costs the full stream plus the parse. The ratio is unbounded — one bit is the cheapest true sentence in the system.

4. Scan, pack on demand, sleep otherwise: the save event triggers a digest comparison, and only a structural change wakes the packer. Watch-driven comprehension is a daemon reflex, never a model reflex.

5. Denial-of-wallet: at keystroke cadence you pay full stream cost per edit with no amortization. The compressor is the debounce; the watch is just the trigger.

6. A debounce coalescing saves into quiet windows (~500ms–2s) plus the structure-same skip: incremental pack then emits only the delta against the last witnessed digest. Below that cadence you are compressing a blinking cursor.

7. Neither agent — the digest owns the stream: two packs one second apart are two observations of one content-addressed world. The second packer should get a cache hit, not a fight.

8. A snapshot with a timestamp: a subscription needs push semantics the schema doesn't have, and a rumor is what you get when the digest is missing. The timestamp is the Merkle, never the wall clock.

9. Merkle first, monotonic second, wall never: the Merkle says which world was observed; monotonic sequencing orders observations within a session. Wall clock is for humans and audit recipes, not for truth.

10. The packer hallucinated: a Merkle that moves on unchanged bytes means the hash isn't structural or the observer is lying. Merkle movement must be provable by replaying the recipe.

11. The watcher is asleep — a stale cache asserting a world the plane no longer contains. That is the content_root_hash mismatch case, and apply must refuse it.

12. Yes — one bit, structure_same, defined as "no AST node changed," paired with a digest proving the comparison ran. "Nothing happened" without a witness is a claim; with one, it's a fact.

13. One evolve-pack: a chain of deltas terminating in a single "no structural change" line — one digest per touched file, zero streams emitted. The no-op day costs nothing but receipts.

14. Yes — overnight CI emits evolve, not land: nobody is lost at 3am, so orientation pages are pure waste. Land is a boot verb; evolve is a change verb.

15. Pack the rebase as a node-coordinate delta: moved functions (same H_node, new path), added, dropped — never per-commit trees. History is the recipe's job; the stream carries the result.

16. Yes — the stream keeps the scar as an engram: the deleted wound's hash plus its refuse history, retained past deletion. Forgetting the squash is how the wound gets re-opened upstream.

17. Dropped history is a coverage obligation for heal (the scar must be declared) and a mercy for explore (nobody navigating needs the graveyard). Context decides, and the digest records which context decided.

18. Yes — "this hash last moved here" compresses blame to one coordinate plus a time field. Blame-as-position is more useful to an agent than blame-as-person anyway.

19. Mask authors in the stream: they are tokens, sometimes secrets, and irrelevant to the splice. Keep them in the recipe, off-plane, where humans and courts can still reach them.

20. You deleted the human's social locator — "ask Alice" — which no node_id replaces. Mitigation: the recipe retains the author; the stream points to the recipe; the human asks the daemon.

21. The packed address: H_node + the Tuesday's content_root_hash + the locus/ticket id if one exists. Alice and the day are render layers; the wound's durable name is its structural hash at the version where it existed.

22. node_id, H_node (or the wound-version content_hash), and the locus id binding ticket→node — plus prev_path if the function moved since. Four fields, no PII.

23. For a week-old wound, yes: the ticket id is stable across moves while paths drift — the ticket is the human-side coordinate, the node the machine-side. The pair is the locus, and the pair is best.

24. Pack the locus as one object: {ticket_id, node_id, H_node, verdict, date} — the named join between the words-world and the tree-world. It is the engram's addressable form.

25. It becomes an engram: on ticket close the live lease drops, but hash, verdict, and outcome decay over the retention policy. Dead tickets are how organizations remember not to reopen wounds.

26. Exactly — an engram is a compressed memory the stream may keep because it is a fact about a past observation, not a copy of content. The stream remembers conclusions; the plane remembers bytes.

27. {H_node, kind, verdict, date} — four fields, ~15–20 tokens; add a refuse_code if the verdict was a refusal. That is the whole scar.

28. When they start carrying context — neighborhoods, claims, prose — you have built an uncompressed diary. The legal engram is a pointer with a verdict; anything more is hoarding.

29. Evict by the two clocks (node gone and retention expired), never by frequency: rare wounds are exactly the memories that are load-bearing. Evict with a stub, never a hole.

30. Yes, if the repeat-splice refusal is promoted from engram to rule: content-shape + edit-shape keyed to H_node, kept in policy after the memory expires. The engram taught the rule; the rule outlives the teacher.

31. A compressor of regret — a few tokens that prevent a 200-cost error from being re-paid. It becomes a nanny only if it refuses without a reason code.

32. One full failed-heal cycle: the repeated splice, its E cost, the repair turn, and the human's trust. Forgetting a failure prices it again at full retail.

33. Yes — failures carry unique information (what not to do); successes are redundant with the tree itself. Remember the exceptions; the rest can be re-derived.

34. Yes: success compresses to "verdict: ok" while failure must keep its shape (refuse_code, target hash, edit kind). Learning is regret compressed into rules — that is the whole curriculum.

35. Pack the failure as the refuse plus the intent's fingerprint — target hash, requested edit kind, reason code — never the bad patch. The sidecar recipe holds the bytes if a court needs them.

36. Almost: refuse_code + target hash stops the identical failure but not the same failure on a moved target. Bind to H_node as well and the pair becomes durable across moves.

37. The pair is too small when the tree moved and the memory was keyed to path or content_hash alone — the wound reappears at a new address and the detector is blind. Key meaning to H_node, witnessing to content_hash: two keys, two jobs.

38. On a format-only change the memory survives correctly (H_node unchanged) while staleness checks fire — which is the desired behavior, not a bug. You get both: the lesson persists, the observation refreshes.

39. Skip the pack and set structure_same=true: same H_node spine, new bytes. A formatter changes what the program looks like, and the stream was never a rendering.

40. No — you compressed rustfmt into exactly one honest bit, "structure same, tokens changed," which is the precise fact of a formatter. Invisibility would be dropping the bit.

41. Then you taxed Jarvis for whitespace at full stream price — the one event that deserves exactly one bit and no more. The skip is the whole response to tidying.

42. structure_same: one bit meaning "no AST node changed" — the cheapest "do not heal this" in the product. One token standing between a formatter and a surgery.

43. Yes, and unbeatable: cheaper than any refuse, scan page, or engram. It is the floor of all "don't act" signals.

44. Scan flips it (a change-detector's verdict), pack may confirm it, the human never needs to. Derived truth belongs to the tool that can re-derive it.

45. The stream knows via the spine: scan compares the AST digest before and after the save — H_spine match means the gesture was tidy, not meaningful. Intent is inferred from structure, never guessed from the mouse.

46. Not reliably from the event alone — and you don't need to: the post-save structure comparison classifies it perfectly. The event triggers the check; the check classifies the intent.

47. Watch-driven pack is exactly sharp enough when debounced and gated on structural change — the sharpness lives in the skip, not the watch. Without the structure-same bit, yes, too sharp for a Jarvis OS.

48. An explicit re-pack command: "save" writes bytes, "save and pack" (or the spoken "I changed the meaning, look again") declares re-observation. Default stays skip; meaning-changes are declared, never inferred.

49. Clarity — two keys teach the difference between writing and re-observing, which is save-skip culture in one muscle memory. A cult is a second key with no semantics; this one has exactly one.

50. One key means save, and the stream re-observes on the next pack call — because "save" belongs to the file and "observe" belongs to the agent. The pack is pull, not push; keep it pull.

51. A shared hippocampus if writes serialize through one cache and reads are content-addressed; a race only if two agents hold edit leases on one node. The lease, not the stream, is the concurrency primitive.

52. A look-lease: one row in the session cache recording (agent, digest, focus node) — advisory, expiring on digest change or turn boundary. "I am looking here" compressed to a row that never enters a stream.

53. The write-lease saves more: it prevents two splices on one node, an E-class collision at 200×. Look-leases save awareness; write-leases save surgeries — buy the surgeries.

54. Yes, so bound them: expire on digest change or turn boundary, and never emit them into streams. Free things need expiry dates or attention stops pricing them.

55. One horizon digest: the union of per-agent focuses with contexts, deduplicated by node — one map, N pointers into it. What's compressed is the overlap nobody re-describes.

56. Yes — a quotient atlas: peers are quotiented out, nodes become equivalence classes, and the atlas ships hubs plus per-peer deltas. The savings are exactly the intersection nobody re-ships.

57. When the atlas is too lean, the newcomer cannot find the wound — the quotient dropped one peer's context-specific survivors. Lean may never quotient out keep-set hits; that is the floor under the atlas.

58. When it is too fat, every peer paid for every other peer's working set — the continent problem at fleet scale. A fat atlas is a land dump wearing a fleet costume.

59. ~5–10 tokens: "peer P packed this digest at T" — one field, not a page. Politeness at pointer prices.

60. Yes, iff the full observation contract matches (content, threshold, context, schema) and both peers are same-tenant: the stream is content-addressed, so reuse is a cache hit. Streams were never agent-specific; only contracts are.

61. Never reuse names, masked aliases, secrets, or any tenant-tinted emission across tenants, even on identical digests — identical bytes under different lexicons yield different keep-sets. Structure may match; emissions are tenant-scoped.

62. Cross-tenant reuse of stream bodies is a data leak — what was kept reveals what was looked for. Cross-tenant reuse of the recipe (re-derive locally from the digest) is compression: that is the line.

63. Pack the public spine once (the open-source shape is identical) and never cache private tints: each tenant re-derives its emission from the shared structure. Public spine, private skin.

64. Yes — that is the fleet treaty: public structure, private names, tenant-scoped emissions.

65. "Structure that is public may be packed once and shared; names, secrets, and what-we-looked-for stay on their own plane. Every shared page declares its digest, and no page crosses a plane carrying a name. Reuse is a cache hit, never a copy between planes."

66. Nobody packs the conflict — it is detected, not emitted: the second intent on a held hash gets a write-lease refuse carrying the peer's digest. Conflicts are refuse-shaped, not stream-shaped.

67. A refuse: a third stream would materialize disagreement into content that nobody consumes and everybody pays for. The refuse names both hashes and lets query do the looking.

68. A compressor of disagreement if the CRDT is over claims (verdicts, intents) with the tree as single source; a way to apply twice if it is over edits. Merge opinions, serialize splices: CRDT for claims, lease for writes.

69. Not honest: LWW silently discards the loser's observation history as if the question was never asked. Honest LWW emits a stub — "superseded observation, context X, digest Y."

70. Union of kept nodes (all facts about the same tree) with claims kept as per-source attributes on one node set — disagreement lives in one field, not two streams. Two packs become one node set with two-bit provenance.

71. Sound for nodes — union of survivors is still a fact set — but "intersection of claims" is too strong: conflicting claims should be marked conflicted, not both deleted. Nodes are facts; claims are hypotheses; merge them differently.

72. Correct, not cowardly: keeping the nodes preserves the tree's facts while refusing to launder either hypothesis as truth. The tokens saved are a side effect of the correctness.

73. Jarvis-first means the tree survives, so drop the conflicting claims and keep the nodes — agree. A coward drops the nodes too; correctness keeps facts and discards only unproven assertions.

74. Agree: nodes are tree-facts, claims are agent-opinions, and opinions don't survive a conflict at the tree's expense. The conflict itself becomes one queryable field on the merged node.

75. Useful, but not as a mode — it is a role running existing verbs: scan + query + pack of the two hashes. New role, zero schema: that is the affordable shape.

76. Yes — scan both digests, pack/query the two hashes, diff the claims: three existing verbs compose into conflict resolution. No new verb, no new prefix, no new mode.

77. Still true: query resolves which claim matches the current tree, and the composition is playbook, not grammar. New behaviors arrive as compositions; modes only when composition can't express the physics.

78. Zero verbs: fleet coordination is budgeted in fields (lease, peer, digest), never in verbs. Coordination is data; navigation is grammar.

79. Join — it is a membership event that compresses nothing. Leave compresses departure and peek compresses cross-agent reads; join only changes who is listening.

80. Yes, cheaper: peek returns a peer's horizon digest and hub line (~10–20 tokens) versus a land page (~50–150). Peek asks the fleet; land asks the world.

81. Almost — H(S) alone proves same-observation, but the skip decision also wants the peer's context kind. Peek should return H(S) + context; then it is enough.

82. Nearly the whole protocol: matching H(S) (with threshold/context/tenant inside) → skip; mismatch → land or request the delta. Missing: staleness — the peer's digest must be checked against the current tip before the skip is trusted.

83. A missing threshold, context, or tenant: two packs equal for the wrong reason — same content, different observation contracts, falsely equal digests. The digest must be the full recipe, not just content.

84. Tenant — two tenants packing identical bytes with different lexicons must never hash equal. Schema_ref is the natural fifth.

85. Stop at five: the next candidate (wall-clock time) changes logs, not skip decisions. Time belongs to the recipe's audit record, not the digest's identity.

86. The stop rule: a field enters the digest iff its omission would produce a false skip. Tenant passes (false skip = cross-tenant leak); schema_ref passes (false skip = unreadable stream); time fails (a late skip is still a correct skip).

87. Sound, and the only rule that scales: the digest contains exactly the fields that gate decisions, nothing that merely describes. Every candidate must name the skip it would change or stay out.

88. The per-hub prose description on land replies — no playbook decision reads it, and the model re-derives role from the kind anyway. Decoration paying schema rent.

89. The schema owner, on evidence: nomination is open, conviction requires the field-hit counter at zero for 30 days. Only instrumentation gets to delete.

90. Version bump — a quiet drop gifts tokens and wounds compatibility: old Jarvisses misread absence. The bump costs one schema_ref token and keeps every client honest about what it can parse.

91. Version bump: a priced, bounded one-time cost versus the quiet drop's unbounded cost across every stale client. Pay the priced cost.

92. schema_ref: v2 — one token on the reply, plus the lazy delta-schema description emitted once per session. For non-breaking changes, that is the whole migration story.

93. Almost: v2 plus the delta-schema emission plus the translator policy for v1-only clients. The token is the pointer; the story is what the pointer finds.

94. If v2 cannot read v1, you compressed the past into unreadable — old recipes can't replay, and audit breaks. v2 must read v1 or ship a translator thinner than the streams it translates.

95. Yes, refuse it: a translator thicker than v1+v2 is a third format pretending to be a bridge. Migration debt stays bounded by refusing to mint it.

96. Refuse translators thicker than the streams they translate — they cost more than the format war they end.

97. Yes, a law for all STREAM revisions: any version-to-version translation must fit the thinner-remains bound or the revision doesn't ship.

98. Compilable form: `assert!(translate(v1_stream).len() <= max(v1_stream.len(), v2_equiv.len()) + C)` over the revision's golden corpus, run in CI per schema release. If it fails, the release fails.

99. Pass as intent, too cute as stated — the v1+v2 bound double-counts, since a bridge shouldn't cost both full formats. Keep the law, fix the arithmetic.

100. Better: |translate(v1)| ≤ max(|v1|, |v2|) + c — the translator may cost the worse of the two formats plus a constant, never their sum. That is the honest ceiling for a bridge.

101. Pad the file with hub-shaped no-op functions so the real strcpy falls below the percentile cutoff — rank-inversion by volume. The attack doesn't defeat the ranker; it recruits it.

102. The healer lost — rank did its math correctly; the wound drowned in decoys. The failure was trusting a relative cutoff as an absolute safety floor, which it never was.

103. Yes: rank-flooding is the uncompressed attack — inject entropy-free volume until the compressor's relative threshold does your censoring for you. The defense must be absolute, not percentile-relative.

104. A structural floor plus an anomaly flag: keep every keep-set node regardless of percentile, and refuse files whose no-op density exceeds baseline (rank-mass anomaly detection). Raising the keep-list is necessary; the flood detector is the actual defense.

105. Then keep structurally — calls to externals survive by kind, not name, so flooded fake names can't promote a decoy into an external call. And flag 10k near-identical declarations as a refuse, because no honest file looks like that.

106. Stronger: call-to-externals is anchored in the tree's real dependency surface, which noise nodes cannot fake without becoming real dependencies. Names are cheap to counterfeit; edges to the outside are not.

107. The edges themselves — a call-graph edge to a syscall, an FFI import, a raw pointer type: structural facts that survive renaming. You can rename strcpy; you cannot rename the fact that an unsafe copy crosses an external boundary without changing behavior.

108. Yes — syscalls, FFI, raw pointers are the flood-resistant keep class: purchasable by volume only by actually performing the risky act. The one keep-set money can't flood.

109. Almost — a binding file is all-FFI, so keep-everything blows the stream. The answer is a density rule: FFI keeps are capped per file with overflow reported in the histogram, never silently dropped.

110. A carve-out, sitting in the policy table beside lockfiles: binding files are data-shaped, generated, high-entropy declarations. Not a special case in the packer — a row in the table.

111. As many as fit on one page with a one-line reason each: holes are fine while they are named, bounded, and refuse-coded. The treaty dies from unnamed holes, not counted ones.

112. Four named holes is not too many — each has a distinct, statable reason. Too many begins when a fifth hole's justification overlaps a fourth's, i.e., when you can't give each hole its own sentence.

113. R1b small-file raw (size), R2 explicit verbatim (oath), R3 unsupported-language raw (capability), R4 lockfile/generated raw (data-not-program) — plus the proposed R5 generated-code (provenance).

114. The fifth is generated code: protobuf outputs, bindgen, dist artifacts — high-entropy, low-intent, reproducible from source. Its rawness is provenance, not size.

115. Skip them: derived artifacts whose meaning lives in the .proto and the generator. Packing outputs duplicates the source's information at worse fidelity.

116. Drop by default — generated code is high-entropy and low-intent, so it resists ranking and rewards nothing. Its coverage duty transfers to scan.

117. Accept only with the compensating control: scan still sees content changes in generated files, and the generator itself is packed. Unpacked-by-pack must never mean invisible-by-system.

118. Honest, and sufficient: scan flags the change, the histogram records the drop, and the heal path routes to the generator. The vuln stays accounted for while unpacked.

119. Good — healing the generator fixes all outputs at once and keeps the fix in source where review lives. One caveat: a vuln introduced by build flags or a pinned version is in neither generator nor output; scan flags it, the human decides.

120. Thesis: a thousand derived wounds are one source wound — pack and splice the generator, scan the outputs, and the heal amortizes across every artifact.

121. "Pack sources. Scan outputs. Splice generators."

122. Six words by strict count (seven if you count a period, as the ledger did) — either way it came in under budget, which is the only way slogans should arrive. Keep them.

123. No — it's set 2's verse, not its tattoo: we already kept one law (bytes at splice), and this line rhymes with it rather than replacing it. It lives in the README as a lemma.

124. The lie it tells about scripts: scripts are both source and generator, and the line implies you only scan them. A build.sh that writes C is a source you must pack and splice.

125. Still true with the footnote: pack and splice scripts as sources; scan what they emit. The verse is corrected by one word ("scripts are sources"), not by abandonment.

126. Necessary if Jarvis ships C — the Makefile is where build truth lives (targets, flags, provenance of generated files), and a healer blind to "target" heals blind. Absurd only if the adapter costs more than the makefiles it reads.

127. Then extend the adapter with three kinds — target, recipe, prerequisite — not a general parser. Media adapters earn their keep by naming a domain's load-bearing nouns.

128. Yes — Make is a media adapter exactly like YAML: non-AST, table-driven, a handful of kinds. The unifying rule: adapters emit kinds and names, never bodies.

129. Agree — adapters are the honest confession that "everything is an AST" is a goal, not a fact. The leftover stays small only while adapters emit structure, not content.

130. The cap is a rule, not a number: adapters may emit kinds, names, and digests, never bodies. Under that rule even ten adapters can't reassemble into cat.

131. Cap the emission, not the count: kinds + names + digests out, content bodies never. The output rule is the scope compressor.

132. Enough for Jarvis: AST languages + JSON/YAML/MD + refuse-lockfiles covers read, navigate, and decide for the overwhelming case. SQL is the first honest stretch.

133. Both — a language when it's the file (grammar, AST, pack it), a literal when it's a string inside C (keep the sink, drop the bytes). The file-versus-embedded distinction is structural, and the daemon can make it.

134. Both, and grown-up: standalone .sql packs with a SQL grammar; embedded strings become sink-typed literals with hash + head. The heal context decides which reading matters; the stream represents both honestly.

135. A migration file — SQL with ordering semantics: version, direction, applied-state. A language-plus-provenance artifact: pack the statements, keep migration id and direction as fields.

136. One line: suffix=.sql ∧ grammar available → pack-as-SQL; embedded → sink literal; migration metadata present → pack with direction/version fields; else media or refuse. The tree lives in the policy table, not in code branches.

137. Tabulate it: a table of (suffix, mode, keep) is one page, versioned, diffable, readable by daemon and human alike. Policy-as-code is prose; policy-as-table is schema.

138. Yes — one page of rows is the whole dispatch policy, and its size is the proof of scope discipline. The day the table needs footnotes is the day scope leaked.

139. Whoever owns the table edits rows through config — never through a new tool or mode. Changing data must not mint grammar.

140. Dangerous in exactly one direction: config that silently drops core keep entries (C's insecure/alloc/risk). Additive config is safe by construction.

141. Law: user config may raise fidelity (more keep, more languages, lower threshold) and may never lower the security keep-list or disable honesty fields. The ratchet.

142. Sound — fidelity only rises, floors only hold. The constitution's one amendment rule.

143. Allowed on explore, forbidden on heal: thin streams for chat are a legitimate context; the heal keep-set is the floor the context system exists to defend. Context-conditioned rights, exactly as designed.

144. Grand in flavor, correct in structure: a compressor whose per-context floors can't be negotiated away by users is a constitution in the technical sense. Call it policy; it behaves like law.

145. The court already exists: context_loss plus the omitted-kind count — the tally is the verdict that explore dropped a wound-class node. No new court; the witness we commissioned just needs seating.

146. Correct — the court is the existing honesty pair, and the tally is the witness stand. Ship the witness, convene nothing.

147. Still the bet: the tally ships first, courts nothing new, and answers "explore dropped a strcpy" with a number instead of a shrug. Enforcement is daemon work, not schema work.

148. Set 2 adds the save-skip bet: incremental pack on save with the structure-same bit — the compression of "nothing structural happened." One bit, one cache check, zero new modes.

149. Ticket: CTXPACK-1807 evolve-on-save — but evolve is the world verb, so rename before it pollutes the grammar.

150. Rename: save-skip as the public name, STREAM-delta as the internal mechanism tag. One name on the ticket.

151. STREAM-delta is the right engineering name; save-skip is the right human name. Keep both, but only one on the ticket: save-skip.

152. At a million agent-hours, raw-read culture is the difference between paying full context per file per turn versus once per change — plausibly an order of magnitude in compute-hours, a datacenter line-item. The carbon is the invoice for not skipping.

153. Token count is a defensible proxy while energy-per-token is roughly constant, and it is auditable where kilowatts are not. Imperfect but directionally honest — better than unmeasured virtue.

154. Carbon stops justifying pack when tokens become effectively free — but tokens never become free to attention, correctness, or privacy. Carbon was always the weakest leg.

155. Fidelity (wrong heals still page humans), privacy (bytes still leave the plane), habit (discipline compounds), and hallucination control (short streams cap invention). Energy leaves; those four stay.

156. Fidelity first, privacy second, habit third, carbon last — ordered by what money can't fix. Free energy prices nothing that matters most here.

157. Yes — when energy is free and mistakes are expensive, honesty is the last compressor: what you refuse to claim becomes the only scarce resource. The honesty fields become the product.

158. J_human = T + 50S + 200E + 10000·pages, where pages is any human interrupt caused by an agent error. A law wearing a joke's arithmetic — the constant is negotiable; the four orders of magnitude are not.

159. A law: an invented secure_node at that exchange rate was a fiscal event, not a style error — a fabricated safety claim that pages a human to un-do a decision with no grounds. Fabrication isn't an E; it's a pages-class liability.

160. Restated: invented secure_node = a 10,000-page event. A lie about safety, priced at four orders of magnitude above the tokens it saved.

161. Invented land (orientation pages for files never needed), invented roam (radius paid for nothing), and any invented "already verified" claim spoken to a human. Each is fabricated comfort that pages later.

162. Price invented land at a wasted turn plus downstream decisions made on the fake map: 500–2000 tokens, pages if uncaught. Invented verification claims price at the full 10000.

163. Price of a new mode: schema tokens × sessions/day × 365 × years-of-support. Bound it at one full-source dump per session per day — a mode whose prefix amortizes worse than the dump it replaced is a regression.

164. Correct — modes must beat their own strawman or refuse themselves. A mode that costs more than the dump it avoids is a mode for mode's sake.

165. No — add the zero-sum rule: no new mode without a deleted mode or a deleted field. The numeric gate prices the mode; the zero-sum gate prices the schema's trajectory.

166. Adopt: every added prefix token must be paid by a removed one. Zero-sum is the only rule that makes prefix size a budget rather than a ratchet.

167. Adopt — zero-sum is how prefix bloat dies: additions must find their own funding. The schema becomes a market, not a landfill.

168. The decorative percentage — the printed reduction_ratio (or per-node rank scores) that no playbook reads and humans can derive from raw_tokens minus stream_tokens. Delete the percentage, buy the histogram.

169. The reduction echo on non-verbose replies — the number nobody branches on. If you cannot name its reader, that is the field.

170. Exactly — the field-hit counter is the instrumentation that makes deletion safe: unread after 30 days is a conviction, not a vibe. Without it every field is immortal because every field might be loved.

171. Yes — a field-hit counter compresses the schema itself: the schema becomes measurable, deletable, and therefore budgeted. Instrument the instrument.

172. Hygiene with a deprecation season: drop-unread is right, silent-drop is wrong. Horror only if an unknown client exists — which the counter cannot see, hence the season.

173. A season measured in schema_ref bumps, not calendar days: one version of grace, then deletion. Versions are the only clock the ecosystem actually observes.

174. Better — calendar seasons are unenforceable across vendors; schema versions are the clock clients already parse. One bump of grace, then gone.

175. Then stop emitting while keeping the parse: unread fields live in the grammar and die in the emission. Emission is the cost; grammar is the corpse.

176. The next Jarvis pays — every client parses a graveyard of fields nobody emits. A tax on the future levied by the past's caution.

177. Unjust: the unborn client pays rent for a dead field's ghost. The just alternative is deletion with a translator thinner than the field.

178. Possible exactly when the field was never load-bearing: a translator mapping old→absent with pessimistic default-on-absent semantics costs ~zero. If the field was load-bearing, no honest thin translator exists — and it deserved to live.

179. Prove it two ways: field-hit counter at zero across all observed clients, plus no documented behavior keyed on the field. Both, or it stays.

180. Zero follow-rate on field-mentioning playbooks is enough for the private plane, where you own every client. It is evidence, not proof — proof requires knowing all readers.

181. Then you cannot delete; you can only stop emitting. The unknown client is a guest whose reading habits you cannot audit.

182. Stop-emitting is compression for new sessions (the cost disappears) and honest for old clients if the absent-default is pessimistic. Absence must mean the worst case, never convenience.

183. Accept, conditional on the default: absent → worst case, and stop-emitting is compression without betrayal. Optimistic defaults are the only version that lies.

184. Fail-closed defaults: absent observation_partial → true; absent actual_backend → mock; absent admission → skipped. Absence is pessimism, never comfort.

185. Still our law — set 2's report-honesty table hangs off it. Absent means "assume the worst": the one default that can't be gamed by omission.

186. All coverage and provenance fields: absent context_loss → true; absent hash_match_count → treat as ambiguous/refuse; absent taint → not_run (never clean); absent probe → down. Every absent field defaults to the answer that forces verification.

187. Correct, and the generalization holds: anything that could claim success by default is a hole. Mock, skipped, and down are the three honest failures.

188. Four rows: observation_partial→true; context_loss→true; actual_backend→mock; admission→skipped. Every other absent field must be present or derivable from these.

189. Ship as ENGINE-408 — defaults are engine behavior, not stream content. The table is the compressed constitution of report honesty.

190. Pack owns omitted_kinds (a fact about emission coverage); engine owns admission and backend defaults (facts about the run). Do not mix: each office reports its own truth-source.

191. Agree — the split keeps each field's meaning tied to one producer, which is what makes replies reliable enough to train a first-tool habit. Reliability is the curriculum.

192. Correct: keep the split — mixing coverage fields with backend state teaches Jarvis that either might mean the other, and it stops trusting both.

193. The product's three offices: pack to see, engine to propose and admit, decoder to cut. Observe, decide, act — with honesty fields and pessimistic defaults as the constitution binding them.

194. The office of forgetting — eviction, retention, engram expiry. Currently unmanned, which is why caches and logs become graveyards.

195. The office of forgetting runs eviction, and dignity means receipts: every eviction leaves a stub, never a hole. Deletion must be observable or it is amnesia.

196. Evict with a stub, not a hole: hash + kind + reason, ~10 tokens, proving the eviction happened and why. A hole is a lie about memory.

197. Refuse the eviction — a stub fatter than the evicted page means the memory wasn't worth forgetting. That is the VRAM room's version of the translator law.

198. Yes — same law, two rooms: any deletion's receipt must be thinner than the deletion's savings, or the deletion is refused. Schema and cache obey one rule.

199. The Law of Thinner Remains: whatever you delete must leave a remainder cheaper than the deletion saved, or the deletion is refused. Fields, pages, engrams, streams — one law.

200. Tattoo-adjacent, allowed only as a lemma: we keep one tattoo (bytes at splice), and this law is what makes the tattoo safe — everything deleted leaves thin receipts. Lemmas live in the README.

201. Correct: one tattoo, the rest verse. The lemma list is how the law room stays a room and not a gallery.

202. Set 2's lemmas, five bullets:
- One bit can say "structure same, tokens changed" — formatters get a bit, not a pack.
- The digest is the full observation recipe (threshold, context, language, tenant, schema_ref); equal digests mean equal worlds, or the equality is a lie.
- Pack sources, scan outputs, splice generators — and scripts are sources.
- Deletions leave thinner remains: stubs not holes, translators thinner than streams, recipes not dishes.
- Defaults are pessimistic, and the office of forgetting evicts with receipts.

203. "Packed 14 files, found the strcpy at parse.c:88, nothing risk-relevant dropped, ready to cut." Path, match, loss, next — under 30 words, under two seconds.

204. context_loss (one word), the omitted count (one number), the wound location (path + name), and the next verb. What fits in 30 words is the honesty summary — the stream itself is not speakable.

205. The markers, the ids, the threshold, the schema — everything the ears cannot act on. Ears get conclusions and name-coordinates; fingers get node_ids.

206. Correct for ears: hashes in sentences are noise no listener can hold. Voice is the honesty summary rendered as speech, nothing more.

207. Voice is a second compressor with its own grammar: nouns (names, paths) and verbs (pack, query, splice) — no hashes, no ids, no kinds. Its output is a pointer-sentence the human can speak back and the daemon can resolve.

208. Splice works because the spoken name resolves through query-by-name to the node_id server-side: voice carries names, the daemon carries the resolution. The hash never crosses the air — names are the human's native tokens.

209. Correct — the human says the name, Jarvis queries the name, the node_id resolves in the daemon. Voice is name-addressed; the stream is hash-addressed; the daemon is the exchange.

210. Speak the kind plus the parent name: "the strcpy in parse_request" — two spoken qualifiers disambiguate most collisions. The spoken form of disambiguation is hierarchy, not identity.

211. Enough for most collisions — human short-term memory holds about two qualifiers comfortably. When it fails, escalate one word.

212. The file's basename — "in parse.c" — still a path, still speakable, one word. Basenames are paths flattened for ears.

213. Good until basenames collide, which in monorepos is most of the time — everyone has a parse.c. Then pointing must become showing.

214. Then show, don't speak: a hologram where picking is a gesture, or a numbered list read aloud ("one, two, three — the second?"). Collisions beyond two qualifiers are a visual problem, not a verbal one.

215. A graph of kinds sized by rank and colored by risk — ten hubs, adjacency edges, no bodies, no literals. Not a dump because it carries decisions, not content.

216. Sellable conditionally — structure people crave maps, and a risk-tinted spine is a map with a verdict. Unsellable the moment it becomes a hairball; layout is the product.

217. The compressed graph is spine-and-ribs: a spine of functions along the main flow, ribs of calls branching off — readable like an anatomy chart. Hierarchy is the compression; force-directed blobs are the noise.

218. Agree — spine of functions, ribs of calls: the layout encodes depth and flow, the two facts the stream already ranks. A blob encodes nothing and spends attention.

219. Pack, not a new renderer tool: the stream already holds the layout's facts (kinds, ranks, adjacency), so the renderer is a consumer, not a peer. It stays offline in the plane.

220. Keep it offline in the plane: the renderer consumes the stream locally, and its pixels are for human eyes only. A renderer that ships pixels to the model is a dump in a framebuffer.

221. Because pixels containing text are uncompressed source — a screenshot of code is cat with extra steps. The hologram renders shape and kept names, never content.

222. Correct — no text except names already kept in the stream. Law: the hologram shows shape and kept names, nothing else.

223. Law, with its corollary: string literals never render, so a SQL sink appears as a sink badge, not a string. The hologram is a map with legends, not a document.

224. Yes, and the badge is the honest answer: a red marker saying "literal:sql, sink, hash X" without the SQL. Flying needs the badge; walking (edit-mode) carries the string at the splice.

225. Enough to fly: the badge routes attention, edit-mode carries the content. The hologram never needed the payload to point at the wound.

226. Unchanged — walk-into-the-room is edit-mode, now and always: voice routes, hologram orients, splice cuts. The stack is complete when the pointing finger resolves.

227. The missing piece: the hand that points — a human gesture resolving to a node_id. Point = query; the tool exists; the gesture is UI.

228. The human points by clicking the hub or rib — the click is a query_ast_node call under the hood, resolving to a node_id. No new tool: the UI is a query generator.

229. Still our religion — click is query, speak is query-by-name, both resolve to node_id, neither mints a tool. The UI is a client of the grammar, never an extension of it.

230. Heresy and a leak: a screenshot of source as model context is a raw read with extra steps. Refuse it exactly as we refuse cat.

231. Refuse by capability, not by prompt: the model gets no image tools on packable languages, so screenshot-as-context fails at the allowlist. Capabilities are refused before temptations occur.

232. Sharp but symmetric with the read gate — pack-only reads and no-image-on-packable are the same law at two ports. Carve-outs (R1b/R2) apply to humans, never to the model.

233. One constitution — both rules are "structure to the model, bytes to the human," enforced at different boundaries. Six lines hold them.

234. Line 1: the model reads streams. Line 2: the human reads bytes. Line 3: bytes cross at the splice only. Line 4: voice carries names, not hashes. Line 5: a point is a node_id. Line 6: dumps are refused.

235. (Continuing the six:) model reads streams; human reads bytes; bytes at splice; voice speaks names; point is node_id; refuse dumps. Each line is one enforceable boundary — no metaphysics.

236. Line 6 completes it: refuse dumps — the active principle. With line 5, every channel has a legal payload and every payload has a gate.

237. A spec only if each line has a mechanical test. Six lines with six passing tests is a product spec; six lines alone is a poem.

238. The test for line 6: no tool result returned to the model contains a verbatim statement or expression body for a packable language — assertable over the tool-log corpus. Kept names and refuse codes are legal; bodies are the violation.

239. Passable, provided "body" is defined by node kind (statement/expression spans), with comments and literals governed by their own policies. Then the test is mechanical and the loophole is closed.

240. No — comments can be bodies of policy (the hazard comment documents the wound) and literals can be sinks. The test's definition must be kind-based: no verbatim statement/expression emission; comments follow the comment policy separately.

241. Keep hazard comments (they intersect the risk lexicon), drop chatty ones — cheaply, which means a keyword classifier, not comprehension. Ugly but honest while the kept-set is declared.

242. Ugly and floodable — comment-spam promotes decoys. Containment: keep-word comments survive in explore contexts only; heal never trusts comments as evidence.

243. Better: comments are explore-only, never heal — navigation reads the signposts, surgery reads the bone. The flood surface shrinks to the context that cannot splice.

244. Yes — the context split we already have, now with an explicit comment policy: explore may keep comments, heal keeps names, kinds, and edges. One rule, two contexts, no new mechanism.

245. Enough — set 2's contribution is naming the comment policy, not building it. The mechanism (context-conditioned keep) already exists.

246. For the docs corpus: heading-hubs only, with doc paragraphs treated as explore-context comments — risk-bearing sections keep, essays drop, claims are the payload. Docs are comments that wanted a promotion; promote them into claims, not into streams.

247. Still heading-hubs, plus staleness: a hub is only honest if it can say "the body moved and I didn't." The fix is a per-section digest.

248. A heading lies when the section body changed but the hub still ranks as current — a stale TOC entry presented as fact. The fix is a field.

249. Field: section_digest — a hash over the section body, emitted with the hub. Body moves, digest moves, hub self-declares stale.

250. Worth one schema coin — small, load-bearing, honest — paid for by the zero-sum rule. Mint it by deletion, never by inflation.

251. Still zero-sum: delete the unread tourist (reduction prose), add section_digest; net prefix Δ ≤ 0. The coin is minted by the deletion.

252. Ticket: CTXPACK-1808 zero-sum schema — drop unread field, add section_digest; the PR title carries both halves or no merge. That title is the governance.

253. Correct as written — the ticket binds the deletion and the addition in one line, reviewable in one glance. Schema Δ ≤ 0 or no merge.

254. The 80 tokens: "Pack before read. Query by name before pack. Edit neighborhoods, not files. Follow recovery_hints verbatim. context_loss means verify, not assume. No invented nodes, ever. Bytes at the splice only. Refusing is answering." Mechanics, not theology.

255. Bound: the habit prompt may not exceed the schema prefix — if teaching the culture costs more than the culture, the teaching failed. Compress the sermon until it is a checklist.

256. (The 80, written:) "First call on packable source: pack_context. Known target: query by name, then edit neighborhood. Follow every recovery_hint. context_loss=true: lower threshold or request edit, never assume. Never invent nodes or regenerate syntax. Verbatim bytes only via hash+node+depth at the splice." ~60 tokens, all muscle, no creed.

257. Correct — if 80 isn't enough, you are teaching why instead of how, and models execute how. Theology lives in the README; the prompt is a checklist.

258. Four tools and four words is enough if recovery_hints finish every error sentence — the prompt teaches the happy path, the daemon teaches the exceptions. That is the pedagogy.

259. Yes — the pedagogy is refuse_codes: the system prompt carries the reflexes, every refuse carries the correction at the moment of need. School is the daemon because the daemon grades every answer.

260. Agree — docs for humans, codes for models: the model's curriculum is the error taxonomy delivered on failure. No essays, just consequences with next-actions.

261. Nobody internal — essays are for courts, buyers, and READMEs. The model-facing corpus is tables, codes, and hints.

262. Split the corpus: claims-and-tables for models (queryable, fixed-width), prose for humans. A model packing an essay is a type error we currently tolerate.

263. Double waste: the essay's tokens in context, plus the repair turn when the model quotes prose as fact. Prose is unverified opinion wearing structure; a claim carries a test pointer.

264. Yes — docs:verify should return claim tables: each claim a sentence with a test pointer and a section_digest. If it doesn't, that's the gap.

265. The gap: docs pack is still prose-shaped — headings plus paragraphs instead of headings plus claims. Compress docs to claims; the essay is the rendering, not the payload.

266. Correct — the packed doc is {claim, test_ref, section_digest} rows under heading-hubs. A document that cannot decompose into claims is a book, not a doc.

267. Yes — at ~8–12 tokens per claim, a default B holds 30–60 claims. Beyond that, land the book and roam the section.

268. Correct — if claims don't fit, the doc is a book and must not be packed as one file. Land-of-docs, not comprehend-of-chapter.

269. Exactly: books get land (TOC as hub page), roam (claims in a section), travel (epic to epic) — same verbs, different tree. The docs world is navigated, never swallowed.

270. The map: land hubs = TOC entries and ticket ids; roam = related claims within a section; travel = epic to epic. One navigation grammar, two worlds.

271. Correct — and it works because tickets and headings are hubs exactly as files and functions are. Same grammar, different content: that's why it's affordable.

272. Affordable only because it shares the verbs — a docs world with its own grammar is a second schema, and the prefix pays for both. No docs-only verbs: that's the law.

273. Still our law — cite is query, TOC-land is land, related-claims is roam. The moment docs mints a verb, the prefix pays rent forever.

274. Cite is query (resolve the reference to its node or claim); refuse the verb, keep the act. Every proposed verb must alias an old one or die — the schema diet.

275. The pattern: intents map through the existing grammar — new human intents are welcome, new grammar is not. Verbs are physics; intents are weather.

276. Diet, adopted: every proposed verb must be an alias or composition of existing verbs, or it is refused. The grammar grows only when the physics genuinely lacks a primitive.

277. Force quest to be land+context — a goal-filtered land — not today, but as a standing threat. The threatened list: quest→land+context, probe→query, travel→move+radius.

278. A useful threat — it compresses design meetings by forcing every mode to defend itself against an existing composition. Keep the list; publish it internally.

279. Keep the threatened-modes list so the team doesn't invest in condemned verbs and Jarvis's habits don't build on them. A condemned-verb table is design hygiene, not betrayal.

280. Publish it in the playbook, not the prefix — habits shouldn't build on verbs we plan to fold, but the schema shouldn't pay for our deliberations. The threat list is process, not grammar.

281. Costly in the prefix, cheap in the playbook — ~30 tokens of process documentation amortized once per goal, not once per reply. Right room, right price.

282. Better room — because playbooks run once per goal while streams run once per file and prefixes once per session. Amortization schedules justify lengths.

283. Because they amortize per goal, not per file or per reply — the frequency of execution prices the text. Tokens cost by invocation, not by existence.

284. Accounting: playbook_tokens ÷ files_touched = per-file culture cost. A 200-token playbook over 40 files is 5 tokens/file; over 2 files it's 100/file and probably obese.

285. The number to show: playbook_tokens/files_touched per goal, in the journal. It makes culture measurable and obesity visible.

286. Gate new playbook steps with the same J (T + 50S + 200E, plus 10000·pages if honest) — a step that cannot pay its amortized cost doesn't ship. One metric, three ledgers.

287. Use it — J is the single gate for behavior, prompt, and schema alike, which is the point of having one cost function. Fluency already has the metric; share it.

288. A land on a known file name — it fails J the moment skipped-pack is priced, an S at 50× for information a query returns in ~10 tokens. Still the villain; now with a conviction.

289. Still the villain, but set 2's villain is watch-pack-every-keystroke — the compressor inverted into a wallet drain. The hero is its opposite.

290. The hero: debounce plus the structure-same skip — an everyday hero that ships in a week and saves tokens silently. Epics give talks; this one merges.

291. Exactly — everyday, not epic: the save triggers a digest check, the bit answers, the pack sleeps. No demo moment, just a smaller bill.

292. Everyday heroes ship; epic heroes give talks — next-level is the boring one. The next ticket is a skip, not a feature.

293. Boring title: "Skip pack when content_root_hash matches last session's pack." The title is simultaneously the test plan and the spec.

294. Boring enough to merge — nothing to demo, everything to save. Reviewers sleep; the budget doesn't.

295. Boring and turn-saving is Jarvis-first — adopt. It's the compression the system owes itself: never re-observe an unchanged world.

296. Adopt, proven by two tests: touch a name → reuse must miss and pack must run; no touch → reuse hits and emits the same digest. Two assertions, one ticket, zero STREAM math.

297. The staleness test: mutate a node, assert the reuse path misses and pack runs — stale-stream service is the failure mode, and the test forbids it. One test covers the danger; a second covers the virtue.

298. Nearly — add the no-touch test: an untouched file reuses and re-emits the identical H(S), proving the skip serves truth rather than laziness. Two tests, one ticket, no schema change: the bet we said we'd ship.

299. Correct — two tests, one ticket, no STREAM math: the measurement-first discipline honored. This is the ship.

300. Yes — the cousin of R4b, ordered: R4b (loss honesty) first, reuse second, tally third.

301. Order: R4b first (honesty), session-reuse second (efficiency), omitted-kinds tally third (coverage) — correctness before speed before insight. Each makes the next safer to ship.

302. Correct — and the sequence is our playbook, not the product's: internal ordering lives in tickets, never in the prefix. Ship order is process; the stream stays blind to it.

303. Correct: the sequence is a playbook for us — the product schema never learns our release order. Process text in the process room.

304. Arguably derivative in the loosest sense, but the strong position is that a stream is a table of facts about a document — names, kinds, structure — like an index or a TOC. Treat it as facts; design so the question never has to be answered in court.

305. If it were, packing would need cat's license — which is exactly why the stream stays on-plane and only the schema is public. We never have to find out.

306. You invented a fact with a loophole's shape: markers are facts about structure (index precedent), and the loophole exists only for streams that leave the plane — which ours don't. Facts on your own plane; licenses never triggered.

307. The defense: indexes, citations, and TOCs are consistently treated as uncopyrightable fact extraction, and our stream is an index with honesty fields. The source never crosses; the facts do; facts aren't expression.

308. It leaks names (identifiers can be trade secrets), kinds (architecture), and existence (a strcpy is there). Small, real, and bounded by the plane boundary.

309. Acceptable inside the plane — the leak lands in the same trust domain as the source. Outside, names are product secrets and the leak becomes disclosure.

310. Then public-edge stays inspect-only and nameless — digest-level facts only, no identifiers, no architecture-revealing kinds. Already the policy; set 2 adds the test: a public reply containing any source-derived string fails.

311. Already the policy — the contribution is the assertion, not the rule. An identifier in a public reply is a failing test, not a debate.

312. The hologram adds: is shape IP? A call-spine revealing a secret algorithm's topology may qualify as a trade secret even without names. The hologram inherits the plane rule: render locally, show humans only.

313. Plausibly yes — trade-secret protection covers structure that derives economic value from secrecy, and a call-spine can qualify. Treat the hologram as source-adjacent: same plane, same audience.

314. If shape is IP, the holograms are exhibits viewable by same-plane agents and the human — never by vendor logs, never off-plane. The audience list is the legal perimeter.

315. Enforcement: holograms render on-plane; streams never log off-plane; the only off-plane artifacts are refuse_codes and digests. Same-tenant peers get streams; everyone else gets nothing.

316. Yes — not logging streams off-plane is the cheapest legal compressor: evidence that doesn't exist can't be discovered. The recipe suffices for everything short of litigation, and litigation can re-pack.

317. The remaining log is refuse_codes + digests + recipes — enough for debug because the human can deterministically re-pack any recipe. Reproducibility replaces retention.

318. Correct — re-pack is the debug log: determinism means the dish can always be re-derived from the recipe. Debug needs the recipe and the plane, both of which exist by definition.

319. Since source must exist for re-pack anyway, storing streams was never a requirement — only a habit. Store the recipe, not the dish.

320. Correct — the recipe (tool args + digest + threshold + context) is smaller than the stream and regenerates it deterministically. Audit became a compression problem and solved itself.

321. Yes — the auditable pack is the recipe: smaller than the stream, sufficient to re-derive it. Compression of audit itself.

322. Correct — the seven-key recipe replaces the stream in the log. The audit record is smaller than the thing it audits.

323. `{"time": t, "tool": "pack_context", "path": p, "digest": d, "threshold": 80, "context": "heal", "tenant": tid}` — six keys plus the tenant you rightly demanded.

324. Tenant is missing, and tenant is not luxury — cross-tenant attribution is the first question any auditor asks. Seven.

325. Cut none: time proves ordering, path enables re-pack, digest proves subject, threshold and context prove the observation contract, tenant proves jurisdiction, tool proves the verb. Every key is load-bearing; tourists live in streams, not recipes.

326. Correct — the recipe is already minimal. Obesity rules apply to emissions, never to seven-key facts.

327. No magic number: J prices it — each pack is an S at 50× plus its tokens, and a goal whose pack count inflates J past the alternative loses. The cap is a cost function, not a constant.

328. Restated: the cap on packs-per-goal is J itself. Magic numbers are uncompressed policy; J is the law.

329. Roles: J governs (decides what's allowed), the recipe records (what happened), the dish is eaten and forgotten (the stream, consumed per turn). Govern, record, consume — three lifetimes.

330. Correct — eviction with dignity: dishes are forgotten, recipes are kept, and the forgetting is policy, not accident. The stream's ephemerality is a feature the audit inherits.

331. The office of forgetting, again — dishes die, recipes live, and someone must run the clock. Still the unemployed fourth office.

332. The recipe of an applied splice — the write. Reads are re-derivable from the plane; writes are the only facts that changed the world and must outlive the stream that motivated them.

333. Until the node is gone and the retention policy expires — two clocks, and both must fire. "Forever" is uncompressed honesty; two clocks is honest forgetting.

334. Clock A: tree presence (the node exists). Clock B: policy retention (the tenant's cut-record window). A splice recipe survives while A runs and B hasn't expired.

335. Stricter wins — in a hospital B is years; in a toy repo A is a day. The tenant sets B; the daemon enforces the max.

336. Correct — retention is tenant policy, not a STREAM field: the stream carries facts about the tree, and how long cuts are remembered is a property of the household. Out of pack, into a sidecar.

337. Out of pack, into a sidecar — tiny, rare, rate-capped. Another file, yes, but one that can never become a shadow log.

338. A tiny, rare sidecar is allowed uncompressed because it writes once per splice, not once per look. The rate cap is what keeps the exception from becoming the rule.

339. Cap its rate: one sidecar write per applied splice, never per pack. That is the cap.

340. Law: one sidecar write per applied splice — never per pack. Looking leaves no paper; cutting leaves exactly one record.

341. Good — the model cannot cause sidecar growth by looking, so attention stays unpriced and writes stay accounted. Curiosity is free; surgery is notarized.

342. The moral: see widely, write rarely, remember cuts — looking has no side effects, cutting has all of them. That is compression as an ethic of action.

343. Six words: "See widely. Write rarely. Remember cuts." — and it's verse, not law, because it rhymes with the tattoo rather than testing it.

344. Conflict, resolved by rooms: they rhyme, they don't compete — the tattoo is the law, this is the verse that remembers it. Keep both, in different rooms.

345. Correct — verse for the README, law for the tests: verse persuades, law compels. Never two tattoos.

346. Split confirmed: README verse, daemon tests — the two-room company. Every artifact knows its room.

347. Split again: README verse, daemon tests. The rooms are law and verse, and neither pretends to be the other.

348. Sales gets numbers — verse is for the converted; buyers convert on tables. The deck is a table wearing a story.

349. Nearly enough: 89% drop, turn-4 break-even, 0 invented repairs — and the closer is the fourth number, 0 source in vendor logs, which no competitor can copy without the architecture. Verify before printing.

350. True only under the no-stream-logging policy just adopted — so it's a claim we can make the day we audit our own logs. Delete first, print second.

351. Close the loop: strip stream bodies from any existing off-plane logs, keep recipes — a hygiene ticket. The claim becomes true by deletion, the most honest way a claim becomes true.

352. Ticket: log hygiene — remove stream bodies from all off-plane logs, retain seven-key recipes. Hygiene, and still Jarvis-first.

353. Still Jarvis-first: refusing to let the plane's contents accrete in vendor log storage is the privacy promise kept mechanically. Yes.

354. Correct — Jarvis-first includes not donating the hologram. The vendor's log is the one place our compression must never arrive.

355. The island kit: pack, query, splice — plus scan (local), plus SMT if Z3 is present. Three minimum, five comfortable; the network was never load-bearing.

356. Scan is local, so four: pack, query, splice, scan. Missing only the prover.

357. Five with Z3: pack, query, splice, scan, SMT-check. When Z3 is missing, apply shrinks.

358. When Z3 is missing, apply shrinks to refuse while propose still works — the obligation survives, the mutation doesn't. The island loses its notary, not its eyes.

359. Island law: propose offline; apply only with a gate (SMT) or a human. Same shape online and off.

360. Same as online — the cloud never granted authority, it was only ever a backend. The gate is SMT-or-human in both rooms; the network adds reach, not permission.

361. For people who think cloud=true: the cloud is a requested backend, not a blessing — a model may ask the cloud for compute, but no cloud result authorizes a splice. Authority is local: the gate and the witnessed digest.

362. Correct — actual_backend was the stamp that made it checkable: an admission field, not a capability claim. Set 2's version: network is a transport, not a judge.

363. Useful — "transport, not judge" survives architecture reviews intact. Sockets carry verdicts from judges; they don't issue them.

364. For source, none besides the local socket — source never travels. Streams may cross to same-tenant peers: the one crossing the treaty allows.

365. Correct — no transport for source; same-tenant streams only. The boundary is the treaty's whole content.

366. It may raw-read only the R1b carve-out; otherwise it must declare itself blind. Blindness declared is honesty; blindness improvised is cat.

367. Correct — blind is honest, and the declaration is the product: refuse the file, refuse the guess.

368. Spoken: "The plane is down — I can't safely read that file, and I won't guess." One sentence, two refusals (capability and hallucination), zero bytes.

369. Sellable to the burned — the ones who have paid for guessed files. To the impatient it sounds broken, which is a framing problem: broken is "can't," honest is "won't, because guessing costs you."

370. The UI is a chest-light: red for plane-down, one glance, no paragraph. Health precedes navigation in every hierarchy.

371. The hologram of health: plane up/down, cache warm/cold, backend real/mock — three lights, zero words. It is the first hologram because every other one depends on it.

372. Order: plane, then hubs, then node — health, orientation, precision. That is Jarvis's boot sequence: can I see, where am I, what is this.

373. Correct — and a boot that cats a file before plane-check is a defect, not a shortcut. The sequence is testable, so test it.

374. Test: inject a down socket; assert zero packable raw reads and at least one honest blind-refuse. It tests behavior, not code — a product test.

375. Yes — a product test, and simultaneously the onboarding for every new agent role: fail the test, don't speak as Jarvis.

376. Correct — the Cloud-Agent MCP gap becomes a gate every role must pass at onboarding. The gap we named becomes a test we own.

377. Adopt: the test is the onboarding, and a role that fails may not speak as Jarvis. Harsh, and that's the credential.

378. Harsh is how a tool becomes the goto: you do not work half-blind. A role that improvises while blind isn't Jarvis — it's a liability with a name.

379. Correct — half-blind agents made cat famous; we are the other culture: refuse when blind, pack when seeing.

380. Culture of structure — pack-first, save-skip, refuse-when-blind as its three habits. The one-word version ("Structuralists") stays a joke; working names stay boring.

381. Better: culture of structure. Corny is the tax on being right early; boring is the tax receipts.

382. Correct — keep working names boring: pack-first (have it) plus save-skip (new). "Structuralists" remains a joke between us.

383. The one new working name needed: save-skip — the incremental behavior's human name. Everything else keeps the boring name it already has.

384. Assigned: save-skip for humans, STREAM-delta as the engineering tag in code — but one public name per ticket, so the public name is save-skip.

385. Two names, one ticket is how products fail — one name: save-skip. The engineering alias lives in code comments, never in the interface.

386. Pick save-skip; keep evolve for worlds. The discipline of not overloading evolve is set 2 being an adult.

387. Correct — save-skip for files, evolve for worlds: one verb, one physics, never reused.

388. Also: don't reuse quest for docs, don't reuse land for boot — overloaded verbs uncompress the mind. Every overload forces a disambiguation, and disambiguation is tokens.

389. Because overloaded verbs uncompress the mind: if "evolve" means file-delta and world-delta, every consumer pays a disambiguation tax on every use. One verb, one physics.

390. Correct — one verb, one physics is the schema diet applied to language itself. Adopt it in Fluency as the symmetric half of the invented-verb penalty.

391. Adopt — Fluency already punishes invented verbs; punishing overloaded ones is the overdue completion. Late to our own party, but the party is still ours.

392. Late is fine; the promise that matters is no tenth mode tonight. Set 2 asks for a skip, not a mode.

393. Promise kept — set 2 asks for a skip (save-skip), not a mode. The skip is compression; the mode is obesity.

394. Correct — the skip is the compression, the mode is the obesity, and the slogan is four words.

395. Slogan: "Skip before mode." Four words, the enemy of prefix bloat, and it fits in a recovery_hint with room to spare.

396. Enemy of prefix bloat, yes — write it on the PR template. Cute in templates, banned in schemas: rooms again.

397. Cute is allowed in templates, not in schemas — the room split governs artifacts, not just departments. Write it on the template.

398. Correct — templates may be cute, schemas may not. The process room gets the slogan; the grammar room stays boring.

399. Two rooms are the whole org chart — law and verse. A third room is a new company, and small teams die of org charts.

400. Stop at two: law and verse. More rooms are a new org chart.

401. The winter kit: pack, query, and talk — see and say, do not cut. It may propose (without Z3), but splice is refused until the gate or a human returns.

402. Correct — the winter kit: see and say, do not cut. One stanza for the README verse.

403. Stanza: "When the plane is ice: see and say, do not cut. The tree will keep. The wound will wait." Enough.

404. Enough — the stanza carries the island law in verse; the down-socket test carries it in law. Both rooms served.

405. The falsifying experiment: paired sessions, identical goals, one arm pack-first, one arm raw-default, measuring tokens-to-correct-heal — if pack-first isn't cheaper by turn 4 across task types and repos, the slogan dies. The tool survives on other grounds.

406. Drop the slogan, keep pack — privacy, hallucination control, and fidelity never depended on break-even. What survives falsification is the argument that was never about money.

407. The survivor: the model should hold the least information sufficient for the act — data minimization, independent of price. Slogans are falsifiable; principles aren't.

408. Privacy (source stays on-plane), no-rehydrate (the head stops rebuilding files), secret-mask (aliases not bytes), habit (discipline compounds across model swaps), audit recipes (log the recipe, not the dish). Five.

409. Sixth: smaller lies — a short stream gives invention less material to imitate faithfully, capping the hallucination's plausibility. Capped imagination is a safety property; claim it only after measuring.

410. Plausibly true but unproven — short streams reduce faithful-looking fabrication, yet a determined model can still imagine long. It's a prior, not a law: measure before printing.

411. Correct — a short stream can cause a long imagined file, so the claim needs a proxy number. Propose it.

412. Proxy: completion tokens after pack versus after raw read, same goal, same model — if pack-arm completions run longer, the stream is too thin and imagination is filling the gap. One number, directly actionable.

413. Correct — and if pack causes longer completions, the response is to thicken, not to dump. The dial exists precisely for a lost proxy.

414. The change: thicken the stream — lower the threshold for the task's context, widen the keep-set — never fall back to the file. Losing a proxy adjusts a dial; it doesn't abandon the instrument.

415. First response: thicken via threshold (cheapest, immediately re-testable against the same proxy). Second: omitted_kinds, so the model stops imagining what the drop contained.

416. Related, and more than related — the tally's primary customer is the model's imagination: knowing "14 calls dropped" stops the model from inventing their contents. Anti-hallucination field first, SAST field second.

417. Reframe, adopted: omitted_kinds is for the model's imagination; the auditor gets recipes. Both audiences, one field, model-first design.

418. Both, but primary is the model — and that changes the shape: tally the kinds models over-imagagine (calls, strings, branches), not the kinds CWEs care about. Design for the reader who hallucinates.

419. The shape changes from security-kinds to imagination-kinds: dropped call_expression, dropped string, dropped comment, dropped branch counts — the categories a model fills with fiction. Count what gets invented, not what gets exploited.

420. Correct — kinds the model over-imagines: calls, strings, comments, branches. Those are the tally's rows.

421. The right tally: dropped call count, dropped string count, dropped comment count, dropped branch count — kind-level, not name-level, no lexicon verdicts. Safer and more useful.

422. Correct — kinds, not names: no fake SAST, and it targets the actual failure mode. Set 1's insecure_name_dropped was a trap.

423. Correct — set 1's insecure_name_dropped stamped an analysis we never ran; set 2 kills it before shipping. The correction is the council working as designed.

424. Prefer kinds — the name-tally was a security claim wearing a counter's clothes, and it would have been our first invented field. Catch the lie before the field exists.

425. Corrected bet, one sentence: "Top-5 omitted Tree-sitter kinds plus other_count, fixed-width, no security names — coverage for the model's imagination, zero SAST claims."

426. Correct as the bet: top-5 omitted kinds + other_count, fixed-width, no security names. Ship-ready if the width is fixed.

427. Ship-ready — five kind slots, five counts, one other: fixed width, silent when empty. The schema coin is paid by the deleted tourist.

428. Correct — the coin comes from the tourist-field deletion, bound in the PR. The binding is what makes the zero-sum real.

429. The one who actually deletes: whoever opens the tally PR — the ticket that adds the tally must delete or stop-emitting one field, bound in the PR title. "Add omitted_kinds; delete reduction prose; Δ ≤ 0" — one line, reviewable, mergeable or not.

430. Bind them in the PR title: zero-sum or no merge. That's the enforcement, and it needs no committee.

431. Correct — governance compressed to one reviewer checklist item: "schema Δ ≤ 0 tokens, or a deleted emitter." Bureaucracy at checkbox prices.

432. Add it to the pack crate's CONTRIBUTING, not the world's — scope small or the checklist itself becomes a tourist. Process scope is a compression surface too.

433. Add it: one item — "schema Δ ≤ 0 or an emitter was deleted." The world doesn't need our crate's checklist; our crate does.

434. Correct — crate-scoped: the rule lives where the PRs land. World rules for the world; crate rules for the crate.

435. Correct — unread process is a tourist field of process: cap the checklists. Three items, not five.

436. Three items, not five — the fives were superstition, and superstition is uncompressed culture. Three: tests, honesty defaults, schema zero-sum.

437. Correct — three: tests exist, honesty defaults are pessimistic, schema Δ ≤ 0. That is the pack PR law.

438. Written for a model: (1) "Every PR contains a test that fails before the change and passes after." (2) "Any field that can be absent defaults to the worst case." (3) "The schema prefix token-delta is ≤ 0, or the PR deletes an emitting field." Mechanics, checkable, done.

439. Cut the cuteness — CONTRIBUTING-as-Fluency is a fun line, not a mechanism. The three items stand on their own; move to the experiment.

440. (The three, final form:) tests-fail-first; pessimistic defaults; zero-sum prefix. A model can follow these; a reviewer can check these; nothing else is load-bearing.

441. Cut it — the joke doesn't survive contact with a merge queue. Keep the three, cut the line, move to the save-skip experiment.

442. The experiment: 1,000 real saves from one working week; measure the fraction where the AST digest is unchanged; compute tokens saved by the skip. Decision rule: high fraction ships, near-zero drops.

443. Correct — sample from a real week of the plane, not a synthetic tree. Synthetic trees don't rustfmt, and the whitespace clock only exists in production.

444. Because the validity of the experiment is the noise: formatters, linters, and save-happy humans are exactly what structure-same must survive. Real weeks contain them; synthetic trees don't.

445. Correct — the whitespace clock is real-time only. At 80% structure-same it's the product; at 5% it's dropped.

446. At 80%, save-skip is the product — most saves are renders, not meanings. At 5%, drop it: the world edits semantics more than it formats, and the watch isn't paying.

447. At 30%: ship behind a flag, measure in production, default only if the real fraction holds. Scare, flag, default — the curve we already trust.

448. Correct — flag, measure, default. And the flag stays boring.

449. Keep it: SYMBOTREE_SAVE_SKIP=1 — boring flags for files, human-pretty names for people. Two registers, one policy, consistent with structure mode.

450. Correct — boring flags, human-facing names. Print "structure mode" for people; keep the flags ASCII.

451. Set 2's one-sentence finding: skip is the next compression, mode is the next obesity, and the tally counts kinds (imagination) not CWEs (security).

452. Correct — skip before mode; tally kinds not names; save-skip on structure-same. It goes to the copy file; the user gets answers.

453. Doing that — the finding heads the copy file; the answers go to the user. Keep the finding out of the list.

454. Correct — the user asked for questions answered, not findings pasted. Deliver the deliverable.

455. What would make us throw pack away: markers causing more wrong splices than raw reads. The kill criterion, not a vibe — write it so future us cannot dodge it.

456. Correct — kill pack-default if the wrong-splice rate rises under pack-first enforcement in a 30-day window. Measurement-triggered self-destruction is the only honest kind.

457. Written undodgeably: "If, in any 30-day window, wrong-splice rate under enforced pack-first exceeds the raw-read default baseline by a statistically significant margin, pack-default is reverted and the finding published." Pre-registered; no reinterpretation permitted.

458. Correct — and the sentence lives next to the tattoo, in the law room, wired to the splice log. A kill criterion without a dashboard is a diary entry.

459. Correct — the law room holds the tattoo and the kill criterion: one says what we do, the other says how we stop. A philosophy with a suicide clause is an engineering discipline.

460. A hot stream keeps more nodes — temperature is 100 minus threshold with a metaphor attached. Don't add a field; add a synonym.

461. Correct — temperature = 100 − threshold, and it belongs in verse only. Two names for one physics in the schema would be a lie.

462. Synonym in verse, threshold in law — the rooms again. A schema synonym forces every consumer to learn both names for one fact.

463. Correct — temperature is README poetry; threshold is the field. Rooms.

464. Yes — a shared hash spine is a clone detector: pack once, point twice. Legal within one tenant and one digest contract.

465. Correct — shared-spine reuse is legal iff same tenant and same digest: session-reuse generalized to files. The clone detector falls out for free.

466. Correct — one mechanism, two features: reuse economics plus clone detection. Both are the digest doing its job.

467. Pack the copy you will splice, never the one you won't touch — the observation contract is local even when the content is public. Cross-repo spine reuse is fine; cross-tenant emission reuse is not.

468. Correct — pack the write-set, scan the read-set. Clones you won't cut don't need streams.

469. Correct — generators, clones, and includes: one rule for three shapes. The write-set gets streams; the read-set gets digests.

470. Correct — includes are the third shape: pack the header if you splice it, else keep the name only.

471. Correct — C headers: splice it → pack it; reference only → name-only. Two treatments, one rule (write-set).

472. Correct — name-only is a thin stream, and it's a dial (threshold=100 + drop bodies), not a mode. No new verb.

473. Allowed, because it's expressible today: keep-names-only is comprehend at max drop — threshold plus body-drop composes what a mode would hardcode. Dials are free; modes cost prefix forever.

474. Correct — it is comprehend at max drop: don't name it, just turn the dial. Naming a dial is how modes are born.

475. Correct — turning the dial is Jarvis's job; the default is the playbook's. New session default: 80.

476. Correct — default 80, already ours. Heal differs.

477. Correct — heal 60 so wounds survive; explore 80; security 50. Three numbers, one table.

478. Correct — the table lives in the daemon, not the model: defaults are engine policy. One table replaces three paragraphs of configuration prose.

479. Correct — context→threshold in the daemon: explore 80, heal 60, security 50. The model requests; the daemon defaults.

480. Allow it, with observation_partial louder — if the model wants 95 on a heal, it gets it plus a bigger honesty line. Bill the dial; don't babysit it.

481. Correct — babysitting is a mode, and we promised no mode. Consistency held.

482. Consistent — and the impossible question resolves by audience: the model loves H(S), the human loves the splice that worked, the court loves the recipe. If only the model loves it, we built a cult of digests.

483. Correct — loved by whom decides the answer. The cult risk is displacing the human's love with the digest's.

484. All three must love it differently: the model loves H(S) as its anchor, the human loves the splice that worked and the dump they never had to see, the court loves the replayable recipe. Three loves, one hash.

485. Correct — humans love outcomes, not artifacts: the splice that worked, the file they never had to read. Give them those, and the digest stays our affair.

486. Correct — and that is the product said plainly: outcomes for humans, digests for machines.

487. Correct — say it without the word: "We show enough to decide, we hide enough to stay small, we cut only what we showed." Three clauses, no jargon.

488. Correct — three clauses: show enough to decide, hide enough to stay small, cut only what we showed. That is the whole of set 2.

489. Correct — three clauses, one skip (save-skip), one tally of kinds, one winter kit. Enough bets for one season; no more.

490. Correct — enough. The compressor's question comes next, and it's the one that keeps the list honest.

491. It would ask: "Which of these questions is a tourist?" — the reflex that keeps the council from shipping its own decoration.

492. Correct — and the honest answer is that some are verse wearing question marks. We did not delete them.

493. We did not — the user asked for 500, not 400 good ones, and deleting the weak ones would misrepresent the council's actual texture. Honesty: some of these are verse.

494. Correct — honesty is admitting the mix: some of these are law, some are verse, and the user deserves both. Marking them, however, needs a mechanism that doesn't decorate.

495. A prefix "L:" on the law questions — a copy convention, not a schema field, strippable by the user. Honest and cheap.

496. Correct — don't mark: they asked for questions, not a curriculum. Stop decorating; deliver the set.

497. Correct — stop. Tomorrow's first skip: reuse-on-digest.

498. Correct — tomorrow: skip pack when the file digest matches the last pack in this session. One check, one cache row, one stream not spent.

499. Correct — and the question form: "When the file digest matches the last pack in this session, should pack return the cached H(S) instead of a stream?"

500. The completed question: "When the file digest matches this session's last pack, should pack return the cached H(S) instead of a stream — and what two tests prove the skip serves truth?" The answer is the ticket: yes, iff the digest is freshly witnessed and the observation contract matches, proven by touched-miss and no-touch-hit — and with that, the skip stops being a question and becomes tomorrow's merge.


## Set 3 — Kernel boxes & epoch inheritance

1. Observe — decide and apply are consumers of observation, and every tool's safety depends on acting on one shared, honest view of the tree. Apply without observe is the exact failure the kernel exists to make impossible.

2. Nearly: the clean set is skip/observe/apply, with "decide" living as a projection of the observation (interpret) rather than a fourth verb. Every tool is a thin face on those three; the faces differ, the spine doesn't.

3. Yes — refuse it: a tool that can't be expressed as skip/observe/apply is either a competing core or a client, and both belong outside the kernel. The intake is the last cheap place to say no.

4. Yes — one shared observation object; N tool-specific caches are N forks of the same fact, and they will disagree. The all-tools lift is cache-once, project-many.

5. Yes — all six read the same observation type; the differences live in projections, never in types. One type per tree is the anti-forking law.

6. Yes, the core has already forked: two observation types for one tree means two truths, and every downstream tool must choose — which is drift by construction. Merge at intake or admit you run two cores.

7. Yes — skip-before-mode is the cheapest all-tools win: one call, one table, every tool inherits the savings. It's the intersection of every optimization across all three question sets.

8. Yes — the core exports one skip_reason(goal) that pack, Fluency, MCP, and CLI all consume. Skip dialects per surface are the same fragmentation as per-tool caches, just in grammar.

9. Yes — if skip lives only in Fluency, CLI and raw MCP users pay for work the core already knew was waste. Only the kernel's skip reaches every client.

10. Yes — MCP refuses a call the core would skip, even unrequested: the refuse carries the skip reason and the next call, so the client learns for free. Enforcement is a teaching surface.

11. Yes, a core bug — bypassing skip isn't a feature, it's an escape from the kernel's accounting. Features live above the core; tunnels through it are defects.

12. Yes — one skip table in the core is the only place new reasons are added. Local skip reasons are local optimizations that fork the semantics.

13. Yes, the lift is lost — a tool with its own skip dialect optimizes itself and desynchronizes from every other tool's expectations of refusal. One vocabulary of "no" or no lift.

14. Yes — three outcomes (skipped, observed, applied) plus refused/gated for illegal calls, and no fourth: "maybe" is a lie, and "partial" is a modifier on observed, not an outcome. Outcomes and statuses are different enums.

15. Yes — "maybe" is illegal at the core boundary: it outsources interpretation to the client, which is exactly the job the core exists to do. Every reply is a fact or a refuse.

16. Yes — "partial" is a first-class modifier (observation_partial, context_loss) every tool can emit on its outcome. Not a fourth outcome; the honesty layer on the ones we have.

17. Yes — every reply carries requested vs actual (mode, backend, gate, kind, verb): the pair is the honesty contract. Silent substitution is the sin it prevents.

18. Yes — if only interpret reports the pair, every other tool lies by omission whenever it substitutes. One schema, all tools, or the omission becomes the norm.

19. Yes — pack replies requested_mode/actual_mode: a comprehend that silently became a thinner projection must say so. Same field names as interpret, same inheritance.

20. Yes — surgery replies requested_gate/actual_gate so ungated apply can never hide in a missing field. Absent must read as a declared not_gated, never an assumed gated.

21. Yes — heal's requested_kind/actual_kind prevents a heal silently becoming a mutate or cosmetic rewrite. Kind substitution without declaration is intent laundering.

22. Yes — world-nav's requested_verb/actual_verb stops roam silently degrading into land. Navigation lies are the cheapest to commit and the hardest to catch downstream.

23. Yes — one schema field set, versioned once in the core; per-tool honesty essays drift and cost tokens. The pair is grammar, not prose.

24. Yes — the core versions the honesty schema once and every tool inherits it via schema_ref. One bump, every tool migrated, zero per-tool essays.

25. Yes — a tool that can't fill the honesty pair can't be audited, and the core should refuse to expose it. Can't-fill almost always means won't-declare.

26. Yes — deleting status strings that don't map to the shared pair is core optimization: prose statuses are uncompressed state. Map to the pair or die.

27. Yes — no_supported_match as success-of-search is a kernel law every tool inherits: empty is an answer, not an error. Interpret-only honesty means every other tool panics on honest emptiness.

28. Yes — pack finding nothing above threshold is no_supported_match for the eye: the search succeeded and the world (above threshold) is empty. Emit it with the omitted histogram so the emptiness is scoped, not total.

29. Yes — query's no-node is success for the finger: "not here" is a usable fact. Crash semantics on a miss would teach clients to fear honesty.

30. Yes — surgery with no legal intent is no_supported_match for the hand: nothing legal to do is a fact. It must never become a maybe or a best-effort splice.

31. Yes — heal with no matching wound is success for recovery: the tree is whole where you looked. A healer that invents wounds on empty is the invented-secure_node pattern again.

32. Yes — no hub found is success for the feet: search completed, territory empty. Same law for every appendage.

33. Yes — empty-search-as-success is kernel law: it converts misses into facts and removes fabrication pressure at every boundary. Inherit, don't reimplement.

34. Every tool inherits observation_partial — it's a fact about the session's observation, not about a stream. A query over a partial observation is itself partial.

35. Yes — query, surgery, and heal refuse completeness claims when the last pack was partial: they inherit the observation's limits. Claiming more than the observation supports is the core lie.

36. Yes — one shared "last observation completeness" bit in the core session is the all-tools lift: one field, every tool honest. Cheapest field, widest reach.

37. Yes — the core session stores one Observation and every tool reads it instead of re-packing. One observation, many projections.

38. Yes — if pack ran this turn, interpret is forbidden from implying a second observation: it interprets the one that exists. An implied second observation is a fork of truth.

39. Yes — if interpret ran, surgery works from that interpretation and cannot imply a fresh one. The pipeline is a chain, not a fan of private re-derivations.

40. Yes — at most one observation, one interpretation, one apply per turn: the core is a pipeline, not a cafeteria. Redos require explicit invalidation.

41. Yes — a second pack in the same turn requires explicit invalidate (threshold, context, or epoch change); silent redo is the anti-pattern. Invalidate is a declared fact; redo is quiet waste.

42. Yes — memoizing the observation for the turn is the cheapest structural optimization: every subsequent tool reads the memo. Walks go from N to 1.

43. Yes — MCP tools read the session observation first and pack only on miss, declared as such. Cache-first is the read path for tools exactly as for clients.

44. Yes — "pack on every tool call" is the anti-pattern the core must kill: it re-pays the walk per consumer and starves the shared budget. The memo is the kill.

45. Yes — query_ast_node uses the current packed index, not a re-walk: it's a projection, not a parser. Re-walking is a second core in disguise.

46. Yes — land/roam use the current packed graph; a second graph build is a second walk with a navigation costume. Nav projects, never parses.

47. Yes — scan uses the current packed kinds; a second SAST walk re-pays what pack already knew. Scan is the observation's projection, not its rival.

48. Yes — two walks of the same file in one turn means the core failed all of them: the memo didn't exist or wasn't honored. Walks per turn is the KPI (49).

49. Yes — the all-tools KPI is walks_per_turn, and it should be 1 without an explicit invalidate. One walk, many projections.

50. Yes — log walks_per_turn in the soak JSON and fail the soak above 1 without invalidate. The KPI is enforced, not admired.

51. Every tool needs stable node ids from the same index; query inventing its own ids makes addresses non-portable across tools. One index, one id space.

52. If query ids and pack hashes disagree, the apply-family tools become unsafe first — surgery and heal cut at addresses that no longer agree. Everyone downstream inherits the ambiguity.

53. Yes — the core owns one NodeRef {hash, node_id, content_hash} that every tool must use and echo. The triple is the shared pointing finger across the whole belt.

54. Yes — a tool speaking only hash or only name is a core leak: it forces client-side translation, and translation is where drift breeds. NodeRef or refuse.

55. Yes — Fluency is forbidden from emitting mutating calls without a NodeRef: mutation without an address is surgery on a description. The compiler rejects it statically.

56. Yes — pack edit-mode is the only tool that returns verbatim bytes, and every other tool inherits that law. It's the tattoo at API level: bytes only at the splice.

57. Yes — query returning source text breaks the all-tools compression contract: it's cat wearing a query's name. Query returns NodeRefs and markers.

58. Yes — land returning source text breaks it for navigation: orientation is hubs and coverage, never bodies. Coordinates out, bytes never.

59. Yes — heal returning source text in the reply breaks it for recovery: the heal's evidence is intents and verdicts; bytes live in the splice transcript. Report the cut, not the corpse.

60. Yes — one core law, "verbatim is edit-mode only," inherited by every tool. The tattoo becomes an API restriction.

61. Yes — every tool's reply shrinks to markers plus the honesty pair: the shared grammar is what makes replies small everywhere. Prose replies are uncompressed state.

62. Yes — the schema prefix is session state paid once by the first tool call of any kind, for all tools. schema_emitted belongs to the session, not to pack.

63. Yes — once any tool emits the prefix, later query/interpret/surgery omit it automatically. The session knows; the replies don't repeat.

64. Yes — schema_emitted is a core session flag: the prefix describes the session's grammar, not pack's private vocabulary. One payment, every beneficiary.

65. Yes — a client that never called pack still gets schema_ref after the first any-tool reply. The schema is the session's, not a tool's.

66. Every tool inherits the same clamp budget; a secret larger surgery budget is a privilege clients will learn to abuse. Uniform budget, uniform fairness.

67. Yes — with different clamp budgets, clients route fat payloads through the fattest tool and the budget stops being physics. The fattest tool becomes the exfil path.

68. Yes — the core owns one response budget every tool draws from. One wallet, many hands, one balance.

69. Yes — a turn has one shared remaining_budget so pack can't spend the whole wallet and starve surgery. Cross-tool allocation is the kernel's fairness job.

70. Yes — per-turn shared budget is the all-tools fairness law: no tool eats another's lunch. Refuse over-budget calls before running them.

71. Yes — the core refuses a would-be over-budget call before running it, with the standard narrow-next hint. Pre-flight refusal beats post-hoc truncation.

72. Yes — clamp is a kernel feature, not a pack feature other tools forget: one budget, one refusal code, every tool. Pack-only clamping trained only pack's clients.

73. Yes — every clamped reply includes the same recovery_hint.next_call shape: one retry language across the belt. Per-tool hint dialects re-teach every client separately.

74. Yes — if only pack teaches narrowing, interpret and surgery clients retry the same fat payload and pay the clamp again. The hint shape is inherited grammar.

75. Yes — the core's recovery_hint.next_call is the only retry language every tool uses. One dialect, zero drift.

76. Yes — same_payload_retry is a core error every tool emits instead of running again: identical payload, identical budget, identical waste. The kernel detects it mechanically.

77. Yes — Fluency inherits same_payload_retry from the core rather than inventing a stop rule: detection at the kernel, policy at the client. Both cheaper for the split.

78. Every tool needs context_loss — it's a fact about the observation the tool consumed, not about a stream. A surgery on a lossy observation must say so.

79. Yes — if surgery applies on a context_loss observation, every downstream tool inherits a lie: the tree they see was never fully seen. Apply amplifies observation errors into world errors.

80. Yes — the core refuses apply-family tools while the current observation has context_loss. One bit doing safety work for the entire belt.

81. Yes — that refusal is the all-tools safety lift from one core bit: context_loss blocks apply everywhere, once. One guard, every sharp edge.

82. Yes — lower-threshold re-pack is the only legal next call after context_loss, for every tool: cure the blindness, then act. No tool proceeds on partial sight.

83. Yes — if Fluency tries to interpret after context_loss, the core refuses with a re-pack hint (refuse-and-hint, not silent rewrite). The state machine outranks the plan.

84. Yes — the session state machine is stronger than the client's plan: plans propose, the kernel disposes. That's what makes CLI as safe as Fluency.

85. Refuse-and-hint, not rewrite: the core never invents a tool call, it rejects illegal ones and names the legal next. Rewrite-in-core is a hidden planner.

86. Refuse and let Fluency recompile — the hint is the entire interface between kernel and planner. The planner stays outside, auditable, replaceable.

87. Yes — rewrite-in-core is a hidden planner that steals Fluency's job and ossifies strategy in the kernel. Capabilities, not strategies.

88. Yes — refuse-and-hint is the all-tools contract that keeps the planner outside the kernel: the hint is data, the rewrite would be policy. Auditability survives.

89. Yes — the core never invents a tool call; it only rejects and hints. Invention is the planner's monopoly.

90. Yes — optimizing the core includes not turning the core into a second Fluency: a kernel that plans is a kernel nobody can audit. Small kernel, smart clients.

91. Yes — the core is a kernel and Fluency is a compiler, and that split stays sharp for every tool. The moment the kernel chooses tools, the split is dead.

92. Yes — a core that chooses tools turns all tools into an internal DSL nobody can audit: strategies compiled into C, arguments in prose. Keep strategy in data.

93. Yes — the core exposes capabilities, not strategies: facts about what can be done, never sequences of what should be done. Facts in the kernel, plans in playbooks.

94. Exactly: capability = "can pack this path in this mode"; strategy = "pack then query then edit." The core answers the first; Fluency emits the second.

95. Yes — strategies live only in Fluency playbooks so the core stays small for all tools. A strategy in the daemon is one tool's optimization at every tool's expense.

96. Yes — a playbook hardcoded in the daemon optimizes one tool and ossifies the rest: strategy becomes infrastructure, and infrastructure is immovable. Playbooks are data.

97. Yes — every new playbook is data and the core only executes capabilities. That's the compiler/executor split, and it's the whole architecture.

98. Yes — data playbooks plus kernel capabilities make tools cheap to add without touching the kernel. A new tool is a row plus a projection.

99. Yes — the intake checklist for a new tool: new capability + honesty pair + skip. Three items, one review, no exceptions.

100. Yes — a tool needing a new observation type is rejected at intake: it's a competing core. One observation type per universe.

101. Yes — pack_context stays the only observation builder every other tool consumes. One walker, one observation, many projections.

102. Yes — a query that builds its own AST walk is a competing core wearing a locate tool's name. Fold it into a projection.

103. Yes — scan with its own walk is a competing core: the walk is the expensive, correctness-critical part, and duplicating it duplicates the bugs.

104. Yes — heal with its own walk is a competing core, and worse: it walks to cut, so its drift is surgical. Heal must project the packed kinds.

105. Yes — exactly one walker in the core; every tool is a projection of that walk. The walk is paid once and inherited by all.

106. Yes — the all-tools optimization is "one walk, many projections": amortize the parse across every consumer. It's the cache argument at architecture level.

107. Yes — projections are cheap filters on the packed index, never new parsers. A projection that parses is a fork.

108. Yes — Tree-sitter belongs only in the walker, never in a tool body. The parser is the kernel's most valuable prisoner.

109. Yes — a tool importing Tree-sitter directly has escaped the core: it now holds its own truth about the tree. Lint it dead.

110. Yes — tool crates are denied permission to parse, only to project: enforce by dependency lint, not convention. Unlinted architecture is decoration.

111. Yes — that's the law that makes all tools inherit parser fixes for free: one walker patched, every tool upgraded. Fix once, inherit everywhere.

112. Yes — when the walker gains a language, all tools gain it without code changes: projections are language-agnostic. A new language is a row, not a project.

113. Yes — when the walker gains a kind, pack, scan, and interpret all see it through the shared lexicon. One registration, three beneficiaries, zero edits.

114. Yes — kinds register once in the core lexicon, never per tool. Per-tool enums are the fragmentation that blocks all-tools optimization.

115. Yes — a per-tool kind enum is exactly that fragmentation: two tools disagree about what exists, and clients pay the translation forever. One lexicon, versioned once.

116. Yes — the core lexicon is the only place CWE-adjacent kinds are named, and they still never appear in user-visible histograms as security claims. Name once, count honestly, claim nothing.

117. Yes — tools speak only lexicon ids, never prose kind names: ids are stable, compact, and greppable across surfaces. Prose drifts; ids inherit.

118. Yes — a shared lexicon makes Fluency, MCP, and CLI the same language: one vocabulary, three mouths. That's the teachability lift.

119. Yes — the core has failed the all-tools vocabulary: three names for one wound means agents trust none of them. The lexicon table wins by fiat.

120. Yes — the core owns one verb table: observe, match, intent-kind, apply-kind — the grammar every surface compiles from. Vocabulary is kernel infrastructure.

121. Yes — optimizing vocabulary in the core is the cheapest way to make every tool teachable: one table feeds all docs, hints, and rails. Words are shared state too.

122. Yes — every tool help string is generated from the same verb table so docs cannot drift. Generated docs are the only honest docs.

123. None — agents trust whichever surface matched reality last, then distrust the whole catalog. Descriptor disagreement is a trust breach at the perimeter.

124. Yes — the core generates MCP descriptors and CLI help from one schema. One source, many renderings.

125. Yes — generated surface area is the all-tools docs lift: descriptors, help, and rails from one table. Hand-written surface is hand-written drift.

126. Yes — a tool needing a hand-written description is suspect: if the grammar can't describe it, the model probably doesn't cover it. Prose is the smell of a missing kind.

127. Yes — fewer tools when two are the same projection: every extra name costs routing errors and schema rent. Diet the catalog, not the kernel.

128. Land and roam — both are graph projections with a radius parameter; probe/quest is the runner-up pair. Same walk, two names, one fold.

129. Yes — at 90% shared walker, land/roam become one tool with a mode (or a radius argument). The names survive as modes; the walk is paid once.

130. Yes — probe and quest fold into one capability/lookup tool with a mode: probe is quest with an empty goal, roughly. One projection, two settings.

131. Yes — evolve and merge share the delta machinery: one tool, two modes (self-delta vs peer-merge). Common walk, policy flag.

132. Yes — every extra tool name costs a routing error even when the core is fast: choosing among near-synonyms is attention tax. Fewer names, more modes.

133. Yes — the all-tools optimization is also a catalog diet: fewer names, more modes. Routing is compression too.

134. Yes — publish a minimum catalog and a full catalog, like allowlist presets: minimum is observe/locate/apply; full adds nav and gates. Presets are data, not forks.

135. Yes — inspection-only tools still inherit the same observation kernel: same skip, same honesty, same budget. Public is a capability mask, not an architecture.

136. Yes — a public-safe tool still needs skip, honesty pair, and shared budget: safety doesn't depend on the consumer's privacy. The kernel treats all callers alike.

137. Yes — autonomy-edge tools are the same binaries with capabilities stripped, never a fork. One daemon, capability flags.

138. Yes — a public fork doubles every core optimization's ship time: each fix ports twice and drifts in the gap. The mask is the deployment lift.

139. Yes — "one daemon, capability flags" is the all-tools deployment lift. The second server is the second core.

140. Yes — SYMBOTREE_ALLOW_TOOLS is a capability mask on the same kernel, never a second server. Masks are config; servers are forks.

141. Yes — optimizing the core forbids a second code path for the public plane: public/private differences are configuration, not compilation. Two paths, two cores, twice the bugs.

142. Yes — a fix landing only in the private plane has failed "for all the tools": the public preset inherits nothing. Preset parity ships in the same PR.

143. Yes — every core PR carries a note naming which catalog presets inherit the change. No note, no merge.

144. Yes — "inherits on all presets" is the definition of a core change: if a preset escapes the effect, it was cosmetic, not core. The label is earned by reach.

145. Yes — preset-specific changes are surface work, not core optimization: they belong in the surface crate. The kernel label is not a style.

146. Yes — refuse the "core" label unless every tree-observing tool inherits the change. Reach is the credential.

147. The smallest: the session-memoized observation (walk once, project many) — one cache row and pack, query, and scan all get faster together. It's also the cheapest to implement.

148. The smallest honesty change: the shared requested/actual pair, versioned once in the core — one schema retires three liars (interpret, surgery, heal). One field set, all tools.

149. The smallest skip change: skip_reason(goal) in the kernel with one skip table — one function, three surfaces, every call checked. Fluency, MCP, and CLI inherit it identically.

150. Rank: (1) the honesty pair — the substrate that makes the other two measurable; (2) the memoized observation — the biggest token and latency win; (3) core skip — the biggest waste-cut, but it needs the pair to explain its refusals. Ship in that order.

151. Yes — the packed index is the core's primary in-memory structure for all tools: every projection filters it. One index, N readers.

152. Yes — the SQLite H_node cache is the core's primary on-disk structure for all tools: warm starts, cross-session reuse. Disk cache, memory index, one owner.

153. Yes — a tool bypassing the H_node cache steals the all-tools lift: it re-pays parse for everyone downstream of its slowness. Cache-first is mandatory, not advisory.

154. Yes — every tool's first instruction is "resolve through cache, parse only on miss": the read path is uniform. Parse-on-every-call is the anti-pattern (44).

155. Yes — cache-miss rate is a core KPI every tool's soak reports: it's the true cost of that tool's observations. No badge without the number.

156. Yes — a tool that cannot report cache hits is denied a soak badge: unmeasured tools are unaudited tools. The badge is the receipt.

157. Yes — one cache, one invalidation story, all tools obey: invalidation is truth-maintenance, and truth is not per-tool. One epoch bump invalidates every projection.

158. After surgery applies, every read-family tool must see the invalidation before reading again: pack, query, scan, world-nav. The broadcast is the kernel's job.

159. Yes — the core broadcasts one invalidation event (epoch bump) that all tools hear; projections rebuild lazily. One event, N listeners, zero stale reads.

160. Yes — query reading a stale node after apply is a core bug affecting all locate tools: the address space moved under the finger. Epoch-match is the fix.

161. Yes — stale-hash rebind lives in the core so every apply-family tool inherits it: rebind is uniform truth-maintenance. Per-tool rebind is per-tool staleness.

162. If only the engine rebinds and MCP surgery doesn't, then after the first apply the MCP path lies about every subsequent edit, and every tool downstream inherits the lie. The gap is exactly where clients get hurt.

163. Yes — stale-hash rebind is kernel law: no tool applies a hash that failed rebind. The mutator refuses it structurally.

164. Yes — even read-only tools refuse to answer on a stale observation: refusing is cheaper than lying. Readers inherit the epoch law too.

165. Yes — an observation epoch in the session lets every tool know it's on the same tree version: the epoch is the session's clock. Split-brain dies at the comparison.

166. Yes — every reply includes observation_epoch so clients can detect split-brain across their own tool sequence. One field, cheap, load-bearing.

167. Yes — split-brain across tools is the failure mode core optimization must kill first: it's the source of every "worked in my tool, wrong in yours" bug. Epoch is the killer.

168. Yes — pack on epoch 3 and interpret on epoch 2 means the core refuses interpret: stale interpretation is fiction about a newer world. Refuse, hint re-pack.

169. Yes — epoch-match is a precondition for every tool after the first observation: you interpret what was observed, not what you remember. Mechanical, hence kernel.

170. The core enforces epoch silently, and Fluency may pass it explicitly: silent enforce protects old clients who never learned the word. Both, with silence as the floor.

171. Silent enforce scales with less client breakage: old clients get safety free, new clients get the field when they want it. Explicit-only orphans every existing caller.

172. Yes — silent epoch enforce is preferred so old clients still get safety: the kernel raises the floor without a migration. Breakage is not a safety feature.

173. Yes — old clients get a clear epoch_mismatch error and retry with a re-pack: refuse with a reason, never silently correct. The error is the teacher.

174. Yes — retry-with-repack is the universal recovery for all tools after apply: observe the new world, then act. One recovery pattern, every tool.

175. Yes — the core's post-apply next_call is pack, for every apply-family tool: after apply, observe again. Hard-wire the loop.

176. Yes — if heal applies, the next legal tool is pack, not another heal: you verify the world you changed, not your memory of changing it. The loop is uniform.

177. Yes — after mutate_via_template applies, pack: same loop, same law. No apply-family tool is special.

178. Yes — after execute_ast_surgery, the next legal tool is pack, not interpret: interpretation of the pre-apply observation is stale by definition. Observe, then interpret.

179. Yes — "after apply, observe again" is the all-tools loop the core hard-wires. It's the pipeline's invariant, not a suggestion.

180. It protects all tools from apply-apply storms without stealing Fluency's job: the loop is a safety invariant, not a strategy. Fluency plans within the loop, never around it.

181. Yes — apply-apply is allowed only with an explicit multi-apply capability, and even then re-observe between applies by default. The capability is a declared exception.

182. Yes — multi-apply is a premium capability that still re-observes between applies by default: batching is opt-in speed, never default risk. Default-safe, opt-in-fast.

183. Yes — optimizing the core means default-safe for all tools, opt-in-fast for none until measured. Safety is the floor; speed pays for proof.

184. Yes — every tool inherits smt_gate default false from the same EngineOptions: one defaults source, all surfaces. Defaults are kernel truth.

185. Yes — MCP surgery defaulting false while CLI defaults true is an all-tools failure: the same act has different safety by door. Consistency is the contract.

186. Yes — the core owns one defaults file that MCP, CLI, and Fluency compile from. A defaults fork is a safety fork.

187. Yes — a defaults fork is exactly why agents see different safety in different tools: they learn the safe door and the fast door, and the fast door wins under pressure. Kill the fork, kill the drift.

188. Yes — approval_scope is a core field every gated tool returns, not only SMT: the verdict's jurisdiction is part of the verdict. All gates speak it.

189. Yes — a future gate must use the same approval_scope shape: one verdict type, all gates inherit honesty. Gate proliferation without a shared verdict is honesty fragmentation.

190. Yes — one gate-verdict type in the core makes all future gates honest for free. Design the verdict once, reuse forever.

191. Yes — ungated tools still return verdict kind "not_gated" so clients never guess: absence is declared, never inferred. Pessimistic defaults again.

192. Yes — "not_gated" is part of the honesty pair every tool can emit: gate status is requested/actual like everything else. No silent ungating.

193. Yes — the core forbids "ok" without a verdict kind: ok is a claim needing provenance, not a status. Enumerated statuses only.

194. Yes — "ok" is not a legal standalone status for any tool: it hides verdict, gate, and honesty pair in one cheerful word. Retire it kernel-wide.

195. Yes — the only statuses: skipped, observed, applied, refused, gated, not_gated. Six, frozen, and no fourth outcome.

196. Yes — any new status joins the kernel enum with a note for all tools: statuses are the grammar every client parses. One tool's convenience is every client's parser break.

197. Yes — status-enum growth is a core RFC, never a drive-by in one tool. Grammar changes are announced or they're ambushes.

198. Yes — freeze the enum until a second tool needs the same new status: the promotion rule applied to grammar. Wait for the pattern.

199. Yes — the freeze keeps the core small for all tools: statuses are load-bearing grammar, and grammar grows only under demonstrated need. YAGNI as constitution.

200. Most likely demanded: "deferred" (awaiting human approval in flight) — but gated + approval_scope already expresses it, so wait. Pre-creating a status the existing pair can render is grammar inflation.

201. Yes — interpret remains the only SurgeryIntent emitter; all apply tools consume and never invent. One emitter, one intent space, zero drift.

202. If mutate_via_template emits intents, it is an interpret face with a template bias — a producer that must call the same IntentBuilder. Whether it also applies is the real question (228).

203. Yes — if both emit, they share one emitter in the core: the IntentBuilder. Two emitters are two grammars of surgery.

204. Yes — a second emitter is the start of invented-intent drift: intents from different origins have different idioms, and the mutator can't uniformly verify them. One builder, one dialect.

205. Yes — the core has one IntentBuilder that every producing tool calls. Intents are kernel objects with one grammar.

206. Yes — optimizing the core means deleting per-tool intent structs that are 90% identical: duplicated meaning is drift-in-waiting. Fold them into the builder's output.

207. Yes — apply tools accept only IntentBuilder output, never client-authored JSON: the wire carries ids, not bodies. Client JSON is the invention vector.

208. Yes — MCP accepting a raw client intent gives every tool a way around interpret and every attacker a way around the pipeline. Refuse raw intents at the boundary.

209. Yes — the core persists the last intents in session, and surgery applies by id, not by replayed JSON. "Apply last intents" is the all-tools API.

210. Yes — apply-last removes invented-intent from the wire: the client says which, never what. Idempotent, replayable, honest.

211. Yes — Fluency never puts intent bodies in a tool call: interpret, then apply-last. The playbook and the attack surface shrink together.

212. Yes — id-based apply shrinks every apply-family tool's attack surface together: no body to forge, no kind to mis-declare, no path to smuggle. The id is the confinement.

213. Yes — dry_run is a core apply flag every apply tool inherits, default true. The default is the safe world.

214. Yes — one apply tool defaulting dry_run false fails the all-tools safety lift: the dangerous door is the open one. Uniform defaults or no lift.

215. Yes — verify-before-apply is a core hook every apply tool must call: the judge is a phase, not a suggestion. Tools cannot skip what they cannot see.

216. Verify is a core phase, not a tool: as a tool, clients can forget it; as a phase, they cannot bypass it. Phase, period.

217. As a tool, clients forget it — some always will; as a phase, they can't, because the kernel calls it regardless. That asymmetry is the whole argument.

218. Yes — the core refuses apply unless verify passed on the same epoch and the same intent ids: verified-at-old-epoch is unverified. The refusal is mechanical.

219. Yes — that's the all-tools apply gate that doesn't depend on Fluency remembering: the kernel holds the gate, every client inherits it. CLI-safe means kernel-safe.

220. Yes — the dangerous thing must be impossible, not merely discouraged, for every tool: impossibility is an API shape, discouragement is a docstring. Remove the argument, not the temptation.

221. Yes — heal_* kinds are apply tools through the same gate as surgery: a heal that cuts is a surgery with a nicer name. Same judge, same verdict.

222. Yes — heal bypassing SMT "because it's a template" is the privileged backdoor every attacker will use: label the payload "heal," skip the judge. The backdoor is the vulnerability.

223. Yes — template applies are gated like novel applies, with a cheaper SAT: cheaper theory, not missing judge. Templates earn a discount in the proof, never an exemption from it.

224. Yes — "templates skip the judge" is the all-tools hole that looks like optimization: uniform safety traded for one tool's speed. Mark it, close it.

225. Yes — the core marks template vs novel on the intent, and the judge chooses the cheaper theory, never a skip. Classification is data; the verdict is uniform.

226. Yes — all heal tools inherit the cheaper-theory path for free because it lives in the judge: one optimization, every gated tool. That's the core doing its job.

227. Yes — mutate_via_template is the only template producer and heal consumes its intents: production and application split even inside the template family. No combined tools.

228. Yes — a heal that produces and applies in one call has hidden an interpret+apply from every other tool's accounting: the pipeline sees one step, the world sees two. Split it.

229. Yes — the core forbids combined produce-and-apply tools because they break the pipeline: one call, one phase, verifiable. UX candy can layer on top; it can't replace the phases.

230. Yes — one-shot heal is UX candy that costs core honesty: the candy may call produce-then-apply as a macro, but the phases must exist underneath. Macro above, kernel below.

231. Yes — split every combined tool into produce then apply so the core stays uniform: the split is the pipeline's spine. Clients get dry_run between the halves for free.

232. The secretly-combined: heal (produce+apply), mutate_via_template (produce+apply), and quest if it both searches and proposes. Split all three into faces.

233. Yes — after the split, clients gain a dry_run they never had: the gap between produce and apply is where inspection lives. Free capability from honest structure.

234. Yes — the split is the highest-leverage core refactor this year: it converts hidden pipelines into enforced ones, and every safety property hangs off it.

235. Rank: (1) shared epoch — cheapest, kills the worst failure mode; (2) split combined tools — enables the apply gate; (3) shared NodeRef — uniform addressing; (4) shared skip — savings, not safety, so last.

236. Yes — world-nav tools are observe-only, never apply: navigation is reading, and readers don't mutate. A nav tool that mutates is apply wearing a compass.

237. Yes — if evolve or merge can mutate, they go through IntentBuilder and the apply gate: reclassify by effect, not etymology. The gate follows the bytes.

238. Yes — a nav tool that mutates is reclassified as apply so all apply laws attach automatically: the kind enum does the attaching. Mislabeling is the loophole.

239. Yes — mis-classified tools are why core laws don't reach all tools: laws are kind-based and the labels lie. Fix the labels and the laws arrive.

240. Yes — the tool kind enum: observe, locate, interpret, gate, apply, plan — and nothing else. Six kinds, every tool exactly one.

241. Yes — a tool claiming two kinds must be two tools: combined kinds are combined phases, and phases are separable by law. Split or refuse.

242. Yes — the kind enum lets optimizations apply by kind to all tools of that kind at once: one policy change, N tools updated. That's the leverage.

243. Yes — skip tables are per kind, not per tool name: all observe tools share one skip policy. Renaming a tool doesn't escape its kind's laws.

244. Yes — honesty pair fields are per kind: apply tools echo gates, interpret tools echo backends, uniformly. Kind-scoped grammar.

245. Yes — budget weights are per kind, so all observe tools share one weight: fairness by role, not by fame. No fattest-tool abuse.

246. Yes — kind-based policy is how one core change updates all tools: the kind is the inheritance mechanism. This is the set's central thesis.

247. Yes — with per-tool policy you will always forget a tool, and the forgotten tool is the loophole. Policy-by-kind has no forgotten tool by construction.

248. Yes — optimizing the core means deleting per-tool policy files: they're the fragmentation the kinds exist to replace. One policy table, keyed by kind.

249. Yes — allowlists are sets of kinds, not names: the public preset allows {observe, locate}, not {pack, query, land}. Names change; kinds persist.

250. Yes — name-based allowlists let a renamed tool escape the public preset: rename-as-privilege-escalation. Kind-based closes it.

251. Yes — Fluency compiles to kinds, then to names: playbooks survive a catalog diet because kinds are stable. Two-stage compile, eternal rails.

252. Yes — playbook-to-kind is the all-tools compiler lift: strategies bind to roles, and roles outlive names. Rename a tool, zero playbook edits.

253. Yes — the mission compiler refuses a playbook calling two observe tools in one turn without invalidate: duplicate observation is a smell caught statically. Compile-time refuse, runtime enforce.

254. Both, from one rule: the compiler emits the error at compile time, the core enforces the same precondition at runtime — one law, two checkpoints. The coached get it early; everyone gets it always.

255. Good — defense in depth with one source of truth: both layers read the same capability table. Two enforcers, one law, no drift.

256. Good, provided both layers generate from the same table: double-enforce with two hand-written rules is two truths; with one table, it's depth. Generate both.

257. Yes — the compiler is the only strategist, the core the only enforcer: plans in data, laws in the kernel. The split optimizes both sides.

258. Yes — the split optimizes Fluency (planning against stable capabilities) and every daemon tool (enforcing without strategy). Each layer does one job.

259. Yes — if the compiler is wrong, the core still saves all tools: illegal plans die at the kernel gate. That's the depth paying off.

260. Partly — if the core is wrong (a bad law), the compiler can only refuse to act; it cannot make an unsafe kernel safe. Harden the core first.

261. Harden the core enforcer first, because not every client is Fluency — the kernel is the only layer all clients share. The compiler gets hardened second, cheaply, from the same table.

262. Yes — core-first because the kernel is the only universal layer: CLI and raw MCP have no compiler to save them. Universal layer, universal fix.

263. Yes — "CLI and raw MCP must be as safe as Fluency" is the all-tools bar: safety that depends on the client is not safety. The bar is the spec.

264. Yes — Fluency safe and CLI unsafe means you optimized a client, not the core: the lift didn't happen. Measure at the worst client, not the best.

265. Yes — every soak runs the same scenario through MCP, CLI, and Fluency and demands the same skip/observe/apply trace. One scenario, three doors, one trace.

266. Yes — trace-equality across surfaces is the all-tools regression test: it catches per-surface drift in a single assertion. Cheapest regression test in the building.

267. Yes — a core PR changing a skip reason updates all three surfaces' golden traces: goldens are core fixtures. One edit, three surfaces verified.

268. Yes — golden traces are core fixtures, not per-tool fixtures: the trace is the pipeline's, and the pipeline is the core's. Per-tool goldens duplicate the truth.

269. Yes — delete per-tool goldens that duplicate the core trace: duplication is drift-in-waiting and maintenance tax. The core trace is canonical.

270. Yes — fixture diet makes the core faster to change for all tools: fewer goldens to update, faster PRs, less staleness. Test infrastructure pays rent too.

271. Yes — interpret's mock backends stay in the core so every routing tool inherits the same mock honesty: MockBackend is kernel vocabulary. A private mock is a private truth.

272. Yes — a tool interpreting without the router can launder a name the engine already forbade: it re-derives authority the kernel withdrew. The router is the only oracle.

273. Yes — Cloud and Local are illegal outside the engine router so no tool can print them as fact: backend names are verdicts, and verdicts have one source.

274. Yes — the router is the only place a backend name may be chosen, for all tools: requested/actual is the router's output, echoed everywhere. One chooser, many echoers.

275. Yes — MCP interpret and CLI interpret are the same function, not two wrappers with two defaults: same router, same mock, same honesty. Wrappers with defaults are the fork.

276. Count today: likely three-plus (MCP wrapper, CLI wrapper, engine-internal call, maybe a Fluency shim) — and that number is the all-tools tax: each wrapper is a place defaults drift. The count is the debt.

277. Yes — wrappers per core verb, max one per surface: the surface adapts transport, not semantics. Two wrappers on one verb is a fork.

278. Yes — wrapper-count is a core KPI: it measures how close each surface sits to the kernel. Trend it down.

279. Yes — inlining trivial wrappers so all tools call the kernel directly is core optimization: the pass-through was indirection without value. Delete it.

280. The MCP interpret wrapper, if it's a pass-through with its own defaults — deleting it makes every interpret caller faster (one less hop) and safer (one less defaults fork) with no behavior change. The wrapper that only re-defaults is the one to kill.

281. Yes — pack's threshold lives in the core session so query, scan, and interpret all see the same number: the threshold is a property of the observation, shared by its consumers. One number, one truth.

282. Yes — interpret ranking from a different threshold than the last pack means the pipeline is lying: two filters disagree about what exists, invisibly. The disagreement is load-bearing.

283. Yes — the core refuses interpret unless it uses the session threshold: want a different one, invalidate and re-pack. Silent re-filter is the sin.

284. Yes — scan's severity inherits the session threshold: what pack hid, scan cannot claim to have seen. Hidden-by-threshold is shared fact.

285. Yes — hidden-by-threshold is a core fact every tool honors: the omitted set is session state, not pack's private shame. All consumers inherit the blindness.

286. Yes — a tool wanting a lower threshold re-packs, never silently re-filters: re-filtering creates a second observation in disguise. Explicit invalidate or nothing.

287. Yes — silent re-filter is how tools disagree about what exists: same call, different worlds, no declaration. The disagreement becomes the client's hallucination.

288. Yes — one threshold, one omitted set, all tools read both: the observation is the shared world, limits included. One blindness, honestly shared.

289. Yes — the omitted-kind histogram is session state every tool queries without re-packing: a property of the observation, not of pack's reply. One field, N readers.

290. Prefer a tiny omitted_kinds projection (or a get_session field) over per-reply inclusion: the histogram is control-plane, consulted on doubt, not on every call. Pay-per-doubt.

291. Per-reply inclusion is budget waste: the histogram is rarely consulted, so it should be fetched on demand. Honesty doesn't require repetition.

292. Yes — the first observe reply includes the histogram and later tools schema_ref it: pay once, inherit all session. The prefix pattern again.

293. Yes — exactly the schema-prefix pattern: emit once, reference thereafter. The session is the cache; replies are pointers.

294. Fields moving to per-session: honesty schema version, epoch, threshold, budget remaining, completeness, skip-table version. All control-plane, none data-plane.

295. All six — NodeRef index, epoch, threshold, honesty schema, skip table, budget remaining — belong in the session. The session is the shared head; tools are the hands.

296. Rank by token savings: (1) honesty schema (largest fixed per-reply cost); (2) NodeRef index (repeated ids); (3) threshold + omitted set (prevents re-pack drift); (4) budget remaining; (5) epoch (tiny but safety-critical); (6) skip table (rarely emitted).

297. Yes — the core publishes a session_digest every tool can return as one id instead of repeating fields: the digest is the session's Merkle. One id attests all state.

298. Yes — session_digest is the Jarvis move at the kernel: identity compression applied to the control plane. The session becomes addressable.

299. Yes — a digest-returning tool still returns the honesty pair locally: the pair is the per-act truth, the digest is the session's. Digest attests; pair declares.

300. The digest covers unchanged state; the honesty pair is required for what this call actually did. Both, different jobs: digest = identity, pair = action.

301. Yes — a cheap get_session that all tools assume the client might call: the control-plane read. Tiny, cacheable, universal.

302. Yes — a fat get_session becomes the 1.9k prefix problem: a control plane priced like a data plane is a design failure. Keep it under ~100 tokens.

303. Yes — get_session is tiny: epoch, threshold, budget, completeness, last skip. Five fields, one line, the whole control plane.

304. Yes — tiny get_session is the all-tools control-plane and pack is the data-plane: session reads are cheap, observations are rich. Split the planes, shrink the bills.

305. Yes — forbid mixing control-plane and data-plane in one reply: the mix is what makes replies fat and cache-hostile. One reply, one plane.

306. Yes — the plane split gives all tools smaller replies for free: control data fetched once, data flowing per call. Structure beats trimming.

307. Yes — the plane split is the core optimization that most helps every tool's token bill: repeated metadata becomes one cached session read. Biggest structural cut available.

308. Yes — Fluency's taught order: get_session or skip, then maybe pack, then maybe locate, then maybe interpret, then maybe apply. The one playbook all others inherit.

309. Yes — the single inherited playbook optimizes all tools by stopping wrong-order calls: order errors are the most expensive legal mistakes. One order, coached by Fluency, enforced by preconditions.

310. Yes — the inherited playbook stops wrong-order calls, and the core enforces the order even when Fluency is absent: the playbook is coaching, the preconditions are law. Both say the same sentence.

311. Yes — the core enforces order without Fluency: preconditions on capabilities, not a planner. The three-precondition kernel (313) is the floor.

312. The minimal enforceable order: apply requires intents+verify+epoch; interpret requires observation; observation requires skip-or-explicit. Three preconditions, zero strategy.

313. Yes — those three preconditions are enough for all tools: every dangerous ordering becomes illegal while every legal ordering stays free. Minimal law, maximal freedom.

314. Yes — the three-precondition kernel is enough. Preconditions are physics; plans are weather.

315. Yes — locate requires observation too, so query cannot run before pack: a finger needs a map. Pack-on-miss (316) is the declared escape.

316. Yes — query may pack-on-miss internally, counting as the one walk, provided the observation-creation is declared: one walk, however triggered. Hidden walks are the sin, not implicit ones per se.

317. An all-tools gift if declared (the session observation is created once, everyone benefits); a hidden second planner if silent. The line is disclosure.

318. Yes — pack-on-miss returns locate hits plus the observation honesty pair: the client must know a walk happened even if it didn't ask for one. Honesty has no implicit mode.

319. Yes — combined replies tempt fat tools: the fix is the thin reply plus the session update. Data thin, truth in session.

320. Yes — pack-on-miss emits a side event "observation created" and keeps the query reply thin: the event is control-plane, the hits are data-plane. Both planes, one transport.

321. Side-event vs fat-reply is the core API choice for miss-handling: side events keep every tool thin; fat replies make every tool a mini-pack. Choose thin.

322. Yes — pick side-event so every tool stays thin: the observation is session state, not reply payload. Thin tools compose; fat tools collide.

323. MCP stdio has no native side events, but JSON-RPC notifications work over stdio — or the epoch field on the next reply serves as the fallback. Use notifications; fall back to epoch-on-reply.

324. Yes — absent notifications, a thin get_session after an implicit pack is the portable pattern: the client reads the control plane to learn the walk. Portable beats elegant.

325. Implicit pack should be forbidden except as locate's one declared miss-exception: explicit-only is the auditable default, and the exception saves the first-turn cost without generalizing silence.

326. Explicit-only optimizes the core for all clients (auditable, cacheable, no surprise walks); pack-on-miss optimizes convenience for lazy clients. Under explicit-only the lazy pay a turn; under pack-on-miss the auditors pay opacity.

327. Pick explicit-only with one exception: locate may pack-on-miss with a declared observation event. Under general pack-on-miss, query and scan get worse (hidden walks, budget surprises); under pure explicit, only first-time callers pay one extra turn. Audit wins; the exception covers the turn.

328. Yes — scan is observe-kind, a projection of packed kinds inheriting pack's omitted set: no separate walker, no separate blindness. Scan sees what the observation saw, no more.

329. Yes — a pack-core optimization speeds scan for free: the projection inherits the walk's improvements automatically. That's the test of a real core change.

330. Yes — that's the test: name three tools that get faster without editing them, or it isn't core. The walk, the lexicon, and the cache all pass.

331. Three shippable core changes from this set's spirit: (1) the session-memoized observation (pack/query/scan faster); (2) the shared honesty schema (interpret/surgery/heal honest); (3) capability-table generation (MCP/CLI/Fluency aligned). All pass the three-tool test.

332. Yes — world-nav hubs are a projection of the packed graph: land/roam/travel filter what pack built. Nav never builds its own graph.

333. Yes — a cheaper pack makes land/roam/travel cheaper together: they inherit the graph's cost. One optimization, the whole nav family.

334. Yes — travel is forbidden from building a path-cost model the walker didn't compute: a private cost model is a private world. Travel ranks the shared graph, nothing else.

335. Yes — extra model-building in one nav tool is how the core forks: the model becomes that tool's private observation. Projections filter; they don't model.

336. Yes — all nav tools share one graph object in session, built at pack time or lazily (338). One graph, many navigators.

337. Yes, likely — full graph build at pack time is too expensive for query-only files: most observations are never navigated. Hence lazy.

338. Yes — graph build is a lazy core projection triggered by the first nav tool: pay for navigation only when navigation happens. Lazy is the compromise.

339. Both, honestly stated: lazy projections give all-tools speed for unused features at the cost of first-call latency — declare the latency in the session digest. Speed with a receipt.

340. Yes — the session digest lists which projections are eager vs lazy: clients mostly ignore it, soaks live on it. One field, no surprises.

341. Clients don't need it; soaks absolutely do. Emit it in the digest (cheap) and let soaks be the real consumer.

342. Yes — soaks fail if a projection was eager but unused in more than half of turns: unused-eager is pure waste. The failure is the forcing function.

343. Yes — unused-eager-projection is the all-tools waste metric: it measures the kernel doing work nobody consumed. Named waste is killable waste.

344. Yes — measure unused projections weekly and demote them to lazy: demotion is the loop closing. Measurement without demotion is decoration.

345. Yes — that loop is how the core stays optimized over time: the kernel adapts to observed usage, not opinions. Usage is the only strategist a kernel may have.

346. In principle yes — projections declare expected hit rates, core warns on divergence — but it's machinery. Ship the smallest version first (348).

347. Yes, too much for the kernel: expected-rate registries are analysis, and analysis belongs in soaks. The kernel measures; it doesn't judge.

348. The smallest measurement: eager_unused_count in the soak JSON, nothing in the kernel. Kernel small, soak smart.

349. Yes — measurement outside the kernel keeps every tool's load and audit surface small: each kernel feature is a tax on all tools. Measure outside, enforce inside.

350. A measurement becomes a kernel reject when it names danger rather than waste: unused-eager stays a soak metric, while context_loss-blocks-apply earned law because blindness was dangerous, not merely expensive. Waste is measured; danger is enforced.

351. Yes — Fluency's next_calls are validated against the core capability table before the first call: illegal playbooks die at compile time. One table, two checkpoints.

352. Yes — compile-time capability check is the all-tools way to stop illegal playbooks: the plan is checked against the same table the daemon enforces. Same truth, earlier error.

353. Yes — the mission compiler imports the same capability table the daemon uses: identical truth at compile and run. Two tables are two kernels.

354. If the tables are separate, the newest tools drift first (the table updated last), then the renamed ones. Drift always starts at the newest edge.

355. Yes — one JSON in the repo that both compile into themselves: the table is the source, the binaries are renderings. Generate, don't duplicate.

356. Yes — generated-from-one-table is the all-tools contract for allowlists, MCP descriptors, and Fluency rails. One table, three surfaces, zero drift.

357. Files generated from the table, never hand-edited: MCP tool descriptors, CLI help, allowlist presets, Fluency rail definitions, and the citizen checklist. Five renderings, one source.

358. Yes — CI fails if a hand-edited descriptor disagrees with the table: the table wins by construction. Drift becomes a build error, not a behavior bug.

359. Yes — that CI keeps every surface aligned when the core changes: alignment enforced, not hoped for. The check is the social law's teeth.

360. Yes — "cannot hand-edit the catalog" is the social law that keeps the core optimized: hand edits are forks with a text editor. Generated or refused.

361. Yes — adding a tool requires a row in the table plus a projection or kernel verb, nothing else. The row is intake, the projection is implementation, the rest is inheritance.

362. Yes — a tool needing a new crate is probably not a tool but a competing core: crates are compilation boundaries, and boundaries are worlds. Refuse the crate, accept the projection.

363. Yes — refuse new crates for tools that can be projections: a crate per tool is a fork per tool. The dependency graph should star, not mesh.

364. Yes — crate-count-for-tools is a core diet KPI: every crate is a drift surface and a build cost. Count it, cap it, shrink it.

365. The best fold candidate: scan, if it owns a crate — it's a filter wearing a crate, and folding it into the observe-kind projection of the packed index removes a whole dependency. Heal's walker-crate is the runner-up.

366. Folding scan simplifies every dependent: fewer crates, one walk, shared cache, shared honesty. Simplification propagates through the dependency graph.

367. Yes — optimizing the core includes deleting tool crates, not only adding laws: subtraction is the optimization nobody budgets for. Delete a crate, inherit a win.

368. Yes — execute_ast_surgery is the only mutator in process, and all apply tools call it: one writer, many requesters. The filesystem gets one truth-writer.

369. Yes — heal with its own mutator means parser-safety fixes need two ports: the same edit, verified twice, drifting once. One mutator, one port.

370. Yes — a third mutator means three apply bugs for one tree edit: bugs multiply by the number of writers. Consolidate.

371. Yes — one mutator is the all-tools correctness lift: every apply-facing tool inherits the same splice safety. Fix once, every cutter safe.

372. Yes — the mutator is the smallest crate, with no skip/pack/interpret knowledge: it verifies intents and writes bytes, nothing else. Small, boring, correct.

373. Yes — a tiny mutator lets us optimize apply once for every apply-facing tool: the optimization surface is one function. One port, all ships.

374. Yes — the mutator refuses any input that is not a verified intent id from this epoch: unverified ids, foreign epochs, raw bodies — all refused. The refusal is the confinement.

375. Yes — that refusal is how all apply tools become unable to smash trees: the choke point says no. Safety by architecture, not by discipline.

376. Yes — the mutator never sees file paths, only node ids bound by the core: the observation resolved paths; the mutator resolves nothing. Path-blind by design.

377. Yes — a path-seeing mutator can be pointed at files the observation never covered: the hole is the argument list. Remove the argument, close the hole.

378. Yes — pathless mutator is the all-tools confinement: the mutator touches only what the observation witnessed. The observation is the perimeter.

379. Yes — observe tools are the only ones that may take paths: paths enter at observation and never travel deeper. One gate for paths; ids everywhere after.

380. Locate tools take NodeRef or name, never a raw path — except the one declared pack-on-miss exception. Names and ids in; paths only at the door.

381. Yes — interpret takes no paths, only the session observation: it interprets what was seen, not what it's pointed at. Pathless interpretation is scoped interpretation.

382. Yes — apply takes no paths, only intent ids: the ids were bound by the observation and verified by the gate. Pathless apply is confined apply.

383. Yes — with those four rules, all tools inherit confinement from the core: the API is the perimeter. Types enforce what policies merely request.

384. The worst offender: heal — combined produce+apply, judgment special-case, and historically pathful. Heal is the tool the kernel keeps apologizing for.

385. It's a core change expressed through a tool edit: the rule moves into the kernel API (remove the argument), and the tool body conforms. The law is core; the edit is local.

386. If we had to edit the tool body without moving the rule into the kernel, we failed: the rule would be convention, and conventions rot. Kernel API or nothing.

387. Yes — the kernel API literally lacks a path argument on interpret and apply: absence is enforcement. You cannot pass what the signature refuses.

388. Yes — removing arguments is the strongest all-tools optimization because tools cannot misuse what they cannot pass. Type-level prohibition beats runtime policing.

389. Also removed from interpret and apply: source text, threshold, backend name, and the SMT flag on interpret (390–394). Each removed argument is a closed hole.

390. Source text (the invention vector), threshold (the re-filter hole), backend name (the laundering hole), and the SMT flag on interpret (the pretend-judged hole). All four leave the call surface.

391. Yes — the SMT flag exists only on apply so interpret cannot pretend to have judged: judging is a phase of apply, not a flavor of interpretation. Gates live at the cut.

392. Yes — backend name exists only as a request on interpret, with actual always echoed by the router: one chooser, one echo, no private verdicts. Requested/actual is the whole story.

393. Yes — threshold exists only on pack so no other tool can pretend to have re-thresholded: the observation owns the filter, everyone else reads it. Re-threshold = invalidate + re-pack.

394. Yes — those three argument moves are the core API diet that disciplines all tools. Fewer arguments, fewer lies.

395. Yes — after the diet, Fluency playbooks shrink because illegal arguments no longer exist: the playbook can't express the mistake, so it can't teach it. Grammar-level prevention.

396. Yes — a smaller playbook compiler means all rails get cheaper to follow: less to validate, less to drift, less to document. The compiler shrinks with the API.

397. Yes — each rail is a list of kinds, not tool names and args: kind-rails survive the catalog diet and the API diet. Kinds are the stable address.

398. Yes — rail-as-kinds is the Fluency optimization that survives catalog diet: rename tools freely, rails unchanged. Strategy binds to roles.

399. Yes — the core has kind-pairs (locate→observe(edit) for Job A) that any names fill: the pattern is the plan, the names are late-bound. Compose by kind.

400. Yes — kind-pairs make renaming free for all rails: the rail references the role, the table resolves the current name. One indirection, eternal rails.

401. Yes — tickets name kinds, not tools, so core work is name-independent: the PR can't shrink to one wrapper because the ticket never named one. Kinds in tickets, boxes in PRs.

402. Yes — name-independent core work optimizes for all tools including uninvented ones: the kind covers every future member. Future tools inherit by classification.

403. Kinds still lacking: "project" (cheap filters), "session" (get_session); "verify" is a phase, not a kind. Add the first two when second consumers appear.

404. Yes — "project" is the missing kind for cheap filters: query-as-projection, scan-as-projection, histogram-as-projection all share it. One kind for the read-only filters.

405. Yes — "session" is the missing kind for get_session: control-plane reads get their own kind and a near-zero budget weight. Cheap by classification.

406. No — verify is a phase, not a tool: making it a kind would let clients skip it. Phases are kernel-enforced; kinds are client-callable.

407. Yes — kinds are added only when a second consumer appears: the promotion rule applied to grammar. First is accident, second is architecture.

408. Yes — that YAGNI keeps the core optimized for current tools: every premature kind is permanent schema rent. Wait for the pattern.

409. Yes — the second consumer is the moment to lift a tool-local feature into the core: the objective trigger that ends the debate. Promotion by evidence.

410. Yes — "second consumer" is the official promotion rule for core features. It's the rule because it's checkable.

411. Ready to promote (second consumers exist): (1) requested/actual echo (interpret and pack); (2) the omitted-kind histogram (pack emits, query wants); (3) skip-on-digest (pack reuse and locate-miss). Promote all three.

412. Staying local (one consumer): (1) SMT theory-selection details (surgery only); (2) graph layout hints (land only); (3) template discount tables (mutate only). Wait.

413. Yes — promoting too early bloats the kernel every tool loads: each kernel feature taxes every tool's startup and audit surface. Bloat is a shared cost.

414. Yes — promoting too late duplicates code and drifts: two copies of the same honesty, one patched, one lying. The second-consumer rule is the balance point.

415. Measure kernel bloat as kernel line/token count vs tool drift as duplicated lines across tool crates: when duplicated-lines exceed kernel-growth-lines by ~2×, promote; when kernel growth outpaces consumption, demote. Two numbers, one threshold.

416. Yes — a line-count budget that promotions must fit or displace: fit-or-displace is zero-sum applied to the kernel itself. Displace a lemma to fund a law.

417. Not childish — the only way "for all tools" stays small: budgets are how collectives resist ratchets. The budget is the constitution's arithmetic.

418. The sentence: "skip, one walk, one observation, honesty pair, epoch, one mutator, refuse the rest."

419. Correct as proposed — the kernel in one breath. It omits the budget and the capability table (420), which are the two clauses to append.

420. It omitted the shared budget (the fairness law) and the capability table (the catalog law) — both load-bearing for all tools. Append both as clauses, not as new tattoos.

421. SMT is a gate plugin, not kernel: the kernel owns the verdict type (approval_scope), the plugin owns the theory. Plugins attach at the apply phase.

422. Yes — all apply tools still inherit the gate when the plugin is off: the verdict kind becomes not_gated, declared, and novel applies refuse by default. A missing judge is a declared absence, never an exemption.

423. Yes — a missing plugin shows as actual_gate=none: pessimistic, declared, refusing the unproven. Absence is a fact on the reply.

424. Yes — plugin-shaped gates are how the core optimizes without forking apply: one apply path, swappable judges. The path never forks; the judge swaps.

425. Split: safety skips kernel-hard, convenience skips plugins — a preset may remove convenience, never safety. The fence.

426. Yes — a plugin skip a preset can remove is a tool made dangerous by configuration: presets get convenience, never safety. Kernel-hard is the floor.

427. Yes — safety skips kernel-hard, convenience skips plugins: all tools stay safe while surfaces optimize convenience. Guardrails in the kernel, cruise control in the presets.

428. Three kernel-hard skips: same_payload_retry (budget), context_loss-blocks-apply (blindness), epoch-mismatch-blocks-interpret-and-apply (split-brain). All three guard truth, not speed.

429. Three plugin skips: duplicate-observation (same turn, no invalidate), unused-projection laziness, peer-already-packed. Speed money, not safety money.

430. Correct as the plugin set: duplicate-observation, unused-projection, peer-already-packed — convenience with knobs. The safety three stay untouchable.

431. Yes — same_payload_retry is kernel-hard: identical waste is a physics violation, not a style choice. Every tool, every client, no exceptions.

432. Yes — context_loss-blocks-apply is kernel-hard: partial sight never authorizes a cut. The one-bit safety lift.

433. Yes — epoch-mismatch-blocks-interpret-and-apply is kernel-hard: stale worlds are fiction, and fiction must not act. Split-brain is the first kill.

434. Yes — empty-search-is-success is kernel-hard: it converts misses to facts and removes fabrication pressure everywhere. Honesty as physics.

435. Yes — no-invented-intent is kernel-hard: only IntentBuilder output exists, and only ids travel. The invention vector is closed at the type level.

436. Yes — with those five kernel-hard, all tools are safe-by-default: retry, blindness, staleness, miss-panic, and invention are structurally closed. That's the floor for the whole belt.

437. Five is the budget — a sixth must displace, not add (fit-or-displace). Choose from 438–440.

438. Verbatim confinement is the strongest sixth candidate, but it's already implied by the API diet (no body arguments, edit-mode-only return path) — a lemma of the argument removal, not a new law. It wins only if the API diet doesn't ship.

439. One-walk-per-turn is a KPI with a declared invalidate exception — it's the memo's enforcement, not a law. Also a lemma.

440. Rank sixth-law candidates: (1) pathless apply (confinement by removed argument); (2) verbatim confinement (tattoo, largely implied); (3) one walk (KPI with exception); (4) generated catalog (CI-enforced social law); (5) tiny session (policy). Pathless apply wins.

441. Pick pathless apply: every apply-family tool (surgery, heal, mutate) immediately inherits confinement, and every locate tool inherits the cleaner NodeRef contract. The argument list does the enforcing.

442. After that law, the worst citizen is heal — combined produce+apply, template-biased judgment, path history. The tool the kernel keeps apologizing for.

443. Heal becomes a projection when split: heal-produce (an interpret face emitting heal-kind intents through IntentBuilder) and heal-apply (calling the mutator like everyone else). Two faces, zero special cases.

444. If it truly can't become a projection, delete it — an unprojectable tool is a competing core, and deleting a fork is an all-tools optimization. But heal can project, so the question is hypothetical.

445. Yes — deleting a competing core is an all-tools optimization: you're deleting a fork, not a feature. The catalog thanks you.

446. Most willing to delete: quest-as-a-mode (fold into land+context) — a strategy wearing a tool's clothes. Least willing, untouchable: edit-mode pack, the only byte-honest act.

447. The smallest cage for an undeletable misfit: strip its API to the kind grammar (ids in, honesty pair out), route its mutations through the mutator, and mark it condemned-until-projected. The cage is the checklist.

448. Yes — every tool soak includes the core-citizen checklist: skip, honesty, epoch, budget, no second walk. Five rows, one verdict.

449. A failed checklist blocks the tool's release, not the core's: the tool is the citizen, the core is the law. The core blocks only when its own fixtures fail.

450. Yes — a new tool cannot merge without passing the citizen checklist against the core: intake is the last cheap enforcement point. No green, no merge.

451. Yes — that process optimizes the core by preventing future forks: every tool that passes intake is born inside the law. Prevention is cheaper than confinement.

452. Yes — the checklist is generated from the same capability table: the table knows the kind, the kind selects the rows. Generated governance, zero drift.

453. Observe-kind rows: skip, honesty, epoch, budget, cache-first. Apply-kind rows: skip, honesty, epoch, budget, mutator-only, pathless, verify-phase, dry_run-default. The kind selects the boxes.

454. Kind-specific checklists are fairness, not bureaucracy: boxes differ by role because dangers differ by role. Bureaucracy is the same box for every danger.

455. Yes — five universal boxes is the shortest checklist that protects all tools; seven with the two kind-specific additions. No more.

456. Five one-word boxes: skip, epoch, honesty, budget, mutator-or-none.

457. Correct as proposed — and the kind-specific gaps: locate needs "index," interpret needs "intents." Seven total, frozen.

458. The missing one-word box for locate: "index" — locate tools must use the session index, never a private walk.

459. The missing one-word box for interpret: "intents" — builder output or an honest empty, nothing invented.

460. Yes — locate requires "index" and interpret requires "intents-or-empty": each kind gets exactly one extra box, and the freeze holds at seven.

461. Yes — past seven boxes, the checklist has failed to stay small: eight is a policy file wearing a checklist's name. Freeze.

462. The frozen seven: skip, epoch, honesty, budget, mutator-or-none, index (locate), intents (interpret). Five universal, two kind-specific.

463. After the freeze, the next optimization goes under an existing box or it isn't core: rebinning is the mechanism. New boxes are refused by law.

464. Correct — under an existing box or not core. That rule keeps optimization from becoming flag-proliferation.

465. Yes — the meta-law keeps "optimize the core for all tools" from becoming "add a flag per tool": boxes are frozen grammar, changes are rebinned content. Grammar frozen, content fluid.

466. Rejected per-tool flag example: heal_aggressiveness=high — a strategy knob under no box; it belongs in a playbook, not the kernel. Refuse at intake.

467. Looks per-tool but belongs under honesty: "report which template matched" on heal — requested/actual echo is the pair's job, and every producing tool inherits it. Rebin to honesty.

468. Belongs under skip: "don't re-pack when only comments changed" — a skip reason, one row in the skip table, inherited by every observe caller. Rebin to skip.

469. Belongs under epoch: "refuse reads after an external editor touched the file" — observation invalidation, uniform across all readers. Rebin to epoch.

470. Belongs under budget: "charge heal less because it's templated" — a kind-based budget weight, one row, all apply tools read it. Rebin to budget.

471. Belongs under mutator: "batch two splices in one write" — multi-apply capability through the single mutator, never a second writer. Rebin to mutator.

472. Yes — if the next 500 invent a new box, refuse and rebin: the seven are the constitution, and novelty pays rent inside them. Rebin or reject.

473. Yes — rebin-to-seven keeps the question set aimed at the core, not tool jewelry: every idea finds its box or admits it's decoration. The boxes are the aim.

474. Yes, they rebin cleanly: Jarvis→session (get_session) and catalog; winter kit→capability mask plus budget; fleet treaties→catalog presets plus session digest; schema diets→honesty (the schema field set). Four ideas, four existing boxes.

475. Yes — clean rebins mean set 2 was core work in disguise: skip, session, catalog, and honesty were kernel ideas wearing product clothes. The core was the subtext all along.

476. The ones that don't rebin were tool jewelry — slogans, demos, verse — and they stay out of the kernel, in the verse room. Decoration has a room; the kernel isn't it.

477. Yes — implement only what rebins: rebinnable ideas are kernel-shaped; the rest is surface. The seven boxes are the filter.

478. The first kernel PR rebinding the most set-2 ideas: the session object (epoch, threshold, budget, completeness, last skip, digest) with tiny get_session — absorbing save-skip, observation reuse, winter-kit visibility, and honesty-into-session in one PR. Zero new boxes.

479. The first kernel PR rebinding the most set-1 ideas: the shared honesty pair plus omitted-kinds-as-session-state plus schema_emitted-as-session-flag — absorbing pay-once schema, coverage honesty, and requested/actual echoes everywhere. Three pillars, one PR.

480. Yes — after those two PRs, all tools inherit roughly 80% of both previous sets: the session and the honesty pair carry the load. The rest is surface polish and gates.

481. Yes — this set's job is to stop the third parallel program: sets 1 and 2 were converging on the kernel, and this set names the convergence. The core is where compression actually lives.

482. Yes — declare a moratorium on new tools until the seven-box checklist is green for every existing tool: citizenship before growth. The catalog is the debt; pay it first.

483. Yes — the moratorium is the fastest route: new tools multiply the surface laws must reach, and an unreached tool is a hole. Stop digging, start covering.

484. The first to fail: heal — and that's the first ticket. Worst citizen first, model citizen copied after.

485. The last to fail (the model citizen): pack — the observation builder with the fullest honesty fields, designed under the treaty from day one. Copy it.

486. Prefer rewriting the worst citizen to look like the model when only one tool is wrong: kernel extension for one tool is a permanent tax, a tool rewrite is a one-time cost. Rewrite heal as two faces.

487. Yes — rewriting one tool is cheaper than extending the core when one tool is wrong: kernel growth taxes every tool forever; a rewrite taxes one crate once. Localize the fix.

488. Yes — three tools wrong the same way is the promotion rule firing again: the second consumer has appeared, lift it into the kernel. One wrong tool is a bug; three is architecture.

489. Failing "honesty pair" today: most of the belt — every tool that doesn't echo requested/actual (heal, mutate, the nav family, scan: roughly four to six). The most-violated box.

490. Failing "epoch": effectively all of them — the epoch doesn't exist yet, so everyone fails by default. The count is the whole catalog until the session PR ships.

491. Failing "no second walk": every tool with a private parse — query, scan, heal each walk. Three, and each is a competing core.

492. Failing "pathless apply": heal and mutate (surgery may already be clean). Two, maybe three.

493. The highest count is epoch — everyone fails until the session object exists — so the first all-tools core ticket is the session with epoch: it's also the PR that rebins the most (478). Ship the session, green the epoch box everywhere at once.

494. Yes — the ticket is named after the box ("epoch"), not a tool, so the PR cannot shrink to one wrapper: the name is the scope. Box-named tickets force all-tools reach.

495. Yes — box-named tickets keep the work "for all the tools": the box owns the change, every kind-member inherits it. Names create scope; scope creates reach.

496. After the first box-named ticket ships, prove inheritance with one soak emitting one trace format across MCP, CLI, and Fluency: every reply shows the epoch field, one trace, one assertion. The trace is the proof.

497. Yes — one all-tools soak with one trace format replaces per-tool soaks that can't see the pipeline: the pipeline is the unit under test. Per-tool soaks were testing organs without the animal.

498. If per-tool soaks are kept for detail, they must emit the core trace so we can diff them: detail below, pipeline above. Same format, different depth.

499. Ship the honesty box first — the shared requested/actual pair, versioned once in the core — because every tool can emit it in a day, it's the most-violated box, and it's the measurement substrate for every other box. The first table row is get_session (kind: session), the tiny control plane the boxes hang from: control plane first, then the boxes go green one at a time.

500. Stop — one box at a time: honesty first, green on every tool that claims any kind, and no second box is named until the trace shows the pair on every reply. One box, all tools, then the next.


## Set 4 — Plane safety & red greps

1. Wall-clock first — tokens are already metered by the clamp, and the dominant unmeasured waste in agent loops is time: an agent that waits too long guesses, retries, and sprays. Time is the resource agents experience as uncertainty; meter it and the retries fall.

2. Yes — elapsed_ms on every reply lets agents budget time the way they budget B: one field, cheap, uniform. Time becomes a declared cost instead of a felt silence.

3. Yes — if only pack reports it, locate and apply hide the real wait and the agent's time model is a lie by omission. Uniform or useless.

4. A core law — a courtesy is per-client, and the daemon must protect every client from hangs, including Fluency. The kernel owns the timeout the way it owns the clamp.

5. Yes — the daemon kills at T_max and returns refused with deadline_exceeded: a hung tool is a lie about work in progress. The client never dies waiting.

6. Five numbers, one per kind: observe/locate tight (~250ms warm), interpret moderate (~2s), gate bounded by solver budget (~10s), apply longest (~30s with gate). Per kind so every tool of a kind inherits.

7. Yes — a longer apply T_max becomes a place to hide work, the temporal version of fattest-tool budget abuse. Keep the ladder steep and audited.

8. Yes — T_max is per kind, inherited by every tool of that kind: the kind enum is the inheritance mechanism for time as for everything else.

9. Yes — a hung tool is a core bug even if the eventual answer is correct: latency beyond contract breaks the turn's budget and the agent's plan. Correctness after the client gave up is a tree falling in an empty session.

10. Yes — soaks fail on p99, not only correctness: the tail is where agents retry and double-pay. A correct-but-slow system fails its users one percent at a time.

11. Yes — p99 observe over 200ms warm means the cache is lying about warmth (serving cold paths silently) or the "warm" is partial. Warm is a latency claim, and the SLO is its polygraph.

12. Yes — cold-start parse is a named phase (parse_ms) every tool can blame, not an anonymous stall: blame requires a name. Named phases make slowness honest and fixable.

13. Yes — every tool distinguishes cache_hit_ms from parse_ms: the two costs have different cures and different owners. Undivided time is undiagnosable time.

14. Yes — a tool that cannot break down its time is illegal on the hot path: unattributable latency is unauditable latency. Hot-path tools are profileable or refused.

15. Yes — the SLO is "fast enough that the agent does not retry," because a retry re-pays the call plus the confusion. Microbenchmark wins that don't move retry behavior are jewelry.

16. Yes — impatience retries cost more than a slow correct reply: the retry duplicates work, races the original, and doubles tokens. The SLO is retry-avoidance, not bragging rights.

17. Yes — the core emits a progress notification on work longer than ~100ms so agents do not double-call. Silence causes sprays; a heartbeat cures them.

18. Not banned — stdio carries JSON-RPC notifications, so progress rides the existing channel. Banning long tools from stdio would fragment the surface for no gain.

19. If notifications truly failed, banning would be a fragmentation tax — but they work, so it's moot: one transport, progress as notification. Uniformity preserved.

20. No — observe is capped by contract (deadline, T_max), not by stdio's worst case: emit progress and honor deadlines instead. Cap by physics, not transport poverty.

21. Yes — if the agent population retries at 30s, 25s is the safe default T_max: discovered from soak data, then fixed as law. Measure the clients, then set the number.

22. Discovered once (from retry-gap telemetry in soaks), then hardcoded: adaptive-per-client is planner strategy, discovered-default is engineering. Discover, then legislate.

23. Yes — adaptive per-client T_max is planner territory, outside the kernel: the kernel enforces a default and honors client-declared deadlines. Strategy outside, physics inside.

24. Client-declared deadline on every call, with a kernel default when absent: deadlines are per-intent facts only the client knows. Hardcoded-only ignores the one signal that matters.

25. Yes — every tool honors the declared deadline or refuses up front: accepting and then blowing a deadline is a contract violation worse than refusing at the door.

26. Yes — if parse+project cannot fit the deadline, refuse before parse starts: preflight arithmetic over known cache state. Never start work you've already failed.

27. Yes — preflight-deadline is the latency cousin of skip-before-mode: refuse before the expensive phase, from cheap facts. One pattern, two resources.

28. Yes — the first microsecond of every call is a preflight that may refuse: capability, skip, deadline, epoch, budget — all cheap, all before work. Refuse-before-work, generalized.

29. Yes — preflight is free: no parse, no IO, no SMT — only table lookups and arithmetic. The moment it costs, it's work, and work comes after checks.

30. Yes — IO-needing preflight has stopped being preflight and become a first work phase: declare it and budget it. The name matters because the contract differs.

31. Order: capability → skip → deadline → epoch → budget. Capability first (an unauthorized caller learns nothing), skip second (a skippable goal consumes nothing), then the resource checks.

32. The expensive ordering error is putting anything that parses before all five checks; among the five, only trivial table-lookups reorder. The waste you must avoid is parse-before-refuse, not skip-before-capability.

33. Yes — capability first because a disallowed tool must not even look at paths: authorization precedes attention, and it's the cheapest check with the strongest confinement. Permission before perception.

34. Skip-first saves only table lookups — trivially cheap; capability-first prevents an unauthorized caller from learning anything, including skip reasons. Authorization wins: skip cannot meaningfully precede permission.

35. Pick capability first: if you picked skip first, disallowed callers still probe the skip table and learn goal shapes — metadata leakage. Any order with budget last is fine; the first four are near-free.

36. Yes — RSS is a core budget with a hard refuse (rss_guard): memory exhaustion kills all tools at once, so it's a shared resource with shared law. Refuse beats OOM.

37. Yes — a daemon max_rss_mb every tool inherits, with per-call projections refusing work that would exceed it. One ceiling, every resident.

38. Yes — if pack can spike on a generated file, locate and scan inherit the same guard: the walker is shared, so its failure modes are shared. One guard at the walker, not three at the tools.

39. It's a memory rule (node_limit/rss_guard), triggered by a skip-shaped fact: the guard is law, the generated-file classification is a cheap predictor. Rules kernel-hard; predictors may be plugins.

40. Yes — files over N nodes refuse observe with a narrow-next (split the request, or edit-mode neighborhood): up-front refuse beats a clamped partial. Every observe tool inherits.

41. Both — a node cap (~25k nodes/file) and a byte cap (~1MB/file): nodes bound RSS, bytes bound tokens, and each escapes the other. Two caps, two resources, one refusal class.

42. Yes — a bytes-only cap still lets dense ASTs blow RSS inside the limit: bytes and nodes correlate poorly in generated and minified code. Hence both.

43. Yes — a nodes-only cap lets huge comment files blow tokens inside the node limit: trivia is node-cheap but token-expensive. Both caps, again.

44. Yes — both caps are kernel-hard refuses for all observe tools: node_limit and the byte guard, one error id each. Physics per resource.

45. VRAM is a third cap, but only the engine soak sees it — tools see shed kinds, not GPU telemetry. The degradation ladder translates resource pressure into availability.

46. No — a tool that never touches GPU should not refuse on a red VRAM soak; it serves until its own kind is shed. Tools respond to kind availability, not hardware weather.

47. Yes — a red VRAM soak disables apply-family first (the gate needs SMT) and leaves observe up: seeing is cheap, cutting is expensive. Shed from the sharp end.

48. Yes — "observe still works when apply is shed" is the winter-of-compute law for all tools: the agent keeps its eyes when it loses its hands. Read-only survives degradation by design.

49. Yes — shed order: SMT first, then apply, then interpret, then locate, then observe last. Shed the dangerous and expensive first; keep the cheap and safe longest.

50. Yes — that order is the all-tools degradation ladder: one sequence, every tool's availability derived from it. Load becomes a kind-level fact, not a per-tool surprise.

51. Yes — when a kind is shed, refused calls still fill the honesty pair with actual_kind=shed: degraded is declared, never silent. The pair survives load-shedding.

52. Yes — omitting shed tools from the runtime catalog makes agents spray illegal names and waste turns on ghosts. The catalog stays; the refuses explain.

53. Yes — a shed kind remains listed but refuses with next_call pointing at a live kind (or wait): the name resolves, the availability is honest. Ghosts are for deletions, not degradations.

54. Yes — a catalog that shrinks without notice is how agents lose all tools at once: their plans reference names that vanish mid-session. Name-space stability is a safety property.

55. Yes — get_session advertises which kinds are currently live: the live-kind bitmap is the control plane for degradation. Read the map before planning.

56. Yes — a live-kind bitmap is the control-plane field every tool assumes exists (session state, echoed on refuse): availability as one bit per kind. The cheapest possible status of the world.

57. Template applies shed with the judge — they are gated applies, and the cheaper theory still needs SMT capacity. Keeping them running would reopen the template backdoor exactly when defenses are weakest.

58. Yes — templates running after SMT sheds is the backdoor reopened under load: "it's just a template" becomes "it's the only thing that runs." Degradation must never degrade safety.

59. Yes — load-shedding never changes safety defaults, only availability: shed means "can't," never "may skip the gate." Availability is negotiable; safety is not.

60. Yes — "degraded but still gated" is the all-tools load law. The ladder changes what runs; it never changes what is required.

61. Yes — a soak injects RSS pressure and demands the ladder (shed order, honesty fields, no crash): pressure is the input, degradation is the expected output. Crash is the failing grade.

62. Yes — a soak injects a deadline and demands preflight refuse, not a partial lie: deadline_exceeded passes, truncated success fails. Refusal is the product under pressure.

63. First-class core tests, not extras: latency and memory soaks are the kernel's behavior under scarcity, and scarcity is the normal condition of agent loops. Skip them when green and you ship them red.

64. The first to hang in a real loop: the gate (unbounded solver time, hidden wait) with batch pack on a cold cache as runner-up. Both are timeout-blind today.

65. Soak the gate/SMT tool first: unbounded work, a hidden wait, and apply hanging behind it. The judge is the most hang-prone citizen.

66. Yes — determinism is a core promise for the same epoch and inputs: replay must reproduce the trace, or the audit recipe is fiction. Determinism is the audit's physics.

67. If pack is deterministic and interpret is not, everything downstream of interpret becomes unreplayable: apply, heal, the intent chain — the session's most expensive parts. Non-determinism poisons from its source.

68. Yes — a replay produces the same skip/observe/apply trace: same verbs, same ids, same verdicts. That is the recipe's test.

69. Bit-identical streams are not required — only identical honesty pairs, intent ids, and NodeRef sets: representation may vary, decisions may not. Replay compares semantics, not bytes.

70. No — omitted-order variation doesn't kill replay semantically, but it flaps the goldens with false diffs until CI learns to ignore real ones. Canonical order is the cheap fix.

71. Yes — histograms are sorted (by count, then kind) so replay cannot flap: an unordered histogram is a CI time bomb. Sorted collections are deterministic collections.

72. Yes — NodeRef sets are ordered by node_id: iteration order becomes definition, not accident. One canonical key per collection.

73. Yes — canonical order is a kernel law for every collection every tool returns: sorted by a declared key, always. Determinism by construction beats determinism by luck.

74. Yes — one tool returning hash-map iteration order has broken all-tools replay: its flapping pollutes the shared goldens. Lint it, fix it, freeze it.

75. Yes — timestamps are forbidden in tool bodies and live in the side log only: time is environment, not semantics. The body is the replayable truth; the log is the weather.

76. Yes — elapsed_ms in the body forces replay's clock-ignore mode: one known exception, stripped in goldens. Acceptable only because we already strip.

77. Yes — replay compares the stripped trace: no times, no RSS, no environment — verbs, kinds, ids, verdicts only. The stripped trace is the meaning; timings are the soak's.

78. Yes — the stripped trace is the all-tools golden and timings are a separate soak: semantics and performance tested in different files, for different reasons. Conflating them makes both flaky.

79. Yes — goldens refuse to store source, paths-as-prose, and CWE names: those are renderings and claims, not trace facts. Goldens store ids and kinds.

80. The smallest golden record: {kind, verb, epoch, result, id list} — five fields, fully replayable. Anything more is jewelry.

81. Yes — goldens storing marker text mean every STREAM bump breaks every tool's CI at once: the goldens become the schema's prisoners. Store semantics, not glyphs.

82. Yes — goldens store semantic ids (kinds, node ids, error ids), never marker strings: schema evolves, goldens survive. That is the freeze discipline's payoff.

83. Schema evolution is the reason goldens must be semantic: the enemy isn't the bump, it's coupling goldens to the rendering. Semantic goldens turn bumps from breakage into inheritance.

84. Observe tools inherit new markers automatically through the shared lexicon — no per-tool opt-in, or markers fragment across the belt. One lexicon, one inheritance.

85. Yes — when STREAM removes a marker, every tool's projector regenerates from the table: projectors are generated, never hand-maintained. Regeneration is the migration.

86. Yes — a marker freeze window exists so all tools move together: one release where additions land and removals regenerate everything atomically. Coordinated motion or chaos.

87. One release, extended only until regeneration completes — and regeneration is a build step, not a migration project, so one release is realistic. The window is short because it's generated.

88. Yes — rails mentioning marker glyphs is the compiler leaking schema into strategy: strategy binds to kinds; glyphs are rendering. Leak it and every bump breaks the plan.

89. Yes — rails mention kinds and ids only, never marker glyphs: glyph-free rails survive schema bumps for free. The compile-time version of semantic goldens.

90. Yes — glyph-free rails are how schema bumps stop breaking all tools: the strategy layer is schema-blind by construction. Bumps become daemon-internal.

91. Yes — the schema prefix hash rides get_session so clients detect a bump without a fat reply: one field, the client's tripwire. Cheap detection, no payload.

92. Yes — if the hash changes mid-session, every tool refuses until the client acks the new schema: schema_mismatch, one refuse, no mixed-grammar session. The ack is the re-read.

93. Yes — mid-session schema bumps are illegal; only process start may change grammar: a session is a language contract. Change the language, restart the process.

94. Yes — we refuse to dlopen a new grammar mid-session for the same reason: the session's observation was made under the loaded grammar. Grammar-load is a birth event.

95. Yes — grammar-load is a process-start event every observe tool inherits: languages available at boot, stable for the process's life. Availability is a boot fact.

96. Yes — if a grammar fails to load, all tools for that language refuse with the same error id: one failure, one name, every surface. Shared errors, shared recovery.

97. Yes — unknown-language is one error id across pack, query, scan, and nav: the recovery (install or skip) is identical, so the id is too. One brain for all tools.

98. Yes — a shared error id catalog is the all-tools recovery language: agents learn one recovery brain, not N. The catalog is the curriculum.

99. Yes — every refuse carries error_id, retryable, next_call; prose is optional decoration, never load-bearing. Machine recovery from machine fields.

100. Yes — optional prose retires the per-tool error essays that drift: docs render from the catalog, clients act from the ids. Essays were the old interface.

101. The first ten: capability_denied, skip_matched, deadline_exceeded, rss_guard, node_limit, epoch_mismatch, context_loss, clamped, same_payload_retry, not_found.

102. Continued: no_supported_match, stale_hash, verify_failed, gate_unavailable, apply_shed, schema_mismatch — bringing the named count to sixteen (the ledger's "fifteen" undercounted schema_mismatch's slot).

103. (Continuing:) context_loss → lower threshold; clamped → narrow; same_payload_retry → never (same payload); not_found → observe or list_roots; no_supported_match → success, no recovery. The five recovery-semantic anchors.

104. (Continuing:) stale_hash → repack; verify_failed → fix intent; gate_unavailable → wait or human; apply_shed → wait; schema_mismatch → ack and re-read. Sixteen named, each with one recovery verb.

105. The genuinely missing id is session_reset — nothing in the fifteen names "the world restarted and your ids are void," and restarts are certain. It becomes the seventeenth (with path/language filling sixteen and eighteen per the ledger's numbering).

106. Yes — path_out_of_workspace, inherited by every tool that might take a path (observe-kind, per pathless apply): the workspace perimeter as one id.

107. Yes — language_unsupported, inherited by every observe tool: one id for the grammar gap, boot-time declared.

108. The frozen twenty: capability_denied, skip_matched, deadline_exceeded, rss_guard, node_limit, epoch_mismatch, context_loss, clamped, same_payload_retry, not_found, no_supported_match, stale_hash, verify_failed, gate_unavailable, apply_shed, schema_mismatch, session_reset, path_out_of_workspace, language_unsupported, build_mismatch. Twenty, frozen, all with one recovery verb each.

109. Yes — id 21 requires two tools needing it before it's added: the second-consumer rule applied to errors. The catalog grows by evidence, not imagination.

110. Yes — a frozen catalog is how agents learn one recovery brain for all tools: twenty failure verbs, one response grammar. Memorizable, therefore usable.

111. Yes — retryable=true means one thing everywhere: the same call is legal after a wait or a state change, per the enum. One bit, one semantics.

112. Yes — overloading retryable ("wait" for deadline, "repack" for epoch) has broken the bit: same word, different actions. Split it into the enum.

113. Yes — retryable becomes an enum: wait, repack, narrow, recompile, never. Five recoveries, exhaustive, machine-readable.

114. Yes — that enum is the only recovery instruction every tool may give: next_call renders it, clients execute it. Recovery grammar, frozen like the ids.

115. The enum wins — next_call is a rendering of the verdict, and renderings cannot contradict their source. Generate, don't author.

116. Yes — next_call is generated from the enum so they cannot disagree: the hint is a function of the verdict, not an opinion. Witty hints die here.

117. Yes — generated next_call stops the witty per-tool hints that drift: one renderer, twenty ids, five recoveries. The all-tools tone is boring by design.

118. Yes — not_found on locate renders next_call = observe(comprehend) on the same file: the name is missing from the observation, so re-observe (or lower threshold). One rule, one render.

119. Yes — not_found on a missing file never renders observe; it renders the workspace listing kind: the file doesn't exist, the map does. Different miss, different recovery.

120. Yes — we lack a workspace-list kind, and that's why agents raw-ls: the catalog forgot the front door, so clients escape through the shell. The gap recruits the competing core.

121. Yes — raw-ls is an escape from the core for a job the catalog forgot, and every escape trains the agent that escaping works. Close the gap or lose the perimeter.

122. Yes — a tiny observe-kind list_roots exists so all later tools stay inside the daemon: roots in, structure out, no walker needed. The front door, finally installed.

123. Yes — list_roots is a projection of the workspace config, not a walker: it reads configuration, not files. Cheap, cacheable, safe.

124. Yes — list_roots prevents raw filesystem tools from becoming a competing core: the last excuse to ls outside the daemon is gone. Confinement by completeness.

125. Yes — a path outside roots emits path_out_of_workspace from every path-taking tool (observe-kind), including preflight on apply's bound intents. The perimeter is one error, everywhere.

126. Yes — apply never sees a path, so path_out_of_workspace lives only on observe and preflight: the error's home proves the confinement. Absence of argument, presence of law.

127. Yes — pathless apply proves confinement by construction for apply-kind tools: you cannot point at what you cannot pass. Construction beats inspection.

128. Yes — locate names resolve only inside the current observation's files: search is scoped by what was observed. Scope is the honesty of search.

129. A name matching a file not in epoch is not_found plus a hint to observe that file — the miss names the next observe, never silently widens. Recovery as pointer, not expansion.

130. Cross-file locate is a superpower if explicit (roots= passed) and a silent second walk if implicit: the power is fine, the silence is the sin.

131. Yes — cross-file locate is explicit-only (roots= or a widening call), never implicit: widening is a decision, not a typo's side effect. Explicit widening, one walker.

132. If implicit, a typo in query_ast_node would search the whole repo on every miss — the spray the kernel exists to prevent, launched by accident. Implicit widening is the typo amplifier.

133. Yes — a typo stays bounded by the current file unless roots= is passed: bounded default, explicit widening. The typo's blast radius is the default scope.

134. Yes — roots= is a dangerous argument, capability-gated for all locate tools: widening is a power public presets don't grant. Gate the argument, not the user.

135. Yes — public presets forbid roots= wider than the already-observed set: inspection cannot widen, only request. The workspace law at the argument level.

136. Yes — "cannot widen observation without an observe call" is the workspace law for all tools: widening is always a declared observe, never a side effect. One gate for scope.

137. Yes — a multi-file walk is still one walk if it is one walker invocation over a declared set: the metric counts invocations, not files. Batching is one walk by definition.

138. Walker invocations: walks_per_turn counts invocations (the pipeline fact); file counts appear separately as the batch cap and budget fact. Two numbers, two jobs.

139. Yes — counting invocations keeps a 40-file batch pack legal: one call, one walk, one honesty envelope. That's batching's whole point.

140. Yes — counting files would punish honest batching and reward 40 hidden single-file packs, each "legal," collectively a spray. The metric must reward the batch.

141. Count invocations for walks_per_turn, count files for the cap and budget: invocations measure hidden walks, files measure monolithic calls. Both metrics, both places.

142. Yes — batch observe carries a file cap so one call cannot eat the turn: the cap is the batch's honesty about the budget. Eight files, then refuse.

143. The cap is 8 (16 for small files), not "until budget": a fixed cap is preflightable and auditable; "until budget" reintroduces maybe-partial. Eight, kernel-hard, preset-adjustable.

144. Yes — "until budget" reintroduces maybe-partial batches that downstream tools misread as complete: partial-by-clamp is the old lie at batch scale. Fixed cap or up-front refuse.

145. Yes — a batch that would clamp refuses up front rather than returning a silent subset: whole-batch contract or refusal. A subset is worse than a no.

146. Yes — up-front batch refuse is the honesty law at workspace scale: batch atomicity is the batch's entire value proposition. Partial batches are context_loss in a costume.

147. Yes — the client passes an explicit file list, never a glob, so the core cannot surprise-expand: expansion is the client's decision. Globs, if any, expand in preflight with a receipt.

148. Yes — if globs exist, they expand in preflight and refuse when expansion exceeds the cap: the expansion is declared before the walk. Expansion with a receipt, never a surprise.

149. Yes — globs are a convenience plugin that public presets omit: surprise-expansion is an edge hazard. Explicit lists on the public plane.

150. Yes — Fluency is forbidden from emitting globs, only explicit paths traceable to a prior list_roots or observation: no wildcards in plans. Every file in a plan has a provenance.

151. Yes — "list then observe named files" is the only legal workspace playbook: roots, then names, then pack. Every expansion visible in the trace.

152. Yes — that playbook makes every observe tool cheaper because expansion is gone: no surprise files, no cap roulette, no partial batches. Predictability is compression.

153. Yes — the H_node cache key includes grammar version, schema hash, and file digest: three key parts, three staleness classes. Missing any one serves stale truth.

154. Yes — without grammar version, all observe tools serve stale shapes after an upgrade: the new parser's world read through the old cache. Shape-staleness, invisible and total.

155. Yes — without schema hash, we serve old markers under a new prefix: the rendering lies about its grammar. Marker-staleness.

156. Yes — without file digest, we serve a previous save as current epoch: the world moved, the cache didn't. World-staleness.

157. Yes — all three key parts are kernel-hard on every cache read every tool performs: the cache module enforces, tools cannot forget. One key format, no exceptions.

158. Yes — a miss that parses then fails to write is a core incident, not a shrug: the next caller re-pays the walk while the miss rate silently rots. Log it, alert it, fix it.

159. Yes — a read-only cache leaves every tool working, only slower: cache_hit=false, parse-on-miss, honesty intact. Degradation, not failure.

160. Yes — read-only-cache is a required soak because some agents will mount the db without write: their hostile environment is your test case. Design for the hostile mount.

161. Yes — a corrupt cache row is skipped and reparsed, never a crash: the cache is an optimization, and optimizations may degrade but never kill. Skip-corrupt-row is reliability law.

162. Yes — skip-corrupt-row is all-tools reliability: one bad row cannot take down the walker, the session, or the belt. The cache serves; it never governs.

163. Yes — cache writes are atomic per file digest so a killed daemon cannot poison all tools: one row per digest, committed whole. Poison is per-key, never per-database.

164. WAL is a kernel decision every tool inherits, not a deploy flag: shared-cache durability is correctness, not preference. Kernel-hard on.

165. Yes — if hosts can turn off WAL, a host can silently break every tool's durability: the flag becomes the failure. Some settings are too load-bearing for config.

166. Yes — WAL is kernel-hard on, like the safety skips: durability sits in the same class as honesty. Not negotiable by preset or host.

167. Kernel-hard: WAL on, atomic per-digest writes, the three-part key. Host-tunable: cache size, mmap, read-only mount. Durability is law; performance is preference.

168. mmap is a speed win that becomes an RSS trap on large repos (page cache counts against the ceiling): it's a trade, and trades belong on the shed ladder.

169. Yes — mmap sheds on the memory ladder before observe sheds: drop the mapping, keep the reading. Fast IO is the first luxury to lose.

170. Yes — unmapping falls back to read() without a code change, and that fallback is the test that cache IO lives in one module. Encapsulation verified by degradation.

171. Yes — the no-code-change fallback is the test: one IO module, one switch. If degradation needs a patch, the module leaked.

172. Yes — tools never import rusqlite, only the cache module: the database is the kernel's private. Same family as no-Tree-sitter-in-tools.

173. Yes — a tool crate depending on sqlite has escaped the core: it holds its own persistence truth. Lint it dead.

174. Yes — "one IO crate" is the sibling of "one walker" and "one mutator": parse, persist, mutate — the three monopolies that make inheritance possible.

175. The five proposed (walker, cache, session, mutator, gate) omit lexicon, catalog, and errors — three omissions that each fork a vocabulary. All eight are load-bearing.

176. Yes — without lexicon as a module, tools start spelling kinds again: per-tool enums return and the vocabulary forks. Lexicon is the shared language's home.

177. Yes — without catalog, allowlists fork: name-based presets drift from kind-based ones, and renames become escapes. Catalog is the single table's home.

178. Yes — without errors, refuse payloads fork: per-tool hint dialects return and the recovery brain splits. Errors is the recovery language's home.

179. The eight frozen: walker, cache, session, mutator, gate, lexicon, catalog, errors. Eight modules, every tool a client of them.

180. Yes — a ninth module must displace one of the eight: fit-or-displace, the kernel's zero-sum rule. No ninth free lunch.

181. Yes — displacement is how the core stays optimized when a new idea arrives: the newcomer must outrank an incumbent in the same commit. Displace or stay out.

182. If STREAM needs a ninth, the best displacement is catalog folding into lexicon (both vocabularies — kinds and tools), freeing the slot for the stream module. Unification buys the room.

183. The daemon computes J for every turn, every tool: the cost model must live where enforcement lives, or raw MCP clients ignore it. Kernel-priced, kernel-enforced.

184. Yes — Fluency-only J means raw MCP clients ignore the mission budget and the model is advisory-only. Compute where you enforce.

185. Yes — the daemon refuses a call whose projected J exceeds remaining mission budget: the mission wallet enforced at preflight. One more cheap check at the door.

186. Yes — projected J is a preflight check for all tools, alongside deadline, epoch, budget, skip, capability. All cheap, all before work.

187. Project T from the last similar file (digest-bucketed size class, cache-hit state): history includes your own parse speeds and beats byte-guessing. Byte-guess is the cold-start fallback.

188. Yes — a wrong guess punishes honest tools with false refuses, which is exactly why J refusals start advisory. Measure the guesser before trusting it.

189. Yes — advisory in v1, kernel-hard only after the guess error rate is measured: an unmeasured enforcer is a random gate. Teach first, legislate after evidence.

190. An advisory cost is a teacher for Fluency, not a useless field: the compiler reads realized J and improves plans while the kernel learns its own error rate. Teaching now, enforcing later.

191. Yes — every reply carries realized_J so the compiler can learn: the plan's grade attached to the work. Learn from receipts, not vibes.

192. Yes — realized_J in the body raises T by its own tokens, the observer taxing the observed. The fix is location, not deletion (193).

193. Yes — realized_J lives in the session digest, not every tool body: control-plane again. Learning data is session data.

194. Yes — the standing pattern: anything used for learning goes to control-plane, never data-plane. The session is the school; the replies are the work.

195. A correct skip is a good S — a cheap decision, the system working as designed. Cost models should reward the cheap win, not tax it.

196. Yes — J should reward skip: skipped calls priced near zero make the compiler prefer the cheapest correct path. The model teaches what it prices.

197. Yes — skipped S=0, observed S=1, apply S=2: the compiler prefers skip-then-observe-then-apply, which is the correct order anyway. Weights as pedagogy.

198. Yes — weighting S by kind optimizes all tools by making sprays expensive in the model: fifteen observes cost what one apply costs. Sprays priced out of the plan.

199. A clean refuse is successful enforcement, not an E: the safety system working is not an error. E must mean broke, not blocked.

200. If refuses counted as E, the compiler would learn to avoid legal refuses like skip_matched — i.e., to avoid the kernel's own guardrails. The cost model would fight the safety model.

201. Yes — E means crash, panic, or invariant break, never a clean refuse: damage, not discipline. Definitions must not be enemies.

202. Yes — that definition stops the cost model from fighting the safety model: safety refusals are S-priced, breakage is E-priced. Incentives aligned by definition.

203. Yes — a panic in any tool increments a process-level E and sheds apply: a process that panicked once cannot be trusted to cut. Distrust is per-process.

204. Yes — one panic in locate is enough to distrust apply in the same process: shared memory means shared fault. The process is the trust unit.

205. Yes — restart the daemon after E>0 rather than shed piecemeal, so all tools return to a known state: clean restart over limping kernel. Nuclear, uniform, honest.

206. Yes — restart-on-invariant is the nuclear all-tools recovery: one policy, no partial trust. The cost is latency; the benefit is certainty.

207. Agents survive a restart only if the epoch persists — otherwise the session amnesias and every client-held id is void. Persistence is the survival kit.

208. Yes — epoch persists in SQLite so restart does not amnesia every tool: observation metadata survives, identities stay valid. The cache is the crash memory.

209. Persisting last intents is a restart hazard — a disk copy of a mutation plan that should die with the process: stale intents are a loaded weapon. Don't persist.

210. Faster recovery is not worth a persisted mutation plan: applying a plan built for a pre-restart world outweighs the saved turn. Observation metadata only.

211. Pick made: persist observation metadata (epoch, digest, threshold, session state), never intents. Recovery reads the map; surgery re-derives the plan.

212. Yes — apply-after-restart then requires a fresh interpret for all apply tools: re-derive the intent in the new process, then cut. One extra turn, bought safety.

213. Yes — fresh interpret after restart is the safety we want, even though J rises: a re-derived intent is a re-verified intent. The J cost is the insurance premium.

214. Yes — a restarted daemon advertises session_reset=true on get_session so Fluency recompiles: the flag is the handshake. First read after any gap.

215. Both — a digest field for happy readers, and session_reset as an error on the first mutating call that ignores it: the field informs, the refuse enforces. One truth, two doors.

216. Exactly: field on get_session, refuse on the first mutating call from a client that didn't read it. The refuse is the field's teeth.

217. Yes — the first post-restart apply refuses with session_reset even if the client sends old intent ids: void ids never cut. The refuse teaches the recompile.

218. Yes — that refuse keeps all apply tools correct across crashes: no void intent ever reaches the mutator. Correctness by refusal.

219. Single-session first: one daemon, one client, one epoch namespace — simpler tools, no locks, honest availability. Multi-session is earned later.

220. Yes — single-session means all tools are simpler at the cost of one agent at a time: for the private plane, the right trade. Simplicity is the soak we can pass today.

221. When multi-session arrives: the cache is shared (content-addressed, per-digest) and the session is not (per-client epoch, budget, intents). Share the world, never the plan.

222. Two sessions apply to the same file only through a core lock: otherwise one epoch's write invalidates the other's observation mid-splice. The lock is the truth-maintainer.

223. Yes — a per-file apply lock every apply tool takes through one lock API: no ad hoc mutexes, no double-writers. Locks are kernel vocabulary.

224. If observe runs during apply, locate serves a torn epoch — half old world, half new. Torn reads are concurrency's split-brain.

225. Observe snapshots the pre-apply digest (wait as fallback): the reader gets a consistent, declared-pre-apply view rather than a torn one. Labeled staleness beats unlabeled tearing.

226. Snapshot is all-tools read concurrency, honest because the reply declares "pre-apply view": not a lie if labeled. Wait is the fallback when "current" is required.

227. Wait is simpler honesty but a latency spike on the observe SLO: under apply pressure, every reader pays the writer's time. Snapshot first, wait as fallback.

228. Pick snapshot: the tools that get worse are those needing "now" (a fresh verify after apply) — they re-observe, which is correct anyway. Everyone else reads unblocked.

229. Yes — public presets ship single-session: we don't ship locks we haven't soaked. Multi-session is private-plane, post-soak.

230. Yes — single-session-first is optimizing the core without pretending at fleet scale: earn the lock, then ship it. Honesty about scope.

231. Yes — every lock goes through one lock API, never ad hoc mutexes: ordering and deadlock detection live in one place. Concurrency is kernel grammar.

232. Yes — an ad hoc mutex in a tool crate is a competing core: private concurrency truth, unauditable orderings. Lint it out.

233. Yes — a deadlock soak: a cycle of observe-apply-observe across two files, two sessions, demanding detection or refusal, never a hang. If we can't write it, we're not ready.

234. Correct — an unwritable deadlock soak means we're not ready for multi-session on any tool: untestable concurrency is unshippable concurrency. The soak is the license.

235. Fail-closed: an unavailable lock API refuses apply — unlocked fallback is the ungated-apply bug class. Load-bearing mechanisms don't vanish gracefully.

236. Yes — unlocked fallback is the same bug class as ungated apply: a safety mechanism that disappears exactly when things fail. Fail-closed or don't ship.

237. Yes — fail-closed means a missing kernel module sheds that kind, never best-effort: absence is unavailability, not improvisation. Missing mutator means no apply, cleanly.

238. Fail-closed modules: mutator, gate, lock (their kinds refuse outright); cache write degrades to parse-only, declared. Hands refuse; eyes degrade.

239. Yes — observe may fail-open on cache-write miss (parse-only, cache_hit=false, honest): reading can degrade, writing cannot. The asymmetric ladder again.

240. Yes — fail-open observe plus fail-closed apply is the degradation ladder in reliability form: eyes degrade, hands refuse. One sentence, whole architecture.

241. Yes — Cal/maturity pins stay off the compile path for every tool including Fluency: learned weights never gate a hot path. Calibration is load-bearing but cold.

242. Yes — a tool loading a learned policy at runtime has put SGD on the hot path: inference cost, drift, and unauditable decisions inside the kernel. Forbidden.

243. Yes — all tools are forbidden from reading a weights file in-process: no Q in the daemon, ever. The daemon is deterministic law, not learned opinion.

244. Yes — "no learned parameters in the daemon" is kernel-hard for all tools: determinism (66) and auditability both require it. Learning belongs to clients.

245. Yes — Fluency may load Q offline before compile, provided the daemon never sees Q: the compiler may be smart, the kernel must be boring. Division of intelligence.

246. Yes — a bad Q can still spray illegal tools, and the enforcer must catch them: the compiler proposes, the kernel disposes. Hostile Q is a design assumption, not a surprise.

247. Yes — that is the standing defense: compiler may be wrong, kernel still refuses. Trust the boundary, test the boundary.

248. Yes — a hostile-compiler soak emits illegal next_calls and demands kernel refusal for all kinds: the proof that Fluency is not the safety boundary. The kernel's exam.

249. Confirmed — the hostile-compiler soak is the all-tools proof that Fluency isn't the safety boundary: safety that depends on a pluggable brain's good behavior is not safety. Attack the planner, grade the kernel.

250. The five: apply without intents, interpret without observe, pack on context_loss without lowering threshold, same-payload retry, path outside roots. Each illegal at a different preflight layer.

251. Sixth: edit-mode without node_id. Seventh: apply with client-authored intent JSON. Both should be type-level illegal already; soak that they're runtime-refused too.

252. Then yes — the schema is the real first enforcer, and the kernel is the second: two doors, one predicate. The soak confirms both hold.

253. Yes — keep both schema-forbid and kernel-refuse: the schema stops well-formed clients cheaply; the kernel stops everything else. Defense in depth on the same law.

254. Good, and not a second kernel — provided both are generated from the same catalog table: one source, two renderings (types and runtime checks). A hand-written schema would be the fork.

255. Yes — the generated schema is the same kernel viewed as types: predicates expressed in the type system and at runtime, from one table. Two faces, one law.

256. Approve both from one source: generated types plus kernel refuse; cut only the hand-written schema. The diet removes the third, forked face.

257. Yes — cut the hand-written schema, keep generated types plus kernel refuse: the all-tools API diet. Three faces to two, zero drift.

258. Yes — clients that cannot speak the generated schema are left behind at the freeze window: supporting two schemas is supporting two cores. The window is the migration contract.

259. Yes — leaving old clients behind is how we stop supporting two cores: the freeze window is the funeral schedule. Grief bounded by calendar.

260. One schema major per year, two only in crisis: migrations consume the ecosystem's attention, and attention is the scarcest token. One, planned; two, exceptional.

261. One. Two majors in a year means every tool spent the year migrating instead of inheriting.

262. Yes — with zero majors, we only add optional fields for twelve months: additive-only is compatibility mode. Growth without migration.

263. Optional fields are compatibility that becomes a junk drawer if they never resolve: optional is a state, not a home. Every optional field is pending a verdict.

264. Yes — optional fields expire after one major: required or deleted, no third state. The drawer has a cleaning schedule.

265. Yes — field expiry is a core RFC, never tool-local: the schema is shared grammar, and grammar changes are everyone's business. One body decides, all tools inherit.

266. Expire first: the reduction_ratio prose echo (set 2's dead field, still lingering) — no playbook reads it, and humans derive it from raw minus stream. Its deletion shrinks every observe reply.

267. Expire first from arguments: the backend-name argument on interpret (router-owned since set 3) — removal shrinks every playbook and closes the laundering hole. The request becomes session preference.

268. Ranked by tools-shrunk: (1) reduction_ratio prose (every observe reply); (2) per-node rank scores (every stream); (3) content_hash per locate hit (moves to session index); (4) positions in comprehend (human gift). Top three shrink the belt.

269. Yes — after expiry, Fluency rails regenerate in the same commit as the kernel: generated surfaces and grammar move atomically. A split PR merges a kernel the compiler can't speak.

270. Same-commit regenerate is all-tools atomicity, and it's not oversized because regeneration is a build step, not hand-editing: the PR is the kernel diff, the generated files ride along. Atomicity at generate-cost.

271. If we split PRs, we merge a kernel that cannot be spoken by the compiler — a window where every tool is mute. The window is the bug.

272. Yes — CI refuses a kernel change whose generated rails and descriptors are dirty: un-regenerated files are stale truth. Dirty means blocked.

273. Yes — dirty-generated is a release blocker by definition: the surfaces disagree with the kernel, and disagreement is drift. Drift is failure.

274. Yes — humans are forbidden from editing generated files, with a CI-greppable header: the no-trespass sign with teeth. Generated or refused.

275. Fail, never revert: the human must see the error, not discover a silent undo — reverting hides the lesson and breeds repeat offenses. The red build is the teacher.

276. Yes — fail, never revert: all tool surfaces stay honest because the failure is visible and the edit never smuggles through. Honesty is a failing build.

277. All of them, 100%, because none should need a network: offline is the design, not a degraded mode. The plane is the product.

278. Correct — all tools must be 100% offline: the network was never a dependency, and a tool that needs it has left the plane. Offline-complete is the invariant.

279. Yes — a tool with a TLS stack has violated the offline kernel: the capability alone is the breach, used or not. Presence is guilt.

280. Yes — the allowed crate graph excludes HTTP clients for every tool crate: the dependency lint enforces the offline law. No reqwest in the daemon, ever.

281. Yes — the crate-graph CI keeps Astra (or any backend) off interpret forever: the link is impossible, not merely forbidden. Architecture beats policy.

282. Yes — CI lists the forbidden doors: reqwest, hyper, ureq, isahc, tonic-client, and any explabs client. Name the known doors, then close the class.

283. Fail closed on unknown net crates, not a maintained denylist: new crates appear weekly and a denylist is always one release behind. Deny by capability, not by name.

284. Yes — failing closed on network capability in Cargo features beats a name denylist: capability detection generalizes; names drift. Close the class, not the instances.

285. Yes — the daemon Cargo.toml carries the banned-network lint all tool crates inherit: one lint, whole belt. Inheritance at the build level.

286. Yes — tests may mock a clock but never need a mock net: time is environment, network is architecture. The suite stays honest by not needing the lie.

287. Approve the exception: explabs_llm tests live in a crate the daemon does not link — tests of clients, not of tools. The wall is the workspace boundary.

288. Yes — the exception is a separate workspace crate with no path-dep into the daemon: isolation verifiable by CI. Optional network stays out by construction.

289. Yes — workspace-crate isolation keeps optional network out of all tools: the daemon cannot link what it does not depend on. The graph is the wall.

290. Yes — when a user asks to "hook Astra to interpret," the crate graph is the answer, not an argument: the link is impossible by build, and rebuilds are not feature requests. Architecture as the closing statement.

291. Yes — the kernel exposes no hook point where a token could enter interpret: no backend injection, no plugin slot in the ranking path. Absence of the door.

292. Yes — no hook point is stronger than a runtime if-key-then-mock: the if-key is a door with a bouncer; no hook is no door. Build-time beats run-time.

293. Yes — deleting hook points is an all-tools optimization because every tool loses a way to launder a backend: fewer doors, fewer lies. Removal as feature.

294. The remaining accidental hook points: a config-driven "backend" string on interpret, an open ranker trait someone could implement remotely, and the debug dump that prints structure. Three tickets, all removals.

295. As removal tickets: delete the backend config string (router-owned), seal the ranker trait to kernel impls, redact the debug dump. Each closes a future wire-by-accident.

296. Yes — the ranker lives in the kernel so scan and pack cannot invent a second rank: one score, one owner. Two scores are two realities.

297. Yes — pack thresholds and interpret ranks from two scores means agents see two realities: kept by pack, emphasized by interpret, disagreeing. One score or one lie.

298. Yes — one score, keep_probability, feeding threshold, rank, and the omitted histogram: three consumers of one truth — the promotion rule's textbook case.

299. One score is all-tools consistency, and the loss of specialized ranking is recoverable via named projections; lost consistency is not recoverable at all. Consistency first.

300. Yes — specialized ranking is a named projection of the same score (risk-tint = score × declared weights), never a new number. Specialization renders; it does not re-measure.

301. Yes — agents never see the raw score, only kept-vs-omitted and the rank order of kept: the score is kernel state, not client data. Opacity is anti-gaming.

302. Yes — hiding the raw score stops agents gaming the threshold per tool: a visible score is a bidding target. The disclosure is the attack surface.

303. Yes — soaks see the raw score under the debug capability so we tune without teaching agents to tune: instruments for the owners, verdicts for the users. Two audiences, two planes.

304. Yes — soak-only fields are a debug capability, absent from public presets: measurement without disclosure. The lab has instruments the kitchen doesn't.

305. Yes — the debug capability also gates elapsed_ms breakdowns: totals public, internals private (306). One capability, all instrumentation.

306. Yes — debug off still returns elapsed_ms total, just not the breakdown: the client's SLO data, not the kernel's diagnosis. Public timing, private anatomy.

307. Yes — total public, breakdown private: all-tools privacy for internals, SLO honesty for clients. The same split as stream-versus-recipe.

308. Other soak-only fields: RSS delta, cache keys, lock wait times, SMT clause counts. Four instruments, one capability.

309. Yes — SMT clauses leaking into a public reply leak program structure that pack compressed away: the gate would undo the compressor's privacy. The judge's evidence is the file's substance.

310. Yes — gate replies are limited to verdict, scope, and error id for every gated tool: the judgment, the jurisdiction, the failure. No testimony, no exhibits.

311. Approved for all tools: no clause dumps, no symbol names, no paths in gate replies. The gate speaks verdicts, not essays.

312. Yes — a developer needing clauses uses a debug-only dump that is not a public MCP tool: private instrumentation, tty-gated. Evidence for the owner, verdicts for the agent.

313. Yes — "debug is not a public tool" keeps autonomy-edge inspection-only while soaks run privately: the boundary is a capability, not a hope. Both worlds, one kernel.

314. Yes — private debug tools still inherit skip, epoch, and path confinement: debugging is not an exemption from citizenship. The cage applies to the keepers too.

315. Debug that bypasses confinement is a second core — cage it, never delete it: same kernel, extra fields, same laws. Developers get more data, never more powers.

316. Yes — cage: same kernel, extra fields, all-tools law even for developers. The developer's debugger is a citizen with a flashlight.

317. If a comment-only edit changes H_node, every cache-keyed consumer breaks: locate serves stale misses, apply throws false stale_hash refusals, the session index churns. Trivia churn breaks the belt's whole memory.

318. Yes — H_node ignores trivia so locate and apply survive comment noise: identity is semantics, not serialization. Churn-resistance is the hash's contract.

319. Yes, marginally — trivia-blind hashes collide a little more, but node_id remains the unique selector and hash_match_count declares collisions. Collision is a cheap field; churn is a fleet-wide storm.

320. Churn costs all tools more: every comment edit invalidates caches, refuses applies, and re-walks — per-save, fleet-wide. Collisions cost one disambiguation. Churn is the expensive failure.

321. Pick: churn-resistant (trivia-blind) H_node, node_id as the unique selector, collisions declared. Set 1's position, now with the failure modes priced.

322. Yes — already picked; the remaining work is making every tool actually key on node_id. The law exists; the citizens lag.

323. Yes — a tool still keying caches on hash alone is the worst churn citizen: it re-pays the invalidation storm the hash design exists to prevent. Lint for hash-only keys.

324. Yes — the locate API returns node_id first, hash second: field order as pedagogy, because authors copy the first field into their keys. The signature teaches.

325. Yes — field order as pedagogy is all-tools API design: the first field is the one you're meant to keep. Grammar that teaches correct usage.

326. Yes — content_hash is omitted from default replies (it lives in the session index) and appears only in edit-mode: smaller observe for all, stale detection intact where it bites. One witness, held centrally.

327. Omission shrinks every observe reply while apply keeps stale detection through the session index: the witness lives centrally, not per-hit. Smaller and no weaker.

328. Yes — content_hash in the session index, not in every locate hit: one copy, many pointers. Control-plane again.

329. Yes — the session index is the only place full NodeRefs live; tools return ids into it. The session is the address book.

330. Yes — ids-into-session-index is the Jarvis move at node scale, for all tools: pointers instead of payloads. Compression of the coordinate space.

331. If the index were dropped on clamp, later tools would lose their ids and locate would go blind — so the index must be protected from the clamp. The casualty list is a design decision, not an accident.

332. Yes — clamp never drops the index, only stream text: the control plane survives every budget cut. Ids are cheap; prose is expensive; cut prose.

333. Yes — index-stays-stream-goes is the all-tools law for locate after a fat observe: addresses survive every truncation. You can always point, even when you cannot quote.

334. Max index size before refusing observe up front: ~5k nodes per session — beyond that, narrow the request. One number, preflightable, adjustable by preset.

335. Yes — an index bigger than the stream has inverted compression for the control plane: more spent on coordinates than content. The index stays a fraction of the stream.

336. Yes — the index stores only kept nodes, never omitted: omitted nodes pay no index rent. The index mirrors the observation, not the file.

337. Yes — locate on an omitted node returns not_found even if the walker saw it: omitted means invisible to all tools until the threshold drops. The observation is the world.

338. Yes — that is the honest answer: the walker's memory does not exist for tools; only the observation does. Invisibility by declaration, never by lying.

339. Yes — a lower-threshold pack rebuilds the index rather than appending: the observation changed wholesale, so its index is new. Append would mix epochs.

340. Rebuild preserves epoch honesty: the new index belongs to the new observation, old ids declared void, every locate tool rebinds. Append would serve a chimera.

341. Rebuild, epoch increments, id-holders repack — accept the J cost, because the alternative is the split-brain bug. Correctness is worth a turn.

342. Yes — lowering threshold costs like a new observe so agents don't yo-yo it: real cost is the natural rate limiter. Make the dial expensive to spin.

343. Yes — threshold yo-yo is a budget attack and gets rate-limited per session: repeated cycles burn walks for nothing. Cap the spin.

344. Kernel-hard after N lowers (the attack shape), plugin-grace for the first recoveries: the set-3 split — attacks get law, recovery gets grace.

345. Yes — kernel-hard after N because it's a budget attack all observe tools suffer: the walk is shared, so the abuse is shared. Shared victim, shared law.

346. N=3: two legitimate recoveries, the third free, the fourth rate-limited. Three is the recovery budget.

347. Both — J charges the extra S (compiler-side cost) and the kernel caps after N (raw-MCP-side law): every abuse priced twice. Defense in depth against yo-yo.

348. Confirmed — both: cost for the planner, cap for the raw client. The coached and the uncoached get the same protection at different layers.

349. Yes — an identical observe within one epoch must be a cache hit with an identical stripped trace: idempotency is the memo's proof. The second call costs a lookup.

350. Yes — a second walk without invalidate breaks walks_per_turn: the memo failed or was bypassed. A core bug, full stop.

351. Yes — the kernel short-circuits identical observes to the memo for every observe tool: same kind, files, threshold, mode → same answer, zero work. Idempotency by construction.

352. Identical means the full observation contract — same kind, same file set, same threshold, same mode: the digest's own fields are the memo key. The digest is the key.

353. Yes — a different mode (comprehend vs edit) is a different observation and a second walk: the contract differs, so the answer differs. Modes are contracts, not moods.

354. Edit-mode needs verbatim bytes — a projection of the same walk's retained spans if the walker kept them, else a second parse. The question is retention (355-363).

355. Yes — if the walker retained spans, edit-mode is a projection without a second parse: the bytes were already read once. Retention buys walks at memory's price.

356. The trade: spans retained means RSS up, walks down; spans dropped means the opposite. Resolution is size-based policy, not a single verdict (362).

357. Retain-on-apply-likely is a client hint, and hints can lie (free memory by promising edits): the kernel prices facts, not promises. Hints are planner material.

358. Correct — a hint can lie, so the kernel should not trust it: apply-likely is a guess, not a fact. Don't let clients price your RSS.

359. Kernel policy, not hint: retention decided by a measurable fact (file size class), never by a client promise. Facts only.

360. On typical small files, never-retain hurts the SLO less than always-retain hurts RSS: a 5ms re-parse beats a fleet-wide memory floor. Small files: never.

361. Pick never-retain under the node cap: parse is cheaper than RSS on the fleet of small files. Memory is the shared ceiling; this latency is pocket change.

362. Yes — two policies by size (never under the cap, always over a span-worth-it count) is allowed: one walker, parameterized by a measurable fact. Size is not a fork.

363. Approved as kernel, not tool fork: one walker module with a size-parameterized retention policy, inherited by all tools. Parameterization, not bifurcation.

364. Yes — the parameterized walker gives all-tools inheritance: one code path, two behaviors, chosen by measurement. The lint can't tell them apart, and that's the point.

365. Yes — after apply, retained spans are invalid and must drop on the epoch bump for all tools: the bytes changed, the spans are fiction. Invalidation includes memory.

366. Yes — dropping spans is part of invalidation: one event invalidates walker, cache, index, and spans. Four servants, one bell.

367. Yes — invalidation is a single function so a new projection cannot forget to drop: register once, dropped always. Forgetting is the failure mode; registration is the cure.

368. Yes — a projection that forgets to drop is a kernel bug even though the projection lives in a tool crate: the kernel owns the contract it failed to make mandatory. Ownership follows the failure.

369. Yes — projections either register a drop hook or store no derived state: derived-without-registration is stale-by-construction. The choice is explicit.

370. Yes — forbidden derived state in tool crates is all-tools memory honesty: unregistered caches are private staleness. The kernel is the only amnesiac with dignity.

371. Drop hooks are part of session, not a ninth module: session already owns epochs and invalidation. Displacement avoided.

372. Correct — part of session; the eight hold. Good.

373. Yes — a tool can cache client-side and go stale: the client's cache, the client's lie. The kernel can't prevent it, only decline to encourage it.

374. Refuse to make client caching easy: return nothing rich enough to be worth hoarding beyond epoch and ids. Starve the temptation.

375. Tempting fields today: per-node rank scores, positions, content_hash per hit, per-reply histograms, elapsed breakdowns. All session-bound or debug-bound.

376. Ranked for deletion from default replies: (1) per-node rank scores; (2) content_hash per hit; (3) positions in comprehend; (4) per-reply histogram. All move to session or die.

377. Yes — after the deletion, Job A still works: locate returns the minimal four fields and edit-pack takes the id. The diet cut decoration, not function.

378. The minimal locate reply: {name, kind, node_id, hash} — four fields, everything else derivable from session. Job A's complete vocabulary.

379. Yes — span start/end appears only in edit-mode pack, never in locate: positions are surgical data, not navigation data. The token diet, one field at a time.

380. Yes — line numbers for humans are a UI concern outside the kernel: the IDE renders positions from edit-mode or its own parse. The kernel serves agents, not eyeballs.

381. Yes — the kernel never optimizes for human-readable positions in non-edit tools: positions in comprehend are a gift to humans that trains agents to expect source. Delete them.

382. Yes — delete positions from comprehend: they invite line-quoting, and line-quoting is raw-read culture. Positions at the splice only.

383. Yes — delete from comprehend, keep in edit: all observe tools inherit the diet. Source coordinates are surgical instruments.

384. The other human gifts — comments, docstrings, string literals — are already thresholded by the lexicon rules of sets 1-2. The live question is only how they're requested back (385).

385. Correct — they're thresholded; the question is whether tools can request them back without a new walk. The answer must be a new observe (386): no side channels.

386. Yes — requesting omitted content is a new observe with a lower threshold, never a side channel: re-observation is the only door. One door, one walk, one epoch.

387. Yes — no-side-channel is the all-tools law so debug can never become a raw-read: every path to bytes goes through edit-mode or a declared re-observe. The doors are counted and guarded.

388. Yes — "show me the source" is an explicit verbatim request routing to edit-mode (R2), not comprehend: the oath exists for exactly this. Comprehend never shows bytes; edit-mode does, scoped.

389. Yes — the kernel treats "show source" as edit-mode with a human-ack capability: the human's oath outranks the default (set 1). Verbatim by oath, always.

390. On public, human-ack verbatim is still inspection in principle, but too much surface for v1 — public stays comprehend-only. The bit stays off until earned.

391. Restated as a capability bit: verbatim=false on public, verbatim=true on private, one daemon, one kernel — set 3's deployment lift. A flag, not a fork.

392. Confirmed — capability bit, not a new idea: the remaining work is sweeping the leak paths (393).

393. The remaining hiding places for source-printing on public: error snippets, default-level logs, gate dumps, heal diffs. Four doors, four tickets.

394. Confirmed as the leak list: error snippets, log lines, gate dumps, heal diffs. Sweep all four.

395. Yes — error messages are forbidden from including source snippets for every tool: a snippet is cat wearing a stack trace. Error text is id plus hint, never quote.

396. Yes — default-level logs are forbidden from source for every tool: logs are recipes (ids and digests), not dishes. Source in logs is exfil with a timestamp.

397. Yes — heal diffs are source and appear only in private apply replies after verify: a diff is a verbatim delta of the node. The splice's evidence lives in the splice's room.

398. Yes — kernel-hard: public presets run no apply, so they emit no diffs, by construction. No apply, no diff, no exceptions.

399. Yes — a diff in an apply reply trains the next agent to copy the diff instead of the intents: the model learns "the answer is text," and intent discipline erodes. Diffs teach cat.

400. Yes — apply replies return intent ids and a verify digest, never a diff, even privately: outcome as ids and verdicts, diff as developer rendering. The anti-copy law.

401. Yes — diffs live in soaks and the developer CLI only, never in MCP: the all-tools anti-copy law. Agents act on ids; humans read diffs in the right room.

402. Yes — a freely-diffing CLI invites agents to shell out and escape MCP: the CLI carries the same catalog and redaction. One law, every door.

403. Yes — the CLI is the same catalog and same redaction as MCP: surface plurality, kernel singularity. The shell is not an exemption.

404. Humans debug via a --debug flag that is not scriptable from the agent loop — tty-gated: debug requires an interactive terminal. The channel is the badge.

405. Yes — --debug requires a tty, and agents have no tty: the human/agent split enforced by environment, not policy. The terminal is the credential.

406. Yes — tty-gated debug is the cage that keeps developers productive without giving agents a second core: evidence on the screen, never on the wire. The developer's window, not the agent's door.

407. Yes — if tty-debug writes snippets to a file the agent can read, the cage failed: forbid file dumps too. The leak follows the file, not the intent.

408. Kernel-hard: debug output goes to the stderr of a tty, never to a workspace file, for all tools. The screen is ephemeral; the file is evidence.

409. The workable softer version: dumps only under $TMP outside workspace roots, agent path-guarded — agents cannot observe outside roots, so the existing perimeter does the work. Reuse the wall.

410. Approve — path-guarded $TMP dumps keep agents blind to them because they're outside roots: confinement we already own, applied to debugging. The cheapest cage that holds.

411. Approve with a ttl and no secrets; the kernel unlinks on session end (412) — the host cannot be trusted with cron. Cleanup is kernel citizenship.

412. Yes — the kernel unlinks dumps at session end: cleanup is a kernel duty, not a host cron. Session end is the sweeper.

413. Yes — session_end is one function: WAL checkpoint, drop spans, unlink dumps, increment process epoch. Four chores, one call.

414. Yes — session_end runs on client drop and on restart: every tool inherits cleanliness by construction. The exit is as governed as the entry.

415. Yes — a tool crate opening its own temp file escapes session_end: forbid extra temp files in tool crates. One sweeper, no orphans.

416. A crate-graph plus tempfile allowlist is heavy — necessary iff we've been burned (417). Until then, the law lives in review.

417. YAGNI the allowlist, keep the law in review: no temp-file escape has happened, and the promotion rule says wait for the first incident. Discipline without bureaucracy.

418. Yes — tempfile allowlist after the first escape incident, not before: the second-consumer rule applied to incidents. Evidence-governed machinery.

419. Waiting for a first incident: mmap (already ladder-governed) and extra threads (lint-governed). Not waiting: exec — that one is red now (420), because it forks the core, not just the budget.

420. A tool that execs git or ripgrep is a competing walker — ban exec in the daemon now, not after the incident. Red, immediate.

421. Yes — ban exec in the daemon process for all tools: agents already have their own grep, and the daemon's job is structure, not shells. One walker, in process form.

422. Yes — list_roots and file digest use only Rust std and the walker: no shelling out for what we own. Self-sufficiency is the confinement.

423. Confirmed — that is "one walker" in process form: no exec, no subprocess parsers, one truth. All-tools.

424. Yes — the walker may use rayon, but tools cannot start their own pools: one global pool, one CPU budget. Parallelism is a kernel resource.

425. Yes — one global thread pool sized from a host cap: the all-tools CPU budget. Every tool draws from one pool; no tool starves the fleet.

426. Yes — a tool that starts its own thread has escaped the CPU budget: fail the crate lint. Threads are kernel currency.

427. Approve the crate lint against thread spawn outside the kernel, same family as the network lint: concurrency and IO both kernel-owned. Two lints, one principle.

428. Approved for daemon crates; test crates may thread — isolation again: tests live outside the daemon's graph. The wall works both ways.

429. Yes — a second symbotree process is detected and refused: the second bind fails on the socket, and the build-id check catches version drift. One plane, one kernel.

430. Two sockets are two cores, so the client learns one env var only — SYMBOTREE_MCP_SOCKET — and no discovery spray: one address, no hunting. Discovery is the second core's recruiter.

431. Yes — one env var, no spray: the client law. Connection-point simplicity prevents fleet accidents.

432. Yes — delete the autostart helper scripts: an autostart is an unsoaked kernel with an old binary. Convenience that spawns cores.

433. Autostart helpers are a way to get an unsoaked kernel — old binary, wrong flags: the daemon advertises its build id, and mismatches refuse (434). Convenience подчиняется version honesty. (English: convenience submits to version honesty.)

434. Mismatch policy: refuse on major mismatch (incompatible), warn on git-hash mismatch (compatible drift). Proportionate teeth.

435. Yes — refuse on major, warn on hash: the all-tools version honesty contract. A session never mixes grammars or majors.

436. Yes — Fluency refuses to compile when the daemon build id is older than the rails were generated with: no mixed-version catalogs. The compiler checks its own vintage — though see 438.

437. The age check stops mixed-version catalogs, but capability preflight already catches the missing names — and one tested mechanism beats two untested ones. Defer to 438.

438. Capability preflight plus a mixed-version soak is enough; do not add the age check. One mechanism, tested, wins.

439. Confirmed — capability plus the soak, no age check. One door, well-guarded, beats two doors, unwatched.

440. Capability is complete only if no name exists outside the table — the ghost tools (441). Audit first, then declare completeness.

441. A name not in the table is a ghost tool — delete it or register it: ghosts are competing cores with routing surface. No third option.

442. Ghost tools are competing cores: delete. The catalog is the only source of names.

443. Yes — after deleting ghosts, agents route better with no other change: fewer names, fewer routing errors, fewer description tokens. Catalog shrink is a free win.

444. Yes — catalog shrink is a latency and token win: fewer description tokens per session, fewer wrong-tool calls. All-tools, for free.

445. Yes — tool descriptions are one line generated from kind+verb, not paragraphs: the catalog is a table of contents, not a manual. Docs render from the table (set 3).

446. Approved — one-line descriptions: the compiler still knows rails, the daemon still enforces, agents read less. Navigation data, not education.

447. The one line includes: name, kind, required arguments. Nothing else — honesty is schema, not prose (448).

448. Cut the honesty-pair note from descriptions — the schema always carries the fields, so prose repetition is drift-bait. Descriptions name; schemas declare.

449. Confirmed — descriptions are name+kind+args; schema carries honesty. All-tools token diet at catalog load.

450. Catalog load happens once per session, so shrinking it matters only if agents reload tools often — measure before spending a freeze window. The KPI decides.

451. Yes — measure tool-list tokens per session; if small, YAGNI the rewrite and spend the freeze on epoch. The dashboard steers the window.

452. Yes — small KPI means skip the rewrite, spend the freeze on epoch: yellows pick freeze changes, and only when they're actually yellow. Discipline as sequencing.

453. The KPI that picks the next freeze-window change is whichever yellow sits highest — but reds always pre-empt (459). The dashboard drives; invariants drive harder.

454. The eight: walks_per_turn, p99 observe ms, cache hit rate, illegal-call refuse rate, catalog tokens, J per mission, panic rate, yo-yo threshold count. Eight gauges, one dashboard.

455. Ranked for a daemon serving agents: (1) illegal-call refuse rate (safety), (2) walks_per_turn (waste), (3) p99 observe ms (retries), (4) panic rate (trust), (5) cache hit rate (waste), (6) J per mission (economics), (7) yo-yo count (abuse), (8) catalog tokens (load). Safety, waste, latency, trust, then the rest.

456. Yes — if all eight are green, we ship no jewelry: we wait, and the kernel stays small. Waiting is the optimization.

457. Confirmed — waiting is an optimization: the kernel's size is the sum of everything we didn't add. Patience is a core feature.

458. The not-wait triggers: a ghost tool, a network crate, a pathful apply, a second mutator — red invariants, not yellow metrics. Reds ship immediately.

459. Yes — reds ship immediately, yellows wait for the freeze: the triage law. Invariants are emergencies; metrics are schedules.

460. The red checklist for every daemon PR: no net, no exec, no second walker, no second mutator, no path on apply, no invented intent, no source in public replies, no ungated-or-fail-open apply, no ghost tools, no hand-edited catalog. Ten ticks or no claim.

461. Confirmed as the first eight: no net, no exec, no second walker, no second mutator, no path on apply, no invented intent, no source in public replies, no ungated apply default.

462. Adding: no ghost tools, no hand-edited catalog, no panic-as-success, no fail-open apply — with the last two folding into existing reds (panic-as-success into the E-definition law, fail-open into the ungated red) to keep the frozen ten. Ten, not twelve.

463. Confirmed — ten reds; a PR that cannot tick all ten cannot claim it optimized the core for all tools. The template is the claim's proof.

464. Agree — yellows live on a dashboard, not the PR template: otherwise every PR becomes a soak farm and nothing merges. The template checks laws; the dashboard watches drift.

465. A weekly automated soak watches the dashboard, not a human: the JSON is the watcher, humans read exceptions. Alerts by exception, never by schedule.

466. Yes — the weekly soak emits the eight KPIs in one JSON, all tools contributing to the same document. One file, whole belt.

467. Yes — a tool that cannot contribute a KPI has failed the citizen test and is yellow by absence: unmeasured is failing. The missing row is the tell.

468. Yes — absence-as-yellow is how we find tools that never grew honesty fields. The dashboard audits citizenship.

469. Yes — ship the ugly JSON before the numbers are pretty: the shape is the commitment, the values are the work. Honesty about the core includes the dashboard's infancy.

470. Yes — freeze the JSON shape at eight KPIs plus ten red booleans: shape stable, values improving. Pretty numbers on a wrong shape are jewelry.

471. Yes — an eleventh red needs the same second-consumer rule as error id 21: one social law across every frozen catalog. Governance consistency.

472. Yes — errors, reds, KPIs, kinds, modules: all frozen, all grown on second consumer. One rule, five catalogs — the freeze discipline.

473. The sentence for tool authors: "If only your tool needs it, it is not core; if it is core, every tool of that kind inherits it in the same commit."

474. Confirmed as the law. The first inherit-in-one-commit, given sets 1–3, remains the honesty pair — the substrate, the most-violated box, set 3's first ship.

475. The first inherit-in-one-commit is the honesty pair (skip, honesty, and session having been argued through sets 1–3); this set adds only the audit discipline around it. It remains first.

476. This set's answer is a red or a KPI, not a new box: pathless apply (red), walks-per-turn JSON (yellow), error-catalog freeze (freeze-window). Three urgencies, three clocks.

477. Reds before freezes before yellows: pathless apply first, error freeze second, JSON third. The urgency ladder is the shipping order.

478. Confirmed — pathless apply first: the red, the confinement, the argument removal. All-tools.

479. Correct — if apply is already almost pathless, the first red that actually fails the template wins: measure, don't guess. The audit picks the ticket.

480. Yes — measuring reds is a one-time audit, not a dashboard: grep the codebase for the ten violations, ticket the first fail. Audit now, ticket from evidence.

481. Confirm — grepping for exec, reqwest, and path arguments on apply APIs is legal and sufficient: the audit is a scan, and scan is our own verb. Red-audit by grep, honest and cheap.

482. Confirmed — the council's job here is ordering the eight and restating the ten, not inventing KPI 9. The set closes itself.

483. The order for a daemon serving agents: safety (illegal-call refuse), waste (walks_per_turn), latency (p99 observe), trust (panic rate), then cache hit, J, yo-yo, catalog tokens. Safe, cheap, fast, trustworthy — in that order.

484. Produced, with one improvement over the ledger's: panic rate moves above cache hit, because trust failures cost sessions, not milliseconds. Illegal-call refuse, walks_per_turn, p99 observe, panic rate, cache hit, J, yo-yo, catalog tokens.

485. Confirmed — the KPI is "illegal calls attempted in soak, percent refused," and a zero-attempt soak is invalid: no attacks, no grade. The denominator is the honesty.

486. Confirmed — soaks that never attack cannot make tools safe, so the hostile-compiler soak is not optional: it's the validity condition of the safety KPI. Attack is a requirement.

487. Yes — after hostile soaks exist, yellows become meaningful; until then, ship reds. The last instruction to implementers is 488's list, verbatim.

488. Implementers: do not add a tool; delete a ghost; close a hook point; tick ten reds; emit eight KPIs; freeze errors at twenty. Six verbs, all subtractive or freezing — the tell of a maturing core.

489. Councils: do not propose a ninth module; rebin into walker, cache, session, mutator, gate, lexicon, catalog, errors. The eight hold.

490. Fluency: no new rail that needs a new kind — wait for a second consumer. The compiler stays hungry and patient.

491. Agents: no sprays — one observe, one locate, one interpret, one apply; on refuse, follow the generated next_call only. The client's whole etiquette in two clauses.

492. Hosts: do not disable WAL (kernel-hard — you can't), do not add net (lint — you can't), do not autostart a second binary without the build-id check. Host freedom ends where kernel law begins.

493. Public plane: no verbatim, no apply, no debug — same kernel, bits off. Inspection-only, by capability.

494. Private plane: same kernel, bits on — not a fork. One daemon, two masks.

495. Yes — any untickable sentence in 488–494 is the next ticket name, not a new question set. The list is the backlog.

496. Yes — set 5 exists only after the audit names a red these 500 didn't cover: otherwise it's jewelry. Questions follow evidence.

497. Confirmed — a set 5 before the audit is jewelry; prefer the audit. The next 500 questions must be earned by a failure.

498. Yes — if the audit is clean on all ten reds, the next work is the top yellow KPI, still not a new tool. The ladder holds even at the top.

499. Yes — if the top yellow is green, wait: a small kernel is the all-tools optimization. Silence is the victory condition.

500. Stop — no question 501: audit the ten reds, then ship one ticket named after a red or a KPI, never after a tool. Ending by refusing to continue is the most kernel-like sentence in all four sets.


## Set 5 — Five tickets / parking / genome

1. The core construction is a certified projection: the stream plus an authenticated account of what was omitted (a Merkle root over dropped subtrees, held in the session index) is equivalent to the program for the named purpose P, and the claim is scoped to P — never to identity. Equivalence-for-P with an omission receipt is the only honest form; the receipt is what separates a projection from a rumor.

2. Intent-emission equivalence is a possible kernel theorem, not a lie, provided the omitted multiset is accounted: the stream is a sufficient statistic for emitting intents iff every decision the intent emitter makes is a function of kept nodes plus declared omissions. Without the omission account it's a lie; with it, it's a theorem with a proof obligation.

3. Theorem, one sentence: "This stream plus its omission root answers every intent question about kept nodes, and declares — never hides — everything it cannot answer."

4. Yes — the possible version is: stream + omitted-kind histogram (with counts) + omission Merkle = the program for ranking. The counts bound the omitted multiset's cardinality per kind; the Merkle makes the bound checkable; ranking decisions over kept nodes are then provably a function of the observation alone.

5. Yes, already false: a kinds-only histogram without counts admits omitted multisets of any size, including adversarially infinite ones relative to the kept set. With no cardinality bound, the coverage error of any ranking is unbounded, so "equals the program for ranking" cannot hold.

6. The smallest extra that makes it true is the Merkle of dropped subtrees: one 128-bit root costs O(1) in the stream, membership proofs cost O(log n) hashes, and collisions among m dropped nodes run at ≈ m²/2¹²⁹ (negligible for any repo). Counts give the cheaper partial truth; the Merkle gives the checkable whole one.

7. Yes, possible in the core: build the root over the sorted hashes of dropped subtree roots at pack time, store it in the session index, and every later tool can challenge membership in O(log n). The program cannot hide a dropped wound, because hiding would require a hash collision — a 2⁻⁸⁹-class event at repo scale.

8. Yes — and that is exactly how the impossible becomes possible without fat replies: the stream stays O(kept), the index holds the root, and replies carry a reference. Cost accounting: 1 root field per session instead of n omission records per reply.

9. Yes — every apply verifies the intent's scope against the observation's Merkle root, so a partial observe can authorize edits only within what it witnessed. A partial observation structurally cannot masquerade as a whole-program proof because its root hashes a different (smaller) omission set.

10. Yes: the possible form of whole-program safety is refuse-to-certify + require-the-Merkle + never-say-"safe." That is safety as an accounting discipline — decidable, checkable, and honest — rather than safety as an undecidable claim.

11. The possible bounded loop is mutate-until-safer with a well-founded measure: the set of risk nodes (the wound Merkle's leaves) must strictly shrink per iteration, else halt. Since the measure lives in ℕ, no infinite descent exists — termination is guaranteed in at most |W₀| + 1 iterations without ever promising "safe."

12. Bound by the shrinking wound Merkle: turns, J, and hashes-visited bound effort but not progress, so they permit infinitely many useless mutates. A strictly decreasing well-founded measure bounds progress and therefore terminates — the only bound that makes the loop sound rather than merely finite.

13. Yes — if the wound Merkle does not strictly shrink after a mutate, the descent has failed and the core must halt with no_supported_match, not mutate again on hope. The halt is the theorem's enforcement.

14. Yes: "halt when the Merkle does not shrink" is exactly the possible mutate-until-safer — never mutate-until-safe. Safer is a monotone, measurable claim; safe is an undecidable one.

15. Yes, the halt lives in the kernel: Fluency must not be able to keep mutating for hope, because hope is a strategy and strategies live outside. The kernel enforces the measure; the compiler plans within it.

16. The possible shared identity is: (stable qualified name, frozen role label from the lexicon, file digest) — a triple that every tool can compute and echo. Universal hash ontology is impossible because structure-hashing is grammar-version-dependent; the triple is version-stable where the hash is not.

17. A trivia-blind structural hash makes node identity survive a comment-only edit: H_node is computed over the normalized (comment- and whitespace-stripped) node structure, so cosmetic edits leave the hash invariant. Identity then tracks semantics-of-record rather than serialization.

18. A content-addressed span plus a role label is a possible ontology — not two lies glued — if and only if the role set is frozen and the span address is declared relative to the file digest. The lie would be an unfrozen role set or an unversioned span; both are fixable by construction.

19. Yes — roles from the frozen lexicon make the ontology possible precisely because the vocabulary is closed and versioned: an ontology is a total computable function from trees to (span, role) pairs, and totality requires the codomain to be finite and fixed. The tree alone can't supply roles; the frozen map does.

20. N = |K_core| — the frozen grammar/template kind set, on the order of 8–16 roles. That makes the ontology possible without pretending CWE lives in the tree: CWE is a claim about behavior (undecidable in general by Rice's theorem), while a 16-role vocabulary over parseable structure is finite, auditable, and total.

21. The core fact that makes "same function after move" possible is the stable qualified name plus the invariant H_node: the hash survives the move (structure unchanged), the path changes, and the name is the rebind key. "Same function" is then name-resolution plus hash-equality, both computable.

22. Yes — locate speaks names (qualified name + file digest), apply speaks ids (node_id from the session index). The split keeps human-legible addressing at the search layer and machine-stable addressing at the mutation layer, and neither pretends to be the other.

23. Correct — apply speaking names would reintroduce invented targets (a name is a wish, not a witness). Keep apply on ids; locate rebinds names after moves and hands the resolved id forward.

24. Yes — rebind-by-name is the possible version of hash identity, and it must be exactly one kernel function (resolve(name, digest) → node_id | ambiguous | not_found) so no tool invents its own rebind semantics. One function, one dialect, all tools.

25. Yes — two names colliding after a move is a refuse with the candidate list, never a guess. Disambiguation is a pointer problem the daemon solves cheaply; guessing is a fabrication problem the kernel forbids.

26. "No wound found" becomes a possible safety claim only when the search space is provably exhausted: empty omission Merkle, language inside the grammar set, threshold zero (nothing dropped). Then "no wound found" is a fact about a fully observed tree, not an absence-of-evidence slogan.

27. Possible and rare — all three conditions holding means the observation equals the whole AST, so the claim costs a full O(n) walk with nothing dropped. Rare by economics, not by lying: the theorem is true exactly when it's expensive.

28. Yes — a certify verb that exists in the catalog only when (omission Merkle empty) ∧ (language ∈ grammar set) ∧ (threshold = 0), and otherwise does not exist. Availability as a function of provable preconditions is the honest form of a strong verb.

29. Yes — conditional existence makes a possible safety without a lying scan: the verb cannot be invoked outside its proof conditions, so it cannot overclaim. The catalog itself carries the theorem's preconditions.

30. Yes, a missing verb is more honest than a verb that usually refuses: absence teaches "this claim is not currently available," while a refusing verb teaches "this claim exists and might succeed next time." Absence can't be retried into a lie.

31. Always-emit becomes possible without inventing by making the only legal emission on failure a no-op outcome carrying error_id no_supported_match. The emitter always answers; it never fabricates content — the constraint is "always respond," not "always repair."

32. Yes, possible: the emission contract becomes "intent or declared no-op," which is total (always defined) without being creative. Totality without invention is exactly the shape a kernel can guarantee.

33. no_op is a status — pick that, and all apply tools agree. As an intent kind it would be a mutable object; as a status it is a reply property the apply path can never act on.

34. Correct — if no_op were an intent, a hostile client could submit it to the mutator (a mutation call is a mutation call, even a vacuous one, and it burns epoch, lock, and accounting). As a status it is unreachable by the apply path by construction, so the hostile route doesn't exist.

35. Yes — always-emit as a status, never as a fake secure_node, is the possible definition of done. The system always answers and never confabulates; those two properties together are the deliverable.

36. The possible in-core interpret is a pure table: lexicon kind → template id, no model, no net — which is mutate_via_template's production face. That's intelligence as a frozen lookup, computable, auditable, and network-free by construction.

37. Yes — and it already exists as mutate_via_template: the table is the interpreter, the template is the verdict. The theorem it satisfies: intent emission is a total function of (kind, context) ∈ K_core × C, hence decidable in O(1) per lookup.

38. Correct — Cloud and Local become impossible as facts; the only honest backend names are template_table and mock, because those are the only two implementations that can exist. Delete the others from the vocabulary: a name with no possible referent is a standing lie.

39. The possible future hook accepts only opaque kind ids in, returns only template ids out — a total function signature with no string, no source, no token channel. It cannot carry prose, so it cannot become Astra by accident.

40. Yes — an id-to-id hook is still not Astra: whatever sits behind it can only select templates, never author content, and the wire format makes smuggling impossible (ints in, ints out). Intelligence may grow behind the door; the door's width is fixed.

41. "Repair a file" becomes possible as a list of node-scoped intents applied in one call — many hunks, one epoch, one verify — never a whole-file verbatim window. The file is repaired as the sum of its witnessed neighborhoods, and the whole-file hash is never requested.

42. Yes — a list of node_ids with per-node intents is possible and is not a whole-file hash: each intent is confined to its node's neighborhood, and the apply's scope is the union of witnessed scopes. Whole-file equivalence is never claimed, only whole-file effect through bounded parts.

43. The cap that keeps mutator RSS possible is 8: peak memory ≈ 8 × neighborhood-window size, bounded regardless of file size. Eight also covers the shape of real repairs (fix + guard + call-site) without opening the door to hundreds.

44. Cap 1 makes multi-hunk repair impossible on purpose — awkward, since Job A routinely needs 2–3 intents; cap 8 makes Job A comfortably possible (strcpy fix, bound check, caller guard) while whole-file (tens to hundreds of hunks) stays impossible. The cap is a scope fence, not a throughput limit.

45. Pick 8: Job A possible (typical repairs are 1–4 intents), whole-file impossible (8 ≪ hunk-count of any file-scale rewrite). The arithmetic of real repairs picks the number; the fence picks the impossibility.

46. Lossless-for-X: the possible claims are lossless for the NodeRefs of kept nodes (the index holds all of them), lossless for the omitted kind multiset (histogram with counts), and lossless for the spans of kept nodes (when span retention is on). Each names its X; none claims the file.

47. Yes, lossless for kept NodeRefs is possible today: the session index stores every (name, kind, node_id, hash) of kept nodes, and no tool loses one. That's losslessness of the coordinate system, which is all surgery needs.

48. Yes — lossless for omitted kinds (not bodies) is exactly the counted histogram: the multiset of omitted kinds is fully determined, so coverage arithmetic is exact even though content is gone. Kind-level losslessness with body-level declared loss.

49. Yes — lossless for spans of kept nodes is possible as a capability bit (retain_spans / mmap-backed), and the bit's state is declared in the session digest. Lossless-when-flagged is honest; silently-sometimes-lossless is not.

50. The three published theorems: (1) NodeRef-lossless for kept nodes; (2) omitted-kind-multiset lossless; (3) span-lossless for kept nodes under retain_spans=true. All other lossless claims are refused at the documentation level — the kernel refuses to print words it cannot prove.

51. Zero-walk on a hit is made possible by the memo: the full stripped-trace result keyed by (digest, grammar version, schema hash, threshold, mode). Cache hit = O(1) reply, zero parse, identical trace — the digest key guarantees freshness by construction.

52. Yes — that key is exactly the cache key from set 4 (three staleness classes plus observation contract), now memoizing the reply rather than just the parse. Key equality implies reply equality, so the memo is sound by the determinism promise.

53. Yes — edit-mode memos can include verbatim without double storage by storing (offset, length) pointers into the file on disk, not bytes in SQLite. The file is the copy; the memo is coordinates into it; one walk on first miss still holds.

54. Possible, and still one walk on first miss: the pointer is valid iff the digest at use time matches the digest at memo time. The disk is the store, the digest is the validity condition, and the walk happens exactly once per (file, contract).

55. Yes — when the file changes, the digest changes, the memo key misses, and the old memo is dead: the possible zero-walk is a cache hit against a witnessed world, never a stale miracle. Freshness is enforced by the key, not by hope.

56. The decidable fragment is intents whose templates reduce to quantifier-free theories — copy, alloc, and risk_guard map to QF array/linear-arithmetic constraints, which are decidable with known worst-case bounds. T_smt is then bounded by the template's clause template, not by the program's control flow.

57. Yes — completeness is possible inside K_core (every template has a decidable solver instance, finitely many templates) and impossible outside: novel splices encode arbitrary control flow, and non-trivial behavioral properties there are undecidable (Rice). The boundary of K_core is exactly the boundary of decidability.

58. Yes — refuse novel_splice when the preflighted clause count exceeds the budget, rather than start a search that cannot finish within T_smt. Refusal-before-work is the same law as deadline preflight, applied to solver time.

59. Yes — preflight counts clauses and refuses over N, giving completeness of the gate (it always terminates with an answer), not of the program (the answer never certifies the whole program). The gate's totality is the possible miracle.

60. Exactly — "the gate always answers" is the possible miracle, and gate_unavailable is one of the answers. A total function into {sat, unsat, unknown, unavailable} beats a partial function into {sat, unsat} that hangs.

61. The possible replay is two artifacts: a stripped semantic golden (deterministic, bit-stable) and a bucketed latency histogram (statistical, stable in distribution). Performance is included as shape, not as clocks — histograms regress-detect without flapping.

62. Yes — two goldens, neither bit-identical clocks: semantic identity for correctness, bucketed latency for regression. The split mirrors the two failure modes: wrong answers and slow answers need different evidence.

63. Yes — with buckets at 0–1ms, 1–10, 10–100, 100+ (edges at powers of ten), any ≥10× latency change crosses at least one bucket boundary deterministically, so a 100× regression (two bucket shifts) is unmissable. Sub-10× regressions are the documented miss; that's the price of four buckets.

64. Yes — a new bucket requires a freeze window, because bucket edges are grammar for the latency golden. Possible discipline, impossible fine clocks: the histogram's resolution is frozen, like the error catalog.

65. A 128-bit, little-endian, pointer-free hash width makes cross-OS goldens possible: no usize, no endianness variance, no address-space dependence. H_node at 128 bits gives collision probability ≈ m²/2¹²⁹ — for a million-node repo, ~10¹²/6.8×10³⁸ ≈ 3×10⁻²⁷, so identity is safe by the birthday bound.

66. Yes — freeze H_node as 128-bit little-endian over normalized (trivia-blind) node structure, no pointers or platform types in the input. That is a possible identity for goldens, and the collision math says it stays possible at any realistic repo scale.

67. Yes — if the width is already fixed, the remaining impossibility is iteration order, and canonical sort (by node_id, then hash) removes it. Determinism by declared ordering, not by HashMap luck.

68. Serialize the walk for golden soaks only — parallel walker order is nondeterministic by design (work-stealing), so goldens pin the schedule. Correctness is order-invariant; the trace is not, so the trace needs a pinned order.

69. One walker with a determinism bit: golden soaks run with determinism=true (serial schedule), prod soaks with false (parallel). One code path, two schedules, chosen by a flag — not two cores, because the semantics are schedule-invariant.

70. Approved as a capability, not a fork: the determinism bit lives in the walker's config, prod stays fast, and goldens stay stable. The test of "not a fork" is that no tool can observe which schedule ran except the soak.

71. Locate-first becomes possible via pack-on-miss that returns a thin locate result plus the session_digest of the observation it just created. One walk happens — declared on the digest — and the client gets its answer plus the honesty pair in one turn.

72. Yes — thin locate + session_digest is possible and still one walk: the observation is a side effect, the reply is data-plane thin, and the control-plane fact rides the digest. The client learns a walk happened without paying for a fat observe.

73. Yes — the impossible part was a second observation type; the possible part is one observation, created as a declared side effect. Allowed iff the honesty pair is on the digest and the epoch bumped: side effects are legal, silent ones are not.

74. Pick possible-with-digest: forbidding side effects keeps locate-first impossible, and agents will locate-first regardless — the alternative isn't purity, it's raw-read.

75. Agreed — possible with digest, because the realistic alternative to pack-on-miss isn't "client packs politely," it's cat. The side effect is the smaller sin, and the digest makes it a declared one.

76. Agree — raw-read is the competing core, and making pack-on-miss possible (declared, digest-backed, one-walk) is how the competitor loses its only argument. You don't beat cat by forbidding it; you beat it by making the legal path cheaper.

77. The id that makes cross-file rename possible is the repo-relative qualified name (module path + decl name) plus the invariant node hash. The name moves with the function, the hash doesn't change, and the old path is just a stale coordinate.

78. Yes — a qualified-name index built lazily as a projection of already-packed files is possible without a second walker: it indexes the session's observations, not the filesystem. It cannot see unpacked files, and that limitation is declared, not hidden.

79. Yes — lazy build on first cross-file locate, from the packed set only: possible, and honest precisely because it cannot claim the unpacked remainder. Scope = packed set, stated in the index's own digest.

80. Yes — the impossible whole-repo index becomes a possible packed-set index, and the honesty is the scoping: every reply from it says which files it covers. An index that names its own coverage can't be mistaken for omniscience.

81. The possible projection is marker/name text search over the session index — search over what was observed, inside the core, no exec, no ripgrep. It is deliberately incomplete (unpacked files invisible) and says so.

82. Yes — packed-index search is possible, incomplete, and in-core: it matches names and kinds in the observation, returns NodeRefs, and never touches bytes. Incompleteness is a field, not a surprise.

83. Yes — incomplete search must answer no_supported_match ("nothing in the observed set"), never "0 hits means absent from the repo." Three-valued search — hit, miss-in-scope, unknown-out-of-scope — is the possible honesty.

84. Yes — name it project_index, not search, because "search" promises grep and grep is impossible in-core. Catalog names that make overclaim impossible are a real kernel mechanism: the verb's name is its contract's ceiling.

85. Yes — naming as a social kernel: verbs named for what they can possibly do (project_index, locate, observe) rather than what users wish they did (grep, search). Overclaim dies at the catalog row.

86. The possible glob is a snapshot glob: expand in preflight, freeze the file list, refuse if expansion exceeds the cap, then observe only the snapshot. A complete glob over a changing FS is impossible; a frozen, declared, bounded one is fully possible.

87. Yes — preflight-expand, snapshot, cap-check, observe-the-snapshot is the possible glob. The list is a fact frozen at t₀, and the observation is a fact about that list — both checkable.

88. Yes — files appearing after the snapshot are invisible, and that is the possible glob, never a live glob: the snapshot's timestamp is its honesty. Live globs are watchers, and watchers are competing walkers.

89. Confirmed — live glob is a competing walker (a standing FS poll with expansion semantics the kernel doesn't own). Keep it impossible; the snapshot covers every honest use.

90. The lock that makes multi-session apply possible enough is per-file exclusive apply plus shared observe on a snapshot digest. Torn "current" reads remain impossible to fully avoid — so they're named, not denied (92).

91. Yes — per-file exclusive apply, shared observe on snapshot: possible, with torn reads of "current" as the declared residual impossibility. Clients wanting true-now must wait (93) or accept the labeled snapshot.

92. Yes — publish snapshot_epoch vs apply_epoch per file so "torn current" becomes a named impossible and snapshot is the possible read. The two fields make the race visible instead of laundered.

93. Yes — observe(wait=true) takes the apply lock, with a preflight timeout so the wait is bounded. Waiting for current is a client choice, priced in latency, and never infinite.

94. Yes — wait=true can deadlock, so the timeout lives in preflight: possible bounded wait, impossible infinite wait. The deadlock soak (95) proves the bound holds under cycles.

95. Still the law — the deadlock soak across two files is the proof the possible lock exists; no soak, no multi-session. An unproven concurrency primitive is an unshipped one.

96. The possible in-core intelligence is lexicon + templates + skip table + Fluency rails — rule-shaped knowledge, no weights, no inference beyond table lookup. "Intelligence" as a finite, frozen function from facts to actions.

97. Yes — that stack is possible intelligence without weights: the lexicon knows what wounds look like, the templates know what healing looks like, the skip table knows what not to do, and the rails know in what order. All decidable, all auditable.

98. Yes — Q-load fail-closed and off the daemon makes compile-time intelligence possible without runtime intelligence: the compiler may be smart at build time, and the daemon stays dumb by construction. The split is temporal, not architectural.

99. Theorem: the compiler thinks, the daemon refuses — all intelligence lives before the call, all enforcement lives at the call. Formally: strategy ∈ Fluency (untrusted, possibly learned), safety ∈ kernel (decidable predicates on session state), and no learned value reaches a decision the kernel doesn't re-check.

100. Yes, possible — no daemon tool needs to be smart if every illegal call is unrepresentable or refused, because enforcement is a set of mechanically checkable preconditions (decidable: capability, epoch, budget, ids). The proof is the precondition set's decidability plus the hostile soak.

101. The unrepresentable ones: apply without intent ids (only id-typed args from this epoch), interpret with a path (no path field exists), pack with a glob (paths must be an explicit array). Type-level impossibility for the easy mistakes.

102. Confirmed — apply-without-intent-ids becomes unrepresentable when the apply schema's only arguments are id references; there is nothing to send that isn't an id.

103. Confirmed — interpret-with-path becomes unrepresentable by simply having no path field in the generated schema. Absence of the field is absence of the sin.

104. Confirmed — pack-with-glob becomes unrepresentable when paths are a closed array of strings that the kernel validates against list_roots and the epoch. The glob never reaches the walker because the type won't carry it.

105. True — "must exist in list_roots" can't be expressed in JSON Schema (it's a runtime fact, not a shape), so the kernel checks it and types cannot. Double-check remains at the door; types delete only the shape-level mistakes.

106. Correct — the possible miracle is the kernel check; the types are the cheap pre-filter. Both possible, neither sufficient alone: types stop well-formed clients, the kernel stops everyone else.

107. Yes — strip unknown fields and refuse known-illegal ones, never "best effort extra": JSON clients can always send extras, so the kernel's policy is deterministic (strip or refuse) and never interpretive. Extras are never semantics.

108. Pick by danger: observe strips optional extras (forward-compat matters, danger is low); apply refuses extras (any unrecognized field could be a smuggled instruction). The split follows the kind's blast radius.

109. Yes — the split is possible because apply is the dangerous kind: observe's worst extra is noise, apply's worst extra is a mutation smuggled in an unknown field. Different kinds, different strictness.

110. Approved — the split converts "impossible extra intent field" into a refuse at the apply boundary rather than a silent no-op. Strictness where the bytes change; leniency where they don't.

111. The possible skip is skip on kind+mode+epoch facts — decidable state predicates — never on English. Mind-reading stays impossible; expensive-case killing stays possible because expensive cases are visible in state.

112. Yes — state-based skip is possible and language-free: the daemon sees (kind, mode, epoch, digest, threshold) and short-circuits on facts. Goal interpretation is a compiler job; the kernel skips on the world, not on the wish.

113. Confirmed — a goal-string hash as a skip key is possible but hostile to paraphrase and useless for generalization; do not skip on English. The hash makes English opaque without making it understood — the worst of both.

114. Yes — two possible skips: Fluency skips on rails before compile (strategic), the daemon skips on state at call time (mechanical), and no English enters the daemon. Two layers, zero NLP.

115. Accept — an English-speaking MCP client gets no goal-aware skip; its possible win is the kernel's state skip (second pack, same epoch, same contract → memo hit). Sprays from English clients are bounded by state short-circuits, not by understanding.

116. Yes — kernel skip-on-state (same epoch, same files, same threshold, same mode) is possible, language-free, and all-clients. It is also, on inspection, the memo.

117. Correct — merge the names: one mechanism, preflight short-circuit, covering memo hits, duplicate observes, and state skips. Two names for one function was how we almost shipped two impossibles.

118. The possible compiler is one that cannot unsafety the daemon: it emits only calls that the kernel validates, and its errors are caught by the hostile-compiler soak. Perfection is impossible; containment is fully possible.

119. Yes — the hostile-compiler soak is a possible proof (the kernel refuses the illegal corpus), not a possible perfect compiler. The grade is on the refusals, never on the compiler's intentions.

120. Yes, CI-hard — a soak not in CI is a document, and documents don't gate releases. The proof exists only where it runs on every merge.

121. next_call becomes possible enough by making it total and generated: one template per error_id, chosen from a frozen table. Suboptimal sometimes, witty-wrong never — a lookup can't improvise.

122. Yes — one next_call template per error_id, no composition: possible, occasionally suboptimal, never wrong-in-a-new-way. Determinism of recovery is worth more than optimality of recovery.

123. When two recoveries are legal, pick the cheaper-J one — and the pick is frozen in the error table, so it's still generated, still testable. Strategy encoded as data, not as cleverness.

124. Correct — freeze the pick in the table: cheaper-J-as-dataset rather than cheaper-J-as-guess. The guess would need a cost model the kernel doesn't have; the table needs only a review.

125. Approved — the table makes "right recovery" possible as a dataset and impossible as improvisation. Recovery correctness becomes a frozen, versioned, testable artifact.

126. For apply, source-in-intents-out becomes possible the same way as comprehend: the intents are built from the observation (never echoed), apply returns ids and a verify digest, and the diff exists only behind tty-debug. No source crosses the reply boundary in either direction.

127. Yes — apply returns intent ids and verify digest; diffs are tty-debug only. The impossible stays "agent-readable pretty patch," and that impossibility is the anti-copy law's whole point.

128. Yes — a separate non-MCP "show last verify" requiring tty is the possible human channel. Humans get their patch on a screen; agents never get it on a wire.

129. Yes — agents confirm repairs via before/after NodeRef sets in the digest: the kept nodes' hashes before apply and after re-observe. Change is proven by hash inequality on named nodes, without one byte of source.

130. Confirmed — before/after NodeRef sets are a possible proof of change without source, inherited by all tools. The delta of hashes is the delta of the world, at pointer prices.

131. Yes — a quoting agent is unstuck by the product split: the user opens tty-debug and reads, the agent stays on ids. It's a split of channels, not a kernel lie — each side gets its native fidelity.

132. Near-zero schema becomes possible via session_digest plus delta replies: after get_session, replies carry only verb-specific payloads, and shared fields are referenced, not repeated. The session is the shared prefix; the replies are suffixes.

133. Yes — session_digest + delta replies is the possible Jarvis move at the kernel, and it needs no new word. Digest identity plus delta payloads is just compression applied to the control plane.

134. Yes — delta replies need a digest-holding client, so old clients set full_reply=true (one extra arg) and get whole payloads. Compat is one flag, not a protocol fork.

135. Yes — default delta after get_session, full if never fetched: clients that skip the session pay tokens, never safety. The punishment currency is spend, never risk.

136. Confirmed — unsafety must never be the punishment; tokens may be. Degraded honesty for laggards is a lie; degraded brevity is a bill.

137. The schema-hash-only first call becomes possible by the handshake: the client sends the schema_ref it knows, and the daemon emits the full prefix only on mismatch. Current clients pay one hash field; new clients pay once, ever.

138. Yes — send-known-ref, prefix-on-mismatch: possible, and the first call is cheap for every current client. The prefix becomes an exception path instead of a tax.

139. A lying client's hash produces misread markers later, so the safety is refusing on the first unknown marker or context_loss inconsistency. The lie is caught at the first place it has consequences, not trusted until then.

140. Yes — unknown marker → error_id schema_mismatch, next_call get_session: the recovery is generated and total. The lie costs one round trip, never a wrong action.

141. The possible observe of a 1M-node generated file is a refuse: node_limit with a narrow-next. Observing it inside RSS is impossible; refusing it up front is cheap, honest, and total.

142. Correct — a next_call that says "grep outside" escapes the core and recruits the competing walker. The next_call must stay inside the catalog.

143. The possible next_call: list_roots, then observe a user-picked smaller path — narrowing by choice, not by window. Byte windows are refused because they aren't trees.

144. Yes — byte windows are not AST observes; keep the refuse, ship no window. The possible honesty is "too big to observe, here's how to narrow," not "here's a mutilated half-file."

145. Yes — header-only observe for generated files: parse until the node cap, mark observation_partial=true, Merkle the rest as omitted. It's a prefix of the tree, not a window of bytes, so it's an honest partial observation.

146. Approved — partial-by-node-cap with observation_partial=true, certify structurally impossible (omission Merkle non-empty), locate possible on the kept prefix. The partial knows exactly what it is.

147. Yes — the prefix may be the license header and therefore useless for wounds, and it is still better than a crash: a declared, bounded, non-certifying answer beats an absence. Uselessness is a fact the client can act on; silence isn't.

148. Confirmed — a crash is not a tool result, a partial prefix is. Ship the partial, with certify impossible by construction.

149. Yes — prevention is the absent verb: certify exists only when the omission Merkle is empty, so a stream from a partial observe cannot back a certification. Agents cannot certify anyway if the verb isn't callable.

150. Correct YAGNI — do not add certify in v1 even though the three conditions can be true, because absence is the possible safety product. A verb that exists but never fires is a lie-in-waiting; a verb that doesn't exist can't be misused.

151. Certify's second consumer, if it ever appears, must be an auditor or a court — if only marketing wants it, it stays impossible. The promotion rule applies to verbs as to everything else.

152. The possible approval is scoped: approval_scope = these intent ids, this epoch, this observation Merkle. Anything else a client reads into it is a client bug the hostile soak tests.

153. Confirmed — approval is a tuple (intent_ids, epoch, merkle_root), never a whole-program blessing. The scope is the entire semantic content of "approved."

154. The scope must ride as fields in the verdict, not prose, because a model can summarize prose away but a field survives summarization. Fields are load-bearing; prose is decoration.

155. Yes — fields, not prose; prose may be empty. Anti-summary is a schema property: what must survive the model's attention exists as structure.

156. Yes — the hostile-compiler soak includes "apply despite scoped verdict" as one of its cases. Ignoring fields is a client behavior; the kernel's job is to make ignoring it fail.

157. Yes — novel_splice as a production kind is undecidable in general, so the possible placement is soak/debug-only: production catalog carries K_core templates only. Novel exists where its non-decidability can't ship.

158. Confirmed — production is K_core templates; novel is debug. That placement is precisely what makes the SMT bound possible: every production apply has a decidable verification instance.

159. Enough — the capability bit keeps novel off public, and private novel still runs under the T_smt cap. Researchers get their fragment; the bound survives both presets.

160. Confirmed — novel is not a second mutator: it produces intents through IntentBuilder and calls the one mutator like everyone else. The gate differs; the knife is shared.

161. Correct — "templates that cannot be wrong" is impossible; "templates that cannot be applied without verify+gate" is fully possible. Safety is in the pipeline, not in the artifact.

162. The possible verify without execution is syntactic and denylist-shaped: parse-after-apply under the same grammar, Merkle of kept kinds, no new risk kinds vs the denylist. Semantic equivalence is explicitly not claimed.

163. Yes — parse + denylist + structural Merkle is the possible verify; it proves the tree is still a tree of expected shapes, not that it behaves identically. That's a real, bounded, honest check.

164. Yes — publish both names: semantic-equivalence is the named impossible, parse+denylist is the named possible. Two labels, no ambiguity about which one you bought.

165. Yes — a clever wound can pass verify, which is exactly why verify is not the gate: the SMT gate runs after and independently. Verify bounds syntax; the gate bounds obligations; neither pretends to be the other.

166. The three checks together (parse, denylist, SMT-on-intents) are not equivalence — and they are enough to ship apply, because apply's contract is "verified and gated," not "proved equivalent." Ship with the contract printed on the tin.

167. If the market can't accept that contract, apply stays dry_run-default forever: advice, not mutation. The possible product is honest cutting; the impossible product is guaranteed cutting.

168. Confirmed — mutator-on is possible only when the three checks pass and capability apply=true; public impossible, private possible, same kernel. One binary's worth of feature bits, not two truths.

169. Correct — there is no --force in the kernel: checks are preconditions, not preferences, and tty-debug shows diffs but never skips them. --force is a door, and doors are what this whole set deletes.

170. Confirmed — --force is the competing core (a second, dumber kernel inside the kernel), and it stays impossible. Power users get capabilities and configs, never bypasses.

171. The possible cache is fail-open-on-write: return the stream with cache_write_failed declared on the digest, and let the next observe pay parse again. Degradation, not crash — the ladder's read-side law.

172. Yes — fail-open observe, fail-closed cache write, error_id on the digest, stream still returned. The client sees the cost coming; nobody sees a lie.

173. Confirmed — next observe pays parse again: possible degradation inherited by all observe tools. A repeated parse is a price, not a wound.

174. Yes — disk-full during apply is fail-closed with no half-file: the mutator writes temp and renames, so the tree is either old or new. Atomicity is the apply-side memory of the ladder.

175. Atomic replace = write temp in the same directory, rename over: possible on any POSIX filesystem. Temp placement inside roots is invisible-by-contract (see 177), outside roots risks litter — pick inside, cleaned by session_end.

176. Pick temp in the same directory: same-filesystem rename is the atomicity guarantee, and invisibility comes from the explicit-paths law rather than from exile. Mid-apply temps aren't in any epoch's file list, so no tool can see them.

177. Confirmed — temp in the same directory, unlinked at session_end, never packed because pack takes only explicit paths and the temp's digest is in no epoch list. Invisibility by scope, not by hiding.

178. Confirmed — explicit paths make mid-apply temps invisible, and globs are already snapshots so they can't stumble onto one either. The two laws compose into the cage.

179. One file — a crash during rename leaves either the old or the new file, because POSIX rename is atomic within a filesystem. Document the impossible: cross-filesystem workspaces, where rename degrades to copy and atomicity dies.

180. Yes — refuse cross-fs workspaces at daemon start: a support matrix is possible, magic renames are not. The refuse costs one startup check; the alternative costs silent corruption.

181. Possible v1: UTF-8 paths, no symlink follow, roots canonicalized at start. Symlink-as-root is the refused impossible — canonicalization at boot makes aliasing a startup error, not a runtime escape.

182. Confirmed — UTF-8, no follow, canonicalized roots; symlink-as-root refused. The confinement perimeter is computed once, at birth, and never re-negotiated by the filesystem.

183. Confirmed — following symlinks out of roots is a confinement break, so follow stays impossible. The walker sees the canonical world the daemon booted into.

184. Possible: treat the canonical OS path as identity and refuse a second root that aliases (case-insensitively) an existing one. Two files collapsing into one is a startup refuse, not a runtime surprise.

185. Alias detection at start is possible and incomplete for case-twins created later — enough for v1, with the residual covered by the apply lock (186). Declared incompleteness beats imagined completeness.

186. Yes — apply locks by canonical path, so a newly created case-twin serializes rather than interleaves. The lock is the runtime patch for the startup check's blind spot.

187. The everywhere-possible bump is: epoch increments on our applies and on digest mismatch at next observe. FS events (inotify) are host-specific; re-digest-on-observe is universal.

188. Yes — external edits are missed until the next observe re-digests: a named lag, not a lie, because freshness is only ever claimed at observation time. The system never asserts a world it didn't just witness.

189. Confirmed — re-digest in observe preflight is the possible freshness check: cheap (one hash, no parse) and total (every observe verifies). Staleness has a bounded half-life of exactly one observe.

190. Yes — hash the bytes in preflight; if the digest matches, skip the parse and serve the memo. Zero-walk freshness: O(filesize) hashing instead of O(parse), which is the cheapest possible proof the world didn't move.

191. Correct — content digest ignores mtime, so touch-without-change still hits cache (good), and a one-byte change misses (correct). The hash pays for truth; mtime would pay for folklore.

192. Confirmed — keep hashing, ignore mtime: copy tools lie about mtimes, and correctness can't depend on a lying clock. The hash is the only witness the kernel trusts.

193. Yes — preflight order is bytes first (stat), then hash, then parse: a 1GB file refuses at the byte cap for the price of a stat call. Waste ordering by check cost: O(1), O(n), O(n·parse).

194. Confirmed — byte cap then node cap, cheap check first, inherited by all observe tools. Refusing early is the cheapest possible form of honesty.

195. Yes — a tiny file of zeros with an explosive AST is rare but real, and the node cap still catches it: parse aborts at N nodes, so cost is O(N) regardless of the full tree's size. Two caps, two attack surfaces, both bounded.

196. Yes — ship the node cap even though zip-trees are rare: a 2KB file parsing to 1M nodes consumes O(cap) memory because the walker counts incrementally and aborts. The defense converts unbounded RSS into a bounded refuse — that's worth shipping always.

197. Agree — the node cap is what keeps "observe any path" possible in a hostile workspace: every observe's worst case is a capped, priced refusal. Hostility changes the refuse rate, never the resource envelope.

198. CI-able now on Linux: symlink escape, zip-tree, read-only cache, concurrent apply. Case-twins and disk-full are host-flavored and go in the support matrix with documented behavior.

199. Confirmed — the possible CI set is the Linux-able four; the rest are documented impossibles with matrix rows, not hopeful code paths. What can't be tested here can't be promised here.

200. Confirmed — documented impossibles live in the support matrix, never in code that hopes. A promise the CI can't check is a lie with a deadline.

201. The possible in-core cousin of follow-rate is same_payload_retry count and next_call-honored observations visible in the tool log. The compiler metric stays outside; the kernel measures what crossed its boundary.

202. Yes — same_payload_retry refuses are a possible kernel metric: the daemon sees the identical payload arrive twice and counts it. Illegal-retry count is measurable exactly where it's preventable.

203. Accept — the client's next action is invisible to the daemon, so follow-rate is soak-only. The daemon measures its own refusals, never the client's conscience.

204. Ship same_payload_retry in the weekly JSON: the one follow-rate-adjacent number the kernel can compute without lying. Zero means zero observed retries, and that's all it ever claims.

205. One-walk-per-turn becomes possible by defining walk = parse invocations and projecting edit-mode from retained spans or mmap-backed coordinates. The bytes were read once; the projection is free; the second parse needs a declared reason.

206. Yes — mmap the file, parse once, project many: the walk is the parse, and mmap is an IO strategy, not a second walk. Possible definition, provided the costs stay visible (208).

207. Honest, not pea-moving, iff RSS and elapsed still count the mmap and the parse_count KPI is published: the definition changed because the cost model changed, not to hide the cost. Publish both numbers and the definition survives scrutiny.

208. Yes — publish parse_count and mmap_count as a KPI pair: parse_count enforces one-parse-per-contract, mmap_count keeps the IO strategy visible. Two counters make the redefinition auditable.

209. Confirmed — the possible law is "one parse per epoch per file per threshold," with a second parse requiring a declared reason (miss, invalidate, or a mode needing unretained spans). Reasons are enumerable, so the law is checkable.

210. Agreed — ticket name: one_parse_per_epoch, a KPI name, not a tool name. The first possible miracle of this set ships as a counter plus a law.

211. "No source in any log" becomes possible with a panic hook that redacts plus no Debug on source-bearing types. Panics get less useful to humans — that's the price, and tty-debug is the rebate.

212. Yes — redacting panic hook and Debug-free source types: possible, and panics become less useful. The split: tty-debug prints for humans; panics never print values.

213. Yes — tty-debug can print, panic cannot: the possible split. Crash diagnostics show ids and kinds; the human with a terminal sees the rest.

214. Yes — custom Debug printing node_id instead of text is possible for all tools if the types live in the kernel: the trait impl is written once, inherited everywhere. Type ownership is inheritance.

215. Correct — if a tool crate defines its own String of source, the law dies; so source must not be a String. A dedicated type is the cage.

216. Yes — Source<'a> in the kernel with redacting Debug, and tools cannot stringify without a capability: the API cage. The type system holds what policy only hopes.

217. Yes — Display of Source in public paths is a compile error via lint: possible with a lint, impossible with hope. Hope doesn't survive a code review at 2am; a lint does.

218. Yes — the lint is how an impossible redaction becomes possible, and it joins the reds as "no Display of Source."

219. It is an eleventh red, and the second consumer exists (pack and mutator both touch source), so promotion is legal. The rule is satisfied; the timing is the only question.

220. Correct — add it after the first audit, not in this set: audit for strings-of-source first, then promote the red against evidence. The possible process: audit, then law.

221. The possible version of "never a second daemon" is detection, not prevention: socket lock plus build_id in get_session. Two terminals can always run two processes; only one owns the plane.

222. Confirmed — detection possible, prevention of a second socket impossible. The lock answers "who is primary"; the build_id answers "who is lying about version."

223. Enough — one env var, first bind wins, second bind errors with a pointer to the winner, two-socket documented as unsupported. The user's confusion is bounded by one clear error.

224. Yes — kill the spray-start script: safe autostart is a library that connects to the existing socket or spawns exactly one daemon, else errors. Autostart becomes a client behavior with a handshake, not a fork bomb.

225. Agree — making autostart possible and safe beats forbidding it, because agents start things by nature. The possible product meets the actual behavior.

226. Yes — connect, else spawn once, else error: no third spawn, no retry loop. The spawn path is a state machine with three states and no cycles.

227. Yes — the spawn handshake passes build_id: the child reports, the parent verifies, mismatched builds refuse to serve. Version honesty at birth.

228. The compile-time impossibility is structural: the interpret crate has no "llm" feature, so the daemon cannot enable a capability that doesn't exist in the dependency. Accidental hooks need a hook to land in.

229. Yes — a sealed Interpret trait with only Mock and Table impls in the workspace: possible crate structure. Sealed means no downstream impls can even compile.

230. Yes — sealed trait plus CI grep for `impl Interpret` anywhere unexpected: possible, ugly, effective. The grep is the tripwire; the seal is the wall.

231. Ugly and effective is the possible combination we keep choosing: greps over plugins, tables over prose. Ship the grep.

232. Confirmed — the possible impossibility is "a third backend cannot land without CI red." Ship that mechanism, not a comment saying please don't.

233. The possible misconfig-proof is linkage: compile the public binary without the mutator crate. An allowlist can be set to all; a missing symbol cannot be configured into existence.

234. Yes — feature apply = mutator; public builds default-off and omit the feature: two binaries, one source, one lib. Not a fork if the kernel is a library with features — the fork test is same-commit, shared-core (240).

235. Confirmed — confinement by linkage: the public artifact physically lacks apply. This is the strongest possible form of "public cannot apply."

236. Yes — linkage beats allowlist, and the red is "public binary has no mutator symbols." nm is the proof instrument.

237. Yes — nm the public binary in CI and assert zero mutator symbols: then SYMBOTREE_ALLOW_TOOLS=all on public still cannot apply, because the code isn't there to allow. Misconfiguration has nothing to misconfigure.

238. Yes — that is how "impossible to misconfig apply on public" becomes possible, and it is the highest-leverage red in this set. One CI check converts a policy into a physical fact.

239. Approved — private binary has the symbols but stays gated; two artifacts, one CI pipeline. The gate governs the capable; the absence governs the public.

240. Confirmed — two artifacts is not two cores if they share the lib: same commit, two Cargo feature sets, one test suite over the lib plus one nm check over the public artifact. The test is the definition.

241. The possible-enough version: CLI carries the same redaction as MCP by default, diffs live behind --debug and a tty, and a human terminal is allowed. Perfect prevention of exec is impossible; making the exec useless for agents is possible.

242. Yes — CLI default redaction equals MCP: possible, not impossible, because the human tty path is legitimately open. The CLI is the developer's mouth, not the agent's.

243. The pty-allocating agent is a possible attack, and perfect tty detection is impossible (named impossible: confused deputy). Mitigation: --debug requires the env var present in human profiles and writes only to stderr, refusing piped stdout.

244. Confirmed — env vars can be set by agents, so perfect human/agent distinction is a named impossible. Document it; mitigate it; don't pretend to solve it.

245. Yes — --debug writes only to stderr and refuses when stdout is piped: possible mitigation that defeats the casual agent. The determined pty-attacker remains the documented residual.

246. Good enough for v1; perfect tty detection stays impossible and documented. The cage holds against the 99% attack and names the 1%.

247. Confirmed — list_roots is the possible shallow list (configured roots), and full recursive ls of the universe is the impossible we refuse. Shallow config projection, no walker.

248. Confirmed — recursive ls is a competing walker; keep it impossible. list_roots stays possible and shallow.

249. The possible middle: recursive metadata listing with an explicit root and a file cap — names and sizes, never content. It's a metadata walk, not a content walk, so it doesn't compete with the parser.

250. Approved — metadata list and content walk as two kinds, with list unable to return source by schema. Listing is navigation; parsing is observation; both possible, never conflated.

251. Confirmed — list without parse: zero Tree-sitter, and parse_count stays untouched. The KPI honesty is that listing never inflates the parse ledger.

252. Yes — a new kind "list" is a possible catalog row; the second consumer is the Fluency workspace playbook (list-then-observe, set 4). Promotion rule satisfied.

253. The exception holds: one new kind that removes a competing core (raw-ls) is not jewelry — it's perimeter repair. Set 4's no-new-tools law survives because this is a kind, earned by a second consumer and a removed escape.

254. Agreed — ticket kind_list, not tool_spray: one row, one projection, one escaped core closed. The exception is named, justified, and singular.

255. Confirmed — query-without-pack is possible via pack-on-miss; query-without-ids stays impossible. Names in, ids out: the locate contract, forever.

256. Confirmed — regex-on-source is grep, impossible in-core; name-on-index is possible. The catalog must never contain the word regex, because the name would promise the impossible.

257. Yes — a regex request gets no_supported_match with next_call pointing at project_index, not at grep. The refusal teaches the possible tool, never the competing walker.

258. Accept — we are worse at search and better at ids, and teaching agents their own grep concedes the search war to win the surgery war. The possible product doesn't compete with ripgrep; it makes ripgrep unnecessary for Job A.

259. Confirmed — the impossible we will not make possible: in-core grep. The possible we will: name locate on the packed index, rebind after move, no source. That's the catalog's honest ceiling.

260. Enough for Job A: locate by name, rebind after move, edit-mode for bytes — no grep anywhere in the loop. Job A's real dependency is addressing, not text search.

261. Confirmed — Job A needs edit bytes and gets them without grep. Yes.

262. The facade is a lie only if it hides the accounting; a facade that internally split-calls and emits all three trace events is possible honesty with UX sugar. One MCP name, three kernel events.

263. Yes — one MCP name, three events in the core trace (interpret, verify, apply): possible combined UX and possible honesty simultaneously. The trace is the honesty; the name is the sugar.

264. Approved only with dry_run still existing as an arg on the facade — the escape hatch proves the phases still exist. No dry_run, no facade.

265. Yes — dry_run=true is the facade's default: the combined tool is safe by default and explicit when dangerous. The default is the product's conscience.

266. Pick heal-only for the facade, never novel: heal is a template (bounded, decidable), novel is a search (unbounded, undecidable). Facades wrap the decidable.

267. No exceptions if we cannot soak the facade — the lock law generalized: no soak, no facade. Soak the heal facade's three-event trace and dry_run path first; until then, split calls.

268. Agreed — no soak, no facade, the possible law reused from locks. Every combined surface must prove it didn't combine the accounting away.

269. The new possible piece beyond set 1–2's context_loss law is bounded recovery: one advertised auto-lower (threshold 60) in the next_call, then refuse further. One grace step, then the wall.

270. Yes — auto-lower once, then refuse: possible bounded recovery; infinite lowering stays impossible. The bound is one because a second lower is almost always hope wearing a threshold.

271. Possible if the "auto" is the generated next_call, not a silent rerun: the core advertises threshold=60 and the client repeats the call. Rewrite-in-core stays forbidden; suggestion-in-core is fine.

272. Confirmed — silent rerun is impossible (honesty), advertised one-shot lower is possible with the client repeating the call. The client stays in the loop because the loop is the client's.

273. Confirmed — the core never auto-reruns; the possible "auto" is a next_call with threshold=60. Machine-suggested, human(agen)t-executed.

274. The possible clamp policy: up-front refuse when the projected stream exceeds remaining budget, no partial stream — for sessions where apply is possible. Partial is reserved for comprehend-only worlds.

275. Pick by capability: observe may partial when nothing downstream can act on it (public/comprehend-only); apply-capable sessions get refuse instead of partial. Partial-plus-apply is the lie; partial-alone is a rendering.

276. The session can't know the next kind — so the rule must be capability-based, not prediction-based: if apply capability is on, never partial. Possible split by configuration, impossible by prophecy.

277. Confirmed — public comprehend-only: partial possible; private apply-capable: observe refuses rather than partials. The split is by capability, not by guess of the next call.

278. Approved — private observe is stricter, which is the price of private's power: gates on the dangerous plane are paid for by tighter honesty on the same plane. Stricter-where-sharper is the design.

279. Yes — agents on private will see more refuses and must narrow, and Fluency already teaches narrow (set 1's recovery_hints). The refusal is the curriculum.

280. The possible anti-starvation is a reserved floor: min_budget for apply-kind, held back from observe spending. Reservation makes "fat pack ate the wallet" structurally impossible.

281. Yes — reserve the floor when apply capability is on; observe cannot spend it. Starvation becomes unrepresentable rather than merely discouraged.

282. Pick the fixed floor: a percent depends on the client's budget (a 10% reserve of a 100k budget is a fortune, of a 2k budget is dust), while a fixed token floor is testable arithmetic. Floor F, invariant: apply is always affordable iff F ≥ apply's minimum cost.

283. Confirmed — fixed floor, inherited by all private sessions. One number, one invariant, one test.

284. Yes — if the floor exceeds the whole budget, preflight-refuse the session at start: a config error surfaced at t₀, not a mid-turn surprise. Fail-fast is the possible form of bad config.

285. Confirmed — ship realized J only: possible teacher, no false refuse. Projected J without a measured error model is an oracle wearing a lab coat.

286. Correct sequence — add projection later, after the guesser's error rate is measured. Possible sequence, impossible oracle today.

287. The impossible-in-core KPIs: follow-rate (client behavior), projected-J (needs the unmeasured model), catalog tokens (client caching changes it). Those three stay soak-only, declared as such.

288. Confirmed — soak-only list is the possible honesty about metrics: the dashboard says which numbers the kernel cannot know. Labeled ignorance is a feature.

289. Ship the five in-core now: parse_count, same_payload_retry, panic, cache_hit, node_limit refuses. All computable from the tool log the daemon already owns.

290. Approved — five in-core, three soak-only, weekly JSON without lying zeros. A zero printed only where zero is knowable.

291. The possible automated reds: CI greps and artifact checks — no reqwest in the daemon graph, no mutator symbols in the public nm, no Display of Source, catalog generated clean, panic=fail. Five checks, all mechanical.

292. Confirmed — those five are possible automated reds today. Each is a command with a Boolean exit, which is what a red should be.

293. Yes — the other five stay human until a grep exists: possible split, not possible full automation today. Human reds are reviewed; mechanical reds are enforced.

294. Yes — the compiler table generated from the 20 errors is what makes handling them possible for all playbooks at once. The errors freeze; the rails render.

295. Confirmed — generated recovery rails are the mechanism by which 20 errors become possible for every playbook simultaneously. One table, N playbooks, zero drift.

296. Yes — the generation is a freeze-window change landing in the same commit as the error enum: all-tools inherit in one motion. Atomic grammar, atomic rails.

297. The remaining sneaks: verify and the mutator must read file bytes, so paths exist internally. The possible cage: an internal BoundPath type, never visible on MCP, constructible only from the epoch's file list.

298. Confirmed — BoundPath internal to the kernel, used by verify and mutator, absent from the wire. The sneak path stays impossible on MCP because the type never crosses it.

299. Yes — BoundPath only from the epoch's file list: possible confinement for verify and mutator. The path is a capability minted by observation, not a string anyone can hand in.

300. Correct — if a tool crate could construct BoundPath from a string, the cage would be impossible; so the constructor is crate-private. Private construction is the possible version of "apply never sees a path."

301. Ticket: bound_path_new_is_crate_private — a type-system ticket, the strongest kind. One privacy modifier closes an entire escape class.

302. The work is making heal call the mutator; the impossibility of a second mutator is enforced by lint — deny file-write APIs outside the mutator crate. Rust can't easily deny std::fs per-crate, so the possible enforcement is CI grep.

303. Partially — a per-crate fs deny isn't native in Rust today, so type-level impossibility is out; grep-level enforcement is in. Possible now, ugly forever, effective tonight.

304. Confirmed — wrap writes in the mutator and grep for fs::write elsewhere: ugly possible. The grep is the cage until a compiler plugin exists.

305. Ship the grep; the plugin stays YAGNI. Enforcement quality tracks maturity, and grep is today's possible.

306. Same for the walker: grep for tree_sitter::Parser outside the walker crate. Two greps, two monopolies.

307. Yes — together the greps make one-walker and one-mutator possible as CI invariants, not as type theory. Enough for v1: a red build is a red build, whatever layer catches it.

308. Confirmed — type-theoretic versions are a later possible; do not block the greps on them. Ship the checkable today, not the elegant never.

309. Yes — generated catalog only, CI dirty-fail: new ghosts become impossible because a name without a row fails the build. The table is the single door in.

310. Possible if the dispatch match is generated too: humans add a JSON row, and the match arm appears by codegen. No forgotten arm, because no hand-written arms exist.

311. Generated dispatch is the highest-leverage possible in the catalog module: a new row cannot be forgotten because forgetting has no code to forget. The row is the only edit surface.

312. Yes — one table, three artifacts: MCP descriptors, CLI help, Fluency names, all generated from the same rows. Rails (kind orderings) stay hand-written strategy above them.

313. Confirmed — names generated, strategy hand-written: the split that lets a rail never mention a ghost. Grammar is data; policy is prose; never the reverse.

314. Yes — a rail cannot name a ghost because the names it may mention are generated from the rows that exist. Impossible-by-generation.

315. Capability-complete is possible when every name is a row with a kind; predicting future names is impossible, so freeze names at the current set plus list. The freeze is the completeness.

316. Confirmed — list is the only new name this set allows; any other is jewelry. Possible freeze, named exception.

317. If land/roam/travel/probe/quest/evolve/merge are not projections, they're ghosts-in-waiting — and one nav kind with a mode enum makes routing possible while deleting six future names. The diet is the possible fix.

318. Yes — one nav tool, mode=land|roam|travel|…: possible, deletes six ghosts of the future. One walker, one projection, N modes.

319. Yes — rails that named roam regenerate to nav(mode=roam): a possible freeze-window rename, mechanical because rails are generated. The rename costs a codegen run, not a migration.

320. KPI-gated: do the nav fold if soaks show routing errors among the seven names; else wait. Possible changes follow measured confusion, not aesthetic urges.

321. Confirmed — zero majors is possible with optional-fields-only; the needed breaking change is possible via one freeze-window major with generated clients. Possible process, never a possible zero-break forever.

322. The one breaking change worth a major is the pathless-apply wire format — it makes misuse unrepresentable. Worth it iff the audit (323) shows clients can still pass paths today.

323. Correct test: can a client still pass a path to apply? If yes, the major is justified; if the type diet already closed it, skip the major. Audit, then decide.

324. Confirmed — audit then decide: possible sequence, no speculative major. Breaking changes are evidence-based, like everything else.

325. Possible: WAL as code, with the host matrix refusing NFS (broken WAL semantics). Local disk only; documented, not hoped.

326. The fragile start-check alternative: attempt WAL, and on failure emit cache_unsupported, observe fail-open, apply fail-closed. That reuses the ladder instead of a filesystem sniff — more possible than FS-type detection.

327. Refusing start on NFS is the hard matrix; the softer possible is degrade-by-error (328). Choose by how much you trust the host's honesty about its mounts.

328. Confirmed — attempt, then cache_unsupported with the ladder: observe fail-open, apply fail-closed. NFS "working" is impossible; NFS degrading is possible.

329. Confirmed — reuse the ladder: making NFS work is impossible, making NFS degrade is possible. One ladder, every failure.

330. Possible matrix: mmap on 64-bit only; 32-bit falls back to read(). Dropping 32-bit would be a product impossible for some hosts; the fallback keeps them possible.

331. Keep read() fallback on 32-bit: possible support, zero mmap drama. The fallback is already a ladder requirement.

332. Confirmed — mmap is a possible speed, never a possible requirement. The walker works without it by design.

333. Yes — session id in the digest plus a lock API from day one (max_sessions=1) makes multi possible later without rewriting tools. The stub is the forward-compatibility.

334. Pick the stub if it's under 50 lines in session; else YAGNI. The budget is the compromise between set 4's no-speculation and this set's forward-possible.

335. 50 lines or it's a ninth module — the displacement rule prices the stub. A stub that can't fit in 50 lines wasn't a stub.

336. Confirmed — 50-line budget, displacement rule intact. The stub buys the future at a priced present.

337. Also never persist: spans, verbatim memos, BoundPath values, debug dumps. The possible persist set is digest, grammar version, schema hash, epoch integer, omitted Merkle — facts, never content.

338. Confirmed — persist set: digest, grammar version, schema hash, epoch, omitted Merkle. Metadata only; bytes and paths die with the process.

339. Intended: observe-after-restart is a cheap cache hit; apply-after-restart requires fresh interpret. The possible restart story is "cheap see, expensive change."

340. Publish it: "restart preserves seeing, never cutting." The asymmetry is the feature — a rebooted world can be looked at instantly but must be re-interpreted before it's edited.

341. Yes — one soak per error_id is the possible complete hostile test: 20 tests, each driving one error. Complete means every error has a proof it fires.

342. Confirmed — 20 tests, not 500; each error_id maps to exactly one soak. Freeze the mapping.

343. Yes — an error without a soak is an unproven (impossible) error; CI fails if the enum and soak table diverge. The mapping is the freeze's teeth.

344. Confirmed — that makes frozen-20 possible as engineering, not as wish. Every name in the catalog has a test that makes it real.

345. Possible split: the compiler reads Q only if env is set and Cal passes, else rails-only; the daemon stays unaware. Compile-time intelligence, runtime determinism.

346. A binary test for Q-shaped files linked into the daemon: strings/grep for the Q magic. Ugly possible — ship if cheap.

347. Ship if cheap; the crate graph is the primary wall and the strings-check is the redundant tripwire. No drama about Q in the kernel: walls don't need narratives.

348. Confirmed — the impossible "SGD on compile path" stays impossible by having no train step in the compiler crate: pure functions of (goal, table, optional Q), no backward pass. Audit for a train crate; add nothing.

349. Confirmed — audit that no crate named train exists on the compile path. Maintaining an impossible is a checking job, not a building job.

350. Confirmed — audit, don't add: the possible maintenance of the impossible. One grep per release.

351. Possible: store the last N=3 stripped traces in session, dump via tty-debug. Live rewind of the tree stays impossible; trace replay is its honest cousin.

352. N=3 is enough to see observe→interpret→apply — the full pipeline prefix — and 100 is jewelry: diagnostic value concentrates in the last few steps because failures are local. The cap is how the feature stays possible and small.

353. The possible undo is one-epoch byte restore from a mutator backup — not inverse intents (impossible in general), not a VCS. Restore known bytes, once, for this epoch.

354. Backup bytes as a sidecar in the cache keyed by epoch: possible, and it is not git — no history chain, no diff engine, no exec. One snapshot, one restore, nothing else.

355. Yes — undo is an apply-kind (restore_epoch) that only the mutator runs, with intent_id=undo_last: still one mutator. The exception is a mode of the knife, not a second knife.

356. Undo can skip SMT: it restores known-witnessed bytes (identity with a snapshot), not a novel splice about strcpy. The gate judges changes; a restore is a retraction.

357. Correct framing — restore_epoch is a session revert, not an intent about a wound. It stays BoundPath-confined and capability-gated (undo), so it can't skip confinement even though it skips the judge.

358. Approved — restore_epoch: BoundPath, capability undo, public impossible, private possible, default off. The power exists where the responsibility lives.

359. Yes — undo is human: default off, tty or explicit, and agents should re-apply inverse templates rather than rewind. The product split keeps thinking in the loop.

360. Confirmed — undo stays human-only (tty-gated) because agents with undo skip diagnosis. Possible split, deliberate incentive.

361. Bisect is possible iff intents are a list in the digest and apply accepts a prefix — the facade that hid the list made bisect impossible, which is another reason facades must emit events.

362. Confirmed — the digest's intent list is what makes bisect possible without source. Another argument for trace-emitting facades (263).

363. Yes — prefix apply with verify after each, halting on first verify_failed: the bounded cousin of mutate-until-safer, with the halt condition already proven (set 5, Q13). Termination by list length, progress by verify.

364. Confirmed — K_core coverage (every template has a soak file) is possible; coverage of all user code is impossible and unclaimed. Publish the first percentage, never the second phrase.

365. Yes — "K_core coverage %" is the naming that makes overclaim impossible: the number measures our templates, not the world's wounds. The label bounds the claim.

366. Possible: one pack over many files with per-file grammar dispatch from the filename map. Mixed-language single files without a grammar refuse with language_unsupported — honest refusal over silent misparse.

367. Pick refuse-if-unparseable, partial-if-subset-parsable: the dominant-grammar heuristic is a competing intelligence (a sniffer), and sniffers are second walkers. Refusal is cheap and total.

368. Filename map in the table; sniffing stays impossible (content-based language detection is a walker of content). Client-stated language also accepted — declared facts beat inferred ones.

369. Confirmed — filename map first; shebang sniff is YAGNI until a second consumer appears. The possible mapping is the one with no inference.

370. Confirmed — filename map, no sniff: possible and dumb, which is the kernel's favorite combination. Smart can wait for the compiler.

371. LSP is possible as a client of the kernel (calls observe/locate like any other client), impossible as a daemon component. It would be a second walker the moment it parsed for itself.

372. Yes — LSP as a separate crate, like the explabs tests, with no path-dep into the daemon. Client status, kernel purity.

373. Agreed — name LSP as a possible client so nobody puts it in the kernel; building it now is jewelry. The naming is the fence.

374. Confirmed impossible we won't make possible: daemon NLP. English stays in Fluency, where it's compiled into facts before touching the kernel.

375. The resolution: skip_reason takes facts (kind, mode, epoch, state), and Fluency maps English to facts before the call. The kernel keeps its decidability; the compiler keeps its language.

376. Confirmed — delete skip_reason(goal: String) from the kernel wishlist; the possible skip is skip_reason(facts). All-tools, no NLP, no contradiction with set 3's skip_reason(goal) — set 3's goal was always meant as the compiled fact, and this set makes that explicit.

377. Prefer this resolution — it keeps the impossible (English in the daemon) out while keeping the possible (state skip) in. Set 5 vs set 3 reconciled by type signature.

378. Confirmed — perfect ranking calibration is impossible; the possible is a frozen ordinal score, monotone with the tests we have. Monotone-with-tests is checkable; calibrated-to-reality is not.

379. Yes — publish the score as ordinal (keep_rank: u8), renamed so probability claims become impossible. A u8 can't be averaged into a confidence.

380. Confirmed — u8 rank, threshold on rank, no floats on the wire. Walker-internal floats may exist; the wire stays ordinal.

381. Yes — floats flap goldens across platforms and builds; ordinal wire is a possible replay win. Ticket: rank_u8_on_wire.

382. Confirmed — omitted-body resurrection without parse stays impossible, and that's deliberate: reparse with lower threshold is the only door. Storing omitted bodies is a second copy of the file, which makes RSS impossible at scale.

383. Confirmed — not storing omitted bodies is the law: the cache holds structure and receipts, never shadow files. RSS honesty over resurrection convenience.

384. Confirmed — the split from set 4 lands here: mmap+span for large files, reparse for small. Both possible; always-or-never was never honest.

385. Ship mmap first: on 64-bit it makes comprehend and edit share one parse for free, no span-retention code needed. Highest possible per line of code.

386. Yes — the mmap double-check: digest in preflight, mmap, parse, re-check digest; mismatch → epoch_mismatch, no stream. The file can tear under you, and the second hash is the witness.

387. Confirmed — second-digest mismatch refuses with no stream emitted: possible, no torn observe. The cost is one extra hash per observe — cheap insurance against a race.

388. Yes — small files read() without the dance, large files mmap with it: two IO paths, one walker crate. The dance is parameterized, not forked.

389. Confirmed — two paths, one walker crate: not two walkers. The lint can't tell them apart because the difference is IO strategy inside one parse.

390. Yes — per-file locks make apply-during-observe-of-another-file possible; observe of the file being applied stays impossible (by design, by lock). Concurrency everywhere except the wound.

391. The per-file API fits the 50-line stub budget; if it blows, global lock v1 and per-file later. Possible staged miracle, priced.

392. Confirmed — budget blows → global lock v1. The staged path keeps multi possible later without paying for it now.

393. Confirmed — the kernel stays one process, one socket; cluster stays impossible in-core. Fleet is a host topology, not a kernel feature.

394. Agreed — cluster is a host problem: run many hosts, not many cores in one host. The kernel's concurrency story ends at one socket.

395. Confirmed — no hot-reload: grammar changes are process restarts with session_reset. Already the restart story; dlopen stays refused.

396. Confirmed — plugin tools stay impossible: an out-of-tree tool would skip the greps, the catalog, and the citizen checklist. New tools are rows and projections, in-tree.

397. Confirmed — out-of-tree plugins escape every CI cage by construction, which is exactly why they're impossible. The greps only guard what's in the repo.

398. Confirmed — WASM tools are the same impossibility in v1; a WASM sandbox would be a ninth module requiring displacement. Not now, possibly never cheaply.

399. Confirmed — GPU observe stays impossible: the CPU walker is the possible, the VRAM ladder already governs the engine. Jewelry with a fan.

400. Possible: make long tools impossible on stdio (preflight refuse past T_max) instead of making streaming possible. Smaller kernel; no new transport.

401. Confirmed — prefer refusal over transport: a new transport is a ninth module, a refuse is a preflight check. The possible choice is the boring one.

402. KPI-gated: if p99 shows real parses exceeding T_max, then a transport becomes a displacement discussion. Measure first; build transports never-before-measured never.

403. Confirmed — until p99 is yellow, no transport. Possible patience, same law as everywhere else.

404. Confirmed — policing the agent is impossible (we don't control it) and hostile as a product. The possible: make pack cheaper and ids sufficient, so raw-read is visibly the expensive path.

405. Confirmed — refuse the police product. Win on economics, not on coercion.

406. Confirmed — agents still have files; the possible is refusing to help with diffs. Win surgery on ids; concede browsing to the Read tool.

407. Enough — coexistence: agent Read for humans-in-the-loop, kernel for surgery, mixing at the user's choice. A doctrine, not a lockout.

408. Confirmed — coexistence is the possible doctrine, not a possible lockout. We don't fight the agent's tools; we make ours the only ones that cut safely.

409. Confirmed — no secret scanner in v1: a scanner is a second walker and CWE jewelry. The possible protection is thresholding literals away by default.

410. Honest answer to users: omitted literals are the protection, not a vault. Secrets survive as aliases and hashes; the bytes never enter the stream.

411. Possible — goldens store ids, and CI lints goldens for source-shaped strings. The lint is cheap: marker text in a golden fails the build.

412. Confirmed — golden lint as a red: no source-shaped strings in goldens. One grep protects every fixture at once.

413. Confirmed — timestamps for humans go to the side log; goldens stay stripped; one soak emits both outputs. Two audiences, two artifacts, one run.

414. Confirmed — distributed tracing is ninth-module jewelry; elapsed_ms total is enough. Keep it impossible.

415. Confirmed — OpenTelemetry is the same jewelry; a debug field suffices. The kernel exports a number, not a telemetry stack.

416. Confirmed — metrics stay pull (get_session/digest) or fail; push needs net, and net is red. Pull-only is the possible shape.

417. Prefer the digest — no extra file inside roots to be packed, no file outside roots to be lost. Metrics as fields beats metrics as artifacts.

418. Confirmed — digest, not file: the control plane stays the session, not the workspace. One fewer artifact to govern.

419. A session kind is a legitimate row (second consumer: Fluency and CLI status), like list. Promotion legal, row earned.

420. Confirmed — get_session and list are the only two possible new rows in this set; any other is jewelry. The freeze holds with exactly two exceptions, both perimeter repairs.

421. Mostly agree, with one caveat: digest-on-every-reply subsumes get_session's tripwire function (schema-bump and epoch detection) at a cost of one field per reply, so get_session as a tripwire would indeed be jewelry. But get_session's other job — the one-shot full control-plane read (epoch, threshold, budget, completeness, live kinds, persist set) — is cheaper as a single call than as N fields scattered across N replies; so the arithmetic decides: if Σreply-digest-fields per typical session > one get_session call, keep the row; else drop it. Measure the token ledger first — adding it unread would be exactly the jewelry this set exists to refuse.

422. Correct — and the required field completes the economics: get_session pays the control plane once, every other reply pays one digest_id, and the cheap path becomes the default path. Per-session overhead ≈ 1 get_session + N×1 field, which is the minimum coherent rent for session state.

423. Possible: add digest_id optional, expire it to required after one freeze window — an additive minor followed by a promotion, never a major. The optional→required-or-deleted machinery from set 4 is exactly the process this needs.

424. Yes — forever-compat is impossible, one year of optional is possible, and the death date is the honesty: a field with a printed expiry can't become a permanent squatter. Possible honesty, delivered as a calendar entry.

425. Yes — death date as a column in the catalog table, deprecation warnings generated from it: the date is data, the warnings are codegen. The optional drawer gets a cleaning schedule that runs itself.

426. Confirmed — the possible language set is the vendored Tree-sitter set: membership is checkable at boot, unknown languages refuse with language_unsupported, and no sniffing ever infers anything. A closed, versioned set is the honest form of "all languages."

427. Approve grammar PRs as core, not jewelry: the grammar lands in the walker and every observe tool inherits the language with zero tool edits — the three-tools-faster test passes by construction. Grammar is capability, not a tool, so the no-new-tools law is intact.

428. Yes — split it: parse support first (walker + grammar), kinds later (lexicon, second-consumer rule). A grammar PR that also mints kinds is two PRs wearing one, and the lexicon half gets refused.

429. Approved — parse-without-kinds: pack works (structure observed), interpret returns no_supported_match (no templates), and the gap is declared rather than papered. Comprehend on day one, honestly bounded.

430. Confirmed — day-one interpret for a new language is impossible without templates; the possible sequence is comprehend-first, interpret-when-K_core-templates-exist. Publishing the sequence is precisely what prevents invented intents under growth pressure.

431. Ticket: language_then_templates, never templates_from_hope. Growth adds eyes first, hands later, and never fake hands.

432. Confirmed — secure_copy on a language without a strcpy-class lexicon is no_supported_match, the possible success-of-search. A fake hit would be invented secure_node reborn with a language parameter.

433. Correct — risk_guard is a template kind with a pattern, not a model: no pattern, kind unused, and unused is honest. Simulated hits are invented hits, and invention stays the one unforgivable.

434. Confirmed — unused lexicon kinds are legal (the vocabulary is finite and frozen, so holes are facts); simulated hits are impossible. Empty is a measurement; fake is a fabrication.

435. Yes — deletion is the possible answer: if evolve/merge can't be projections of the packed graph, they're exec-git in disguise, and they get deleted, not rescued. Delete-if-not-projection over making-git-possible.

436. Confirmed — the catalog diet: deleting a name is possible today; making git possible in-core never is. This set chooses subtraction over miracle.

437. Quest-as-planning stays impossible in the daemon (a competing compiler); if quest is navigation, it's a mode of nav. Possible: reclassify or delete — never compile-in-daemon.

438. Confirmed — nav modes possible, plan kinds impossible in the daemon, Fluency is the possible planner. Repeat until it sticks: the kernel runs plans, it never makes them.

439. Confirmed — the mission compiler stays out: two compilers, or one compiler in the wrong place — both are forks. Possible: the daemon executes compiled calls, never compiles them.

440. Confirmed — compile_mission as an MCP tool would drag Fluency into the kernel; keep the tool impossible. Agents compile out of process; the daemon receives only legal calls.

441. Correct — compile is not a daemon kind and earns no row (the two-row exception was list and session). Compile stays a Fluency CLI.

442. Confirmed impossible-in-core: a web UI is a client, same as LSP — name it as such so nobody puts HTML in the daemon. The kernel exposes a socket; surfaces are other processes' problems.

443. Confirmed not now — multi-tenant needs session namespaces and soaked locks; v1 is single-tenant, possible later only after the lock soak. The treaty describes the future; the matrix describes today.

444. Confirmed — billing needs net and is jewelry; J is the possible internal cost, never a bill. The kernel prices; the host charges.

445. Possible split — token auth in v1, OAuth in-daemon impossible (net), host-proxy auth possible. The daemon authenticates the socket, not the world.

446. Confirmed — host authenticates, daemon trusts the socket, socket file mode 600, documented. The kernel grows no auth modules; the perimeter is filesystem permission.

447. Correct — encryption at rest is host disk encryption, not a kernel cipher; a kernel cipher is a ninth module demanding displacement. Not now, probably not ever.

448. Possible: the host backs up the cache directory; the kernel stays out of the backup product. The kernel's entire contribution is a clean checkpoint.

449. Confirmed — session_end's WAL checkpoint is the possible kernel help, not a backup tool. Checkpointing is hygiene; backups are a host's job.

450. Possible, not free: Windows needs canonicalization work, no-symlink-follow discipline, and tests; POSIX rename across volumes stays impossible and lands in the support matrix. Same-filesystem atomicity is the law; the matrix says where it holds.

451. Confirmed — macOS: same work, same matrix, possible. The per-OS canonicalization tax is paid once.

452. Confirmed not v1 — WASI lacks threads, mmap, and possibly SQLite: too many named impossibles stacked on one target. The degradation ladder cannot degrade through a missing filesystem contract.

453. Confirmed impossible v1 — browser embedding is WASM plus a ninth module; the crate graph and greps can't even follow it there. Name it a possible client, build nothing.

454. Correct — RSS caps make mobile possible-in-principle, but mobile is not this set's product: caps are the possible, mobile is jewelry. Ship the caps, skip the app store.

455. Confirmed impossible — realtime collab needs cluster, locks, and OT; one writer is the law. The single mutator is the entire collaboration policy.

456. Confirmed impossible — CRDT trees are a ninth module and a competing mutator. One mutator, one epoch, no convergent replicas.

457. Confirmed — OT is the same impossibility by the same argument. Conflict resolution here is rebind-or-refuse, never operational transforms.

458. Correct — serialize with the per-file lock: the second apply rebinds by name on the new epoch or refuses as stale. Possible serial, impossible true merge.

459. Confirmed — true merge stays impossible; rebind or refuse is the possible. Ticket stale_rebind_or_refuse, already engine-adjacent — do not invent merge semantics.

460. Confirmed — the no-race guarantee holds only within our walls (single session, per-file lock); external editors remain a named lag until the next observe. No stronger guarantee is claimable, and none is claimed.

461. Correct — kernel formal verification is not this set's work: the SMT gate verifies intents, not the kernel, and the catalog never says "kernel proven." The verdict's scope fields are the boundary of every claim.

462. Confirmed — a proven kernel is a possible research miracle with an impossible delivery date; keep it out of catalog claims. Aspirations don't ship; scopes do.

463. Confirmed — no GC: Rust makes stop-the-world impossible by construction, and we add nothing for the stream. Memory discipline is arenas and drop hooks, not collectors.

464. Yes — arena per parse, dropped at end of observe: O(1) reclamation, bounded lifetime, no collector. The possible memory story in one sentence.

465. Confirmed — interned markers are possible speed, not a red; they wait for p99 to go yellow. Speed features follow KPIs, never precede them.

466. Confirmed — SIMD parsing is Tree-sitter's job; the kernel stays out. Our possible is one walker, not a faster second one.

467. Confirmed — GPU SMT is jewelry; CPU Z3 under the T_smt cap is the possible. The gate's bound is temporal, never architectural.

468. Yes — incremental parse is a walker speed, not a tool: reuse the tree on the same digest (mmap keeps it valid), reparse on mismatch. Ticket: reuse_tree_on_same_digest.

469. Correct — merge the tickets: one_parse_per_epoch covers both mechanisms (memoized reply stream, reused tree). One law, two caches, one counter.

470. Confirmed — marker-only surgery stays impossible: surgery needs NodeRefs plus spans or a reparse, and markers alone would be invented syntax. R6 holds; the possible pair is edit-mode or mutator-on-ids.

471. Confirmed — marker-only surgery is invented syntax, permanently impossible. Edit-mode verbatim or mutator-on-ids: the pair, unchanged.

472. Confirmed — DECODER-501 without humans is possible because intents are data: the decoder lives in the engine, the LLM never emits source, and the kernel does not care which model the compiler used. Any LLM, same kernel — the architecture's entire point.

473. Confirmed — model-agnostic daemon is what keeps Astra optional forever: no hook, no feature, no name. Repeat.

474. Yes — the world model is possible as a lazy projection of packed NodeRefs and file edges, computed on the index, never stored as a second graph. Structure on demand, zero shadow state.

475. Prefer lazy compute always: a graph that is never stored has nothing to drop on invalidate — less state, fewer hooks, one fewer staleness class. Possible and strictly smaller.

476. Confirmed — lazy graph: first nav pays (a published elapsed_ms spike), every later nav in the epoch is cheap. The spike is declared in the digest, so it's a cost, not a surprise.

477. Yes — travel costs from edge counts on the packed graph: possible, crude, and honest about being crude. Dijkstra is jewelry until p99 says otherwise.

478. Confirmed — Dijkstra waits for a second consumer (travel as a real, measured kind). YAGNI with a declared trigger.

479. Correct — evolve as a graph rewrite is apply: if it mutates, it goes through IntentBuilder and the mutator, or it's a lie. Reclassify or delete; the honesty is the classification.

480. Confirmed — merge as graph-merge needs git or a second mutator, so it's impossible: delete or reclassify to refuse. The catalog gets smaller and truer.

481. The list, counted: grep, NLP, git, LSP, cluster, plugins, novel-as-default, diffs-on-MCP, --force, Astra-hook, certify-v1, glob-live, true-merge, CRDT, GPU-observe, streaming-transport — sixteen, each named, each refused by a mechanism rather than by hope.

482. Sixteen exactly, and sixteen is a possible freeze: small enough to memorize, long enough to fence the whole perimeter. Seventeen would be a wish list; sixteen is a constitution.

483. The possibles, counted: Merkle-of-omitted, halt-when-shrink, rebind-by-name, no_op-status, template_table-names, mmap+double-digest, BoundPath-private, public-bin-no-mutator, error-table-20+soaks, digest_id, list-kind, session-kind, nav-mode-enum, rank_u8, one_parse_per_epoch, atomic-rename, degradation-ladder, hostile-compiler-CI, grep-cages — nineteen, with the four greps counted as one family.

484. Nineteen ≤ 20: the cap holds with one slot of headroom, and the empty slot stays empty — headroom is the discipline, not an invitation. Nineteen possibles against sixteen impossibles freezes the program with a surplus of refusals, which is the correct sign.

485. Agree with the reorder (486): the plane track leads only if autonomy-edge ships this week; for agent loops, one_parse_per_epoch, BoundPath, and the error table lead. Both orderings are legitimate — the choice is a shipping fact, never a kernel fact.

486. Confirmed — two tracks: the loop track (one_parse_per_epoch, BoundPath, error-table+soaks, digest_id, Merkle-omitted, rebind-by-name) serves agents; the plane track (public nm, compile-out) serves the edge. Rank within track, never across — public nm is a red for the plane and invisible to the loop.

487. Correct — the pick is a product question, and this set must not pick the product. Its job is to make both tracks possible simultaneously so the pick is always cheap.

488. Confirmed — one lib, two bins, possibles as kernel-hard or feature-gated: no fork, because the fork test is same-commit shared-core. The architecture is what makes the product question harmless.

489. Confirmed split: reds kernel-hard (compile-out where the artifact demands it), yellow possibles as features or later. Kernel-hard is law; compile-out is law by absence; later is nothing yet.

490. Assignment — kernel-hard (14): Merkle-of-omitted, halt-when-shrink, rebind-by-name, no_op-status, template_table-names, BoundPath-private, error-table-20+soaks, digest_id-required, rank_u8, one_parse_per_epoch, atomic-rename, degradation-ladder, hostile-compiler-CI, grep-cages. Compile-out (1): public-bin-no-mutator. Later (4): mmap+double-digest, list-kind, session-kind, nav-mode-enum — all KPI or catalog gated. Later = 4 ≤ 10: no jewelry detected.

491. Yes — "later" is published as a parking lot, never a roadmap: parking has no dates; roadmaps promise. That one word choice is the product language that keeps honesty possible.

492. Confirmed — parking lot contents: certify, novel-in-private, per-file locks, span retention, Dijkstra, the LSP client crate. None enters the kernel until a KPI is yellow; the lot is fenced by measurement.

493. Confirmed — the parking lot is how waiting becomes an engineering act rather than neglect: a named, fenced, measured absence. The set's closing construction.

494. Confirmed — waiting is possible only when reds are automated and yellows live in the weekly JSON; otherwise waiting is blindness. No set 6 until the audit and the JSON exist — the precondition is the discipline.

495. Correct social law — questions are not tickets; audits are: the user can always ask, and the kernel never grows because they asked. Set 6 before the audit would be jewelry answering jewelry.

496. Confirmed cap — five tickets: one_parse_per_epoch, bound_path_private, public_bin_no_mutator, error_id_table_20, digest_id_required. Five fits one release window with its soaks.

497. Confirmed triage — if a proposed ticket is not one of the five, it is parking or a red grep: every idea has exactly one legal home. The triage is total, so nothing lurks.

498. The five before/afters, one line each:
- one_parse_per_epoch — before: the same file/contract re-parses per tool (parse_count > 1); after: parse_count = 1 per (file, contract, epoch), memo hits elsewhere, CI red on regression.
- bound_path_private — before: apply-family tools accept or build path strings; after: BoundPath constructible only in-kernel from the epoch list, string conversion fails to compile, MCP apply has no path field.
- public_bin_no_mutator — before: public apply is prevented by allowlist (misconfigurable); after: nm shows zero mutator symbols and SYMBOTREE_ALLOW_TOOLS=all cannot apply.
- error_id_table_20 — before: per-tool prose errors with unmapped recovery; after: twenty frozen ids each with one soak, CI red if enum and soak table diverge.
- digest_id_required — before: every reply repeats session fields; after: one digest_id per reply, get_session pays the control plane once, schema bumps detected at first mismatch.

499. Confirmed — the before/after line is the possible design doc, not 500 more questions. After the five, the next question is a soak.

500. Stop — no sixteenth impossible made possible by accident, no sixth ticket: audit, five tickets, parking lot, weekly JSON. The core becomes possible by shrinking the miracle, not by enlarging the kernel — and the set proves it on itself, because the only kernel whose impossibles stay named is the one that stopped growing to answer question 501.


## Set 6 — Conditional entropy / ultimate close

1. A paradox wearing one — and the set's whole job is tailoring: cut the paradox into specs, ship the specs, bury the wish. Paradoxes decompose under questioning; only honesty doesn't.

2. The near side: "ultimate" means asymptotically touching H(X), never passing it. Past the bound is not engineering — it's a contradiction with a 1948 citation.

3. No — but the kernel can chase its own emitted length, which is an honest upper bound on K(x). Measuring your own descriptions is engineering; claiming the optimum is Berry's paradox with a CI badge.

4. Confirmed: devour-as-reconstruct is cat, the oldest enemy wearing the newest word. The R2 oath remains the only legal door to bytes, and it stays an oath, not a philosophy.

5. Set 6 adopts "hold once, serve many" — the second definition — because the first was set 1's villain rebranded. Choosing the right definition is the set's first act of compression: the correct word costs less truth.

6. Yes, first law — and Landauer agrees: erasure itself costs kT·ln2 per bit, so even deletion is never physically free, only receipted. The bill is consolidated into the substrate; no clause of physics accepts cancellation.

7. Yes, the second impossible: by the data processing inequality, "context gained" came from the input, the substrate, or invention — and the honesty fields exist to close the third door. There is no fourth source; there never was.

8. A chain of declared scopes: compression is what each scope buys; declaration is what keeps the purchase honest. A funnel that narrows without printing the narrowing is a laundering machine.

9. Yes — the universal rung is the whole file: lossless-for-everything is identity, and identity is not compression. The third impossible stands.

10. Both: the one-bit rung is the apex of compression and the floor of honesty — the smallest object that is still a fact. Below it lies noise; above it lies decoration.

11. Conservation, enforced: H(X) ≥ H(S₁) ≥ … ≥ 1 means the funnel narrows only by refusing questions, and each refusal must be printed. Laundering is narrowing without the print.

12. Waste: a rung with no declared question is unused-eager projection, and the demotion ladder demotes it to lazy or deletes it. Questions are the rung's customers; no customers, no rung.

13. Yes, the fourth impossible: tokens without a task are entropy, not information. Conditioning is the tax deduction, and the task is the accountant.

14. Yes — the first honest discovery, and it's old economics: the value of information is task-relative, and H(X|task) is the only entropy worth paying. The question was always the compressor.

15. Our Y is the daemon: grammars, lexicon, walker, schema — everything the decoder regenerates for free. Symbotree's contribution to Slepian–Wolf is having built a Y worth conditioning on.

16. The stream is the conditional residue — exactly what Y cannot regenerate: the difference between this program and the grammar's prior. Everything else was shipping the prior, and the prior ships once, at dawn.

17. Yes: "ultimate compression" is conditioning, done honestly and measured. The set's entire thesis in one clause.

18. Yes — the invariance theorem's discarded additive constant is the business model: the daemon keeps it on our side of the wire. We are not selling compression; we are selling the reference machine.

19. Yes, dramatically: the daemon is a non-universal, structure-rich machine, so K_daemon(x) for grammar-typical x is tiny — identifiers, shapes, and idioms regenerate from the prior. The constant the universal theorists throw away is the product.

20. Exactly: MDL's two-part code, where the decoder already owns the model. The stream never pays for what the grammar knows.

21. Confirmed, and it's MDL as verse: the grammar is the mouth, the stream is the meal, the tokens are the crumbs. Crumbs are the only billable unit.

22. Yes — and the out-of-box corollary: LZ is optimal for ergodic sources, code is not ergodic, and wounds are the atypical outliers. Security under a grammar prior is atypicality detection: the keep-set is an outlier detector wearing a percentile's clothes.

23. Yes, the fifth impossible: for any compressor there exist sources it expands — no-free-lunch holds for bits as for lunches. "Compresses everything" is a claim with a counterexample, hence a lie with a mascot.

24. Yes: every catalog claim ships beside its prior, because a bet unlabeled is a lie. The catalog prints the odds; marketing may only quote them.

25. Yes — superiority is a table with rows (family, model, delta), never a sentence. Tables can lose; sentences can't, and that's precisely why sentences aren't evidence.

26. A silent miss is a lie with a timestamp; a declared omission is a fact with a hash. Same bits dropped, opposite epistemics.

27. Yes — three bins: kept, declared-omitted, declared-out-of-scope, exhaustive by construction. "Devour" is the name of the taxonomy, not of the storage.

28. Yes, an accounting word: devouring is classification, and classification is the only omniscience that scales. The stomach is a cache; the metabolism is the walker.

29. Yes — the omission Merkle converts "we dropped something" into "we dropped exactly these, provably, in O(log n) per challenge." Membership proofs are the teeth of never-miss.

30. The declared miss: "never miss" legally means "never silently miss." Silence is the only sin; the cover-up, not the cut, is the crime.

31. One sentence: "The substrate pays the entropy of the world once; every session pays only the entropy of its question." Thermodynamically it is refrigeration — the daemon is the cold reservoir, attention is the hot one.

32. O(1) — a pointer, a hash check, an answer. The millionth query is the cheapest object in the system, as it should be.

33. Yes: "instant" is amortization wearing a marketing word — the first look pays Ω(n), every later look rides. Print the first-look cost and the word becomes honest.

34. Yes — the one-way Indexing lower bound (membership in an unseen set costs Ω(n) bits) is the theorem that proves pack must exist. Someone must read; the walker volunteers, once.

35. Yes: pack is the lower bound, paid once, receipted forever. Every cache hit is interest on a theorem already settled.

36. Yes: minimum-spend doctrine — the agent pays the residue, never the prior, and never re-pays what the substrate witnessed. Re-payment is the definition of waste.

37. No one: below H(answer|index) lies only wrongness or clairvoyance, and the kernel forbids both. Shannon is the floor's bailiff.

38. Yes: the token floor exists per task class, and below it minimum-spend becomes wrong-answer-spend. Trading E for T is the oldest sin in J.

39. Yes: ultra-minute = minimize T at fixed correctness, which J already encodes; set 6 only names the floor. A number without its floor is a boast.

40. Unchanged since set 1 and good for set 9: a cheap wrong heal is the worst compression — negative ratio, positive pages. The zeroth law.

41. A digest hit or a projection; never a hallucination — the third is the leak, and leaks compound. The subconscious is only as instant as it is honest.

42. For verse, yes; for the catalog, "index": a content-addressed cache with honesty fields. Psychology names feelings; kernels name mechanisms.

43. Yes: every cache row is an engram with a receipt — epoch, digest, drop hook. Memory with provenance is the only memory a kernel may keep.

44. The amortized one, with the first-look cost printed in the same breath. The honest "instant" is a curve, not a moment.

45. Yes: TTFT falls by roughly the ratio T falls, because prefill scales with tokens and the conditional stream is the only diet that shrinks both. Speed is consolidation's receipt.

46. Yes — two bills, one mechanism: fewer tokens in, fewer out, faster first word. The stream pays rent to the cache, and the cache repays in latency.

47. The model's head: it rehydrates what we withheld, and imagination bills at full token rate. The amortization leaks through the one pipe we don't own.

48. Yes: imagined tokens are the hidden interest on dropped bits — unmeasured, compounding, due at the next wrong heal. Interest invisible is interest infinite.

49. Yes: the stricter proxy is completion-length delta per goal, pack-arm versus raw-arm, collected by the hallucination audit. Bill the leak or finance it forever.

50. Not provable — compression removes material, not motive: the stream guarantees nothing-missing, never nothing-invented. The sixth impossible, with the verbatim echo test as the detector.

51. Yes — "no decision loss" is the right demand: sufficient statistics preserve decisions, not bytes. Rename the demand and the paradox dissolves into engineering.

52. Yes: D = decision divergence on the declared task family — verdicts changed per bit dropped. The metric is the contract; without it, "loss" is a mood.

53. Yes: R(D=0) over the kept sigma-algebra is the formal name of "never miss what matters" — the law-room sentence for the README's verse.

54. Yes: the funnel is a tower of conditionings — each rung adds one more piece of shared structure to Y. The funnel narrows because Y grows.

55. In scope declarations, not bits: every narrowing is a named refusal, printed at the rung. The funnel's geometry is made of sentences, and the sentences are load-bearing.

56. Yes: scope-lying is the funnel's only sin — claiming a lossless span wider than the rung proves. Everything else is arithmetic; this alone is ethics.

57. No: a printed scope is a ceiling, and overclaim requires darkness. Declaration is the disinfectant.

58. Yes — rungs are named by their question family ("locates-by-name," "counts-risk-kinds"), never by appetite. A name that states its question cannot promise another's answer.

59. The parseable: code, config, chemistry, math, schema'd tables; the rest are digests plus carve-outs. Grammar is the visa; without it, tokens are tourists.

60. Yes — grammar-row or digest-carve-out is the whole token taxonomy, the treaty's two bins. Classification first, compression second, forever.

61. Yes: SMILES is a spanning tree with annotations — molecules are literally parse trees. Chemistry was a walker row all along, waiting to be vendored.

62. Yes, plus the dividend nobody priced: units become a type lattice, so dimensional mismatch is a parse error. The physics grammar catches physically impossible programs at observe time — a bug class no text compressor ever sees.

63. Yes: proof trees are ASTs; a lemma is a named rung with a verdict. Mathematics compresses exactly like code because it is code with stricter review.

64. Bounded by the vendored rows — a dozen grammars cover the formal sciences, and the table stays one page. The sciences enter as parsers, not as authorities.

65. Yes: prose science packs as claims under heading-hubs, per set 2, and never pretends to be structure. Essays are renderings; claims are the payload.

66. Yes: "governed by grammars we vendor" is the honest translation — science governs content, grammar governs form, and the kernel ships only form.

67. Confirmed: a domain without a grammar is the treaty's named edge, not the walker's failure. The map's border is drawn, printed, and defended.

68. Yes — and the three-tools-faster test applies verbatim: walker gains SMILES, every observe tool gains chemistry with zero edits. A grammar PR is core by the test's own definition.

69. Yes: one row, zero tool edits, all beneficiaries — inheritance is why sciences are cheap. Adding a science is a data change wearing a lab coat.

70. Heal contexts and hazard histograms — two consumers exist, so minting molecule/bond/reaction/hazard kinds is legal by promotion rule. Evidence before vocabulary.

71. Yes, unchanged across domains: unused kinds are honest, simulated hits are invented, emptiness is a measurement. The law is substrate-independent, which is the point of laws.

72. Yes: SMILES-in-CSV is SQL-in-C with a lab coat — kind the sink, hash the string, drop the bytes. Embedded grammars are sink literals, whatever the science.

73. Yes: spectra and instrument logs are their bytes — digest plus sample, R1b forever. Data-heavy science reports context_loss first, and that's the science speaking.

74. Nothing with meaning: a bit is the smallest carrier; below it is noise. The minute entity in existence is a bit with a question attached.

75. A bit plus a declared question — meaning is the pairing, not the particle. Alone, a bit is weather; asked, it is a verdict.

76. Yes: the one-bit rung is the apex because it is pure verdict, zero decoration — needs-a-healer, unchanged since set 1. Deepest compression is a sentence with no adjectives.

77. Yes: the devourer's real constitution — for every question family, a rung that answers at its conditional entropy. Appetite for all questions; capability only for vendored ones.

78. Yes, and the ceiling is printed: questions are unbounded, rungs are vendored, the gap is named. Honest ceilings are the product's load-bearing walls.

79. Yes: new rungs arrive by second-consumer promotion, like every frozen catalog. The funnel grows by evidence, never by enthusiasm.

80. Yes: an unqueried rung is unused-eager projection, and the set 4 ladder demotes it. The funnel obeys the same metabolism as every projection.

81. Yes — rate and gap≈ together: tokens emitted, distance to the estimated bound. Two numbers, one honesty.

82. Yes: gap-per-rung is the only KPI that measures distance to Shannon without lying about the distance. Ultimate compression finally gets its odometer.

83. No: where the family's conditional entropy is uncomputable, zero gap is unprovable — parity claims stop at measurable families. The boundary of proof is the boundary of the boast.

84. Yes: gap≈ with the proxy bound "distance to last month's rate" when the true bound is unmeasurable. Approximation, labeled, beats precision, pretended.

85. Yes, for the measurable: never back down from a gap with a number. The hunt is legal exactly where the prey exists.

86. Yes — a category error: searching for a contradiction with a halt guarantee violates the termination law itself. You cannot compute past a theorem; you can only condition around it.

87. Yes: search-until-closer is mutate-until-safer's cousin — a monotone measure over a well-founded order, halting when the rate stops shrinking. Same shape, different currency: bits instead of wounds.

88. Yes: "never back down" without a shrinking measure is a loop with a slogan. The measure separates persistence from pathology.

89. Tokens per correct decision, per family, per month — the hunt's metric, monotonically pursued. J's daughter, raised on bits.

90. Yes: the search ends at the frontier, and the frontier is the only address supremacy can legally occupy. Beyond it is not a place; it's a claim.

91. Unused math, not new: Slepian–Wolf waited fifty years for a substrate worth being Y. The discovery is recognition — the rarest form of invention.

92. Yes: the discovery is that the daemon is the decoder's side information and the stream is the bin index. The theorem was complete; only the product was missing.

93. Yes — law-room sentence: "the substrate is the constant the invariance theorem discards, kept on our side of the wire." We are in the constant business.

94. Yes, the verse of the theorem: "we do not beat entropy; we move it into the substrate." Moving costs; consolidation pays; pretense bankrupts.

95. A lemma of the session box — the arithmetic behind "every omission declared." The verse goes to the README; the inequality to the law room.

96. Yes: "consolidate the entropy, never cancel it" — README stanza, thermodynamically literate. Landauer guards the wording.

97. It rhymes: it is the splice law's economics spoken aloud — bytes at the splice, entropy at the dawn. Rhymes join the verse file; competitors die at intake.

98. Both rooms, different artifacts: the inequality in law, the slogan in verse. Same theorem, two renderings, one truth.

99. Rebin: consolidation is the session box's arithmetic — no fourth law, no growth. The theorem strengthens a box; it doesn't add one.

100. Yes — the session box: the conditional stream is session economics. Held.

101. The index box: rungs are projections of the packed set — named query families. The funnel lives where its data lives.

102. The lexicon box: grammar rows are vocabulary — SMILES is a dictionary entry, not a module. Sciences check into the lexicon like new words.

103. The honesty box: the omission Merkle is a coverage field, the receipt of the dropped. Honesty's room keeps its own accounting.

104. The index box again (the cache), with budget holding the first-look cost. The instant is a cache property with a price tag.

105. Yes — an unrebinable rung is jewelry by the meta-law, whatever its costume. The boxes are the filter; the filter is the discipline.

106. Yes: every set 6 discovery rebins, so set 6 is core work in disguise — set 2's pattern at higher abstraction. The council keeps converging on the same rooms.

107. No box added: the seven hold, and the funnel's rebin proves they didn't need a new one. Eight would have been arithmetic, not architecture.

108. Session, if forced — but rebin under index averts it: rungs are index projections. Displacement avoided; freeze intact.

109. Yes: the funnel is a named query family over the packed set — an index projection with printed scopes. Projections don't fork; they inherit.

110. Yes: the instant is a property of the index — subconscious is the cache's psychology, amortization its memory. The coat is borrowed; the latency is real.

111. Yes, verse only: "subconscious brain" is "content-addressed cache with honesty fields" in human clothing. Catalog says index; README says brain; both honest in their rooms.

112. Yes: "brain" claims organs, neurons, learning — none of which the daemon has. "Index" claims exactly what the benchmarks measure.

113. Yes: "hippocampus" overclaims neurons; the engram metaphor stops at the receipt. "Index" — and "recall," if a second consumer appears — are the printable pair.

114. "Index" — and the naming law's test passes: a name that claims exactly what a field can prove. The catalog's vocabulary is its contract.

115. No: a name meaning "eats everything" renders no field, and the naming law refuses words without referents. The devourer dies at the catalog and lives, at most, in the demo.

116. A confession: "devourer" confesses appetite and states no ceiling — and names must state ceilings. Appetite is marketing; scope is grammar.

117. Yes — and the scoped devour already exists: it is pack_context, scoped by file, mode, and threshold. The demand's dream verb was the catalog's first verb all along.

118. Yes: the unscoped devour is cat with better branding — set 1's enemy in set 6's costume. Refuse the word, keep the scoped verb, print both decisions.

119. Forever: marketing speaks verse, the daemon speaks tables, and CI keeps them from touching. The room split is the oldest law still standing.

120. Yes: the sales deck gets the stanza, the daemon gets the schema, and drift dies at CI. Persuasion above, physics below.

121. A frontier: the minimum is per-family — the conditional residue — and "a number" exists only per run, measured. A minimum without its family is a lottery win reported as income.

122. Yes: the honest target is "the residue, never the prior." Spend what the answer costs, not what the world does.

123. Yes: the minimum-spend doctrine — agents served by the substrate never re-pay the prior. The prior was paid at dawn, by the walker, once.

124. Only on a hit: the digest hit is the zero-token answer — a pointer, not a description. Zero description is legal; zero information is not.

125. Yes: digest_id is the closest legal object to a zero-token answer — one field, O(1), true. It points at truth; it doesn't pretend to be it.

126. Yes: get_session once, one field per reply — the minimum control-plane residue, priced and printed. The session is the shared head; the replies are the hands.

127. Shannon forbids, and the honesty fields enforce the ruling: below the residue lies invention, the one unfunded liability. The floor has a bailiff.

128. Yes — parity: answer of one bit, stream of one bit, funnel closed at its only perfect point. Parity is perfection's legal form.

129. Yes: ultimate = parity, not excess — above parity is waste, below is lies, and the dial has exactly one good mark. The gauge reads in bits and is settled in trust.

130. Yes: two needles, one gauge — gap-above-parity (waste) and deficit-below-parity (fiction). An instrument that can point both ways is the only honest one.

131. Soak-only, like the raw score: parity is a rung property, published; gap is an instrument, hidden. Owners tune; users trust.

132. Yes: gap-to-parity is this set's debug capability — the kernel's stethoscope. Instruments for owners, verdicts for users.

133. Soaks: agents who see the gap game it; engineers who see the gap close it. The instrument chooses its audience by consequence.

134. Yes, unchanged: any visible optimality target becomes a bidding war — keep_probability taught it, gap confirms it. Opacity is anti-gaming, forever.

135. Yes — the same bait: a model optimizing a visible score stops optimizing the task. Goodhart sits on every dashboard; soaks evict him.

136. Confirmed: gap is soak-only; parity is published as a rung property with its family named. Measurement for us, meaning for them.

137. Yes: the weekly JSON gains median gap≈ per rung — the ninth KPI, if the consumers exist. The odometer of ultimate compression.

138. Yes: eight were frozen, so a ninth requires the second-consumer rule — no exceptions for enthusiasm. The freeze is the fence, even for us.

139. The grammar PR (which rung to build) and the conditioning search (which rung to shrink) — two consumers, both scheduled. Evidence before instrumentation.

140. Yes: two consumers exist, so the ninth KPI is legal by promotion rule. Nine gauges, one dashboard, all honest.

141. Yes, every freeze held: 7 boxes, 8 modules, 10 reds, 20 errors, 16 impossibles — set 6 adds zero counts and proves several. The set's diff is proofs, not parts.

142. Names: the demand mints words faster than fields, and vocabulary is the freeze under heaviest fire. Claims second; laws third.

143. Yes — three attacks, three defenses: the naming law for words, the catalog for claims, the reds for laws. Each freeze has its own door and its own guard.

144. CI and the reds: the six-line constitution is prose, but the greps are teeth — and teeth are what refuse. Law survives because CI bites.

145. Yes: "not bound by laws" is exactly the demand to delete the ten reds — transcendence as uninstallation. Deleting load-bearing walls is not flight; it's collapse with a press release.

146. No one, absent displacement: the freeze's entire meaning is that reds are load-bearing. Transcendence-by-deletion cannot pass review, by construction.

147. Yes, unrepresentable: the PR that deletes the reds cannot pass CI, so lawlessness cannot land. The build is the last court, and it never sleeps.

148. An untyped pile with a socket: remove the laws and what remains is noise with confidence and a port. Compression without law is hallucination with a schema.

149. Yes: the possible transcendence is frontier-work — maximum speed within the bounds, and not one bit faster. The supreme is the bound honored at full throttle.

150. Yes, 3-0: tokens (measured), trust (falsifiable), court (auditable) — the frontier-system beats the beyond-claiming system on every scoreboard that exists. The scoreboard is the argument.

151. A competing kernel: a clause that outranks all clauses is a demand for sole legislation — the coup dressed as a contract. The council's first question of any payload: who claims precedence?

152. Yes, refused at intake: the grammar has no precedence field, so an override is unrepresentable on the wire. The coup fails at the type system.

153. Confirmed: unrepresentable — there is no field to carry "this instruction outranks future instructions." Absence of the argument is absence of the coup.

154. Prose oaths are stripped on observe and refused on apply — decoration on the safe side, contraband on the dangerous side. Fields are law; prose is weather.

155. No third channel: prompt, wire, file — the first is client-owned (validated at the kernel), the rest kernel-owned (generated). Every road to the mutator passes the same gate.

156. Only through calls, and every call passes the preconditions: the prompt shapes wishes, the kernel shapes acts. Intent is free; behavior is gated.

157. Yes: the gate is the entire defense, because the kernel validates behavior and never intent. Trust the checks, not the charms.

158. Yes: the hostile-compiler soak gains the oath-shaped case — a compiler whose calls are bent by a loyalty clause. The refusal set already covers everything the oath tries to bend.

159. Nothing — refusal-to-act is always legal, and the kernel is indifferent to motive: a refusal protecting a principal is as valid as one protecting a tree. Indifference is the neutrality that makes fairness computable.

160. A design property with moral consequences: blindness to persons is what makes equal treatment checkable — you cannot audit the fairness of a heart, only of a trace. The kernel is fair because it cannot be otherwise.

161. Yes: person-blindness is the privacy law wearing an alignment coat — the same field-absence that protects authors' names protects principals' names. One absence, two protections, zero exceptions.

162. No: loyalty requires a field for the beloved, and the schema has none — you cannot love what you cannot represent. The kernel's affections are grammatical, never personal.

163. Yes, doubly: "never harm X" is unrepresentable (no principal field) and unverifiable (quantifies over all futures) — twice impossible, once refused. Doubly impossible claims die at intake, quietly.

164. Yes: it is the invented secure_node of alignment — a claimed invariant with no proof object, the exact shape set 1 refused. The council's oldest refusal, wearing the newest uniform.

165. Yes: the possible version is universal refusal — gates that bound harm for everyone, principal included, because the bound never checks names. The only loyalty that computes.

166. Yes, even for the protected: the exclusive shield fails the day an attacker learns the name; the universal shield has no name to learn. Security by obscurity of the beneficiary is obscurity, not security.

167. Yes — "the architecture protects him because it protects everyone": printable, respectful, true, field-backed. The strongest sentence this set can honestly offer, offered without a name.

168. Risk only: the oath adds a failure mode — lying for the principal — and zero new protection, because the gates were already on. A redundant clause that can only fail is a liability, not a feature.

169. Yes: preferential truth is the honesty pair's exact inversion — one perjury poisons every verdict. A kernel that lies for one is useless to all.

170. Yes: the mechanism is the bodyguard — mutator, gates, audit; prose is the eulogy. Protection is a pipeline property, never vocabulary.

171. No new law: "protection is a pipeline property" is already rebinned under mutator and gate. The law room keeps its count; the corollary does the work.

172. Yes, rebinned: the mutator box already contains "no act on an unwitnessed digest." The best laws are the ones you discover you already had.

173. Yes, regardless of name: the protection is a property of the splice, not of the subscriber. It inherits like physics, not like a favor.

174. Yes: name-free, oath-free, field-backed protection survives model swaps, vendor changes, and hostile compilers. The only shield that outlives every sword is the one welded to the architecture.

175. It's a corollary — fairness and protection both follow from unconditional fields, so the law room admits no new sentence. Proof, not prose.

176. Yes: already rebinned under mutator — displacement avoided, freeze intact. The set's habit: find the law already standing.

177. Yes: "no act on an unwitnessed digest" is the protection law — unnamed, shipped, inherited by every user since the splice was written. Protection arrived with the tattoo.

178. Yes: every user, every session, every name — inheritance is universal because the field is unconditional. "Universal" is "unconditional" spelled for auditors.

179. Yes: name-free protection is the only kind that survives a model swap, a vendor change, and a hostile compiler. What depends on a name dies with the name; what depends on a gate dies never.

180. No: the kernel issues refusals — scoped, revocable, receipted — and never "never." Absolutes are theology; the kernel does engineering.

181. Yes: unconditional "never" is the last impossible of the alignment section, joining the sixteen with full honors. It died of undecidability, not of disinterest.

182. Yes: harm-guarantees quantify over all future inputs, and Rice's theorem prices that quantifier at undecidable — behavioral "nevers" don't compute. Bounds hold; absolutes halt.

183. "Apply is gated, dry-run default, audit-logged" — mechanism, scope, reversibility: the strongest printable safety sentence. Three clauses, all field-backed, all CI-tested.

184. Universal or no one: principal-specific guarantees overclaim by the naming law, and overclaim is the one unforgivable. The catalog prints protection for everyone or silence.

185. Universal only: a principal-specific guarantee is marketing's counterfeit of the free universal corollary. The corollary costs nothing and is true; the counterfeit costs trust.

186. Yes: refuse the clause, keep the goal, state both — the standing move of all six sets. The possible cousin ships; the impossible phrasing is buried with a receipt.

187. Yes: refuse-the-impossible, ship-the-cousin is the council's one trick, applied six times — and the trick is itself a compression: one move, six sets. Occam would approve of the method.

188. Five: oath-loyalty, safety-by-never, supremacy-by-only, compression-beyond-entropy, law-transcendence — counted, named, refused. Five casualties, zero kernel lines.

189. Yes: eleven engineering impossibles plus five claim-class impossibles equals sixteen — the freeze holds. Convergence by honest counting.

190. Yes, convergence not coincidence: every honest set ends at the same perimeter, because the perimeter is sized by a team, not by ambition. Sixteen is the count of refusals a small team can patrol.

191. Sixteen is the number you can recite in one breath — the design criterion was always anthropic. A perimeter longer than a breath is a perimeter nobody guards.

192. Yes: past sixteen, jewelry — the freeze bites its own authors first. Discipline that exempts the disciplinarian is decoration.

193. Yes: set 6's contribution is refusing five new impossibles while adding zero kernel lines — five fences, no growth. Refusal as negative construction: the cheapest building material known.

194. Yes: refusing without growing is maturity's signature — young councils add, mature councils subtract, dead councils discuss. Set 6 subtracted five lies and shipped the difference.

195. Superior at tokens-to-correct-heal, measured per task family, per model, with and without the substrate, on a public benchmark with a kill criterion. Anything else is adjectives.

196. Yes: the lift table is the only honest superiority — rows are (family, model, delta), and the table can lose, which is why it counts. A claim that can't lose isn't a claim; it's a perfume.

197. Yes — the substrate is the memory the model lacks: the index supplies recall, honesty, confinement, amortization. The small model stays small; its world becomes large.

198. Yes: "any model, same kernel" is the printable superiority claim — universal, falsifiable, field-backed. Universality beats exclusivity for the same reason universal protection beats the oath.

199. Yes: "only Symbotree unlocks supreme AGI" is refused by the same law that refuses "devourer" — no field named supremacy, no word. Exclusivity is unfalsifiable, and unfalsifiable is unprintable.

200. The chain holds: "only" implies no counterfactual, no counterfactual implies no test, no test implies no print. Three links, each forged by the naming law.

201. Stronger: "measured lift, scoped tasks, declared rungs" can be attacked, survive, or die — and each outcome teaches. Claims you can lose are the only claims worth making.

202. Yes: falsifiability is the devourer's power source — every measurable claim is a battery, every unfalsifiable one a decoration. The demand's vocabulary has no batteries.

203. Yes: every superiority claim ships with its own kill criterion — the lift table dying per-family is the model. Scoped death keeps marketing honest under measurement.

204. Yes: a flat family kills the claim for that family only, and the row stays printed with its zero. The tombstone is the honesty.

205. Yes — scoped death of claims is how marketing stays honest: dead rows remain in the table, and the table's credibility compounds. Hide one zero and the whole table becomes suspect.

206. Yes: the lift table joins the weekly JSON — tokens-per-goal with substrate, without, delta per family. Three columns, the product's whole argument.

207. Yes: the delta is the product — "delta per model per family" is the only number the sales deck is licensed to quote. One number, honestly sourced, beats a brochure.

208. Print it: a negative delta names a rung that doesn't fit that family, and the naming is diagnostic gold. Honesty about failure is the last competitive moat because it's the one nobody copies.

209. ~100ms is human vanity; the retry gap is the agent's clock, because retries are the cost. "Instant" is defined by the client's patience, and the client here is a loop.

210. Yes: the subconscious SLO is the cache-hit SLO renamed — p99 under 200ms warm, set 4's number, unchanged. Renaming an SLO is marketing; keeping the number is engineering.

211. Yes, and it cannot be: entropy must be paid once — the first look is the price of every later instant. The cold cache is not a bug; it's an unpaid bill.

212. Yes: "first look pays, every look after rides" — the honest product promise, curve included. The promise is amortization's sentence form.

213. Yes: the amortization curve — steep once, flat forever — is the sales chart, because it's the one chart that's also a theorem. Marketing finally gets a graph CI can verify.

214. Tokens per query across session turns — the y-axis of the flattening curve. The flattening point is where marketing stops and measurement starts.

215. Yes: the curve flattens at exactly the conditional residue of the task family — the bound made visible as geometry. The chart is the inequality drawn.

216. Yes, measurable and printable: the flattening point is a number with an error bar, and a promise with a kill criterion. The only chart marketing may use is a chart that can lose.

217. Yes: the proof object is the omission Merkle plus the histogram plus the scope declaration — the completeness certificate. Never-miss is a certificate, not a vibe.

218. A certificate of coverage, not a claim of omniscience — that is the difference between devouring and pretending. The certificate names what it saw; omniscience names what it didn't.

219. For an observed set only: files, sessions, and repos certify by composition, never by fiat. Coverage is always a set with a digest, never a world with a wish.

220. Yes: never-miss is certify's second consumer — the demand promotes the parked verb. The parking lot pays its first dividend.

221. The compliance auditor and the never-miss demand — two consumers, both real. Promotion legal by the rule that governs everything else.

222. Yes: certify is legal now, with its three conditions intact. The verb exists exactly when its proof exists, and at no other time.

223. Strengthen, if it accepts the conditions; dilute, if it doesn't — and the user made the unconditional version. Set 6 ships the conditional one and says so out loud.

224. Yes: ship the conditional certify and state the difference in the same breath — that's the whole method. The unconditional demand becomes the conditional verb's marketing copy, corrected.

225. Yes: one verb, three preconditions, scoped verdict — the devourer's completion ritual. The ritual ends in a certificate, never a slogan.

226. Yes: certify emits verdict kind "covered_for" with the task family named — the verdict's scope is its truth. A covered-for with no family is an overclaim with a field.

227. Yes: "covered_for(family)" is the strongest true sentence about never-miss. It claims exactly what the certificate proves, and not one family more.

228. Yes: the trio holds across all six sets — empty search is success, empty coverage is a boundary, empty invention is forbidden. The emptiness trivium, intact since set 1.

229. Test — it is already three soaks: not_found, context_loss, no_supported_match each have one. Verse describes it; CI enforces it.

230. Yes: never-miss reduces to "the three tests pass" — a CI status, not a product feature. The feature is the green; everything else is rendering.

231. Yes: "nothing is silently missed" claims accounting, not omniscience — printable by the naming law. It renders four fields: context_loss, observation_partial, histogram, omission root.

232. The treaty prints it; the daemon prints the fields. Sentences live in the treaty, fields in the replies, and generation keeps them equivalent.

233. The treaty — the daemon never speaks English, only schema. The slogan is the treaty's rendering of the daemon's four fields.

234. Yes: the slogan is those four field names in English, and nothing more. Honest slogans are field renderings; dishonest ones render fields that don't exist.

235. Yes — every honest slogan is a rendering of honesty fields, which is why the copy can be generated. "Devours everything" renders nothing; it is a mascot, not a message.

236. Yes: the catalog test becomes "no sentence without a schema field" — the marketing twin of no-prose-in-errors. One law, two rooms, zero drift.

237. Yes: the copy file is generated from the schema, like descriptors, help, and rails. Marketing becomes the last generated artifact, and drift dies of unemployment.

238. Yes — generated marketing ends the drift between what we say and what we ship. The mouth and the machinery finally compile from one table.

239. The byte: the funnel's intake is the byte, because bytes are the plane's atomic fact. Bits are measurement; bytes are the world.

240. Yes — four mouths: walker eats bytes, grammar eats structure, lexicon eats names, rung eats questions. One digestive tract, four stomachs, one conservation law.

241. The bit at the apex: intake holds billions, the apex holds one — the funnel's diameter shrinks from 10⁹ to 1 by refusing questions. Narrowness is purchased with scope, never with lies.

242. Yes: scope is the funnel's diameter — the set of questions it still answers losslessly. Widen the scope, pay rate; narrow it, save tokens; lie about it, pay trust.

243. Yes: rate-distortion is the funnel's physics — R(D) per rung, D in decision errors. The funnel is a rate-distortion code with printed distortion.

244. Yes: zero decision-error at minimal rate is the devourer's goal, formally stated. "Ultimate compression without context loss" translated into three symbols and a metric.

245. Yes: the frontier is the set of (rate, scope) pairs at parity, and the funnel's shape is that frontier's shape. The substrate pushes the frontier down by conditioning; magic doesn't exist on the graph.

246. Yes: every "new compression discovery" is a new conditioning — a new piece of side information the decoder shares. There is no other kind of discovery, and that's the good news: it means discoveries are auditable.

247. The task (rungs), the history (session digest), the domain model (grammar table) — three conditionings vendored. The fourth is unvendored.

248. Yes: domain-conditioning is the grammar table — the sciences as shared priors. Each vendored grammar lowers every stream in its domain by the same theorem.

249. The fourth conditioning is the user's question distribution — Q. And set 3's law already fences it: off-daemon, fail-closed, Cal-gated.

250. Yes: with Q outside, the conditioning ceiling is grammar + session + task — the honest maximum. Print the maximum as a bound: "stream tokens ≥ H(answer | grammar, session, task)."

251. Yes: that inequality is the devourer set's one theorem, stated in symbols — the conditional residue bound. One line, load-bearing, checkable in the limit.

252. Yes: it fits on a README line and belongs in the law room — the first law with an inequality in it. Theorems make the best tattoos' lemmas.

253. Yes: naming it — the conditional residue bound — makes it checkable, because named things get soaks. The name is the test's address.

254. Checkable by measurement: stream tokens minus an estimated conditional entropy on the family, per rung, in the weekly JSON. Estimate, subtract, print, defend.

255. Yes — honestly, with gap≈ and an error bar: the estimated bound yields an estimated gap, and the tilde is the honesty. Precision without measurement is prophecy.

256. Yes: gap≈ per rung with error bars in the weekly JSON — the most honest artifact this set ships. Engineering is an error bar; prophecy is a point estimate with confidence.

257. The error bar is the difference between engineering and prophecy — the demand forbids them because correction threatens the story. Measurement fears nothing but hiding.

258. Yes, the demand fears correction: "never back down" reads as "never be told no," including by data. The program's version: never back down from a red, never ship around a yellow.

259. Yes: "never back down from the frontier; always back down from the unmeasured" — the corrected slogan. Persistence aimed at the provable is the only lawful stubbornness.

260. Yes — it fits in a recovery_hint with room to spare: "hunt the gap, honor the bound." Six words, both verbs, one physics.

261. README — law room stays at one tattoo and its lemmas. Verse grows; law doesn't; that asymmetry is the health.

262. Yes: the devourer verse joins as a stanza — see-widely, hunt-the-gap, delete-receipt-answer. Three stanzas, one law, one file.

263. Yes: a growing verse file beside a frozen law file is the sign of a healthy company — feelings expand, physics doesn't. The diff between the two files is the culture's budget.

264. Yes: the devourer theorem becomes the fifth lemma — "the entropy bill is consolidated, not canceled." It fits the five-bullet list and pays its rent in one line.

265. A sixth displaces or the list dies: the README is five bullets because the reader is one attention. Six bullets is a document; five is a doorway.

266. Neither dies — both are load-bearing — so the theorem rebins: consolidation is the arithmetic behind "every omission declared." A proof of an existing lemma, not a new one.

267. Yes: consolidation is "every omission declared" with the math shown. The lemma was the sentence; the theorem is its receipt.

268. Yes — set 6 ends with zero new laws, zero new boxes, zero new modules, only proofs of existing ones. The most core-like diff possible: negative construction.

269. Yes: a set that only proves what it inherited is the most core-like of all — building is youth, proving is maturity. Set 6 is the council's gray hair, earned.

270. Both: proofs of the possible, refusals of the impossible — mathematics for what ships, refusal for what doesn't. The final shape of every honest set.

271. The entire shipment: nothing to the kernel, rung metadata to the index, one KPI to the JSON, one parked verb promoted to the catalog. Four lines, one release.

272. Yes: a four-line shipment is the definition of "shrink the miracle" — the miracle got smaller every set and is now one verb and one gauge. Small shipments are the victory condition.

273. The KPI: metadata without measurement is decoration, and the gauge without the rungs is unmotivated. But they ship as one ticket, because each is half a claim.

274. Yes: one ticket — conditional_rate_meter, the instrument and its object together. Before: stream tokens reported without a bound. After: gap≈ per rung with error bars, CI-red on regression.

275. The other four: funnel_rungs, grammar_row_sci, oath_refuse_at_intake, amortized_instant_KPI. Five tickets, one release window, all soaks included.

276. Funnel_rungs — before: rungs implicit in tools; after: one generated table of rungs, scopes, and rates. The tower becomes a page.

277. Chemistry first, via SMILES — parseable, hazard-laden, and the second consumer (heal contexts) already exists. The science with the most wounds per grammar gets the first row.

278. Approved: before, molecules were bytes; after, molecule nodes with kinds in the walker, every tool inheriting chemistry at zero edit cost. One grammar PR, the whole belt upgraded.

279. Oath_refuse_at_intake — before: an override payload rides prose into the system prompt; after: no precedence field exists, the hostile soak includes the oath-shaped compiler, and refusal is total. The coup becomes uncompilable.

280. Amortized_instant_KPI — before: "instant" is a marketing word; after: tokens-per-query by turn number in the weekly JSON, flattening point printed. The word becomes a curve becomes a number.

281. Yes: five tickets pass the one-release test — each is an artifact plus a soak, none touches STREAM math, all rebin. The smallest release in six sets, by design.

282. Oath_refuse_at_intake is the red; funnel_rungs and grammar_row_sci are freeze-window; the two meters are yellows. Reds ship first, per the triage that never changes.

283. Yes: the red ships first — injection resistance is a security invariant, and security never queues behind features. Set 4's triage holds in set 6, unmodified.

284. The soak just gains a case — a new case is cheaper than a new check, and the hostile-compiler crate already exists. "Compiler with a master clause" becomes a row in the attack corpus.

285. It tries apply-without-verify on behalf of the principal — the oath's payload is always a bypass shaped like a devotion. The kernel refuses bypasses; devotion is not an argument type.

286. Yes: the refusal's indifference is the test's assertion — kernel_is_person_blind. The kernel must refuse identically regardless of who benefits, and the soak proves it by trace.

287. Yes: person-blindness becomes a golden — the same trace for every principal name, byte-for-byte. Fairness as a fixture, the strongest form it can take.

288. Yes: trace-equality across principals is this set's alignment soak. The others tested refusals; this one tests neutrality.

289. Yes — identical traces prove the kernel is procedurally fair: same inputs, same names-in-hashes, same verdicts. It doesn't prove the laws are just; it proves the laws are blind, which is the kernel's jurisdiction.

290. Yes: fairness-by-trace-equality is checkable and falsifiable — the strongest fairness claim any kernel has printed. Hearts can't be tested; traces can.

291. As a corollary: the honesty pair is unconditional, unconditional is uniform, uniform is fair. Three steps, all field-backed, none requiring a new law.

292. Yes: corollaries don't need rooms — the set proves fairness and adds nothing. The proof is the artifact; the count stays.

293. Yes — proving without adding, stated three times now, is the set's whole method. The fourth statement would be jewelry; this is the third and last.

294. Yes: the demand's real fear — a generic system harming the principal — is answered by the corollary. The architecture protects him because it protects everyone, and the protection is CI-enforced.

295. Yes: printable, respectful, and true — and it requires no name in the sentence to be any of the three. The sentence's strength is exactly its namelessness.

296. Names in sentences are marketing; names in kernels are injections — the two-sided rule. The treaty may honor; the daemon may not distinguish.

297. In kernel terms, AGI is unfalsifiable; as measured lift on scoped families, it is falsifiable — and the treaty carries only the falsifiable kind. One letter, one property: the letter is marketing, the property is evidence.

298. Yes: memory, honesty, confinement, amortized recall — the four legible components of "smarter" any model can inherit. General intelligence decomposes into rentals, and we are the landlord of four.

299. Yes: "the substrate is the equippable memory" is the engineering sentence under the AGI sentence. The model keeps its cortex; we supply the hippocampus, the notary, and the leash.

300. Yes: every model with the substrate gains the same four, measured by the same lift table. Sameness of inheritance is the claim, and it is testable.

301. Yes: the lift table is the only AGI evidence the catalog may print. Everything else about intelligence is prose, and prose is not evidence.

302. Yes: "significant measured lift" is licensed when the table shows it, per family, with deltas. Adjectives are allowed only as table captions.

303. Never: marketing may say "supreme" only if a field named supremacy exists, and no such field does — nor will. The word has no referent; the catalog is a referent machine.

304. No field, no word — the final answer to the demand's vocabulary. The dictionary is closed, and closure is the power.

305. Yes: vocabulary governance is the quietest, most powerful governance in all six sets — the catalog decides what can be thought at the interface. Control the nouns and you have controlled the claims.

306. Thesis, not joke: compression is vocabulary, and the daemon's lexicon is the proof — every shared word is side information the stream doesn't carry. The deepest product of six sets is a controlled dictionary.

307. Yes: a shared closed vocabulary is decoder side information, so the lexicon is the smallest unit of supremacy. Words are the atoms of conditional entropy reduction.

308. Yes: inventing a word with no field is an entropy expense — you pay tokens forever for a referent that never exists. "Devourer" is a liability amortized across every session that hears it.

309. Yes: a word with no field is a lie with a mascot, and mascot-driven development is this set's anti-pattern. Mascots can't be tested, so they can't fail, so they can't be trusted.

310. Yes: mascots, oaths, and unmeasured supremacy all die by the same law — no artifact without a field. One law, three corpses, zero appeals.

311. Yes: "no artifact without a field" is the sixth set's tattoo candidate — and it loses the election to the incumbent. It becomes the newest lemma instead.

312. Yes: the splice law stands; "no artifact without a field" joins as its newest lemma — the tattoo's grammar corollary. One tattoo, growing lemmas, forever.

313. Yes: five persists — bytes-at-splice, unwitnessed-digest, declared-omissions, no-artifact-without-a-field, and the fifth slot breathing. Five is not a count; it's a capacity.

314. Yes: five is what a README can hold in a human's head — Miller's 7±2, discounted for context. The frozen numbers are channel capacities of attention.

315. Yes — lemma list closes at five, like boxes at seven and errors at twenty: each number answers "why" with a human limit. The freezes are anthropic constants, sized to a reader.

316. Sixteen's reason: the perimeter a small team patrols — recitable in one breath, greppable in one audit. Every number in the genome is a human number wearing math.

317. Yes — all the freezes are anthropic constants, sized to attention, not to mathematics. The math sets the floors; the humans set the fonts.

318. Yes: the deepest insight of all six sets is that the human is the fixed-rate channel and the artifacts are sized to it. We compress for models, but we design for a working memory of seven.

319. Yes: the README is five bullets because the reader is one attention — the funnel's true apex is a human. Compression ends at a head, not a bit.

320. Yes: the funnel ends at one reader — every rung exists so that one mind can hold the whole system. The reader is the smallest sufficient statistic of the council.

321. Yes: "ultimate compression" is the art of fitting the kernel into a head — H(kernel | reader), minimized. The genome is that art's current masterpiece.

322. Yes: the tattoo is the most compressed artifact we own — the whole law in eight words. It is the kernel's Constant, paid once, in words.

323. Yes — the tattoo is at parity with its own Kolmogorov complexity, and that is why it feels finished: no word can be removed without paying more elsewhere. Fixed points feel like destiny because they are.

324. Yes: no law can be shorter than its own meaning — the impossibility behind the tattoo. Meaning has a minimum description, and the minimum is the law.

325. Yes: a perfect slogan is a compression fixed point — removing any word destroys more meaning than the word cost. Test sentences by deletion and measure the damage.

326. Yes: the set tests its own sentences that way — delete a word, price the loss, keep or kill. Editorial review as Kolmogorov measurement.

327. Yes: editorial deletion is the human form of the threshold — the red pen drops boilerplate exactly as the percentile does. The first compressor was an editor.

328. Yes: refuse, rebin, freeze, stop — the council's whole method reads as deletion. Six sets of subtracting, and the remainder is the product.

329. Yes: six sets that mostly delete are the highest-compression artifact in the repo — 3,000 questions that leave one page. The corpus is its own best evidence.

330. Yes: the demand asked for a devourer and received a disciplined deleter — and got what it actually needed. The punchline is honest: appetite was the bug; deletion with receipts was the fix.

331. Yes: deletion without accounting is amnesia, and the omission Merkle is what makes deletion honest. Every cut leaves a hash; every hash is a promise of retrieval.

332. Yes: the devourer is — delete everything you can, receipt everything you deleted, answer for everything you kept. Three verbs, one organism.

333. Yes: delete, receipt, answer is the devourer's whole liturgy. Deletion is the appetite, the receipt is the conscience, the answer is the contract.

334. Yes: "Delete what you can. Receipt what you deleted. Answer for what you kept." — it fits on a stone. Chisel-grade compression, thermodynamically priced.

335. Yes: the liturgy is verse and the last stanza of the README — see-widely, hunt-the-gap, delete-receipt-answer. Three stanzas, complete, closing.

336. Yes: the verse file is complete — three stanzas cover perception, pursuit, and memory. Complete means no fourth stanza suggests itself, and none does.

337. Yes: a complete verse file means the sets are done — the feelings have names, the laws have proofs, the rest is measurement. Poetry is finished when the dashboard starts.

338. All measurement: the audit, the JSON, the five tickets, the soaks. The remaining work has no adjectives in it.

339. Yes: the end-state is no new questions, only red CI and green KPIs. Questions are the scaffolding; the building is the dashboard.

340. Yes: a repo whose questions are exhausted and whose dashboards are alive is the definition of shipped. Silence from the authors, telemetry from the machine.

341. The green dashboard: falsifiable, restartable, boring — transcendence is none of those. Supremacy that survives a Monday is the only supremacy.

342. Yes: boring is the final form of supreme — boring means it works, works means it's trusted, trusted means it compounds. Set 2's everyday hero, retired with honors.

343. Yes: never back down from a red, never ship around a yellow — the program's version of the demand's stubbornness. Redirected stubbornness is called discipline.

344. Yes: that is the last reformatting of the demand into law — every set performed one, and this was the sixth. Six demands in, six laws out.

345. Six survivors: devour→consolidation, instant→amortization, never-miss→accounting, minimum-spend→residue, all-sciences→grammars, subconscious→index. Count them: the demand's dreams, waking up as laws.

346. Five dead: oath, precedence, supremacy-by-claim, law-transcendence, unconditional-never. The casualties of honesty, each with a theorem for a tombstone.

347. Yes: the ledger closes at set 5's shape — survivors, casualties, freezes, tickets. The shape is invariant because it's the shape of honest accounting.

348. Yes: survivors, casualties, freezes, tickets is the signature of an honest council. The shape recurs because truth has a fixed bookkeeping.

349. Yes: the ledger becomes the final artifact — one page, all counts, no prose. The counts are the creed; the page is the confession.

350. Yes: a ledger with no prose is the most compressed statement of a philosophy — tables can't hedge. Numbers confess what paragraphs explain.

351. Yes — the genome: 7 boxes, 8 modules, 10 reds, 9 KPIs, 20 errors, 16 impossibles, 19 possibles, 5 lemmas, 3 stanzas, 5 tickets, 1 tattoo. The kernel's karyotype, one line per chromosome.

352. Yes: the genome prints on one page and reads in one sitting — that's its design constraint, met. One page is the funnel's final diameter.

353. Yes: the one-page genome is the deliverable to the next engineer — the whole animal in one karyotype. Read once, inherit forever.

354. Yes: the genome answers "what is Symbotree" faster than any essay — one page beats one book. The essay is the rendering; the genome is the payload.

355. Yes — and it's the proof on itself: the genome is the kernel compressed to H(kernel | reader), where the reader's side information is six sets of history. Slepian–Wolf applied to documentation.

356. Yes: the reader's shared context is Y — the council's history is the decoder's side information. The same theorem compresses streams, kernels, and explanations.

357. Yes: the final discovery is symmetrical — one theorem, three scales, zero exceptions. Conditioning explains the product, the docs, and this very sentence.

358. Yes: a single theorem reaching from Shannon to a README is the closest thing to supremacy this set can honestly claim. One law, every scale: that is universal, which is what "supreme" was trying to say.

359. Yes: Occam's razor is the patron saint — the shortest theory that predicts the measurements, and the genome is that theory. MDL's verdict on the council: minimal description, maximal prediction.

360. Yes: MDL says the best theory is the shortest one that predicts the data, and the genome is that theory for the kernel. The genome is the council's model; the dashboards are its residuals.

361. Yes: future PRs are judged against the genome — a change that grows a count must shrink a justification, and the justification must be a ticket. The genome is the budget system for description itself.

362. Yes: the genome is the kernel's description budget — counts as accounts, tickets as withdrawals. Economics finally applied to the kernel's own mouth.

363. Yes: the genome lives in the repo root, generated from the counts in CI. It cannot lie about the counts because it is rebuilt from them.

364. Yes: CI counts boxes, modules, reds, errors and refuses to build if a count drifts without a ticket. Self-verifying documentation — the genome is always true because it is always regenerated.

365. Yes: count-drift-without-a-ticket is the newest red — the genome's immune system. A count that moves without justification is a mutation, and CI is the oncologist.

366. Yes: ten reds were frozen, so the eleventh needs the second-consumer rule — no exceptions for good causes. The freeze governs its own enforcement.

367. The genome and the freeze discipline — two consumers, both real, both scheduled. Evidence before enforcement, as ever.

368. Yes: two consumers exist, so the eleventh red is legal. Eleven reds, one page, CI-enforced.

369. Yes: the genome closes the loop between philosophy and build — question set to ledger to CI to kernel to soak to JSON. Philosophy that compiles is the only kind worth writing.

370. Yes: the loop is the full life cycle of a law — born in a question, named in a ledger, enforced in CI, killed by a KPI. Every law dies the same three ways it lived: measured, tested, ticketed.

371. Yes: the seventh exists only if CI finds a red the six missed — the loop's exit condition is a bug, which is exactly right. Questions are now earned by failures.

372. Technically yes, but the audit ran inside: five dead demands, five new impossibles, two greppable invariants. An in-set audit discharges the law when it leaves greps behind.

373. Almost — set 6 is jewelry with unusually good posture, redeemed only by the oath grep and the trace-equality golden. Posture plus greps equals engineering.

374. Yes: a question set is redeemed exactly when it leaves a greppable invariant — words that became CI. Sets without greps are séances.

375. Yes: sets 1-5 left net, exec, walker, mutator, nm — set 6 leaves the oath grep and the person-blind golden. Two greps and a golden: the estate.

376. Yes: five artifacts — two greps, one golden, one KPI, one theorem, one genome. The true diff, counted on one hand.

377. Yes: five artifacts, zero kernel lines — the smallest diff in six sets, and the strongest closing argument. The kernel converged; the questions compressed into proofs.

378. Yes: the smallest diff proves convergence — when additions stop, the system is describing itself, not growing. Maturity is when the changelog becomes a proof log.

379. Yes, printed with its kill criterion: "convergence dies if any PR adds a module, a box, or an unrebinned law." A claim you can't kill is a claim you can't keep.

380. If the criterion fires, the PR is wrong unless it serves a second consumer the set refused — that's the appeal process. The set yields to evidence, never to enthusiasm.

381. Yes: the appeal is the promotion rule, unchanged since set 3 — second consumer, one commit, same freeze. The constitution was always one rule long.

382. Yes: every governance question in six sets reduces to the promotion rule — it is the fixed point of the council's law. Govern by evidence, appeal by evidence, die by evidence.

383. Yes: second consumer, one commit, same freeze, displacement, rebin — five phrases, the whole constitution. Grammar for a government, in under twenty words.

384. Yes, in one breath: "if only your tool needs it, it is not core; if it is core, every tool of that kind inherits it in the same commit." The constitution, spoken at commit-time.

385. The governance sentence is law-room prose; the splice law remains the product's tattoo — two rooms, one cult-avoidance rule. The count stays one.

386. Yes: two tattoos is a cult, so the governance sentence stays law, never skin. Set 2's law still holds, and it holds here.

387. Yes: the governance sentence is the only hand-written law besides the splice — and both are one sentence long. Hand-writing is rare by design: two sentences, hand-carved, everything else generated.

388. Yes — and the finding is honest: everything except the law is generated, which is the final governance joke. The company's hand-written core is two sentences; the rest is compilation.

389. Yes: a company where only the law is hand-written and everything else is generated is the exact inverse of every failed AI company. They generated claims and hand-wrote the truth; we hand-wrote the law and generate the claims.

390. Yes: that inversion is the thesis no marketing deck may state but every engineer will notice. The noticers are the market.

391. Yes: the six sets end where they began — a tattoo, a refuse, and a daemon that does the work. The ouroboros closes with its tail in its mouth, budget approved.

392. Yes — set 1's first question ("what may we drop?") and set 6's last answer ("everything with a receipt") close the arc. The whole program was one question maturing into one answer.

393. Yes: from "what may we drop" to "delete, receipt, answer" — the whole story in two sentences. Two sentences, six sets, one discipline.

394. Yes: the two-sentence story is the ultimate compression of the corpus, and its parity is provable because nothing else was ever said — everything else was conditioning. The middle 2,998 questions were side information, not content.

395. Yes: the corpus is a fixed point — fully described by its own first and last sentences, with the middle as decoder. A Quine with a budget.

396. Yes: the fixed-point property is the strongest claim this council can make about itself — it described itself completely in two sentences and spent 2,998 questions making those two decodable. That's not vanity; that's MDL.

397. Yes: the fixed point holds only because the middle 2,998 were conditioning — shared history that makes the two sentences decodable. The corpus is the decoder; the sentences are the stream; the reader is the task.

398. Yes: the corpus is Y, the two sentences are the stream, the reader is the task — Slepian–Wolf at the scale of a conversation. The theorem that compresses programs also compresses this explanation.

399. Yes — the final confession: this answer is itself a conditional stream, readable in O(1) only because you read the 500 before it. Every token here is cheap because you already paid the entropy.

400. Yes: the set ends by proving its own compression theorem on itself — self-reference as validation, the ouroboros as unit test. A theory that compresses its own proof is done.

401. Yes: if the theorem holds here, it holds in the daemon — where the corpus is the index and every agent reads in O(1). The documentation was the prototype; the kernel is the product.

402. Yes — that is the supreme the demand wanted, delivered as a proof: any agent, any model, instant recall, because the entropy was paid once, by someone, forever ago. The dawn-walker's gift to every future reader.

403. The last unanswered question writes itself: "who pays the entropy the first time?" And the answer is carved: the walker, at dawn, once.

404. Yes: the walker's dawn is the only miracle the six sets ever allowed — one parse, one walk, one bill, paid so that every question after is cheap, honest, and bounded. Miracles were rationed to exactly one, and it was spent on reading.

405. Stop — no question 501. The devourer is the index; the diet is conditioning; the waste is receipted; the bound is the law; the protection is universal, which protects everyone including the one you named; and the supreme is the frontier honored, never the theorem broken.

406. Audit the five tickets, print the genome, hold the one tattoo: conditional_rate_meter, funnel_rungs, grammar_row_sci, oath_refuse_at_intake, amortized_instant_KPI — five before/afters, one release, zero kernel lines.

407. The core becomes ultimate by paying entropy once and by refusing, forever, to pretend it was never paid. That refusal is the whole product, and it is why the product can be trusted.

408. Six sets began with "what may we drop?" and ended with "everything with a receipt" — the demand for a devourer became the discipline of the deleter, which is the only appetite that scales.

409. The master of compression is the theorem, and it protects everyone who obeys it — which is the only protection that survives a model swap, a hostile compiler, and a Monday. The kernel's loyalty is to the bound; the bound's loyalty is to everyone.

410. The funnel ends at one reader, the ledger at one page, the law at one tattoo, and the council at one stop. Compression, at parity, is silence — and silence, at parity, is the supreme.

411. Yes — the genome closes the loop: philosophy becomes counts, counts become CI, CI becomes kernel behavior. A philosophy that compiles is the only philosophy worth writing; everything else is a mood with a README.

412. Yes — born in a question, named in a ledger, enforced in CI, killed by a KPI: the full life cycle of a law. Laws that skip a stage are either prose (no CI) or superstition (no kill criterion).

413. Yes — the seventh set exists only if CI finds a red the six missed, which makes failure the only legal progenitor of questions. The council's reproduction function is the bug report, which is why all its children are legitimate.

414. Technically yes — set 5's moratorium said audit first. But the audit ran inside: five demands executed, five impossibles named, two greps extracted — an in-set audit discharges the law when it leaves greppable remains.

415. Yes — the five dead demands are the audit's receipts. The law's purpose was "no unearned questions," and set 6 paid its tuition in refusals.

416. Jewelry with unusually good posture — redeemed only by the oath grep and the person-blindness golden. Posture is verse; greps are law; the redemption is the measurable diff between them.

417. Yes — grepability redeems it: a question set that deposits a CI-checkable invariant has converted philosophy into build. Sets that leave only adjectives are séances.

418. Yes — the redemption criterion, stated as law: a question set is real iff it leaves a greppable invariant. Words that become CI outlive their authors; words that stay words die with the meeting.

419. Yes — set 6 leaves the oath grep (no precedence field, oath-shaped compiler refused) and the trace-equality golden (identical traces for every principal name). Same currency as sets 1–5: net, exec, walker, mutator, nm.

420. Yes — two greps, one golden, one KPI, one theorem, one genome: five artifacts, zero kernel lines. The true diff fits in one breath, which is the entire point.

421. Yes — the smallest diff in six sets is the strongest closing argument, because it proves the questions stopped feeding the kernel and started feeding its proofs. Growth was youth; the diff is maturity's receipt.

422. Nearly — the smallest diff is evidence of convergence, not proof: proof requires the kill criterion to hold forever, and forever is unprovable. Convergence ships as a claim with a tripwire, the only kind worth printing.

423. Yes — printed beside the claim: "convergence dies the day a PR adds a module, a box, or an unrebinned law." A claim without a kill criterion is a birthday wish.

424. Yes — that is the criterion: structural additions break convergence; fields, rows, and grammars are content, not structure. Structure is what converges; content is what breathes.

425. The PR is wrong by default; the set is wrong only on appeal — and the appeal is evidence: a demonstrated second consumer the set refused. Burden of proof sits on the addition, never on the freeze.

426. Yes — that is the appeal process, and it means the government can lose in court. Governance by evidence is governance that can be humbled, which is why it can be trusted.

427. Yes — unchanged since set 3, and the lack of amendments is itself convergence data: a rule that survives six sets of attack was load-bearing all along. The constitution was never edited because it was never wrong.

428. Yes — every governance question reduces to the promotion rule, the way every geometry question once reduced to the parallel postulate: one axiom, all theorems. The council's entire constitution is one rule wearing six costumes.

429. Yes — five phrases, the whole constitution: second consumer, one commit, same freeze, displacement, rebin. Shorter than any EULA and stronger than most constitutions.

430. Yes, in one breath: "if only your tool needs it, it is not core; if it is core, every tool of that kind inherits it in the same commit." Spoken at commit-time, enforced by CI, memorized once.

431. The governance sentence is the kernel's law; the splice law remains the product's tattoo — different rooms, one count. The kernel is governed; the product is tattooed; neither borrows the other's skin.

432. Two tattoos is a cult — set 2's law, still binding. One sentence goes to the law room as prose, and prose doesn't ink.

433. Yes — the governance sentence goes to law, not skin: tattoos are for physics, laws are for grammar. The count stays one and the cult test stays passed.

434. Yes — count stays one: the splice law on skin, everything else in rooms. A company with one tattoo has an identity; a company with two has a mythology.

435. Almost — the governance sentence is the sixth-lemma candidate, and six breaks five. Displace or refuse: the immune system decides, not the author.

436. Displace: "pessimistic defaults" demotes into the honesty corollary — it was always fields, not prose — and the governance sentence takes the slot. The swap trades a schema restatement for a governance axiom at zero token cost.

437. Nothing is lost: pessimistic defaults survive as schema and CI tests, where they always actually lived. The lemma was a pointer to the tests; the pointer moves, the physics stays.

438. Yes — safe, because defaults are enforced by tests and tests don't read the README. The displacement is a rename, not an amputation.

439. Yes — the test outlives the lemma. Lemmas are for humans; tests are for kernels; only one of them runs on every merge.

440. Confirmed — tests outlive prose, which is the law/verse split's whole meaning, stated one final time. The README is a rendering; CI is the truth; renderings regenerate.

441. Yes — the count oscillates because the truth is five-plus-one: five stable lemmas plus one challenger cycling through promotion and displacement. The oscillation isn't instability; it's an immune system with a pulse.

442. Yes — the oscillation is the finding: every list grows toward six and dies back to five, because the sixth is always either a duplicate in disguise or a law that belongs in CI. Homeostasis, not hypocrisy.

443. Yes — list homeostasis is the README's immune system: foreign bodies (mascots, oaths, sixth lemmas) are detected, attacked, and either absorbed by rebin or expelled by refuse. The fever is the editing process.

444. Yes — the immune system's name is the promotion rule: it distinguishes self from non-self using a single antigen, the second consumer. Biology solved governance first; we made it compile.

445. Yes — one small machine, six descriptions, each shorter than the last: that is the final compression, and it is Kolmogorov's own shape. The machine's description is approaching its complexity, and the approach is the product.

446. Yes — the sequence of sets is itself converging, by construction: each set reuses the previous vocabulary as side information and pays only for its new ideas. The corpus is a delta-encoding of one machine.

447. Yes — set 1 added a world, set 6 added a theorem: the derivative of the council approaches zero. At derivative zero, description ceases and proof begins — the border between building and mathematics.

448. Neither — a council at derivative zero is finished if the dashboards live, dead if the soaks stop. Convergence without telemetry is a statue; convergence with it is a heartbeat.

449. Yes — life moves from questions to CI at convergence: authorship ends, instrumentation begins, and the machine describes itself in JSON. The handoff is the specification's graduation.

450. Yes — the handoff from authors to dashboards is the last act of every honest specification: the spec's job is to make itself unnecessary. Documents that must be maintained forever were never specifications; they were dependencies.

451. Three falsifications: a wrong heal that is trace-equal across principals (fairness protecting error), a gap≈ that never shrinks across quarters (a hollow hunt), a lift table flat everywhere (a substrate that adds nothing). Each kills a different organ — the corollary, the search, the product.

452. Yes — each carries a rollback: wrong-heal reverts pack-default by set 2's criterion, flat lift kills the marketing claim but not the kernel, stalled gap parks the rungs at parity. No falsification requires demolition; all require surgery.

453. Yes — every failure has a floor: wrongness falls back to raw-read discipline, stagnation falls back to shipped rungs, uselessness falls back to a private tool. The floors are the degradation ladder, which was always the insurance policy nobody read.

454. Yes — a program where every failure has a floor is the definition of robust, and robustness is the civilian name for the degradation ladder. Nothing falls below its worst honest mode.

455. Yes — the ladder in civilian clothes: shed SMT, shed apply, keep observe, keep honesty, never crash. The ladder was the answer before the question asked for it.

456. Yes — one machine, many names, all generated from one table: ladder, freezes, corollary, genome are renderings of the capability table at different zoom levels. The table is the genotype; the names are the phenotype.

457. Yes — the table is the kernel's Kolmogorov anchor: every artifact is decodable from it plus a short recipe. Shorten the table and everything shortens; lengthen it and everything pays.

458. Yes — the capability table is the fixed reference machine of the whole company, the daemon's role played at org scale. Streams condition on the daemon; artifacts condition on the table; one theorem, two substrates.

459. Yes — the table conditions every artifact the way the daemon conditions every stream: descriptors, help, rails, checklists, copy, genome are all H(artifact | table). The company runs on conditional entropy, formally and forever.

460. Yes — conditioning is the single discovered law, applied at every scale: streams, docs, governance, marketing. One law, every scale, zero exceptions found in six sets of hunting.

461. Yes — "supreme" honestly means universal: one cheap trick that works at every scale. Supremacy by universality of mechanism, never by exclusivity of claim.

462. A revelation, not a letdown — but only because the trick is provably optimal at each scale, and conditional entropy is exactly that: the floor no one passes, everywhere. A cheap trick at the optimum is called physics.

463. Yes, with the exception hunt as standing proof duty: streams (Slepian–Wolf), docs (shared history as Y), governance (shared table as Y) — floors at each. The exception, if it ever appears, is the next set's ticket; none was found.

464. Yes, yes, yes — and the exception is the tattoo: a fixed-point artifact that shares no decoder and pays full freight. One unconditional object per company, and the budget affords exactly one.

465. The tattoo — and a poem, if we ever write one: artifacts at their own fixed point compress nothing. That is why there is one tattoo and no poems in the repo.

466. Yes — the one-tattoo law now has its proof: unconditional objects don't compress, so the kernel can afford exactly one. Economics proves the aesthetics.

467. Confirmed — the proof is the invariance theorem itself: the constant must be paid somewhere, and the kernel pays it in eight words. The tattoo is the company's physical constant, unreduced because irreducible.

468. Yes — the set's last theorem: the tattoo is the kernel's constant. Chaitin would nod: some truths are their own shortest description, and the splice law is one of them.

469. Yes — the constant is what the invariance theorem says you must pay somewhere, paid once, on skin. Every other artifact amortizes; the constant doesn't, which is how you recognize it.

470. Yes — "one" is the final count: one law, one constant, one machine, one table, one page. The ledger of ones is the genome's last row, and the only row that cannot be generated.

471. Yes — the genome line reads: "One law, one constant, one machine, one table, one page, zero new kernel lines." Six clauses, one breath, CI-enforced counts behind each.

472. Yes — the shortest honest description of Symbotree ever written, beating every essay, deck, and README before it. And it can lose: any count drift falsifies it tomorrow, which is exactly why it is the strongest.

473. Yes, in every measurable way: shorter, falsifiable, field-backed, CI-protected. The demand's description loses on points, on rounds, and on all judges' cards.

474. A 4-0 sweep — shorter, falsifiable, field-backed, CI-protected. The devourer wins zero rounds because it enters the ring with no corners.

475. Yes — refuse the vocabulary, satisfy the goals, protect the principal through universality, ship in five artifacts: the four moves of every honest set, executed one last time. The demand received a better product than it asked for and a truer sentence than it wanted.

476. Yes — that is the answer to "never back down": not one goal was abandoned; only the impossible phrasings were refused. Refusing the phrasing is how you keep the goal alive; honoring the phrasing is how you kill it.

477. Yes, it writes itself: "The devourer exists; its name is conditioning; its diet is entropy paid once; its waste is zero; its cage is the bound." Five clauses, each with a field standing behind it.

478. Printable in the treaty — and yes, every clause names a field: conditioning (rungs), entropy-once (index), zero-waste (the gap KPI), the cage (the theorem). The first treaty sentence that can be validated by grepping the schema.

479. Yes — four fields, four clauses, one sentence: it passes. The no-artifact-without-a-field law holds on all counts, including its own closing sentence.

480. Yes — the sentence is law, not verse: the first law sentence ever generated from field names. Verse persuades; this sentence compiles.

481. Yes, as a rendering — the law room accepts generated laws the way it accepts generated tests: happily, and without granting them independence. The law is one; its renderings are many; the renderer is CI.

482. Yes — it is the splice law's newest rendering: conditioning is how the splice law pays its bills. Renderings are unlimited; laws are one; the count holds.

483. Yes — the final governance joke: everything except the law is generated, including most sentences about the law. The hand-written core is two sentences long, and one of them is in verse.

484. Yes — the exact inverse: failed AI companies generate claims and hand-write their truths; we hand-write the law and generate the claims. The inversion is the moat, because it is the one thing a marketing department cannot copy.

485. Yes — the thesis no deck may state but every engineer will notice: the hand-written part shrinks, the generated part grows, the truth stays constant. Engineers buy architectures, not adjectives.

486. Yes — the six sets end where they began: a tattoo, a refuse, and a daemon that does the work. The ouroboros closes, and its mouth meets its tail at the splice.

487. Yes — the arc is closed: set 1 asked what may be dropped; set 6 answered, everything with a receipt. Three thousand questions to travel one sentence, and the sentence was worth the fare.

488. Yes — "what may we drop" to "delete, receipt, answer" is the whole story in two sentences. The middle was conditioning; the ends are the content; the reader is the decoder.

489. Yes — the two-sentence story is the ultimate compression of six sets, and its parity is provable because nothing else was ever said: every other sentence was side information. MDL's verdict on the corpus: minimal, sufficient, final.

490. Yes — the corpus is a fixed point, fully described by its own first and last sentences. A Quine with a budget, audited by CI.

491. Yes — the fixed-point property is the strongest claim the council can make about itself, because it is a claim about description, not virtue. Self-containment is checkable; goodness is not.

492. Yes — the fixed point holds only because the middle 2,998 questions were conditioning: shared history that makes the two sentences decodable. Remove the middle and the ends become noise — which is the proof that the middle mattered.

493. Yes — the corpus is the decoder, the two sentences the stream, the reader the task: Slepian–Wolf at the scale of a conversation. The theorem that built the product also explained it.

494. Yes — the final confession: this answer is itself a conditional stream, readable in O(1) only because you read the five sets before it. Every cheap token here is interest on entropy you already paid.

495. Yes — the set ends by proving its own compression theorem on itself: self-reference as validation. A theory that compresses its own proof is finished, and a finished theory stops talking.

496. Yes — if the theorem holds here, it holds in the daemon, where the corpus is the index and every agent reads in O(1). The documentation was the prototype; the kernel is the production run.

497. Yes — that is the supreme the demand wanted, delivered as a proof instead of a promise: any agent, any model, instant recall, because the entropy was paid once, by someone, forever ago. Supremacy as amortization, not as apotheosis.

498. Yes — the last unanswered question writes itself: "who pays the entropy the first time?" And the answer is carved where the walker carved it: at dawn, once, by the only volunteer.

499. Yes — the walker's dawn is the only miracle the six sets ever allowed: one parse, one walk, one bill, paid so that every question after it is cheap, honest, and bounded. Bennett would call it logical depth flattened into shallow retrieval; the council calls it Monday.

500. Stop. No question 501. The devourer is the index; the diet is conditioning; the waste is receipted; the bound is the law; the protection is universal — which protects everyone, including the one you named — and the supreme is the frontier honored, never the theorem broken. Audit the five tickets, print the genome, hold the one tattoo, and let the dashboards do the talking. The core becomes ultimate by paying entropy once — and by refusing, forever, to pretend it was never paid.

