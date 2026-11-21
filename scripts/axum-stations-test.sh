#!/bin/bash
# Compares the station list of axum (streamed) with the one of rouille and
# tests the cache layer of axum (TODO.md, packages API and FILES).
#
# WARNING: drops ALL tables of the database "radio" on 127.0.0.1:3306
# (user radiouser / password). Only use it with a throwaway database, see TODO.md.
# Needs: a built debug binary (cargo build), mariadb client, curl, python3.
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
S="$(mktemp -d)"
PORT=18080; PAX=18081; PH=18070
O=http://127.0.0.1:$PORT; A=http://127.0.0.1:$PAX
FAILED=0; PID=""; PIDH=""
q(){ mariadb -h127.0.0.1 -P3306 -uradiouser -ppassword --skip-ssl --default-character-set=utf8mb4 radio -N -B -e "$1" 2>&1; }
cleanup(){ kill $PID $PIDH 2>/dev/null; echo "log and test files: $S"; }
trap cleanup EXIT
ok(){ echo "  PASS: $1"; }
fail(){ echo "  FAIL: $1"; FAILED=$((FAILED+1)); }
expect(){ if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 (expected '$3', got '$2')"; fi; }

# 300 stations with characters that need escaping in the output formats
python3 - "$S/changes.json" <<'P'
import json, sys, uuid
names = ['Plain Radio', 'Quote "Radio"', "It's <b>bold</b> & more", 'Comma, Semicolon; Tab\tRadio', 'Ünïcödé Rädiö 中国之声', 'Line\nBreak']
out = []
for i in range(300):
    out.append({
        "changeuuid": str(uuid.UUID(int=i + 1)), "stationuuid": str(uuid.UUID(int=100000 + i)),
        "name": "%s %03d" % (names[i % len(names)], i), "url": "http://example.com/stream%d?a=1&b=2" % i,
        "homepage": "http://example.com/%d" % i, "favicon": "" if i % 3 else "http://example.com/%d.png" % i,
        "tags": "rock,pop" if i % 2 else "", "country": "Austria", "countrycode": "AT" if i % 2 else "DE",
        "iso_3166_2": "AT-9" if i % 4 == 1 else None, "state": "Wien" if i % 4 == 1 else "",
        "language": "german", "languagecodes": "de", "votes": i % 17,
        "lastchangetime": "2026-01-01 00:00:00", "lastchangetime_iso8601": "2026-01-01T00:00:00Z",
        "geo_lat": 48.2 if i % 5 == 0 else None, "geo_long": 16.3 if i % 5 == 0 else None,
    })
json.dump(out, open(sys.argv[1], "w"))
P
printf 'uuid\n' > "$S/delete.csv"; echo '[]' > "$S/update.json"
python3 "$REPO/scripts/test-helper-server.py" $PH "$S/changes.json" > "$S/helper.log" 2>&1 & PIDH=$!
q "SET FOREIGN_KEY_CHECKS=0; $(q "select concat('DROP VIEW IF EXISTS \`',table_name,'\`;') from information_schema.views where table_schema='radio'") $(q "select concat('DROP TABLE IF EXISTS \`',table_name,'\`;') from information_schema.tables where table_schema='radio' and table_type='BASE TABLE'")"

# start <extra args..>
start(){ ( cd "$S" && exec $REPO/target/debug/radiobrowser-api-rust -f "" -vvv \
   -d "mysql://radiouser:password@127.0.0.1:3306/radio" -p $PORT -t 4 --static-files-dir $REPO/static --log-dir "$S" \
   --replace-tag-file "$REPO/etc/tag-replace.csv" --replace-language-file "$REPO/etc/language-replace.csv" \
   --language-to-code-file "$REPO/etc/language-to-code.csv" --iso-3166-2-list "$REPO/etc/iso_3166_2.csv" \
   --stream-update-list "$S/update.json" --stream-deletion-list "$S/delete.csv" \
   --cleanup-interval 0secs --backup-dir "" "$@" ) >> "$S/server.log" 2>&1 & PID=$!
   for i in $(seq 60); do curl -sf $O/json/stats >/dev/null && curl -sf $A/json/stats >/dev/null && return 0; sleep 1; done
   echo "SERVER DID NOT START"; tail -20 "$S/server.log"; exit 1; }
stop(){ kill $PID; wait $PID 2>/dev/null; PID=""; }

echo "== load stations"
start --mirror-pull-interval 2secs -m http://127.0.0.1:$PH/old
for i in $(seq 60); do [ "$(q 'select count(*) from Station')" = "300" ] && break; sleep 1; done
stop
q "update Station set Codec='MP3', Bitrate=128, LastCheckOK=(StationID % 3 <> 0), UrlCache=concat(Url,'&resolved'), clickcount=StationID % 11, LastCheckTime='2026-01-02 03:04:05', LastCheckOkTime='2026-01-02 03:04:05', LastLocalCheckTime='2026-01-02 03:04:05'"
expect "stations in the database" "$(q 'select count(*) from Station')" "300"

# both <label> <path with query> <curl args..>: same request to rouille and axum, compare body and headers
both(){ local label=$1 path=$2; shift 2
   curl -s -D "$S/h-old" -o "$S/b-old" "$@" "$O$path"; curl -s -D "$S/h-new" -o "$S/b-new" "$@" "$A$path"
   local ho hn
   ho=$(grep -i -E "^(content-type|content-disposition):" "$S/h-old" | tr 'A-Z' 'a-z' | tr -d '\r' | sort | tr '\n' ' ')
   hn=$(grep -i -E "^(content-type|content-disposition):" "$S/h-new" | tr 'A-Z' 'a-z' | tr -d '\r' | sort | tr '\n' ' ')
   local so sn; so=$(head -1 "$S/h-old" | cut -d' ' -f2); sn=$(head -1 "$S/h-new" | cut -d' ' -f2)
   if [ "$so" != "$sn" ]; then fail "$label: status $so (rouille) vs $sn (axum)"
   elif ! cmp -s "$S/b-old" "$S/b-new"; then fail "$label: body differs ($(stat -c %s "$S/b-old") vs $(stat -c %s "$S/b-new") bytes)"
   elif [ "$ho" != "$hn" ]; then fail "$label: headers differ: '$ho' vs '$hn'"
   else ok "$label ($so, $(stat -c %s "$S/b-new") bytes)"; fi; }

echo "== same answers as rouille, without cache"
start
for f in json xml csv m3u pls xspf ttl soundtouch; do
   both "$f default" "/$f/stations"
   both "$f all parameters" "/$f/stations?limit=70&offset=13&order=clickcount&reverse=true&hidebroken=true"
   both "$f empty list" "/$f/stations?limit=0"
   both "$f one station" "/$f/stations?limit=1&order=votes"
done
for o in name url homepage favicon tags country state language votes codec bitrate lastcheckok lastchecktime clicktimestamp clickcount clicktrend changetimestamp unknown; do
   both "order=$o" "/json/stations?order=$o&limit=300"
done
both "invalid values are ignored" "/json/stations?limit=abc&offset=-1&reverse=1&hidebroken=yes"
both "limit above the maximum" "/json/stations?limit=99999999"
both "unknown parameter" "/json/stations?limit=5&foo=bar"
both "POST form" "/json/stations" -X POST -d "limit=7&order=votes&reverse=true"
both "POST form wins over query" "/json/stations?limit=3" -X POST -d "limit=7"
both "POST json with numbers" "/json/stations" -X POST -H "Content-Type: application/json" -d '{"limit":7,"offset":2,"hidebroken":true,"order":"votes"}'
both "POST json with text" "/json/stations" -X POST -H "Content-Type: application/json" -d '{"limit":"7","reverse":"true"}'
both "POST without body" "/xml/stations?limit=4" -X POST
both "unknown format" "/foo/stations"
expect "valid json" "$(curl -s "$A/json/stations?limit=300" | python3 -c "import json,sys; print(len(json.load(sys.stdin)))")" "300"
expect "valid xml" "$(curl -s "$A/xml/stations?limit=300" | python3 -c "import sys,xml.dom.minidom as m; print(len(m.parse(sys.stdin).getElementsByTagName('station')))")" "300"
stop

echo "== cache layer (builtin cache, answers up to 20000 bytes are cached)"
start --cache-type built-in --cache-max-size 20000
hits(){ curl -s $A/metrics | awk '/^[a-z_]*cache_hits /{print $2}'; }
H0=$(hits)
curl -s -D "$S/h1" -o "$S/c1" "$A/m3u/stations?limit=20&offset=5"; sleep 0.5
curl -s -D "$S/h2" -o "$S/c2" "$A/m3u/stations?limit=20&offset=5"
expect "small answer: second request is a hit" "$(( $(hits) - H0 ))" "1"
expect "hit has the same body" "$(cmp -s "$S/c1" "$S/c2" && echo same)" "same"
expect "hit has content type and disposition" "$(grep -i -E "^(content-type|content-disposition):" "$S/h2" | tr 'A-Z' 'a-z' | tr -d '\r' | sort | tr '\n' ' ')" "$(grep -i -E "^(content-type|content-disposition):" "$S/h1" | tr 'A-Z' 'a-z' | tr -d '\r' | sort | tr '\n' ' ')"
curl -s -o "$S/c3" "$A/m3u/stations?offset=5&limit=20"
expect "other order of parameters is a hit too" "$(( $(hits) - H0 ))" "2"
expect "and has the same body" "$(cmp -s "$S/c1" "$S/c3" && echo same)" "same"
curl -s -o /dev/null "$A/m3u/stations?limit=21&offset=5"
expect "other value is not a hit" "$(( $(hits) - H0 ))" "2"
H1=$(hits)
curl -s -o "$S/big1" "$A/json/stations?limit=300"; sleep 0.5; curl -s -o "$S/big2" "$A/json/stations?limit=300"
expect "big answer ($(stat -c %s "$S/big1") bytes) is never a hit" "$(( $(hits) - H1 ))" "0"
expect "big answer is complete both times" "$(cmp -s "$S/big1" "$S/big2" && python3 -c "import json; print(len(json.load(open('$S/big1'))))")" "300"
H2=$(hits)
curl -s -o "$S/p1" -X POST -H "Content-Type: application/json" -d '{"limit":3,"order":"votes"}' "$A/json/stations"; sleep 0.5
curl -s -o "$S/p2" -X POST -H "Content-Type: application/json" -d '{ "order":"votes", "limit":3 }' "$A/json/stations"
expect "POST json with other order of keys is a hit" "$(( $(hits) - H2 ))" "1"
expect "and has the same body" "$(cmp -s "$S/p1" "$S/p2" && echo same)" "same"
H3=$(hits)
curl -s -o "$S/t1" "$A/json/tags?limit=5"; sleep 0.5; curl -s -o "$S/t2" "$A/json/tags?limit=5"
expect "other cached endpoint still works (tags)" "$(( $(hits) - H3 ))$(cmp -s "$S/t1" "$S/t2" && echo same)" "1same"
stop

echo "== errors in log: $(grep -cE " ERROR |panicked" "$S/server.log")"
grep -E " ERROR |panicked" "$S/server.log" | cut -c1-240 | sort | uniq -c | sort -rn | head -5
echo "== result: $FAILED failed"
exit $FAILED
