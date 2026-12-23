#!/bin/bash
# Build once, then run every test binary side by side.
cd "$(dirname "$0")/.." && set -o pipefail
bins=$(cargo test --no-run --message-format=json 2>/tmp/kerfly-build.$$ | python3 -c "
import sys,json
for l in sys.stdin:
    try: m=json.loads(l)
    except ValueError: continue
    if m.get('executable') and m.get('profile',{}).get('test'): print(m['executable'])") || { grep -E -A14 '^(error|warning: unused)' /tmp/kerfly-build.$$; rm -f /tmp/kerfly-build.$$; exit 1; }
grep -E -A9 '^warning' /tmp/kerfly-build.$$ | head -60; rm -f /tmp/kerfly-build.$$
pids=(); for b in $bins; do "$b" "$@" 2>&1 | sed "s|^|[$(basename "$b" | sed 's/-[0-9a-f]*$//')] |" & pids+=($!); done
rc=0; for p in "${pids[@]}"; do wait "$p" || rc=1; done; exit $rc
