#!/usr/bin/env bash
# Test of setup.sh in an empty folder: no account, no network, no root.  bash trading/host/test.sh [FA_BINARY]
# With FA_BINARY (a Linux build of fa), the installed program must also answer "algo --help".
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; t="$(mktemp -d)"; trap 'rm -rf "$t"' EXIT
bad=0
ok() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; bad=1; fi; }
real="${1:-}"
if [ -n "$real" ]; then cp "$real" "$t/fa-linux-x86_64"; else printf '#!/bin/sh\necho fake\n' > "$t/fa-linux-x86_64"; fi
(cd "$t" && sha256sum fa-linux-x86_64 > SHA256SUMS && echo "$(printf '0%.0s' $(seq 64))  fa-linux-x86_64" > WRONG && : > EMPTY)
run() { bash "$here/setup.sh" --root "$t/$1" --binary "$t/fa-linux-x86_64" --sums "$t/$2" >"$t/out" 2>&1; }
env="$t/r/etc/fa-algo.env"; svc="$t/r/etc/systemd/system/fa-algo.service"; tmr="$t/r/etc/systemd/system/fa-algo.timer"
bin="$t/r/home/algo/fa/rust/target/release/fa"

ok "a wrong checksum stops, and nothing is written" '! run w WRONG && [ ! -e "$t/w" ]'
ok "a program with no checksum line stops, and nothing is written" '! run w EMPTY && [ ! -e "$t/w" ]'
ok "the first run is ready" 'run r SHA256SUMS && grep -q READY "$t/out"'
ok "the program is installed and is the same file" '[ -x "$bin" ] && cmp -s "$bin" "$t/fa-linux-x86_64"'
ok "the key file is private and has no value" '[ "$(stat -c %a "$env")" = 600 ] && ! grep -Eq "KEY[A-Z_]*=." "$env"'
ok "the service has the simulator line and sends no order" 'grep -q "algo run --strategy demo" "$svc" && ! grep -Eq -- "--send|--broker" "$svc"'
ok "the timer is Monday to Friday, 09:31 New York" 'grep -q "OnCalendar=Mon..Fri 09:31 America/New_York" "$tmr"'
sed -i 's/^APCA_API_KEY_ID=$/APCA_API_KEY_ID=test-value/' "$env"; sed -i 's/SPY/QQQ/' "$svc"
ok "a second run keeps the keys and a changed service" 'run r SHA256SUMS && grep -q "=test-value" "$env" && grep -q QQQ "$svc" && grep -q KEPT "$t/out"'
if command -v systemd-analyze >/dev/null; then
  ok "systemd reads the timer calendar" 'systemd-analyze calendar "Mon..Fri 09:31 America/New_York" >/dev/null 2>&1'
else echo "skip  systemd is not on this machine"; fi
if [ -n "$real" ]; then ok "the installed program answers" '"$bin" algo --help >"$t/help" 2>&1; [ -s "$t/help" ] && grep -q -- "--strategy" "$t/help"'; fi
[ $bad = 0 ] && echo "PASS" || echo "FAILED"; exit $bad
