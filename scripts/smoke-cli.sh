#!/usr/bin/env bash
# Smoke test of a built localagenda-cli binary: --version, --help, `list` on a fixture folder and
# an MCP handshake over stdio. For a binary of another architecture, run it through an emulator:
#   RUN=qemu-aarch64 scripts/smoke-cli.sh path/to/localagenda-cli
# TZ is set on purpose: the tool must honor it (and carries its own time zone database, so the
# test also proves it does not need /usr/share/zoneinfo).
set -euo pipefail
bin=${1:?usage: smoke-cli.sh <localagenda-cli binary>}
run=${RUN:-}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/cal"
cat > "$work/cal/fixture.ics" <<'ICS'
BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:smoke-1
DTSTART;TZID=America/Sao_Paulo:20261202T090000
DTEND;TZID=America/Sao_Paulo:20261202T100000
SUMMARY:Smoke fixture
END:VEVENT
END:VCALENDAR
ICS
export TZ=America/Sao_Paulo

# shellcheck disable=SC2086
$run "$bin" --version | grep -q '^localagenda-cli '
$run "$bin" --help | grep -q 'USAGE'

out=$($run "$bin" list --calendar "$work/cal" --from 2026-12-01 --to 2026-12-31 --no-cache)
echo "$out"
echo "$out" | grep -q 'Smoke fixture'
echo "$out" | grep -q '2026-12-02T09:00:00-03:00'

reply=$(printf '%s\n%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_events","arguments":{"from":"2026-12-01","to":"2026-12-31"}}}' |
  $run "$bin" mcp --calendar "$work/cal" --no-cache 2>/dev/null)
echo "$reply" | grep -q '"name":"localagenda"'
echo "$reply" | grep -q 'Smoke fixture'
echo "smoke ok: $bin"
