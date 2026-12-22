#!/usr/bin/env bash
# Set up the always-on host of the paper algo (guide: docs/guides/algo-host-gcp.md).
# Use on the machine:   sudo bash setup.sh --binary fa-linux-x86_64 --sums SHA256SUMS
# Use in a test:        bash setup.sh --root DIR --binary FILE --sums FILE
# With --root, all files go below DIR and no system command runs. A second run is safe.
# The script writes no key, starts no order line, and does not contain --send.
set -euo pipefail

root="" binary="" sums=""
while [ $# -gt 0 ]; do
  case "$1" in
    --root|--binary|--sums)
      [ $# -ge 2 ] || { echo "STOP: $1 needs a value" >&2; exit 2; }
      case "$1" in --root) root="${2%/}";; --binary) binary="$2";; --sums) sums="$2";; esac
      shift 2;;
    *) echo "STOP: unknown option $1" >&2; exit 2;;
  esac
done
[ -f "$binary" ] || { echo "STOP: --binary FILE is missing" >&2; exit 2; }
[ -f "$sums" ] || { echo "STOP: --sums FILE is missing" >&2; exit 2; }
if [ -z "$root" ] && [ "$(id -u)" != 0 ]; then echo "STOP: run with sudo" >&2; exit 2; fi

# 1. The program must have the checksum of the store. This check comes before any write.
name="$(basename "$binary")"
want="$(awk -v n="$name" '{f=$2; sub(/^\*/,"",f); if (f==n) print $1}' "$sums")"
have="$(sha256sum "$binary" | cut -d' ' -f1)"
[ -n "$want" ] || { echo "STOP: $name has no line in $sums" >&2; exit 1; }
[ "$want" = "$have" ] || { echo "STOP: the checksum of $name is wrong" >&2; exit 1; }

# 2. Time zone, user, folders, program.
fa="$root/home/algo/fa"
own=()
if [ -z "$root" ]; then
  timedatectl set-timezone America/New_York
  id algo >/dev/null 2>&1 || useradd -m -s /bin/bash algo
  own=(-o algo -g algo)
fi
install -d "${own[@]}" "$fa" "$fa/rust" "$fa/rust/target" "$fa/rust/target/release" \
  "$fa/data" "$fa/data/processed" "$fa/data/processed/algo"
install "${own[@]}" -m 755 "$binary" "$fa/rust/target/release/fa"

# 3. The key file: made one time with empty values. A file that exists stays as it is.
mkdir -p "$root/etc/systemd/system"
env="$root/etc/fa-algo.env"
if [ ! -e "$env" ]; then
  (umask 077; cat > "$env" <<'END'
ALPACA_PAPER_KEY_ID=
ALPACA_PAPER_SECRET_KEY=
APCA_API_KEY_ID=
APCA_API_SECRET_KEY=
FA_REPO=/home/algo/fa
END
  )
fi
chmod 600 "$env"

# 4. The service (the simulator line) and its timer. A service file that a person changed stays as it is.
new_service="$(cat <<'END'
[Unit]
Description=fa paper algo (Alpaca paper account)
Wants=network-online.target
After=network-online.target
[Service]
User=algo
WorkingDirectory=/home/algo/fa
EnvironmentFile=/etc/fa-algo.env
ExecStart=/home/algo/fa/rust/target/release/fa algo run --strategy demo --symbol SPY --until 15:55
Restart=on-failure
RestartSec=60
END
)"
service="$root/etc/systemd/system/fa-algo.service"
if [ -e "$service" ] && [ "$(cat "$service")" != "$new_service" ]; then
  echo "KEPT: $service is different from the script; no change"
else
  printf '%s\n' "$new_service" > "$service"
fi
cat > "$root/etc/systemd/system/fa-algo.timer" <<'END'
[Unit]
Description=start fa algo on market days
[Timer]
OnCalendar=Mon..Fri 09:31 America/New_York
Persistent=false
[Install]
WantedBy=timers.target
END

# 5. Start the timer only when the keys are there.
if [ -n "$root" ]; then echo "READY (test root, timer not started)"; exit 0; fi
systemctl daemon-reload
if grep -Eq '^[A-Z_]*KEY[A-Z_]*=$' "$env"; then
  echo "KEYS MISSING: write the paper keys in $env (sudo nano $env), then run this script again"
else
  systemctl enable --now fa-algo.timer
  systemctl list-timers fa-algo.timer --no-pager
  echo "READY"
fi
