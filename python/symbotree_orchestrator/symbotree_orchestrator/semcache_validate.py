"""CACHE-4400 structural-context-retrieval validate — Phase 54 (LOAD=0).

Phase 52 KERNEL physics and Phase 53 habit five stay on their rails.
Exactly five Phase-54 children. No AES-GCM. No new MCP tool.
Successor prefix: CACHE-44. After CTXPACK-4305, global next_open follows
remaining Phase-54 shippable kids (4402→4404→4403). CACHE-4405 stays
parked (not next_open). After 4403, global next_open is CACHE-4501 while
that ticket needs work. After 4501 ships with gate_pass=false, 4502–4505
are parked and global next_open is empty (stop at the meter).
Do not implement CACHE-4502 from this validator.
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import (
    is_allowed_successor_next_open,
    load_catalog,
)

EPIC = "CACHE-4400"
PHASE = 54
KERNEL_PHASE = 52
HABIT_PHASE = 53
CHILD_TICKETS = (
    "CACHE-4401",
    "CACHE-4402",
    "CACHE-4404",
    "CACHE-4403",
    "CACHE-4405",
)
SHIP_ORDER = CHILD_TICKETS
SHIPPED_KIDS = ("CACHE-4401", "CACHE-4402", "CACHE-4404", "CACHE-4403")
PARKED_KIDS = ("CACHE-4405",)
IMPLEMENTED_AT_CHARTER = ("CACHE-4401",)
PHASE55_NEXT = "CACHE-4501"

REQUIRED_DOCS = (
    Path("docs/project-files/20-semcache/CACHE-4400-structural-context-retrieval-epic.md"),
    Path("docs/project-files/20-semcache/CACHE-4400-research-integration.md"),
    Path("docs/project-files/20-semcache/CACHE-4400-parking-lot.md"),
    Path("docs/project-files/20-semcache/CACHE-4401-identity-vs-retrieval-adr.md"),
    Path("docs/project-files/20-semcache/CACHE-4402-order-insensitive-near-match.md"),
    Path("docs/project-files/20-semcache/CACHE-4404-near-reuse-honesty.md"),
    Path("docs/project-files/20-semcache/CACHE-4403-vault-wrap-session-pack.md"),
    Path("docs/project-files/20-semcache/CACHE-4405-embedding-ninth-park.md"),
    Path("docs/project-files/20-semcache/CACHE-4406-minhash-file-dedup.md"),
    Path("docs/project-files/19-kernel/KERNEL-4200-parking-lot.md"),
)
CHARTER_4406 = Path("docs/project-files/20-semcache/CACHE-4406-minhash-file-dedup.md")
CHARTER_4015 = Path("docs/project-files/14-world/WORLD-4015-scip-ingest.md")
FILE_MINHASH_RS = Path("crates/symbotree-daemon/src/file_minhash.rs")
FILE_MINHASH_PY = Path(
    "python/symbotree_orchestrator/symbotree_orchestrator/file_minhash.py"
)
SCIP_INGEST_RS = Path("crates/symbotree-cache/src/scip_ingest.rs")
SCIP_INGEST_PY = Path(
    "python/symbotree_orchestrator/symbotree_orchestrator/scip_ingest.py"
)
EVIDENCE_4403 = Path(
    "docs/project-files/20-semcache/CACHE-4403-vault-wrap-session-pack-evidence.json"
)
PARSE_EPOCH = Path("crates/symbotree-daemon/src/parse_epoch.rs")

CATECHISM_NAMES = (
    "identity_vs_retrieval_adr",
    "order_insensitive_near_match",
    "near_reuse_honesty",
    "vault_wrap_session_pack",
    "embedding_ninth_park",
)

BANNED_DEP_PATTERNS = (
    r"\baes-gcm\b",
    r"\baes_gcm\b",
    r"\bsqlite-vec\b",
    r"\busearch\b",
)
BANNED_TOOL_NAMES = (
    "retrieve_blob",
    "semantic_search",
    "fuzzy_cache",
    "embed_context",
    "retrieve_completion",
    "god_nodes",
    "query_graph",
)
LSH_IDENTITY_PATTERNS = (
    r"NodeHash\s*\(\s*(?:sketch|minhash|lsh|simhash|scip)",
    r"INSERT\s+INTO\s+nodes[^;]{0,200}(?:minhash|lsh|simhash|scip_v1:)",
    r"PRIMARY\s+KEY[^,\n]{0,80}(?:minhash|lsh|simhash|scip_v1:)",
)
FIRST_PARTY_MANIFEST_GLOBS = (
    "Cargo.toml",
    "crates/*/Cargo.toml",
)


def _repo_root(start: Path | None = None) -> Path:
    cur = (start or Path.cwd()).resolve()
    for candidate in [cur, *cur.parents]:
        if (candidate / "agents" / "tickets.yaml").is_file():
            return candidate
    return cur


def _scan_banned_deps(root: Path) -> list[str]:
    hits: list[str] = []
    combined = re.compile("|".join(BANNED_DEP_PATTERNS))
    for glob in FIRST_PARTY_MANIFEST_GLOBS:
        for path in root.glob(glob):
            text = path.read_text(encoding="utf-8")
            if combined.search(text):
                hits.append(path.as_posix())
    return hits


def _scan_lsh_as_identity(root: Path) -> list[str]:
    hits: list[str] = []
    combined = re.compile("|".join(LSH_IDENTITY_PATTERNS), re.IGNORECASE)
    for glob in ("crates/*/*.rs", "crates/*/src/*.rs", "crates/*/src/**/*.rs"):
        for path in root.glob(glob):
            try:
                text = path.read_text(encoding="utf-8")
            except OSError:
                continue
            if combined.search(text):
                hits.append(path.as_posix())
    return hits


def verify_semcache(
    root: Path | None = None,
    *,
    ticket_id: str | None = None,
) -> dict[str, Any]:
    root = _repo_root(root)
    errors: list[str] = []

    if ticket_id and ticket_id not in {EPIC, *CHILD_TICKETS}:
        return {
            "ok": False,
            "epic": EPIC,
            "errors": [f"unexpected_ticket:{ticket_id}"],
        }

    missing = [p.as_posix() for p in REQUIRED_DOCS if not (root / p).is_file()]
    if missing:
        errors.append(f"missing_docs:{missing}")

    epic_path = root / REQUIRED_DOCS[0]
    epic_txt = epic_path.read_text(encoding="utf-8") if epic_path.is_file() else ""
    for name in CATECHISM_NAMES:
        if name not in epic_txt:
            errors.append(f"epic_missing_catechism_name:{name}")
    if "mcp_tools_new" not in epic_txt:
        errors.append("epic_missing_mcp_tools_new")

    parking = root / Path("docs/project-files/19-kernel/KERNEL-4200-parking-lot.md")
    if parking.is_file():
        park_txt = parking.read_text(encoding="utf-8")
        if "CACHE-4400" not in park_txt:
            errors.append("kernel_parking_missing_phase_54_pointer")

    catalog = load_catalog(root)
    nxt52 = catalog.next_open(KERNEL_PHASE)
    if nxt52 is not None:
        errors.append(f"next_open_52_not_empty:{nxt52.id}")

    nxt53 = catalog.next_open(HABIT_PHASE)
    t4305 = catalog.get("CTXPACK-4305")
    habit_five_closed = t4305 is not None and t4305.is_done
    if habit_five_closed:
        if nxt53 is not None:
            errors.append(
                f"next_open_53_must_be_empty_after_4305:{nxt53.id}"
            )
    elif nxt53 is None or nxt53.id != "CTXPACK-4305":
        errors.append(
            f"next_open_53_must_stay_CTXPACK-4305:{None if nxt53 is None else nxt53.id}"
        )

    phase_tickets = {t.id: t for t in catalog.by_phase(PHASE)}
    if EPIC not in phase_tickets:
        errors.append("catalog_missing_CACHE-4400")
    elif not phase_tickets[EPIC].is_done:
        errors.append(f"charter_not_implemented:{phase_tickets[EPIC].status}")

    for cid in CHILD_TICKETS:
        if cid not in phase_tickets:
            errors.append(f"catalog_missing_{cid}")

    kids = [t.id for t in catalog.by_phase(PHASE) if t.id != EPIC]
    extra = sorted(set(kids) - set(CHILD_TICKETS))
    if extra:
        errors.append(f"sixth_or_unknown_child:{extra}")
    if len(kids) > 5:
        errors.append(f"more_than_five_children:{kids}")
    if len(kids) < 5:
        errors.append(f"fewer_than_five_children:{kids}")

    for tid in IMPLEMENTED_AT_CHARTER:
        t = phase_tickets.get(tid)
        if t is None or t.needs_work:
            errors.append(f"{tid}_not_implemented")

    for tid in SHIPPED_KIDS:
        t = phase_tickets.get(tid)
        if t is None or t.needs_work:
            errors.append(f"{tid}_not_implemented")

    for tid in PARKED_KIDS:
        t = phase_tickets.get(tid)
        if t is None:
            errors.append(f"catalog_missing_{tid}")
        elif t.needs_work:
            errors.append(f"{tid}_must_stay_parked_not_pending")
        elif not t.is_parked:
            errors.append(f"{tid}_status_must_be_parked:{t.status}")

    ev4403 = root / EVIDENCE_4403
    if not ev4403.is_file():
        errors.append("missing_4403_evidence")
    else:
        try:
            ev = json.loads(ev4403.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            errors.append(f"4403_evidence_invalid_json:{exc}")
            ev = {}
        if not ev.get("not_applicable_in_memory"):
            errors.append("4403_missing_not_applicable_in_memory")
        if ev.get("aes_gcm") is True:
            errors.append("4403_aes_gcm_must_stay_false")
        if ev.get("ast_sqlite_kernel_encrypted") is True:
            errors.append("4403_must_not_encrypt_ast_sqlite")

    pe = root / PARSE_EPOCH
    if pe.is_file():
        pe_txt = pe.read_text(encoding="utf-8")
        if "Mutex<HashMap<PackReuseKey, CachedSessionPack>>" not in pe_txt:
            errors.append("4403_pack_reuse_not_process_local_hashmap")
        if "not_applicable_in_memory" not in pe_txt:
            errors.append("4403_parse_epoch_missing_skip_claim")
        if "ChaCha20Poly1305" in pe_txt or re.search(
            r"(?m)^use\s+.+\bSecretVault\b", pe_txt
        ):
            errors.append("4403_parse_epoch_must_not_wrap_ram_packs")
        if "aes-gcm" in pe_txt or "aes_gcm" in pe_txt:
            errors.append("4403_parse_epoch_aes_gcm")

    pending_kids = [
        t.id for t in catalog.by_phase(PHASE) if t.id != EPIC and t.needs_work
    ]
    implemented_kids = [
        t.id for t in catalog.by_phase(PHASE) if t.id != EPIC and t.is_done
    ]
    expected_next = next((tid for tid in SHIP_ORDER if tid in pending_kids), None)
    nxt54 = catalog.next_open(PHASE)
    got_next = None if nxt54 is None else nxt54.id
    if got_next != expected_next:
        errors.append(f"next_open_54:{got_next}!=expected:{expected_next}")
    if got_next == "CACHE-4405":
        errors.append("parked_CACHE-4405_must_not_be_next_open")

    nxt = catalog.next_open()
    global_id = None if nxt is None else nxt.id
    if habit_five_closed:
        if pending_kids:
            if global_id != got_next:
                errors.append(
                    f"next_open_global_must_follow_54:{global_id}!={got_next}"
                )
        else:
            if got_next is not None:
                errors.append(f"next_open_54_must_be_empty_after_4403:{got_next}")
            if global_id == "CACHE-4405":
                errors.append("parked_CACHE-4405_must_not_be_next_open")
            t4501 = catalog.get(PHASE55_NEXT)
            t4502 = catalog.get("CACHE-4502")
            if t4501 is None:
                errors.append("CACHE-4501_missing")
            elif t4501.needs_work:
                if global_id != PHASE55_NEXT:
                    errors.append(
                        f"next_open_global_must_be_{PHASE55_NEXT}_after_4403:{global_id}"
                    )
            elif t4502 is not None and t4502.needs_work:
                if global_id != "CACHE-4502":
                    errors.append(
                        f"next_open_global_must_be_CACHE-4502_on_gate_pass:{global_id}"
                    )
            else:
                if global_id is not None and str(global_id).startswith("CACHE-45"):
                    errors.append(
                        f"next_open_global_must_not_unpark_4502:{global_id}"
                    )
                elif global_id is not None and not is_allowed_successor_next_open(
                    global_id
                ):
                    errors.append(
                        f"next_open_global_must_be_empty_or_successor_after_4501_stop:{global_id}"
                    )
                if t4502 is not None and not t4502.is_parked:
                    errors.append("CACHE-4502_must_stay_parked_when_gate_pass_false")
    elif global_id != "CTXPACK-4305":
        errors.append(f"next_open_global_stolen:{global_id}")
    if not is_allowed_successor_next_open(global_id):
        errors.append(f"successor_prefix_rejected:{global_id}")
    if not is_allowed_successor_next_open("CACHE-4402"):
        errors.append("successor_prefix_missing_CACHE-44")
    if not is_allowed_successor_next_open("CACHE-4501"):
        errors.append("successor_prefix_missing_CACHE-45")

    dep_hits = _scan_banned_deps(root)
    if dep_hits:
        errors.append(f"banned_dep_manifest:{dep_hits}")

    lsh_hits = _scan_lsh_as_identity(root)
    if lsh_hits:
        errors.append(f"lsh_as_identity:{lsh_hits}")

    t4406 = catalog.get("CACHE-4406")
    if t4406 is not None:
        errors.append("CACHE-4406_must_not_be_phase_54_catalog_child")

    charter_4406 = root / CHARTER_4406
    if charter_4406.is_file():
        c4406 = charter_4406.read_text(encoding="utf-8")
        for needle in (
            "WORLD-4010",
            "CACHE-4400",
            "retrieval only",
            "H_node",
            "execute_ast_surgery",
        ):
            if needle not in c4406:
                errors.append(f"cache_4406_charter_missing:{needle}")
    parking_4400 = root / Path("docs/project-files/20-semcache/CACHE-4400-parking-lot.md")
    if parking_4400.is_file():
        park_4400 = parking_4400.read_text(encoding="utf-8")
        if "CACHE-4406" not in park_4400:
            errors.append("parking_lot_missing_named_park_CACHE-4406")
        if "PARK-H-3" not in park_4400:
            errors.append("parking_lot_missing_PARK-H-3")

    minhash_rs = root / FILE_MINHASH_RS
    if minhash_rs.is_file():
        mh = minhash_rs.read_text(encoding="utf-8")
        if "CREATE TABLE" in mh:
            errors.append("cache_4406_must_not_create_sqlite_table")
        if "retrieval_only" not in mh:
            errors.append("cache_4406_missing_retrieval_only_role")
        if "file_minhash_v1:" not in mh:
            errors.append("cache_4406_missing_sketch_prefix")
        if "refuse_as_surgery_hash" not in mh:
            errors.append("cache_4406_missing_surgery_refuse_check")
        if "SYMBOTREE_FILE_MINHASH_RETRIEVAL" not in mh:
            errors.append("cache_4406_missing_fail_closed_flag")
    else:
        errors.append("missing_file_minhash_rs")

    minhash_py = root / FILE_MINHASH_PY
    if minhash_py.is_file():
        mh_py = minhash_py.read_text(encoding="utf-8")
        if "retrieval_only" not in mh_py:
            errors.append("cache_4406_python_missing_retrieval_only")
        if "refuse_as_surgery_hash" not in mh_py:
            errors.append("cache_4406_python_missing_surgery_refuse")
    else:
        errors.append("missing_file_minhash_py")

    t4015 = catalog.get("WORLD-4015")
    if t4015 is not None:
        errors.append("WORLD-4015_must_not_be_phase_54_catalog_child")
    charter_4015 = root / CHARTER_4015
    if charter_4015.is_file():
        c4015 = charter_4015.read_text(encoding="utf-8")
        for needle in (
            "WORLD-4010",
            "WORLD-4011",
            "extractor adapter",
            "H_node",
            "execute_ast_surgery",
            "scip_ref",
        ):
            if needle not in c4015:
                errors.append(f"world_4015_charter_missing:{needle}")
    else:
        errors.append("missing_WORLD-4015_charter")
    if parking_4400.is_file():
        park_4400 = parking_4400.read_text(encoding="utf-8")
        if "WORLD-4015" not in park_4400:
            errors.append("parking_lot_missing_named_park_WORLD-4015")
        if "PARK-W-15" not in park_4400:
            errors.append("parking_lot_missing_PARK-W-15")
    scip_rs = root / SCIP_INGEST_RS
    if scip_rs.is_file():
        scip = scip_rs.read_text(encoding="utf-8")
        if "CREATE TABLE" in scip:
            errors.append("world_4015_must_not_create_sqlite_table")
        if "extractor_adapter" not in scip:
            errors.append("world_4015_missing_extractor_adapter_role")
        if "scip_v1:" not in scip:
            errors.append("world_4015_missing_symbol_prefix")
        if "SYMBOTREE_SCIP_INGEST" not in scip:
            errors.append("world_4015_missing_fail_closed_flag")
    else:
        errors.append("missing_scip_ingest_rs")
    scip_py = root / SCIP_INGEST_PY
    if scip_py.is_file():
        scip_py_txt = scip_py.read_text(encoding="utf-8")
        if "extractor_adapter" not in scip_py_txt:
            errors.append("world_4015_python_missing_extractor_adapter")
        if "refuse_as_surgery_hash" not in scip_py_txt:
            errors.append("world_4015_python_missing_surgery_refuse")
    else:
        errors.append("missing_scip_ingest_py")

    allowlist = root / "crates/symbotree-daemon/src/allowlist.rs"
    if allowlist.is_file():
        allow_txt = allowlist.read_text(encoding="utf-8")
        for name in BANNED_TOOL_NAMES:
            if name in allow_txt:
                errors.append(f"banned_mcp_tool:{name}")

    ok = not errors
    return {
        "ok": ok,
        "epic": EPIC,
        "phase": PHASE,
        "ticket_id": ticket_id or EPIC,
        "next_open_52": None if nxt52 is None else nxt52.id,
        "next_open_53": None if nxt53 is None else nxt53.id,
        "next_open_54": got_next,
        "next_open_global": global_id,
        "pending_children": pending_kids,
        "implemented_children": implemented_kids,
        "mcp_tools_new": 0,
        "error_id_cap": 20,
        "errors": errors,
        "claim_bound": (
            "semcache_ok iff phase_52 empty and phase_53 next_open empty after "
            "CTXPACK-4305 and phase_54 has CACHE-4400 plus exactly five children "
            "and 4401/4402/4404/4403 are implemented and CACHE-4405 stays parked "
            "and next_open(54) is empty after 4403 and global next_open is "
            "CACHE-4501 while that ticket needs work, else CACHE-4502 on "
            "gate_pass or empty-or-AGENT-37 successor after meter stop, and "
            "successor prefix allows CACHE-44/CACHE-45/AGENT-37 and no aes-gcm "
            "and mcp_tools_new=0"
        ),
    }


def write_semcache_evidence(root: Path | None = None) -> Path:
    root = _repo_root(root)
    result = verify_semcache(root, ticket_id=EPIC)
    out = root / "docs/project-files/20-semcache/CACHE-4400-charter-evidence.json"
    out.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out
