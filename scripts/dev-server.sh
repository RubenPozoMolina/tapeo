#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
PORT="${1:-18099}"
pkill -x tapeo 2>/dev/null || true
sleep 1
cargo build 2>&1 | tail -1
DATABASE_URL="postgresql://postgres:postgres@localhost:55432/tapeo_manual?sslmode=disable" \
SESSION_SECRET=manual-test-secret-value-123 \
ADMIN_USERNAME=admin \
ADMIN_PASSWORD=tapeo-admin-2024 \
RUST_LOG=tapeo=debug \
LISTEN_ADDR="127.0.0.1:${PORT}" \
nohup ./target/debug/tapeo >/tmp/tapeo-dev.log 2>&1 &
echo $! > /tmp/tapeo-dev.pid
sleep 2
curl -sf -m 5 "http://127.0.0.1:${PORT}/health" >/dev/null && echo "healthy on ${PORT}"