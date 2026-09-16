# AGENT-3731 | negated_implement_does_not_steal

**Status:** arrived  
**Epic:** AGENT-3730  
**mcp_tools_new:** 0  
**Depends on:** AGENT-3730

---

## Aim

`compile_prompt_ir` / `ponytail_intent` must not select `ponytail_implement` when the goal **negates** implement, or when Design/Read is the mode.

Observed: goal “how should we architect … do not implement” compiled `design:true` and still `mode: Implement` / `ponytail:true` because the substring `implement` fired.

## Precedence (locked)

1. Negation adjacent to implement (`do not implement`, `never implement`, `don't implement`) → not Ponytail.
2. `design_intent` without `ponytail_strong` → Council (Ĵ=90) when a FILE/lexicon is bound, else Explore.
3. Read words (`what is`, `benefits`, `review`, `explain`) without edit/fix/patch → Read.
4. Explicit `implement` / `yagni` / `shortest diff` without negation → Ponytail.

No sixth playbook. Golden goals include the 2026-09-16 council prompt.

## Ship

`ponytail_strong` counts the word `implement` only when it is not adjacent-negated. `yagni` / `/simplify` still win. Job A `edit path::name` is unchanged.

## Non-goals

New MCP tool; land-on-known; stealing Job A `edit path::name`; unparking CACHE-4502.
