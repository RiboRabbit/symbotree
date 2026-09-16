<!-- CTXPACK-2001 generated channel: do not edit.
     Source: .cursor/rules/symbotree-pack-context.mdc
     Regenerate: cargo run -p symbotree-daemon --bin symbotree-delivery-channels -- --write -->

# Symbotree packed context — portable agent memory

Include this file (or paste it) in any MCP client without a rules file: `CLAUDE.md`, `GEMINI.md`, a project memory, or a pinned system prompt. It carries the same rule ids Cursor gets from `.cursor/rules/symbotree-pack-context.mdc`.

The `symbotree-local` MCP server exposes one read-only code-reading tool,
`pack_context`. It returns the Thresholded Symbol Stream (STREAM-301..304)
instead of raw source, which is ~89% cheaper per file on the benchmark suite.
These rules are the delivery path: without them the compression never reaches
the model context.

## R1 — comprehend by default

For ANY code reading — navigation, "how does X work", call-graph questions,
review, ranking, locating a change site — call:

```json
{"name": "pack_context", "arguments": {"paths": ["<file>", "..."], "mode": "comprehend"}}
```

`comprehend` is the default mode; it returns `op[ name]` marker lines plus
`{raw_tokens, stream_tokens, reduction_ratio, context_loss}`. Batch the files
of one task into a single call — one reply is cheaper than N replies.

## R1b — know when packing costs more

Packing starts behind: the first reply of a session also carries the ~1.9k-token
static schema prefix. Measured on the benchmark suite
(`CTXPACK-1802-session-report.json`): a one-question, one-file session costs
**~37% more** tokens packed than raw, break-even is **turn 4**, and by turn 12
packing is ~13k tokens ahead.

So R2 has one bounded, quantified carve-out: if this session will read a
**single** file under **~2,300** `approx_cl100k` tokens (~8 KB of source) and
then answer without reading anything else, a raw read is cheaper — take it.
Anything else (a second file, a second look at the same file, any follow-up
question) is a pack call per R1. When unsure, pack: break-even is a few turns
away.

## R2 — never raw-read when pack_context is available

Do not `cat`, `head`, `tail`, `sed -n`, or whole-file `read_file` a source file
that `pack_context` can pack. Raw reads are permitted only for:

- the measured single-small-file carve-out in R1b,
- non-code text the tool does not parse (Markdown, JSON, YAML, lockfiles),
- files whose language `pack_context` reports as unsupported,
- an explicit user instruction to show verbatim file contents,
- **after a failed already-up soak** — missing `pack_context` from the Cursor
  tool list is **not** a skip. Call the soak environment start already baked:
  `python3 scripts/cursor_local_mcp.py --rpc tools/call --no-autostart`.
  `--probe --no-autostart` is fail-closed fallback only if the sock is down,
  not the session ritual. If that lists `pack_context`, use it for the rest of
  the session (R1–R7). Do not autostart from the model prompt. Do not ask the
  user to re-check. Raw-read only if the soak is down; say so once. Never stall.
  (Cloud Agents load repo rules but not repo MCP config;
  `scripts/cursor_cloud_start.sh` listens on `.symbotree/mcp.sock` before
  handoff.)

Grep/search for *locating* files is fine; read what you found with
`pack_context`.

## R3 — edit mode needs one H_node hash **and its `node_id`**

Editing a span is the only case that justifies verbatim bytes:

```json
{"name": "pack_context", "arguments": {"path": "<file>", "mode": "edit", "hash": "<H_node>", "node_id": 567, "depth": 1}}
```

Resolve both fields first with `query_ast_node` (by name or node id) and pass
its `node_id` through. H_node is a *structural* hash, so one hash matches every
structurally identical site in the file; `node_id` is the only always-unique
selector (`content_hash` narrows, but repeated identical text shares it).
Check the echoed `node_id` / `content_hash` / `hash_match_count` against what
you located (CTXPACK-1803).

`edit` refuses multi-file requests and whole-file H_nodes by design, and
refuses an ambiguous hash with its candidate spans rather than guessing.
Answer a refusal by **narrowing** — re-issue with the `node_id` of the
candidate you want — never by retrying the same call. If you feel the need to
fetch a whole file, you are still in comprehension, so use R1.

## R4 — the static schema prefix is emitted once per session

The first `pack_context` reply of a session carries `schema_prefix` (the
immutable STREAM-304 schema, ~1.9k tokens) and `schema_emitted: true`. Later
replies carry only `schema_ref: "symbotree-stream-schema-v1"`. Never ask for
the prefix again, never paste it back into a prompt, and never re-explain the
marker vocabulary — reference the id instead.

## R4b — honour `context_loss`

A reply with `context_loss: true` means thresholding dropped structure that the
stream needs to stay faithful (common in files that are mostly data literals).
Re-pack that path with a lower `threshold` (e.g. 60, then 40) until
`context_loss` is `false`; the reduction barely moves. Never reason from a
stream that reported `context_loss: true`.

## R4c — cite a session-pack hit (CTXPACK-4310)

When `session_pack_reuse=hit` and `files[i].body_cited` is true, the STREAM
body is omitted. Reason from the **prior** comprehend in this session with the
same `digest_id` and `schema_ref: "symbotree-stream-schema-v1"`. Do not invent
source. Do not re-request the same payload (`same_payload_retry`). Near
(`session_pack_reuse=near`) still carries a body — it is not identity. Miss,
touch, cutoff, and edit-mode still carry their payload.

## R5 — respect the response budget

Every tool reply passes the daemon's response budget clamp (default 8000
`approx_cl100k` tokens). A reply with `clamped: true` was truncated: narrow the
request (fewer paths, higher `threshold`, `mode: edit` on one hash) rather than
re-requesting the same payload.

## R6 — reason structurally, don't regenerate source

The stream is abstract structural intent. Do not reconstruct source syntax from
markers. Propose changes as SurgeryIntents against `NodeHash` values resolved
by the local engine (DECODER-501..504), or as a narrow `edit`-mode patch.

## R7 — scope

`pack_context` is read-only and never mutates source. It is available on the
local workspace daemon and the private `autonomy` preset only; it is
deliberately absent from the public Cloud Run `autonomy-edge` allowlist, which
stays inspection-only. Never widen that allowlist and never set
`SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint.

