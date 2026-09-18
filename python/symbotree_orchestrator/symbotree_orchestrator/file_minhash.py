"""CACHE-4406 file MinHash as retrieval only (Python lockstep).

Mirrors `symbotree_daemon::file_minhash`. Never a NodeHash / nodes.hash /
execute_ast_surgery address. Opt-in via SYMBOTREE_FILE_MINHASH_RETRIEVAL=1.
"""

from __future__ import annotations

import hashlib
import json
import os
from dataclasses import dataclass
from pathlib import Path
from typing import Any

TICKET = "CACHE-4406"
EPIC = "CACHE-4400"
ROLE_RETRIEVAL_ONLY = "retrieval_only"
SKETCH_PREFIX = "file_minhash_v1:"
CLAIM_BOUND = "minhash_retrieval_not_h_node_identity"
RETRIEVAL_FLAG = "SYMBOTREE_FILE_MINHASH_RETRIEVAL"
NUM_HASHES = 32
BANDS = 8
ROWS_PER_BAND = 4
JACCARD_FLOOR = 0.5
DOMAIN = b"symbotree/cache-4406/file-minhash/v1"
REFUSE_STALE = "stale_hash"

FIXTURE_REL = "docs/project-files/20-semcache/CACHE-4406-file-dedup-fixture-corpus.jsonl"
SCHEMA_REL = "docs/project-files/20-semcache/CACHE-4406-file-minhash-schema.json"


def unique_tokens(source: str) -> list[str]:
    tokens: set[str] = set()
    i = 0
    n = len(source)
    while i < n:
        ch = source[i]
        if ch.isascii() and (ch.isalpha() or ch == "_"):
            j = i + 1
            while j < n and source[j].isascii() and (source[j].isalnum() or source[j] == "_"):
                j += 1
            tokens.add(source[i:j])
            i = j
        else:
            i += 1
    return sorted(tokens)


def _hash_token(perm: int, token: str) -> int:
    hasher = hashlib.sha256()
    hasher.update(DOMAIN)
    hasher.update(perm.to_bytes(4, "little"))
    hasher.update(token.encode("utf-8"))
    return int.from_bytes(hasher.digest()[:8], "little")


@dataclass(frozen=True)
class FileMinHashSketch:
    signature: tuple[int, ...]

    @classmethod
    def from_source(cls, source: str) -> FileMinHashSketch:
        toks = unique_tokens(source)
        signature: list[int] = []
        for perm in range(NUM_HASHES):
            best = (1 << 64) - 1
            for token in toks:
                hashed = _hash_token(perm, token)
                best = min(best, hashed)
            signature.append(best)
        return cls(tuple(signature))

    def encode(self) -> str:
        return SKETCH_PREFIX + "".join(f"{slot:016x}" for slot in self.signature)

    def band_keys(self) -> list[str]:
        keys: list[str] = []
        for band in range(BANDS):
            start = band * ROWS_PER_BAND
            hasher = hashlib.sha256()
            hasher.update(DOMAIN)
            hasher.update(b"band")
            hasher.update(bytes([band]))
            for slot in self.signature[start : start + ROWS_PER_BAND]:
                hasher.update(slot.to_bytes(8, "little"))
            keys.append(f"band:{band}:{hasher.hexdigest()[:16]}")
        return keys

    def shares_band(self, other: FileMinHashSketch) -> bool:
        return any(left == right for left, right in zip(self.band_keys(), other.band_keys(), strict=True))

    def estimated_jaccard(self, other: FileMinHashSketch) -> float:
        matched = sum(1 for a, b in zip(self.signature, other.signature, strict=True) if a == b)
        return matched / NUM_HASHES

    def role(self) -> str:
        return ROLE_RETRIEVAL_ONLY


def retrieval_enabled() -> bool:
    return os.environ.get(RETRIEVAL_FLAG) == "1"


def is_file_minhash_sketch(hash_value: str) -> bool:
    return hash_value.strip().startswith(SKETCH_PREFIX)


def refuse_as_surgery_hash(hash_value: str) -> dict[str, Any] | None:
    if not is_file_minhash_sketch(hash_value):
        return None
    return {
        "ok": False,
        "tool": "execute_ast_surgery",
        "refuse_code": REFUSE_STALE,
        "ticket": TICKET,
        "applied": 0,
        "file_minhash_role": ROLE_RETRIEVAL_ONLY,
        "file_minhash_claim_bound": CLAIM_BOUND,
        "mcp_tools_new": 0,
    }


def detect_near_duplicate_files_unchecked(files: list[tuple[str, str]]) -> list[dict[str, Any]]:
    sketches = [(path, FileMinHashSketch.from_source(source)) for path, source in files]
    hits: list[dict[str, Any]] = []
    for i, (left_path, left_sketch) in enumerate(sketches):
        for right_path, right_sketch in sketches[i + 1 :]:
            if left_path == right_path:
                continue
            jac = left_sketch.estimated_jaccard(right_sketch)
            if jac < JACCARD_FLOOR:
                continue
            shared = sum(
                1
                for a, b in zip(left_sketch.band_keys(), right_sketch.band_keys(), strict=True)
                if a == b
            )
            if shared == 0:
                continue
            hits.append(
                {
                    "left_path": left_path,
                    "right_path": right_path,
                    "estimated_jaccard": jac,
                    "shared_bands": shared,
                    "role": ROLE_RETRIEVAL_ONLY,
                }
            )
    return hits


def detect_near_duplicate_files(files: list[tuple[str, str]]) -> list[dict[str, Any]]:
    if not retrieval_enabled():
        return []
    return detect_near_duplicate_files_unchecked(files)


def rank_pack_candidates_unchecked(
    query_source: str, files: list[tuple[str, str]]
) -> list[tuple[str, float]]:
    query = FileMinHashSketch.from_source(query_source)
    ranked = [
        (path, query.estimated_jaccard(FileMinHashSketch.from_source(source)))
        for path, source in files
    ]
    ranked = [(path, jac) for path, jac in ranked if jac >= JACCARD_FLOOR]
    ranked.sort(key=lambda item: item[1], reverse=True)
    return ranked


def rank_pack_candidates(query_source: str, files: list[tuple[str, str]]) -> list[tuple[str, float]]:
    if not retrieval_enabled():
        return []
    return rank_pack_candidates_unchecked(query_source, files)


def load_fixture_rows(root: Path) -> list[dict[str, Any]]:
    text = (root / FIXTURE_REL).read_text(encoding="utf-8")
    rows: list[dict[str, Any]] = []
    for line in text.splitlines():
        trimmed = line.strip()
        if not trimmed:
            continue
        row = json.loads(trimmed)
        if not isinstance(row, dict):
            raise ValueError("row_schema_invalid")  # noqa: TRY004
        rows.append(row)
    return rows
