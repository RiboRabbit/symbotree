"""AGENT-3743 parked observation JSONL + ecc2-shaped eval (Python lockstep).

Mirrors `symbotree_daemon::playbook_observation`. Observations never mutate
`_PLAYBOOKS` / `select_playbook`. Promotion is Q-load + Cal only.
"""

from __future__ import annotations

import hashlib
import json
import os
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

TICKET = "AGENT-3743"
EPIC = "AGENT-3700"
OBSERVATION_FIXTURE_REL = (
    "docs/project-files/16-agent-fluency/AGENT-3743-observation-fixture-corpus.jsonl"
)
EVAL_SAMPLE_FIXTURE_REL = (
    "docs/project-files/16-agent-fluency/AGENT-3743-eval-fixture-samples.jsonl"
)
OBSERVATION_SCHEMA_REL = (
    "docs/project-files/16-agent-fluency/AGENT-3743-observation-schema.json"
)
FIXTURE_PROJECT_HASH = (
    "b25d766f673cef8df78fcd0a8218c86a093012e09c88dadaad7878d3c7cbe925"
)
PARKED_CANDIDATE_DIGEST = (
    "c28ac4b89a76f486d9f34a776c75c72b196891a00f652d3ce9aa277153d96338"
)
MIN_SAMPLES = 8
MIN_MEAN_DELTA_J = 0.0
MIN_WIN_RATE = 0.55
CONFIDENCE_MIN = 0.3
CONFIDENCE_MAX = 0.9

REFUSE_Q_LOAD_OFF = "mission_q_load_off"
REFUSE_CAL = "mission_q_cal_refuse"
REFUSE_MIN_SAMPLES = "min_samples_unmet"
REFUSE_DUP_SEED = "duplicate_seed"
REFUSE_MEAN_DELTA = "mean_delta_j_unmet"
REFUSE_WIN_RATE = "win_rate_unmet"
REFUSE_CATALOG_WRITE = "catalog_write_forbidden"
REFUSE_IMMUTABLE = "immutable_row"
REFUSE_SCHEMA = "row_schema_invalid"
REFUSE_PROJECT_SCOPE = "project_hash_mismatch"
REFUSE_HEALTH = "health_failed_rollback"


MISSION_Q_LOAD_FLAG = "SYMBOTREE_MISSION_Q_LOAD"


def playbook_catalog_len() -> int:
    from symbotree_orchestrator.mission_compiler import _PLAYBOOKS

    return len(_PLAYBOOKS)


def _req_str(row: dict[str, Any], key: str) -> str:
    val = row.get(key)
    if not isinstance(val, str) or not val:
        raise ValueError(REFUSE_SCHEMA)
    return val


def validate_observation(obs: dict[str, Any]) -> None:
    if obs.get("ticket") != TICKET:
        raise ValueError(REFUSE_SCHEMA)
    for key in ("trigger", "domain", "evidence", "seed", "project_hash"):
        _req_str(obs, key)
    conf = obs.get("confidence")
    if not isinstance(conf, (int, float)) or not (CONFIDENCE_MIN <= float(conf) <= CONFIDENCE_MAX):
        raise ValueError(REFUSE_SCHEMA)
    if obs.get("scope") not in ("project", "team"):
        raise ValueError(REFUSE_SCHEMA)


def parse_observation_jsonl(text: str) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    project_hash = ""
    for line in text.splitlines():
        trimmed = line.strip()
        if not trimmed:
            continue
        row = json.loads(trimmed)
        if not isinstance(row, dict):
            raise ValueError(REFUSE_SCHEMA)  # noqa: TRY004
        validate_observation(row)
        if not project_hash:
            project_hash = row["project_hash"]
        elif row["project_hash"] != project_hash:
            raise ValueError(REFUSE_PROJECT_SCOPE)
        if any(existing["seed"] == row["seed"] for existing in rows):
            raise ValueError(REFUSE_DUP_SEED)
        rows.append(row)
    return rows


def try_rewrite_observation(_idx: int, _obs: dict[str, Any]) -> None:
    raise ValueError(REFUSE_IMMUTABLE)


def apply_observation_to_playbooks(_obs: dict[str, Any]) -> None:
    raise ValueError(REFUSE_CATALOG_WRITE)


def parked_candidate() -> dict[str, Any]:
    return {
        "body_steps": ["LOC", "READ"],
        "id": "parked_candidate",
        "j_hat": 240.0,
        "maturity": "candidate",
        "refuse_if": ["pack_context mode=land"],
        "stop_when": "reuse query then pack comprehend",
        "ticket": TICKET,
    }


def canonical_candidate_json(candidate: dict[str, Any]) -> str:
    return json.dumps(candidate, sort_keys=True, separators=(",", ":"))


def candidate_digest(candidate: dict[str, Any]) -> str:
    return hashlib.sha256(canonical_candidate_json(candidate).encode()).hexdigest()


def load_eval_samples(text: str) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    for line in text.splitlines():
        trimmed = line.strip()
        if not trimmed:
            continue
        row = json.loads(trimmed)
        seed = _req_str(row, "seed")
        if "delta_j" not in row or "win" not in row:
            raise ValueError(REFUSE_SCHEMA)
        out.append({"seed": seed, "delta_j": float(row["delta_j"]), "win": bool(row["win"])})
    return out


def eval_pins_from_env() -> dict[str, bool]:
    flag = os.environ.get(MISSION_Q_LOAD_FLAG, "").strip()
    q_load = flag in ("1", "true", "TRUE", "yes", "YES")
    return {"q_load": q_load, "cal_ok": False}


@dataclass
class HarnessEval:
    candidates: dict[str, str] = field(default_factory=dict)
    eval_rows: list[dict[str, Any]] = field(default_factory=list)
    audit_rows: list[dict[str, Any]] = field(default_factory=list)
    samples: list[dict[str, Any]] = field(default_factory=list)
    seed_set: set[str] = field(default_factory=set)
    active_pointer: str | None = None
    previous_pointer: str | None = None

    def insert_candidate(self, candidate: dict[str, Any]) -> str:
        canonical = canonical_candidate_json(candidate)
        digest = hashlib.sha256(canonical.encode()).hexdigest()
        existing = self.candidates.get(digest)
        if existing is not None and existing != canonical:
            raise ValueError(REFUSE_IMMUTABLE)
        self.candidates[digest] = canonical
        return digest

    def try_rewrite_candidate(self, _digest: str, _new_json: str) -> None:
        raise ValueError(REFUSE_IMMUTABLE)

    def try_rewrite_eval_row(self, _idx: int, _row: dict[str, Any]) -> None:
        raise ValueError(REFUSE_IMMUTABLE)

    def add_sample(self, sample: dict[str, Any]) -> None:
        seed = sample["seed"]
        if not seed:
            raise ValueError(REFUSE_SCHEMA)
        if seed in self.seed_set:
            raise ValueError(REFUSE_DUP_SEED)
        self.seed_set.add(seed)
        self.samples.append(sample)

    def stats(self) -> tuple[int, float, float]:
        n = len(self.samples)
        if n == 0:
            return 0, 0.0, 0.0
        mean = sum(s["delta_j"] for s in self.samples) / n
        win_rate = sum(1 for s in self.samples if s["win"]) / n
        return n, mean, win_rate

    def maybe_promote(
        self,
        digest: str,
        *,
        q_load: bool,
        cal_ok: bool,
        min_samples: int = MIN_SAMPLES,
        min_mean_delta_j: float = MIN_MEAN_DELTA_J,
        min_win_rate: float = MIN_WIN_RATE,
    ) -> dict[str, Any]:
        n, mean, win = self.stats()
        report = {
            "promoted": False,
            "refuse_code": None,
            "digest": None,
            "active_pointer": self.active_pointer,
            "previous_pointer": self.previous_pointer,
            "n_samples": n,
            "n_unique_seeds": len(self.seed_set),
            "mean_delta_j": mean,
            "win_rate": win,
            "catalog_len": playbook_catalog_len(),
            "mcp_tools_new": 0,
            "rolled_back": False,
        }
        if not q_load:
            report["refuse_code"] = REFUSE_Q_LOAD_OFF
            return report
        if not cal_ok:
            report["refuse_code"] = REFUSE_CAL
            return report
        if digest not in self.candidates:
            report["refuse_code"] = REFUSE_SCHEMA
            return report
        if n < min_samples:
            report["refuse_code"] = REFUSE_MIN_SAMPLES
            return report
        if mean < min_mean_delta_j:
            report["refuse_code"] = REFUSE_MEAN_DELTA
            return report
        if win < min_win_rate:
            report["refuse_code"] = REFUSE_WIN_RATE
            return report
        self.previous_pointer = self.active_pointer
        self.active_pointer = digest
        self.eval_rows.append(
            {
                "digest": digest,
                "n_samples": n,
                "n_unique_seeds": len(self.seed_set),
                "mean_delta_j": mean,
                "win_rate": win,
                "ticket": TICKET,
            }
        )
        self.audit_rows.append(
            {
                "event": "pointer_set",
                "digest": digest,
                "previous": self.previous_pointer,
                "ticket": TICKET,
            }
        )
        report.update(
            {
                "promoted": True,
                "digest": digest,
                "active_pointer": self.active_pointer,
                "previous_pointer": self.previous_pointer,
            }
        )
        return report

    def rollback_on_failed_health(self) -> dict[str, Any]:
        dropped = self.active_pointer
        restored = self.previous_pointer
        self.active_pointer = restored
        self.previous_pointer = None
        self.audit_rows.append(
            {
                "event": "rollback",
                "dropped": dropped,
                "restored": restored,
                "ticket": TICKET,
            }
        )
        n, mean, win = self.stats()
        return {
            "promoted": False,
            "refuse_code": REFUSE_HEALTH,
            "digest": dropped,
            "active_pointer": self.active_pointer,
            "previous_pointer": None,
            "n_samples": n,
            "n_unique_seeds": len(self.seed_set),
            "mean_delta_j": mean,
            "win_rate": win,
            "catalog_len": playbook_catalog_len(),
            "mcp_tools_new": 0,
            "rolled_back": True,
        }


def repo_root() -> Path:
    return Path(__file__).resolve().parents[3]
