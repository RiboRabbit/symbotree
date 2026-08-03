# CTXPACK-2001 | Multi-client MCP delivery beyond Cursor

**Type:** Ticket (epic CTXPACK-2000)
**Status:** Implemented
**Depends on:** CTXPACK-1801 (`pack_context` + dispatch-point clamp), CTXPACK-1802
(default-on rules, prompt pack, session-accounting harness), CTXPACK-1803
(edit-mode disambiguation), CTXPACK-1804 (per-client pack session scope),
CTXPACK-1902 (measured economics behind rule R1b)

`pack_context` was already portable; the *discipline* was not. Any
spec-compliant MCP client can call the tool over the existing stdio bridge, but
`.cursor/rules/symbotree-pack-context.mdc` is a Cursor-only surface — so a Gemini
CLI or Claude Code CLI session got the tool and none of rules R1/R1b/R2..R7, and
kept raw-reading files. That is the precise failure CTXPACK-1802 exists to
prevent, reintroduced by the choice of client.

> **Scope sentinel.** This ticket widens *client reach*. It does not add an MCP
> tool, a server or a gateway; it does not migrate the MCP protocol version; it
> does not change the `pack_context` schema, the four reply bounds, or
> `PACK_THRESHOLD_FALLBACKS`; and it does not widen the public Cloud Run
> `autonomy-edge` allowlist — `pack_context` stays off the edge.

---

## 1. Two decisions, not options

### 1a. One source of truth, generated channels

`.cursor/rules/symbotree-pack-context.mdc` stays canonical.
`crates/symbotree-daemon/src/delivery.rs` parses it into rule sections and
*generates* the other two channels:

| Channel | Consumer | Surface | Tokens |
|---|---|---|---:|
| `mdc` | Cursor Desktop / Cursor CLI / Cloud Agents | `.cursor/rules/symbotree-pack-context.mdc`, `alwaysApply: true` | 1,318 |
| `instructions` | Gemini CLI (appends it to the system prompt unconditionally); any client reading `InitializeResult.instructions` | `mcp::initialize_result()` | 1,220 |
| `memory_file` | Claude Code / any client with a memory file | `CTXPACK-2001-packed-context-memory.md` (committed, generated) | 1,396 |

No channel is hand-copied, and four tests fail on drift:
`every_channel_carries_every_rule_and_is_not_materially_cheaper` (a channel that
omits a rule id, or falls below `MIN_CHANNEL_TOKEN_SHARE = 0.60` of the source,
is a summary rather than a delivery),
`instructions_carry_the_measured_carve_out_and_the_prefix_rule` (R1b's numbers
and R4's once-per-session rule are the two a bare client cannot infer),
`instructions_survive_the_shortest_client_truncation` (§2e), and
`committed_memory_file_artifact_is_not_stale` (the committed artifact must equal
the generator's output byte for byte). A fifth, in the harness
(`economics_do_not_restructure_the_existing_report`), fails if rule R1b stops
quoting the break-even turn the harness actually measures — the rules and the
measurement can no longer drift apart, which matters more now that every channel
is generated from the rules and a stale figure would reach every client at once.

Regenerate with:

```bash
cargo run -p symbotree-daemon --bin symbotree-delivery-channels -- --write
cargo run -p symbotree-daemon --bin symbotree-delivery-channels -- --print json
```

### 1b. Bill the worst-case client

Underneath the delivery gap sat a measurement defect: the CTXPACK-1802 harness
modelled exactly one client. `packed_rules_tokens` was the `.mdc` alone, so
Cursor was billed for its guidance while Gemini and Claude Code were not — and
any guidance that migrated to an unbilled channel would have improved the
headline ratio for free. Fixed structurally rather than by review discipline:

- `SessionAccountingReport::delivery_channels` reports the token cost of every
  channel, the billed channel's name, the rule ids all channels carry, and the
  documented drift floor;
- `packed_rules_tokens` **is** `max(channels)` — 1,396 (`memory_file`) rather
  than 1,318 (`mdc`).

Shrinking one channel now buys nothing. The field name is unchanged, so every
existing consumer and assertion keeps working; the breakdown sits beside it.

**What that cost, measured.** The headline moved 49.61% → **49.31%**, the
first-turn premium 2,149 → **2,228** tokens, and break-even 3 → **turn 4** (T03
now lands 6 tokens short of the baseline). Rule R1b was updated to quote the new
numbers — the same discipline CTXPACK-1902 used, with the cost charged to the arm
that benefits from it. All DoD thresholds still hold: session reduction ≥ 40%
with `context_loss=false`, per-file ≥ 75% (0.8933 aggregate / 0.8690 worst),
`schema_prefix_emissions == 1`, `clamped_replies == 0`, `task_count == 12`,
`fixture_count == 10`. See
`CTXPACK-1802-cursor-default-on-session-accounting.md` §5 / §5a.

---

## 2. Client configuration (verified)

`scripts/cursor_local_mcp.py` is a **generic stdio MCP server**. The `cursor_`
filename is deliberately unchanged — `.cursor/mcp.json`,
`scripts/validate_session_accounting.sh`, `scripts/smoke_cursor_default_on.py`,
the orchestrator validation nodes and four shipped docs all reference it — and
both bridge docstrings now say so.

Print any shape with `--print-config [cursor|gemini|claude|generic]`; it defaults
to `cursor` and that default output is byte-for-byte what CTXPACK-1802 shipped.
**No snippet contains a secret**: the bridge reads the gitignored 0600
`.symbotree/rpc-token` itself (or `SYMBOTREE_RPC_TOKEN`), so no client needs
auth wiring.

### 2a. Cursor CLI — nothing new is needed

Cursor CLI reads the same project MCP config and the same repo rules as Cursor
Desktop, so the shipped `.cursor/mcp.json` entry and
`.cursor/rules/symbotree-pack-context.mdc` cover it with no additional file.
Verified by printing the default shape and diffing it against the committed
config entry:

```bash
python3 scripts/cursor_local_mcp.py --print-config          # == .cursor/mcp.json entry
```

Cursor Web / Cloud Agents remain the one Cursor case that needs manual setup:
they load repo rules but not repo MCP config, so register the stdio server in the
MCP dropdown with an absolute path (CTXPACK-1802 §2a). `${workspaceFolder}` does
not interpolate there.

### 2b. Gemini CLI — `~/.gemini/settings.json` or `.gemini/settings.json`

Gemini CLI uses a `mcpServers` map with `command` / `args` / `env` / `cwd` /
`timeout` / `trust` and **no `type` key**, and it does not interpolate
`${workspaceFolder}` — so absolute paths:

```bash
python3 scripts/cursor_local_mcp.py --print-config gemini
```

```json
{
  "mcpServers": {
    "symbotree-local": {
      "command": "python3",
      "args": [
        "/abs/path/to/symbotree/scripts/cursor_local_mcp.py",
        "--workspace",
        "/abs/path/to/symbotree"
      ],
      "cwd": "/abs/path/to/symbotree",
      "timeout": 600000,
      "trust": false
    }
  }
}
```

Gemini CLI appends `InitializeResult.instructions` to its system prompt
unconditionally (the earlier `useInstructions` opt-in was removed), so this
client receives rules R1..R7 **automatically** — that is the whole point of the
generated `instructions` channel, and why it carries R1b's measured carve-out and
R4's once-per-session prefix rule rather than pointing at a file the client
cannot read. The generous `timeout` covers the bridge's `cargo run` fallback on a
cold workspace; build the daemon first to avoid it:

```bash
cargo build --release -p symbotree-daemon --bin symbotreed
```

### 2c. Claude Code CLI — `.mcp.json` (requires `"type": "stdio"`)

A project-scoped `.mcp.json` ships in the repository root. It uses a *relative*
script path, because a committed file has to work in every checkout, and the
bridge derives the workspace root from its own location:

```json
{
  "mcpServers": {
    "symbotree-local": {
      "type": "stdio",
      "command": "python3",
      "args": ["scripts/cursor_local_mcp.py"]
    }
  }
}
```

Claude Code holds project-scoped servers at `⏸ Pending approval (run claude to
approve)` until you approve them interactively — its security model for config
that arrives with a repository, not a problem with the entry. For a user-scoped
config (or to skip the approval prompt via `claude mcp add-json`), print the
absolute form:

```bash
python3 scripts/cursor_local_mcp.py --print-config claude
```

```json
{
  "mcpServers": {
    "symbotree-local": {
      "type": "stdio",
      "command": "python3",
      "args": [
        "/abs/path/to/symbotree/scripts/cursor_local_mcp.py",
        "--workspace",
        "/abs/path/to/symbotree"
      ]
    }
  }
}
```

Equivalent one-liner, which writes the same entry:

```bash
claude mcp add-json symbotree-local "$(python3 scripts/cursor_local_mcp.py --print-config claude \
  | python3 -c 'import json,sys; print(json.dumps(json.load(sys.stdin)["mcpServers"]["symbotree-local"]))')"
```

Verified: that command reports `Added stdio MCP server symbotree-local to local
config`, and `claude mcp list` then reports `✔ Connected`.

Claude Code CLI 2.1.220 **does** consume `InitializeResult.instructions`
(`client.getInstructions()` on connect) — but it truncates them at 2,048
characters, logging `Server instructions truncated from N to 2048 chars`. The
generated channel is 5,712 characters, so Claude Code receives roughly the first
third of it. That is why the memory file, not the instructions field, is the
delivery path this ticket recommends for Claude Code; §2e covers what the
truncated case still guarantees. Include the generated artifact from your
`CLAUDE.md`:

```markdown
@docs/project-files/08-ctxpack/CTXPACK-2001-packed-context-memory.md
```

or paste its body. Do not hand-copy the rules: the artifact is generated and a
test fails if the copy drifts.

### 2d. Any other MCP client

```bash
python3 scripts/cursor_local_mcp.py --print-config generic
```

```json
{
  "name": "symbotree-local",
  "transport": "stdio",
  "command": "python3",
  "args": ["/abs/path/to/symbotree/scripts/cursor_local_mcp.py", "--workspace", "/abs/path/to/symbotree"],
  "protocol_version": "2024-11-05",
  "auth": "none required; the bridge reads the gitignored 0600 .symbotree/rpc-token itself",
  "tools": "pack_context (read-only) plus the CLI-1102 catalog"
}
```

Deliver the discipline through whichever channel the client supports: a memory
file (paste or include the generated artifact), or nothing at all if the client
consumes `instructions` — the daemon returns it on `initialize` either way. Rule
R2's own carve-out covers the remaining case: a client that has neither reads
normally and says so once, instead of stalling.

The daemon speaks MCP `protocolVersion` **2024-11-05** over stdio with the legacy
`initialize` / `notifications/initialized` handshake. The current specification
(2026-07-28, stateless, `_meta`-carried version) explicitly keeps legacy stdio
handshakes valid, so migrating is deliberately **out of scope** here.

### 2e. `instructions` is capped by at least one client — measured

| Client (installed version) | Consumes `instructions`? | Cap |
|---|---|---|
| Gemini CLI 0.53.1 | Yes, unconditionally — it wraps every connected server's instructions into the prompt as `---[start of server instructions]---` | none observed |
| Claude Code CLI 2.1.220 | Yes, on connect | **2,048 characters**, then `… [truncated]` |
| Cursor (Desktop / CLI) | No — which is why CTXPACK-1802 built the `.mdc` rules file | n/a |

The generated channel is 5,712 characters, so the cap is real rather than
theoretical, and the channel is *ordered* for it: a digest naming every rule id
(built from the source headings) comes first, then the rules in source order. A
client truncating at 2,048 characters therefore still receives every rule id, the
whole of R1/R1b/R2 — the rules that actually change behaviour — including R1b's
"~2,300 `approx_cl100k` tokens" threshold and R4's once-per-session prefix rule.
`instructions_survive_the_shortest_client_truncation` asserts exactly that, and
fails if a future rule edit pushes any id past the cut.

Cutting the channel down to fit 2,048 characters would have been the wrong fix:
nine rules with measured numbers do not fit, so the result would be a summary, not
a delivery — which is what `MIN_CHANNEL_TOKEN_SHARE` exists to forbid. Clients
with a memory file get the whole discipline through §2c instead.

### 2f. Bug found by connecting a real second client

`ping` returned `{"ok": true}` in both stdio bridges. Cursor tolerated it; Gemini
CLI validates every reply against the MCP schema and rejected it:

```text
MCP ping failed for symbotree-local, but connect succeeded: $ZodError: [
  { "code": "unrecognized_keys", "keys": ["ok"], "message": "Unrecognized key: \"ok\"" } ]
```

MCP `ping` must return an **empty** result, so both bridges now reply `{}`. In the
same pass, `notifications/cancelled` stopped being answered at all — it is a
notification, and a response to one is equally a violation. After the fix Gemini
CLI reports `✓ symbotree-local … Connected` with no error, and Claude Code
reports `✔ Connected`. Neither the tool schema nor any packed reply changed, so
the committed session report is unaffected by this fix.

---

## 3. What did not change

- The `pack_context` tool schema (billed to **both** accounting arms on every
  request), the four reply bounds (`MAX_INDEXED_NODES_REPORTED` 100,
  `MAX_HASH_MATCHES_REPORTED` 40, `MAX_SCAN_RESULTS_REPORTED` 30,
  `MAX_SCAN_NODE_IDS_REPORTED` 16), and `PACK_THRESHOLD_FALLBACKS = [60, 40]`.
- `samples/benchmark` (10 fixtures) and `session-tasks.json` (12 turns).
- The public Cloud Run `autonomy-edge` tool list, byte for byte;
  `pack_context` is still absent from it; `SYMBOTREE_ALLOW_TOOLS=all` is never
  used.
- `scripts/cursor_local_mcp.py` / `scripts/cursor_remote_mcp.py` filenames, the
  CTXPACK-1804 per-client session scoping in both, and the default
  `--print-config` output.
- STREAM-301..304 internals, the `approx_cl100k` tokenizer, CACHE hashing.

---

## 4. Verification

```bash
# Generated channels + drift guards
cargo test -p symbotree-daemon --lib delivery
cargo run -p symbotree-daemon --bin symbotree-delivery-channels -- --print json

# Config shapes (no secrets in any of them)
for c in cursor gemini claude generic; do
  python3 scripts/cursor_local_mcp.py --print-config "$c"
done

# The CTXPACK-1802 gates, against the re-billed report
bash scripts/validate_session_accounting.sh
python3 scripts/smoke_cursor_default_on.py --dry-run

# LangGraph multi-client delivery chunk
python -m pytest python/symbotree_orchestrator/tests/test_pack_context_validate.py
```

**Live evidence — raw stdio client.** The bridge was driven as a stdio MCP client
(`initialize` → `notifications/initialized` → `tools/list` → `tools/call`), and the
`instructions` string the client actually receives is the generated one: server
facts and tool list, the rule-id digest, then `R1 COMPREHEND BY DEFAULT` …
`R7 SCOPE` including R1b's "~2,300 approx_cl100k tokens (~8 KB of source)" and
"break-even is turn 4", and R4's `schema_ref: "symbotree-stream-schema-v1"`.
`tools/list` reports `pack_context`; `tools/call` returns a packed reply.

**Live evidence — real clients.** Both CLIs were installed and connected against
the *generated* config, with no hand editing:

```text
$ gemini --version                                  # 0.53.1
$ python3 scripts/cursor_local_mcp.py --print-config gemini > .gemini/settings.json
$ gemini mcp list
✓ symbotree-local: python3 …/cursor_local_mcp.py --workspace … (stdio) - Connected

$ claude --version                                  # 2.1.220 (Claude Code)
$ claude mcp add-json symbotree-local "$(… --print-config claude …)"
Added stdio MCP server symbotree-local to local config
$ claude mcp list
symbotree-local: python3 …/cursor_local_mcp.py --workspace … - ✔ Connected
```

The committed `.mcp.json` is discovered too, and sits at `⏸ Pending approval`
until approved interactively (§2c). Neither `.gemini/settings.json` nor
`.claude/settings.local.json` is committed: the Gemini shape needs absolute paths,
so it belongs in a user-level config.

Gemini CLI additionally needs the workspace to be trusted before it will start
*any* MCP server (`MCP servers are configured but disabled because this folder is
untrusted`); trust it in `~/.gemini/trustedFolders.json` or by answering the
prompt. Connecting Gemini CLI is also what surfaced the `ping` bug in §2f and the
Claude Code truncation cap in §2e.

**Not verified.** No model turn was run in either CLI (no API credentials in this
environment), so the *end-to-end* claim "the model then prefers `pack_context`"
rests on each client's own instruction-handling code path (quoted in §2e) plus the
connection evidence above, not on an observed model transcript.

---

## 5. References

- Generator + drift tests: `crates/symbotree-daemon/src/delivery.rs`
- Generated artifact: `docs/project-files/08-ctxpack/CTXPACK-2001-packed-context-memory.md`
- `instructions` channel: `crates/symbotree-daemon/src/mcp.rs` (`initialize_result`)
- Billing: `crates/symbotree-daemon/src/session_accounting.rs` (`DeliveryChannels`)
- Config shapes: `scripts/cursor_local_mcp.py` (`config_snippet`)
- Prompt pack: `CTXPACK-1802-agent-prompt-pack.md` §"Multi-client delivery"
- Epic: `CTXPACK-2000-multi-client-readiness-honest-baselines.md`
