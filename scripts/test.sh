#!/usr/bin/env bash
#
# Runs the full QA suite (scripts/qa.sh) and writes a timestamped transcript to
# test.log in the repo root (gitignored). Use this when you want a saved record
# of a QA run; use scripts/qa.sh directly for a plain interactive run.

set -euo pipefail

cd "$(dirname "$0")/.."

LOG="test.log"

{
  echo "# QA run: $(date --iso-8601=seconds)"
  echo
} > "$LOG"

# Tee all output to the log while preserving the exit status of qa.sh (not tee).
set -o pipefail
./scripts/qa.sh 2>&1 | tee -a "$LOG"
