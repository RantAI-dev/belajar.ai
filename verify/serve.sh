#!/usr/bin/env bash
# Builds this checkout and serves it for the flows: the real server and the built web app, the in-repo
# fake of the upstream, and a new database with the demo student. playwright.config.ts sets
# BELAJAR_ADDR and FAKE_UPSTREAM_ADDR.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
server_url="${DATABASE_URL:-$(scripts/dev-db.sh)}"
db="verify_$(date +%s)_$$"
export DATABASE_URL="${server_url%/*}/$db"
sql() { bun -e 'const s = new Bun.SQL(process.argv[1], { max: 1 }); await s.unsafe(process.argv[2]); await s.close();' "$server_url" "$1"; }
export BELAJAR_WEB_DIR=web/dist BELAJAR_COOKIE_SECURE=false BELAJAR_UPSTREAM_URL="http://$FAKE_UPSTREAM_ADDR"
export BELAJAR_UPSTREAM_KEYS=7.ask=fake-7-ask,7.learn=fake-7-learn,7.practice=fake-7-practice
# Slow enough to see an answer arrive, fast enough for a flow.
export FAKE_UPSTREAM_STEP_DELAY_MS=200

(cd web && bun run build --logLevel warn)
(cd rust && cargo build --quiet -p belajar-server --bins -p belajar-fake-upstream)
bin="${CARGO_TARGET_DIR:-rust/target}/debug"
sql "create database $db"
trap 'kill $(jobs -p) 2>/dev/null; sql "drop database if exists $db with (force)"' EXIT
"$bin/seed-demo"
"$bin/belajar-fake-upstream" &
"$bin/belajar-server" &
wait -n   # when either one stops, the flows have nothing left to talk to
