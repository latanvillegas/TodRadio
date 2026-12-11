#!/bin/bash
# Test for TODO.md CHKSTUCK-1: a station whose check result can not be
# written completely must still be marked as checked. Otherwise it is in
# every round again and blocks the check of all other stations
# (de1, 2026-12-04).
#
# 1. A station that answers like httpbin.org/anything: the log of its check
#    is longer than the column. It is cut and written.
# 2. The same with a column that is made too short by hand, so that the
#    insert of the check steps fails: the station is marked anyway and is
#    checked only once.
#
# WARNING: drops ALL tables of the database "radio" on 127.0.0.1:$DBPORT
# (default 3306), user radiouser / password.
# Only use it with a throwaway database, see TODO.md.
# Needs: a built debug binary (cargo build), mariadb client, curl, python3.
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
S="$(mktemp -d)"
DBPORT="${DBPORT:-3306}"
PA=18080; PH=18070
H="http://127.0.0.1:$PH"
FAILED=0
PIDA=""; PIDH=""
qa(){ mariadb -h127.0.0.1 -P$DBPORT -uradiouser -ppassword --skip-ssl --default-character-set=utf8mb4 radio -N -B -e "$1" 2>&1; }
cleanup(){ kill $PIDA $PIDH 2>/dev/null; echo "log and test files: $S"; }
trap cleanup EXIT
ok(){ echo "  PASS: $1"; }
fail(){ echo "  FAIL: $1"; FAILED=$((FAILED+1)); }
info(){ echo "  INFO: $1"; }
expect(){ if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 (expected '$3', got '$2')"; fi; }

printf 'from;to\n' > "$S/tag-replace.csv"; printf 'from;to\n' > "$S/state-replace.csv"
printf 'from;to\n' > "$S/iso.csv"; printf 'uuid\n' > "$S/delete.csv"; echo '[]' > "$S/update.json"

# recheck is off: only stations that were never checked are in a round,
# a station that is not marked shows up as a second check
start(){ mkdir -p "$S/A"
   ( cd "$S/A" && exec $REPO/target/debug/radiobrowser-api-rust -f "" -vvv \
   -d "mysql://radiouser:password@127.0.0.1:$DBPORT/radio" -p $PA --static-files-dir $REPO/static --log-dir "$S/A" \
   --replace-tag-file "$S/tag-replace.csv" --replace-language-file "$REPO/etc/language-replace.csv" \
   --replace-state-file "$S/state-replace.csv" \
   --language-to-code-file "$REPO/etc/language-to-code.csv" --iso-3166-2-list "$S/iso.csv" \
   --stream-update-list "$S/update.json" --stream-deletion-list "$S/delete.csv" \
   --cleanup-interval 5secs --refresh-config-interval 3secs --backup-dir "" \
   --source "checkA" --pause 3secs --tcp-timeout 5secs --retries 1 --enable-check "$@" ) >> "$S/A/server.log" 2>&1 &
   PIDA=$!
   for i in $(seq 60); do curl -sf http://127.0.0.1:$PA/json/stats >/dev/null && return 0; sleep 1; done
   echo "SERVER DID NOT START"; tail -20 "$S/A/server.log"; exit 1; }
reset(){ qa "SET FOREIGN_KEY_CHECKS=0; $(qa "select concat('DROP VIEW IF EXISTS \`',table_name,'\`;') from information_schema.views where table_schema='radio'") $(qa "select concat('DROP TABLE IF EXISTS \`',table_name,'\`;') from information_schema.tables where table_schema='radio' and table_type='BASE TABLE'")"; }
# add <path of the helper server>: prints the uuid
add(){ curl -s -X POST http://127.0.0.1:$PA/json/add -d "name=Test $1" -d "url=$H/$1" -d "countrycode=AT" | python3 -c "import json,sys; print(json.load(sys.stdin).get('uuid'))"; }
wait_marked(){ for i in $(seq ${1:-120}); do [ "$(qa "select count(*) from Station where LastLocalCheckTime is null")" = "0" ] && return 0; sleep 1; done; return 1; }
checks(){ qa "select count(*) from StationCheckHistory where StationUuid='$1'"; }
steps(){ qa "select count(*) from StationCheckStep where StationUuid='$1'"; }
errors(){ grep ' dbcheck: ' "$S/A/server.log" | grep -c "$1"; }

python3 "$REPO/scripts/test-helper-server.py" $PH > "$S/helper.log" 2>&1 & PIDH=$!
reset

echo "== phase 1: a log that is longer than the column is cut"
start
info "sql_mode: $(qa "select @@sql_mode")"
UOK=$(add plain.mp3); UECHO=$(add echo/one); UBIG=$(add biglog.m3u)
if wait_marked; then ok "all stations are marked as checked"; else fail "stations without a local check: $(qa "select group_concat(Name) from Station where LastLocalCheckTime is null")"; fi
info "requests of the checks to the helper server: $(wc -l < "$S/helper.log")"
expect "the working station is ok" "$(qa "select LastCheckOk from Station where StationUuid='$UOK'")" "1"
expect "the echo station is broken" "$(qa "select LastCheckOk from Station where StationUuid='$UECHO'")" "0"
expect "the steps of the echo station are written" "$(steps $UECHO)" "1"
expect "its log has the length of the limit" "$(qa "select max(length(Error)) from StationCheckStep where StationUuid='$UECHO'")" "16384"
expect "its log ends with the mark" "$(qa "select right(Error,9) from StationCheckStep where StationUuid='$UECHO'")" "... (cut)"
expect "a shorter log is not cut" "$(qa "select count(*) from StationCheckStep where StationUuid='$UBIG' and Error not like '%... (cut)' and length(Error)>1000")" "1"
sleep 12
expect "no station is checked a second time" "$(checks $UOK)/$(checks $UECHO)/$(checks $UBIG)" "1/1/1"
expect "no write errors in the log" "$(errors 'failed to')" "0"

echo "== phase 2: the steps can not be written, the station is marked anyway"
qa "DELETE FROM StationCheckStep; ALTER TABLE StationCheckStep MODIFY Error VARCHAR(1000)"
UFAIL=$(add echo/two)
if wait_marked; then ok "the station is marked as checked"; else fail "the station is not marked as checked"; fi
sleep 12
expect "the error of the steps is in the log, once" "$(errors "failed to write check steps of station $UFAIL")" "1"
expect "the check is written" "$(checks $UFAIL)" "1"
expect "no steps are written" "$(steps $UFAIL)" "0"
expect "the station is broken" "$(qa "select LastCheckOk from Station where StationUuid='$UFAIL'")" "0"
expect "no station could not be marked" "$(errors 'could not be marked')" "0"
info "rounds of the check: $(grep -c 'Check started' "$S/A/server.log")"

echo "== result: $FAILED failed"
exit $FAILED
