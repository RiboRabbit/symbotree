"""WORLD-4015 SCIP ingest as CACHE-201 extractor adapter (Python lockstep).

Mirrors `symbotree_cache::scip_ingest`. SCIP symbol wires are never NodeHash /
nodes.hash / execute_ast_surgery addresses. Opt-in via SYMBOTREE_SCIP_INGEST=1.
"""

from __future__ import annotations

import json
import os
from dataclasses import dataclass
from pathlib import Path
from typing import Any

TICKET = "WORLD-4015"
EPIC = "WORLD-4010"
ROLE_EXTRACTOR_ADAPTER = "extractor_adapter"
SYMBOL_PREFIX = "scip_v1:"
CLAIM_BOUND = "scip_extractor_not_h_node_identity"
INGEST_FLAG = "SYMBOTREE_SCIP_INGEST"
EXTERNAL_STUB_PATH = "external:scip"
REFUSE_STALE = "stale_hash"

FIXTURE_REL = "docs/project-files/14-world/WORLD-4015-scip-ingest-fixture.json"
SCHEMA_REL = "docs/project-files/14-world/WORLD-4015-scip-ingest-schema.json"


def encode_symbol(scip_symbol: str) -> str:
    return f"{SYMBOL_PREFIX}{scip_symbol}"


def is_scip_symbol_wire(hash_value: str) -> bool:
    trimmed = hash_value.strip()
    return trimmed.startswith((SYMBOL_PREFIX, EXTERNAL_STUB_PATH))


def ingest_enabled() -> bool:
    return os.environ.get(INGEST_FLAG) == "1"


def ident_from_scip_symbol(symbol: str) -> str:
    tail = symbol.rsplit("/", 1)[-1].strip()
    tail = tail.rstrip(".")
    tail = tail.removesuffix("()")
    parts = tail.split()
    return (parts[-1] if parts else tail).strip()


def refuse_as_surgery_hash(hash_value: str) -> dict[str, Any] | None:
    if not is_scip_symbol_wire(hash_value):
        return None
    return {
        "ok": False,
        "tool": "execute_ast_surgery",
        "refuse_code": REFUSE_STALE,
        "ticket": TICKET,
        "applied": 0,
        "scip_ingest_role": ROLE_EXTRACTOR_ADAPTER,
        "scip_ingest_claim_bound": CLAIM_BOUND,
        "mcp_tools_new": 0,
    }


@dataclass(frozen=True)
class ScipNode:
    symbol_wire: str
    scip_symbol: str
    path: str
    ident: str
    kind: str


@dataclass(frozen=True)
class ScipEdge:
    from_symbol: str
    to_symbol: str
    from_path: str
    to_path: str
    from_ident: str
    to_ident: str
    confidence: str


@dataclass
class ScipGraph:
    nodes: list[ScipNode]
    edges: list[ScipEdge]

    def never_dangles(self) -> bool:
        keys = {node.scip_symbol for node in self.nodes}
        return all(edge.from_symbol in keys and edge.to_symbol in keys for edge in self.edges)

    def stub_count(self) -> int:
        return sum(1 for node in self.nodes if node.kind == "external_stub")

    def extracted_count(self) -> int:
        return sum(1 for edge in self.edges if edge.confidence == "EXTRACTED")

    def ambiguous_count(self) -> int:
        return sum(1 for edge in self.edges if edge.confidence == "AMBIGUOUS")


def _is_definition(roles: list[str]) -> bool:
    return any(role.strip().lower() in {"definition", "def", "1"} for role in roles)


def _is_reference(roles: list[str]) -> bool:
    return any(role.strip().lower() in {"reference", "ref", "8"} for role in roles)


def parse_scip_index(index: dict[str, Any]) -> ScipGraph:
    if index.get("ticket") != TICKET:
        raise ValueError(f"{TICKET}: ticket mismatch")
    if index.get("role") != ROLE_EXTRACTOR_ADAPTER:
        raise ValueError(f"{TICKET}: role must be {ROLE_EXTRACTOR_ADAPTER}")
    honesty = bool(index.get("not_h_node")) and bool(index.get("not_nodes_hash"))
    if not honesty or not index.get("not_surgery_address"):
        raise ValueError(f"{TICKET}: honesty flags must refuse identity")
    documents = index.get("documents") or []
    defs: dict[str, tuple[str, str]] = {}
    for doc in documents:
        for occ in doc.get("occurrences") or []:
            if not _is_definition(list(occ.get("roles") or [])):
                continue
            ident = occ.get("ident") or ident_from_scip_symbol(str(occ["symbol"]))
            defs[str(occ["symbol"])] = (str(doc["relative_path"]), str(ident))

    nodes: dict[str, ScipNode] = {}
    edges: list[ScipEdge] = []
    for symbol, (path, ident) in defs.items():
        nodes[symbol] = ScipNode(
            symbol_wire=encode_symbol(symbol),
            scip_symbol=symbol,
            path=path,
            ident=ident,
            kind="in_corpus",
        )
    for doc in documents:
        rel = str(doc["relative_path"])
        for occ in doc.get("occurrences") or []:
            if not _is_reference(list(occ.get("roles") or [])):
                continue
            symbol = str(occ["symbol"])
            from_ident = occ.get("ident") or ident_from_scip_symbol(symbol)
            from_symbol = f"{rel}#{symbol}"
            nodes.setdefault(
                from_symbol,
                ScipNode(
                    symbol_wire=encode_symbol(from_symbol),
                    scip_symbol=from_symbol,
                    path=rel,
                    ident=str(from_ident),
                    kind="in_corpus",
                ),
            )
            if symbol in defs:
                to_path, to_ident = defs[symbol]
                to_kind = "in_corpus"
                to_key = symbol
                confidence = "EXTRACTED"
            else:
                to_path = EXTERNAL_STUB_PATH
                to_ident = ident_from_scip_symbol(symbol)
                to_kind = "external_stub"
                to_key = symbol
                confidence = "AMBIGUOUS"
            nodes.setdefault(
                to_key,
                ScipNode(
                    symbol_wire=encode_symbol(symbol),
                    scip_symbol=to_key,
                    path=to_path,
                    ident=str(to_ident),
                    kind=to_kind,
                ),
            )
            edges.append(
                ScipEdge(
                    from_symbol=from_symbol,
                    to_symbol=to_key,
                    from_path=rel,
                    to_path=to_path,
                    from_ident=str(from_ident),
                    to_ident=str(to_ident),
                    confidence=confidence,
                )
            )
    return ScipGraph(nodes=list(nodes.values()), edges=edges)


def load_committed_fixture(repo_root: Path) -> ScipGraph:
    payload = json.loads((repo_root / FIXTURE_REL).read_text(encoding="utf-8"))
    return parse_scip_index(payload)
