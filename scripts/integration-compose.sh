#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
  mariadb) files=(-f docker-compose.yml);;
  mysql) files=(-f docker-compose.yml -f docker-compose-mysql.yml);;
  *) echo 'Usage: bash scripts/integration-compose.sh mariadb|mysql' >&2; exit 2;;
esac
engine=$1
command -v docker >/dev/null
command -v python3 >/dev/null
umask 077
tmp=$(mktemp -d)
project="todradio-ci-${engine}-$(python3 -c 'import secrets; print(secrets.token_hex(8))')"
# Do not reuse any operator-supplied credentials or Compose project settings.
unset TODRADIO_DB_PASSWORD TODRADIO_DB_ROOT_PASSWORD COMPOSE_PROJECT_NAME COMPOSE_FILE
export TODRADIO_PORT=0
python3 scripts/init-local-env.py --output "$tmp/.env"
compose=(docker compose --project-name "$project" --env-file "$tmp/.env" "${files[@]}")
cleanup() {
  rc=$?
  trap - EXIT
  if (( rc != 0 )); then
    "${compose[@]}" ps || true
    echo 'Integration failed; inspect the isolated service locally before diagnosing. No credentials printed.' >&2
  fi
  if ! "${compose[@]}" down --volumes --remove-orphans; then rc=1; fi
  rm -rf -- "$tmp"
  exit "$rc"
}
trap cleanup EXIT
"${compose[@]}" config --quiet
"${compose[@]}" up --build --wait --wait-timeout 240
api() { "${compose[@]}" exec -T api curl --fail --silent --show-error --max-time 20 "$@"; }
api http://127.0.0.1:8080/json/stats > "$tmp/stats.json"
api http://127.0.0.1:8080/json/stations > "$tmp/before.json"
python3 - "$tmp" <<'PY'
import json, pathlib, sys
p = pathlib.Path(sys.argv[1])
s = json.loads((p/'stats.json').read_text())
assert s['status'] == 'OK', s
assert json.loads((p/'before.json').read_text()) == []
PY
api -X POST --data-urlencode 'name=TodRadio CI Fixture' --data-urlencode 'url=https://example.invalid/radio.mp3' --data-urlencode 'countrycode=PE' --data-urlencode 'tags=ci' http://127.0.0.1:8080/json/add > "$tmp/add.json"
station=$(python3 - "$tmp/add.json" <<'PY'
import json, sys, uuid
with open(sys.argv[1]) as f: result = json.load(f)
assert result['ok'] is True, result
print(uuid.UUID(result['uuid']))
PY
)
# The initial empty list can be cached; use an unused UUID endpoint.
api "http://127.0.0.1:8080/json/stations/byuuid/$station" > "$tmp/station.json"
python3 - "$tmp/station.json" "$station" <<'PY'
import json, sys
with open(sys.argv[1]) as f: stations = json.load(f)
assert len(stations) == 1, stations
assert stations[0]['stationuuid'] == sys.argv[2], stations
assert stations[0]['name'] == 'TodRadio CI Fixture', stations
assert stations[0]['countrycode'] == 'PE', stations
PY
# Restart the API only; existing DB data must remain readable and migrations repeat safely.
"${compose[@]}" restart api
ready=0
for ((i=0; i<60; i++)); do
  if api http://127.0.0.1:8080/json/stats > "$tmp/stats-restart.json" 2>/dev/null; then ready=1; break; fi
  sleep 2
done
(( ready == 1 ))
"${compose[@]}" exec -T cacheserver redis-cli FLUSHDB >/dev/null
api "http://127.0.0.1:8080/json/stations/byuuid/$station" > "$tmp/after.json"
python3 - "$tmp/after.json" "$station" <<'PY'
import json, sys
with open(sys.argv[1]) as f: stations = json.load(f)
assert len(stations) == 1 and stations[0]['stationuuid'] == sys.argv[2], stations
PY
printf 'PASS: %s migrations, API, create/read, restart persistence\n' "$engine"
