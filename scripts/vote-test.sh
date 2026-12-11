#!/bin/bash
# End to end test of the votes with a time window (TODO.md, V) with two
# servers that pull from each other.
#
# WARNING: drops ALL tables of the database "radio" on 127.0.0.1:3306 (server A)
# and 127.0.0.1:3307 (server B), user radiouser / password.
# Only use it with throwaway databases, see TODO.md.
# Needs: a built debug binary (cargo build), mariadb client, curl, python3.
# No internet access needed. Takes about 2 minutes.
# RB_BIN: another binary than target/debug/radiobrowser-api-rust.
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${RB_BIN:-$REPO/target/debug/radiobrowser-api-rust}"
S="$(mktemp -d)"
PA=18080; PB=18090
A="http://127.0.0.1:$PA"; B="http://127.0.0.1:$PB"
# a server that does not exist: must not stop the fetch from the other one
DEAD="http://127.0.0.1:18099"
WINDOW=60
FAILED=0
PIDA=""; PIDB=""
qa(){ mariadb -h127.0.0.1 -P3306 -uradiouser -ppassword --skip-ssl radio -N -B -e "$1" 2>&1; }
qb(){ mariadb -h127.0.0.1 -P3307 -uradiouser -ppassword --skip-ssl radio -N -B -e "$1" 2>&1; }
cleanup(){ kill $PIDA $PIDB 2>/dev/null; echo "log and test files: $S"; }
trap cleanup EXIT
ok(){ echo "  PASS: $1"; }
fail(){ echo "  FAIL: $1"; FAILED=$((FAILED+1)); }
expect(){ if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 (expected '$3', got '$2')"; fi; }

printf 'from;to\n' > "$S/empty.csv"; printf 'uuid\n' > "$S/delete.csv"; echo '[]' > "$S/update.json"

# start <name> <port> <db port> <extra args..>
start(){ local name=$1 port=$2 dbport=$3; shift 3
   mkdir -p "$S/$name"
   ( cd "$S/$name" && exec "$BIN" -f "" -vv \
   -d "mysql://radiouser:password@127.0.0.1:$dbport/radio" -p $port --static-files-dir "$REPO/static" --log-dir "$S/$name" \
   --replace-tag-file "$S/empty.csv" --replace-language-file "$S/empty.csv" --replace-state-file "$S/empty.csv" \
   --language-to-code-file "$S/empty.csv" --iso-3166-2-list "$S/empty.csv" \
   --stream-update-list "$S/update.json" --stream-deletion-list "$S/delete.csv" \
   --cleanup-interval 3secs --refresh-config-interval 3600secs --mirror-pull-interval 3secs --backup-dir "" \
   --source "check$name" --pause 3600secs --cache-type none \
   --trusted-proxies 1 --vote-window ${WINDOW}secs --vote-fetch-interval 3secs --vote-peer-timeout 8secs "$@" ) >> "$S/$name/server.log" 2>&1 &
   local pid=$!
   if [ "$name" = "A" ]; then PIDA=$pid; else PIDB=$pid; fi
   for i in $(seq 60); do curl -sf http://127.0.0.1:$port/json/stats >/dev/null && return 0; sleep 1; done
   echo "SERVER $name DID NOT START"; tail -20 "$S/$name/server.log"; exit 1; }
reset(){ $1 "SET FOREIGN_KEY_CHECKS=0; $($1 "select concat('DROP VIEW IF EXISTS \`',table_name,'\`;') from information_schema.views where table_schema='radio'") $($1 "select concat('DROP TABLE IF EXISTS \`',table_name,'\`;') from information_schema.tables where table_schema='radio' and table_type='BASE TABLE'")"; }
add(){ curl -s -X POST $A/json/add "$@" | python3 -c "import json,sys; print(json.load(sys.stdin)['uuid'])"; }
wait_for(){ local what=$1 cmd=$2 want=$3; for i in $(seq 100); do [ "$(eval "$cmd")" = "$want" ] && { ok "$what"; return 0; }; sleep 1; done; fail "timeout: $what (got '$(eval "$cmd")', wanted '$want')"; }
# vote <server> <station> <value of X-Forwarded-For> -> true / false
vote(){ curl -s -H "X-Forwarded-For: $3" "$1/json/vote/$2" | python3 -c "import json,sys; print(str(json.load(sys.stdin)['ok']).lower())"; }
# numbers <query function> <station> -> "LocalVotes|Votes"
numbers(){ $1 "select concat(LocalVotes,'|',Votes) from Station where StationUuid='$2'"; }
field(){ curl -s "$1/json/stations/byuuid/$2" | python3 -c "import json,sys; s=json.load(sys.stdin)[0]; print(str(s['$3']))"; }

reset qa; reset qb

echo "== phase 1: the tables"
start A $PA 3306 -m $B -m $DEAD
start B $PB 3307 -m $A
expect "the new tables exist" "$(qa "select group_concat(table_name order by table_name) from information_schema.tables where table_schema='radio' and table_name in ('StationVote','ServerSecret','StationPeerNumbers','IPVoteCheck')")" "ServerSecret,StationPeerNumbers,StationVote"
U1=$(add -d "name=Vote Radio One" -d "url=http://127.0.0.1:1/one.mp3" -d "countrycode=AT")
U2=$(add -d "name=Vote Radio Two" -d "url=http://127.0.0.1:1/two.mp3" -d "countrycode=DE")
# local_list <server> [query] -> the list of the server as "U1=3 U2=1"
local_list(){ curl -s "$1/json/stations/local${2:-}" | U1=$U1 U2=$U2 python3 -c "
import json, os, sys
names = {os.environ['U1']: 'U1', os.environ['U2']: 'U2'}
rows = sorted((names.get(i['stationuuid'], i['stationuuid']), i['local_votes']) for i in json.load(sys.stdin))
print(' '.join('%s=%d' % row for row in rows))" 2>&1; }
echo "  stations: $U1 $U2"
wait_for "B has pulled 2 stations" "qb 'select count(*) from Station'" 2
expect "a new station has no votes" "$(numbers qa $U1)" "0|0"
expect "nothing to offer without votes" "$(curl -s $A/json/stations/local)" "[]"

echo "== phase 2: one vote per voter"
T0=$(date +%s)
expect "first vote" "$(vote $A $U1 1.2.3.1)" "true"
expect "the vote is visible at once" "$(numbers qa $U1)" "1|1"
expect "the same voter again" "$(vote $A $U1 1.2.3.1)" "false"
expect "the same voter with invented entries in front" "$(vote $A $U1 '9.9.9.9, 8.8.8.8, 1.2.3.1')" "false"
expect "message is the one of before" "$(curl -s -H 'X-Forwarded-For: 1.2.3.1' $A/json/vote/$U1)" "{\"ok\":false,\"message\":\"VoteError 'you are voting for the same station too often'\"}"
expect "another voter" "$(vote $A $U1 1.2.3.2)" "true"
expect "a voter with IPv6" "$(vote $A $U1 2001:db8:1:2::1)" "true"
expect "another address of the same IPv6 /64" "$(vote $A $U1 2001:db8:1:2:aaaa:bbbb:cccc:dddd)" "false"
expect "the same voter for another station" "$(vote $A $U2 1.2.3.1)" "true"
expect "unknown station" "$(vote $A 00000000-0000-0000-0000-000000000000 1.2.3.1)" "false"
expect "A counts 3 voters for U1" "$(numbers qa $U1)" "3|3"
expect "no address is stored" "$(qa "select count(*), min(length(VoterHash)), max(length(VoterHash)) from StationVote" | tr '\t' ' ')" "4 32 32"
expect "one salt with 32 bytes" "$(qa "select concat(Name,' ',length(Value)) from ServerSecret")" "vote-salt 32"
expect "the salt of B is another one" "$(qb "select count(*) from ServerSecret where Value=0x$(qa "select hex(Value) from ServerSecret")")" "0"

echo "== phase 3: every server counts for itself, the sum is the same on both"
expect "vote on B" "$(vote $B $U1 1.2.3.7)" "true"
# the same client on both servers counts on both, like a click does
expect "a voter of A votes on B too" "$(vote $B $U1 1.2.3.1)" "true"
wait_for "A: 3 own votes for U1, 5 with B" "numbers qa $U1" "3|5"
wait_for "B: 2 own votes for U1, 5 with A" "numbers qb $U1" "2|5"
wait_for "B: no own vote for U2, 1 with A" "numbers qb $U2" "0|1"
expect "A offers its own numbers only" "$(local_list $A)" "U1=3 U2=1"
expect "B offers its own numbers only" "$(local_list $B)" "U1=2"
expect "limit does not shorten the list" "$(local_list $A '?limit=1&offset=1')" "U1=3 U2=1"
expect "the list as csv" "$(curl -s $A/csv/stations/local | head -1 | tr -d '\r')" "stationuuid,local_votes"
expect "the list as xml" "$(curl -s $A/xml/stations/local | grep -c "stationuuid=\"$U1\" local_votes=\"3\"")" "1"
expect "the list in another format" "$(curl -s -o /dev/null -w '%{http_code}' $A/m3u/stations/local)" "406"
expect "station answer: votes" "$(field $A $U1 votes)" "5"
expect "station answer: local_votes" "$(field $A $U1 local_votes)" "3"
expect "station answer as xml" "$(curl -s $B/xml/stations/byuuid/$U1 | grep -c 'votes="5" local_votes="2"')" "1"
expect "local_votes is the last column of the csv" "$(curl -s $A/csv/stations/byuuid/$U1 | head -1 | tr -d '\r' | awk -F, '{print $NF}')" "local_votes"
expect "topvote" "$(curl -s "$B/json/stations/topvote/1" | python3 -c "import json,sys; s=json.load(sys.stdin)[0]; print(s['stationuuid'], s['votes'])")" "$U1 5"
sleep 10
expect "A: no number is counted twice after more rounds" "$(numbers qa $U1) $(numbers qa $U2)" "3|5 1|1"
expect "B: no number is counted twice after more rounds" "$(numbers qb $U1) $(numbers qb $U2)" "2|5 0|1"
qa "update Station set Votes=999 where StationUuid='$U1'" > /dev/null
wait_for "a wrong number on A is corrected" "numbers qa $U1" "3|5"
expect "and never reaches B" "$(numbers qb $U1)" "2|5"
expect "the server that does not exist is only an error in the log" "$(grep -c "Error fetching local numbers from '$DEAD'" "$S/A/server.log" | awk '{print ($1>0) ? "logged" : "missing"}')" "logged"

echo "== phase 4: a server that does not answer"
kill $PIDB; wait $PIDB 2>/dev/null; PIDB=""
expect "the numbers of B stay at first" "$(numbers qa $U1)" "3|5"
wait_for "and are gone after vote-peer-timeout" "numbers qa $U1" "3|3"
start B $PB 3307 -m $A
wait_for "B is back, A has its numbers again" "numbers qa $U1" "3|5"

echo "== phase 5: votes expire, a renewed vote stays"
NOW=$(date +%s)
if [ $((NOW-T0)) -ge $((WINDOW-5)) ]; then fail "the test was too slow to renew a vote within the window ($((NOW-T0)) s)"; fi
expect "voting again within the window is refused" "$(vote $A $U1 1.2.3.1)" "false"
echo "  waiting for the end of the window.."
while [ $(( $(date +%s) - T0 )) -lt $((WINDOW+8)) ]; do sleep 1; done
wait_for "A: only the renewed vote for U1 is left" "numbers qa $U1" "1|1"
wait_for "B: no own vote left, 1 with A" "numbers qb $U1" "0|1"
wait_for "U2 has no votes anymore" "numbers qa $U2" "0|0"
expect "the old votes are deleted" "$(qa "select count(*) from StationVote")" "1"
expect "A offers what is left" "$(local_list $A)" "U1=1"
expect "B offers nothing" "$(curl -s $B/json/stations/local)" "[]"
expect "a voter whose vote expired can vote again" "$(vote $A $U1 1.2.3.2)" "true"
expect "and it counts" "$(numbers qa $U1 | cut -d'|' -f1)" "2"

echo "== log"
for name in A B; do
   # the pull from the server that does not exist and from B while it was stopped are expected
   n=$(grep -c "panicked" "$S/$name/server.log"); expect "$name: no panic" "$n" "0"
   n=$(grep " ERROR " "$S/$name/server.log" | grep -v "$DEAD\|Error pulling from\|Error fetching local numbers from" | wc -l); expect "$name: no unexpected error in the log" "$n" "0"
done

echo
if [ $FAILED -eq 0 ]; then echo "ALL PASSED"; else echo "$FAILED CHECKS FAILED"; fi
exit $FAILED
