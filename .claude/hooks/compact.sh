#!/bin/bash
# The compaction hook of the heads. It only prints text. It stops and blocks nothing.
#   compact.sh before   PreCompact: the text becomes instructions for the summary.
#   compact.sh after    SessionStart with source "compact": the text goes to the head.
set -u
dir="$(cd "$(dirname "$0")" && pwd)"
case "${1:-}" in
  before)
    cat "$dir/before-compact.md" ;;
  after)
    input="$(cat 2>/dev/null || true)"
    case "$input" in
      *'"source":"compact"'*|*'"source": "compact"'*) cat "$dir/after-compact.md" ;;
    esac ;;
esac
exit 0
