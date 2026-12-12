#!/bin/bash
# The forms of requests that old clients send. An app that is installed on a
# phone does not follow a change of the API, so these must keep working.
#
# Found on 2026-12-12: RadioDroid 0.86 sends the parameters of every list as
# a json body with text values ({"hidebroken":"true"}). The lists of tags,
# countries, country codes, languages, states and codecs answered with 400
# since 0.8.0.
#
# WARNING: drops ALL tables of the database "radio" on 127.0.0.1:3306,
# user radiouser / password. Only use it with a throwaway database, see
# TODO.md. Needs: a built debug binary (cargo build), mariadb client, curl,
# python3. No internet access needed. Takes about 1 minute.
# RB_BIN: another binary than target/debug/radiobrowser-api-rust.
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${RB_BIN:-$REPO/target/debug/radiobrowser-api-rust}"
S="$(mktemp -d)"
PORT=18080
A="http://127.0.0.1:$PORT"
FAILED=0
PID=""
JSON="Content-Type: application/json; charset=utf-8"
q(){ mariadb -h127.0.0.1 -P3306 -uradiouser -ppassword --skip-ssl radio -N -B -e "$1" 2>&1; }
cleanup(){ kill $PID 2>/dev/null; echo "log and test files: $S"; }
trap cleanup EXIT
ok(){ echo "  PASS: $1"; }
fail(){ echo "  FAIL: $1"; FAILED=$((FAILED+1)); }
expect(){ if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 (expected '$3', got '$2')"; fi; }
# status <curl arguments..> -> http status code, the body goes to $S/body
status(){ curl -s -o "$S/body" -w "%{http_code}" "$@"; }
# same <description> <path with query of the reference GET> <curl arguments of the request..>
# The request must be answered with 200 and with the same body as the reference.
same(){ local what=$1 ref=$2; shift 2
   local ref_code code
   ref_code=$(curl -s -o "$S/ref" -w "%{http_code}" "$A$ref")
   code=$(status "$@")
   if [ "$ref_code" != "200" ]; then fail "$what (the reference $ref answered $ref_code)"
   elif [ "$code" != "200" ]; then fail "$what (status $code: $(head -c 120 "$S/body" | tr '\n' ' '))"
   elif ! cmp -s "$S/ref" "$S/body"; then fail "$what (other answer than GET $ref)"
   else ok "$what"; fi; }
# names <path> -> the names of a json list, sorted, joined by comma
names(){ curl -s "$A$1" | python3 -c "import json,sys; print(','.join(sorted(x['name'] for x in json.load(sys.stdin))))" 2>/dev/null; }
wait_for(){ local what=$1 cmd=$2 want=$3; for i in $(seq 60); do [ "$(eval "$cmd")" = "$want" ] && { ok "$what"; return 0; }; sleep 1; done; fail "timeout: $what (got '$(eval "$cmd")', wanted '$want')"; }
add(){ curl -s -X POST "$A/json/add" -H "$JSON" -d "$1" | python3 -c "import json,sys; print(json.load(sys.stdin)['uuid'])"; }

printf 'from;to\n' > "$S/empty.csv"; printf 'uuid\n' > "$S/delete.csv"; echo '[]' > "$S/update.json"

q "SET FOREIGN_KEY_CHECKS=0; $(q "select concat('DROP VIEW IF EXISTS \`',table_name,'\`;') from information_schema.views where table_schema='radio'") $(q "select concat('DROP TABLE IF EXISTS \`',table_name,'\`;') from information_schema.tables where table_schema='radio' and table_type='BASE TABLE'")"

( cd "$S" && exec "$BIN" -f "" -vv \
   -d "mysql://radiouser:password@127.0.0.1:3306/radio" -p $PORT --static-files-dir "$REPO/static" --log-dir "$S" \
   --replace-tag-file "$S/empty.csv" --replace-language-file "$S/empty.csv" --replace-state-file "$S/empty.csv" \
   --language-to-code-file "$S/empty.csv" --iso-3166-2-list "$S/empty.csv" \
   --stream-update-list "$S/update.json" --stream-deletion-list "$S/delete.csv" \
   --cleanup-interval 3secs --refresh-config-interval 3600secs --backup-dir "" \
   --source "clienttest" --pause 3600secs --cache-type none ) >> "$S/server.log" 2>&1 &
PID=$!
for i in $(seq 60); do curl -sf "$A/json/stats" >/dev/null && break; sleep 1; done
curl -sf "$A/json/stats" >/dev/null || { echo "SERVER DID NOT START"; tail -20 "$S/server.log"; exit 1; }

echo "== test data"
U1=$(add '{"name":"Client Test One","url":"http://example.com/one.mp3","countrycode":"AT","state":"Wien","tags":"rock,pop","language":"german"}')
U2=$(add '{"name":"Client Test Two","url":"http://example.com/two.mp3","countrycode":"DE","state":"Bayern","tags":"jazz","language":"german,english"}')
U3=$(add '{"name":"Client Test Three","url":"http://example.com/three.mp3","countrycode":"AT","state":"Tirol","tags":"rock","language":"english"}')
expect "three stations added" "$(q "select count(*) from Station")" "3"
# the lists of tags and languages come from caches that the cleanup fills
wait_for "tags are listed" "names /json/tags" "jazz,pop,rock"
wait_for "languages are listed" "names /json/languages" "english,german"
expect "country codes are listed" "$(names /json/countrycodes)" "AT,DE"

echo "== the requests of RadioDroid 0.86 (json body with text values)"
RD=(-A "RadioDroid2/0.86" -X POST -H "$JSON")
for hide in false true; do
   for c in tags countrycodes languages; do
      same "$c, hidebroken $hide" "/json/$c?hidebroken=$hide" "${RD[@]}" -d "{\"hidebroken\":\"$hide\"}" "$A/json/$c"
   done
   for l in topvote/100 topclick/100 lastclick/100 lastchange/100; do
      same "stations/$l, hidebroken $hide" "/json/stations/$l?hidebroken=$hide" "${RD[@]}" -d "{\"hidebroken\":\"$hide\"}" "$A/json/stations/$l"
   done
   for l in bycountrycodeexact/AT bytagexact/rock bylanguageexact/german byname/client; do
      same "stations/$l, hidebroken $hide" "/json/stations/$l?order=clickcount&reverse=true&hidebroken=$hide" "${RD[@]}" \
         -d "{\"order\":\"clickcount\",\"reverse\":\"true\",\"hidebroken\":\"$hide\"}" "$A/json/stations/$l"
   done
done
expect "tags of the app are the tags" "$(curl -s "${RD[@]}" -d '{"hidebroken":"false"}' "$A/json/tags" | python3 -c "import json,sys; print(','.join(x['name']+':'+str(x['stationcount']) for x in json.load(sys.stdin)))" 2>/dev/null)" "jazz:1,pop:1,rock:2"
same "stations/byuuid with a list of uuids" "/json/stations/byuuid?uuids=$U1,$U3" "${RD[@]}" -d "{\"uuids\":\"$U1,$U3\"}" "$A/json/stations/byuuid"

echo "== lists of categories: every form of the parameters gives the answer of the GET request"
P="order=name&reverse=true&hidebroken=false&offset=1&limit=2"
for f in json xml csv; do
   for c in countries countrycodes languages codecs tags states; do
      same "$f $c: json body, values as text" "/$f/$c?$P" -X POST -H "$JSON" \
         -d '{"order":"name","reverse":"true","hidebroken":"false","offset":"1","limit":"2"}' "$A/$f/$c"
      same "$f $c: json body, booleans and numbers" "/$f/$c?$P" -X POST -H "$JSON" \
         -d '{"order":"name","reverse":true,"hidebroken":false,"offset":1,"limit":2}' "$A/$f/$c"
      same "$f $c: form body" "/$f/$c?$P" -X POST -d "$P" "$A/$f/$c"
      same "$f $c: POST without content type, parameters in the query" "/$f/$c?$P" -X POST "$A/$f/$c?$P"
      same "$f $c: values of the body count before the query" "/$f/$c?limit=1" -X POST -H "$JSON" -d '{"limit":"1"}' "$A/$f/$c?limit=3"
      same "$f $c: values that can not be read count as not sent" "/$f/$c" "$A/$f/$c?hidebroken=abc&reverse=&limit=abc&offset=-1"
      same "$f $c: 1 is no boolean, counts as not sent" "/$f/$c" "$A/$f/$c?hidebroken=1&reverse=True"
      same "$f $c filtered: json body, values as text" "/$f/$c/e?reverse=true&limit=1" -X POST -H "$JSON" \
         -d '{"reverse":"true","limit":"1"}' "$A/$f/$c/e"
   done
done
expect "reverse as text is used" "$(curl -s -X POST -H "$JSON" -d '{"reverse":"true","limit":"1"}' "$A/json/tags" | python3 -c "import json,sys; print(json.load(sys.stdin)[0]['name'])" 2>/dev/null)" "rock"
expect "limit and offset as text are used" "$(curl -s -X POST -H "$JSON" -d '{"limit":"1","offset":"1"}' "$A/json/tags" | python3 -c "import json,sys; print(','.join(x['name'] for x in json.load(sys.stdin)))" 2>/dev/null)" "pop"

echo "== what stays refused"
for c in countries countrycodes languages codecs tags states; do
   expect "$c: another content type" "$(status -X POST -H "Content-Type: text/plain" -d 'limit=1' "$A/json/$c")" "415"
   expect "$c: a json body that is no json" "$(status -X POST -H "$JSON" -d '{"limit":1' "$A/json/$c")" "400"
done

echo "== log"
expect "no panic" "$(grep -c "panicked" "$S/server.log")" "0"

echo
if [ $FAILED -eq 0 ]; then echo "ALL PASSED"; else echo "$FAILED CHECKS FAILED"; fi
exit $FAILED
