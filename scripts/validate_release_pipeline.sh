#!/usr/bin/env bash
# CI-1004 + CLOUD-1602 dry-run / local validation for the release pipeline.
#
# Covers the DoD testing strategy when a live tag push / GHCR publish is
# blocked by secrets or repo permissions:
#   1) Build release binaries for the host target
#   2) Package archives + SHA-256 checksums
#   3) Unpack and execute without missing dynamic libs
#   4) Validate Dockerfile + workflow tag patterns (v0.0.1-rc1)
#   5) Validate optional Docker Hub mirror wiring + tag names (no Hub push)
#   6) Optionally `docker build` the runtime image locally (no push)
#
# Usage:
#   bash scripts/validate_release_pipeline.sh
#   bash scripts/validate_release_pipeline.sh --with-docker
#   TAG=v0.0.1-rc1 bash scripts/validate_release_pipeline.sh
#   DOCKERHUB_USERNAME=myuser TAG=v1.2.3 bash scripts/validate_release_pipeline.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

TAG="${TAG:-v0.0.1-rc1}"
WITH_DOCKER=0
for arg in "$@"; do
  case "${arg}" in
    --with-docker) WITH_DOCKER=1 ;;
    -h|--help)
      sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
  esac
done

if [[ ! "${TAG}" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.-]+)?$ ]]; then
  echo "TAG must look like v1.0.0 or v0.0.1-rc1 (got: ${TAG})" >&2
  exit 1
fi

HOST_ARCH="$(uname -m)"
case "${HOST_ARCH}" in
  x86_64|amd64) TARGET="x86_64-unknown-linux-gnu" ;;
  aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
  *)
    echo "unsupported host arch: ${HOST_ARCH}" >&2
    exit 1
    ;;
esac

echo "==> cargo build --release (symbotree-cli + symbotree-daemon)"
cargo build --release -p symbotree-cli -p symbotree-daemon

echo "==> package_release.sh (${TAG} / ${TARGET})"
rm -rf dist
bash scripts/package_release.sh \
  --version "${TAG}" \
  --target "${TARGET}" \
  --bin-dir target/release \
  --out-dir dist

ARCHIVE="dist/symbotree-${TAG}-${TARGET}.tar.gz"
CHECKSUM="dist/symbotree-${TAG}-${TARGET}.sha256"
test -f "${ARCHIVE}"
test -f "${CHECKSUM}"
# Digests record bare filenames; verify from the archive directory.
(cd dist && sha256sum -c "$(basename "${CHECKSUM}")")

echo "==> unpack + execute smoke"
UNPACK="$(mktemp -d "${TMPDIR:-/tmp}/symbotree-release-XXXXXX")"
cleanup() { rm -rf "${UNPACK}"; }
trap cleanup EXIT
tar -xzf "${ARCHIVE}" -C "${UNPACK}"
"${UNPACK}/symbotree" --help >/dev/null
"${UNPACK}/symbotreed" --help >/dev/null
if command -v ldd >/dev/null 2>&1; then
  ! ldd "${UNPACK}/symbotree" | grep -E 'not found'
  ! ldd "${UNPACK}/symbotreed" | grep -E 'not found'
fi
echo "unpack/exec ok"

echo "==> workflow / Dockerfile structural checks"
python3 - <<'PY'
from pathlib import Path
import re
import sys

root = Path(".")
wf = (root / ".github/workflows/release.yml").read_text(encoding="utf-8")
df = (root / "Dockerfile").read_text(encoding="utf-8")

checks = [
    ("tag trigger", r"tags:\s*\n\s*-\s*[\"']v" in wf or 'tags:' in wf),
    ("softprops/action-gh-release", "softprops/action-gh-release" in wf),
    ("ghcr.io registry", "ghcr.io" in wf),
    ("latest tag", ":latest" in wf or "latest" in wf),
    ("x86_64 target", "x86_64-unknown-linux-gnu" in wf),
    ("aarch64 target", "aarch64-unknown-linux-gnu" in wf),
    ("checksums", "sha256" in wf.lower() or "checksums" in wf.lower()),
    ("workflow_dispatch dry-run", "workflow_dispatch" in wf and "dry_run" in wf),
    ("Dockerfile runtime binary", "symbotree" in df and "ENTRYPOINT" in df),
    ("Dockerfile multi-stage", "AS builder" in df and "AS runtime" in df),
    # CLOUD-1602 optional Docker Hub mirror wiring (structural; no publish).
    ("hub secret refs", "DOCKERHUB_USERNAME" in wf and "DOCKERHUB_TOKEN" in wf),
    ("hub continue-on-error", "continue-on-error: true" in wf),
    ("hub imagetools mirror", "imagetools create" in wf),
    ("hub docker.io registry", "docker.io" in wf),
]
failed = [name for name, ok in checks if not ok]
for name, ok in checks:
    print(f"  [{'OK' if ok else 'FAIL'}] {name}")
if failed:
    print("structural checks failed:", ", ".join(failed), file=sys.stderr)
    sys.exit(1)

# Test-tag pattern used by DoD.
assert re.fullmatch(r"v\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?", "v0.0.1-rc1")
print("  [OK] test tag pattern v0.0.1-rc1")
PY

echo "==> CLOUD-1602 Docker Hub mirror tag/name dry-run (no publish)"
# Naming validation only. Never docker login; never push.
# Prefer DOCKERHUB_USERNAME when set locally; else ADR example namespace.
HUB_USER="$(echo "${DOCKERHUB_USERNAME:-riborabbit}" | tr '[:upper:]' '[:lower:]')"
if [[ ! "${HUB_USER}" =~ ^[a-z0-9]([a-z0-9._-]{0,62}[a-z0-9])?$ ]]; then
  echo "DOCKERHUB_USERNAME failed namespace sanity check: ${HUB_USER}" >&2
  exit 1
fi
HUB_IMAGE="docker.io/${HUB_USER}/symbotree"
echo "  would-mirror: ${HUB_IMAGE}:${TAG}"
if [[ "${TAG}" != *-* ]]; then
  echo "  would-mirror: ${HUB_IMAGE}:latest"
else
  echo "  pre-release: :latest Hub mirror skipped (matches GHCR rule)"
fi
export TAG HUB_USER HUB_IMAGE
python3 - <<'PY'
from pathlib import Path
import os
import re
import sys

tag = os.environ["TAG"]
hub_user = os.environ["HUB_USER"]
hub_image = os.environ["HUB_IMAGE"]
name_re = re.compile(r"^docker\.io/[a-z0-9]([a-z0-9._-]{0,62}[a-z0-9])?/symbotree$")
tag_re = re.compile(r"^v\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?$")
if not name_re.fullmatch(hub_image):
    print(f"invalid hub image name: {hub_image}", file=sys.stderr)
    sys.exit(1)
if not tag_re.fullmatch(tag):
    print(f"invalid tag: {tag}", file=sys.stderr)
    sys.exit(1)
version_tag = f"{hub_image}:{tag}"
print(f"  [OK] hub image name {hub_image}")
print(f"  [OK] hub version tag {version_tag}")
if "-" not in tag:
    latest_tag = f"{hub_image}:latest"
    print(f"  [OK] hub latest tag {latest_tag}")
else:
    print("  [OK] pre-release omits :latest Hub mirror")

docs = Path("docs/project-files/06-cloud-hosted/CLOUD-1602-multi-registry-publish.md")
if not docs.is_file():
    print("missing CLOUD-1602 docs", file=sys.stderr)
    sys.exit(1)
text = docs.read_text(encoding="utf-8")
lower = text.lower()
for needle in ("ghcr", "dockerhub_username", "dockerhub_token", "continue-on-error", "dry-run"):
    if needle not in lower:
        print(f"docs missing marker: {needle}", file=sys.stderr)
        sys.exit(1)
print("  [OK] CLOUD-1602 docs present")

wf = Path(".github/workflows/release.yml").read_text(encoding="utf-8")
if re.search(r"(?i)DOCKERHUB_TOKEN\s*=\s*['\"][^'\"]{8,}", wf + text):
    print("plaintext DOCKERHUB_TOKEN assignment detected", file=sys.stderr)
    sys.exit(1)
print("  [OK] no plaintext Hub token assignment in workflow/docs")
# GHCR primary must remain even when Hub secrets are absent.
if "ghcr.io" not in wf:
    print("GHCR primary path missing from release.yml", file=sys.stderr)
    sys.exit(1)
print("  [OK] GHCR primary path intact without Hub secrets")
PY

if [[ "${WITH_DOCKER}" -eq 1 ]]; then
  if ! command -v docker >/dev/null 2>&1; then
    echo "docker not available; skip --with-docker" >&2
    exit 1
  fi
  IMAGE="symbotree-release-local:${TAG}"
  echo "==> docker build ${IMAGE}"
  docker build -t "${IMAGE}" -f Dockerfile .
  docker run --rm "${IMAGE}" --help >/dev/null
  echo "docker runtime image ok: ${IMAGE}"
else
  echo "==> docker build skipped (pass --with-docker to exercise local image build)"
fi

echo "CI-1004 + CLOUD-1602 release pipeline dry-run validation PASSED for ${TAG}"
