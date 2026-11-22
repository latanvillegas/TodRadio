#!/bin/bash
# Tests the API: the answers of the web server (axum) are compared with the
# answers of the old web server (rouille), which was removed from the
# software (TODO.md, NOROUILLE). And tests the cache layer and the list
# files (TODO.md, packages API and FILES).
#
# For the comparison a binary of the last version with rouille is needed:
#     git worktree add /tmp/rb-reference 35d2592
#     (cd /tmp/rb-reference && cargo build --offline)
#     export REFERENCE_BIN=/tmp/rb-reference/target/debug/radiobrowser-api-rust
# It is started next to the current binary with the same database. Status,
# body and headers must be the same, apart from the content types, which
# follow the standards now and are checked against a list.
# The reference only starts as long as the database has no newer migrations
# than it knows.
#
# WARNING: drops ALL tables of the database "radio" on 127.0.0.1:3306
# (user radiouser / password). Only use it with a throwaway database, see TODO.md.
# Needs: a built debug binary (cargo build), mariadb client, curl, python3.
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
S="$(mktemp -d)"
PORT=18080; PREF=18180; PH=18070
# O: the reference (rouille), A: the current server
O=http://127.0.0.1:$PREF; A=http://127.0.0.1:$PORT
REF="${REFERENCE_BIN:-}"
if [ ! -x "$REF" ]; then echo "REFERENCE_BIN is not set or no binary, see the top of this script"; exit 2; fi
FAILED=0; PID=""; PIDR=""; PIDH=""
q(){ mariadb -h127.0.0.1 -P3306 -uradiouser -ppassword --skip-ssl --default-character-set=utf8mb4 radio -N -B -e "$1" 2>&1; }
cleanup(){ kill $PID $PIDR $PIDH 2>/dev/null; echo "log and test files: $S"; }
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
# run <binary> <port> <log> <args..>
run(){ local bin=$1 port=$2 log=$3; shift 3
   ( cd "$S" && exec $bin -f "" -vvv \
   -d "mysql://radiouser:password@127.0.0.1:3306/radio" -p $port -t 4 --static-files-dir $REPO/static --log-dir "$S" \
   --replace-tag-file "$REPO/etc/tag-replace.csv" --replace-language-file "$REPO/etc/language-replace.csv" \
   --language-to-code-file "$REPO/etc/language-to-code.csv" --iso-3166-2-list "$REPO/etc/iso_3166_2.csv" \
   --stream-update-list "$S/update.json" --stream-deletion-list "$S/delete.csv" \
   --cleanup-interval 0secs --backup-dir "" "$@" ) >> "$S/$log" 2>&1 & }
ready(){ for i in $(seq 60); do curl -sf $1/json/stats >/dev/null && return 0; sleep 1; done
   echo "SERVER DID NOT START ($1)"; tail -20 "$S/$2"; exit 1; }
# start <args..>: the current server and the reference with the same arguments.
# With REFARGS set the reference gets these arguments instead.
start(){ run $REPO/target/debug/radiobrowser-api-rust $PORT server.log "$@"; PID=$!; ready $A server.log
   if [ -n "${REFARGS+x}" ]; then run $REF $PREF reference.log $REFARGS; else run $REF $PREF reference.log "$@"; fi
   PIDR=$!; ready $O reference.log; }
# only the current server
start_new(){ run $REPO/target/debug/radiobrowser-api-rust $PORT server.log "$@"; PID=$!; ready $A server.log; }
stop(){ kill $PID $PIDR 2>/dev/null; wait $PID $PIDR 2>/dev/null; PID=""; PIDR=""; }

echo "== load stations"
start_new --mirror-pull-interval 2secs -m http://127.0.0.1:$PH/old
for i in $(seq 60); do [ "$(q 'select count(*) from Station')" = "300" ] && break; sleep 1; done
stop
q "update Station set Codec='MP3', Bitrate=128, LastCheckOK=(StationID % 3 <> 0), UrlCache=concat(Url,'&resolved'), clickcount=StationID % 11, LastCheckTime='2026-01-02 03:04:05', LastCheckOkTime='2026-01-02 03:04:05', LastLocalCheckTime='2026-01-02 03:04:05'"
expect "stations in the database" "$(q 'select count(*) from Station')" "300"

# headers that must be the same on both servers
HDRS="content-disposition|cache-control|expires|pragma"
# content type of an answer with status 200, by the format in the path
ctype(){ case "$(echo "$1" | cut -d/ -f2 | cut -d'?' -f1)" in
   json|soundtouch) echo "application/json";; xml) echo "text/xml; charset=utf-8";; csv) echo "text/csv; charset=utf-8";;
   m3u) echo "audio/mpegurl";; pls) echo "audio/x-scpls";; xspf) echo "application/xspf+xml";; ttl) echo "text/turtle; charset=utf-8";;
   "") echo "text/html; charset=utf-8";; health|ping) echo "text/plain; charset=utf-8";; *) echo "";; esac; }
# both <label> <path with query> <curl args..>: same request to the reference and the server, compare body and headers
both(){ local label=$1 path=$2; shift 2
   curl -s -D "$S/h-old" -o "$S/b-old" "$@" "$O$path"; curl -s -D "$S/h-new" -o "$S/b-new" "$@" "$A$path"
   local ho hn
   ho=$(grep -i -E "^($HDRS):" "$S/h-old" | tr 'A-Z' 'a-z' | tr -d '\r' | sort | tr '\n' ' ')
   hn=$(grep -i -E "^($HDRS):" "$S/h-new" | tr 'A-Z' 'a-z' | tr -d '\r' | sort | tr '\n' ' ')
   local so sn; so=$(head -1 "$S/h-old" | cut -d' ' -f2); sn=$(head -1 "$S/h-new" | cut -d' ' -f2)
   if [ "$so" != "$sn" ]; then fail "$label: status $so (rouille) vs $sn (axum)"
   elif ! cmp -s "$S/b-old" "$S/b-new"; then fail "$label: body differs ($(stat -c %s "$S/b-old") vs $(stat -c %s "$S/b-new") bytes)"
   elif [ "$ho" != "$hn" ]; then fail "$label: headers differ: '$ho' vs '$hn'"
   elif [ "$sn" = "200" ] && [ -s "$S/b-new" ] && [ -n "$(ctype "$path")" ] && [ "$(grep -i "^content-type:" "$S/h-new" | cut -d' ' -f2- | tr -d '\r')" != "$(ctype "$path")" ]; then
      fail "$label: content type '$(grep -i "^content-type:" "$S/h-new" | cut -d' ' -f2- | tr -d '\r')', expected '$(ctype "$path")'"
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
echo "== other station lists, same answers as rouille"
U0=$(python3 -c "import uuid; print(uuid.UUID(int=100000))"); U7=$(python3 -c "import uuid; print(uuid.UUID(int=100007))")
for c in topvote topclick lastclick lastchange; do
   both "$c" "/json/stations/$c"
   both "$c with parameters" "/json/stations/$c?limit=12&offset=3&hidebroken=true"
   both "$c with rows in the path" "/xml/stations/$c/9"
   both "$c rows in the path win over limit" "/json/stations/$c/9?limit=3&offset=2"
   both "$c rows that are no number" "/json/stations/$c/abc"
done
# broken is in random order: compare the number of stations
expect "broken (random order): same number" "$(curl -s "$A/json/stations/broken" | python3 -c "import json,sys; print(len(json.load(sys.stdin)))")" "$(curl -s "$O/json/stations/broken" | python3 -c "import json,sys; print(len(json.load(sys.stdin)))")"
expect "broken with rows: same number" "$(curl -s "$A/json/stations/broken/5" | python3 -c "import json,sys; print(len(json.load(sys.stdin)))")" "5"
for c in byname bynameexact bycodec bycodecexact bycountry bycountryexact bycountrycodeexact bystate bystateexact bytag bytagexact bylanguage bylanguageexact; do
   for s in "radio" "PLAIN%20RADIO%20000" "mp3" "Austria" "aust" "AT" "at" "Wien" "wie" "rock" "ro" "german" "germ" "nothing-like-this"; do
      both "$c/$s" "/json/stations/$c/$s?limit=40"
   done
done
both "byname with special characters" "/json/stations/byname/%C3%9Cn%C3%AFc%C3%B6d%C3%A9"
both "byname with quote" "/xml/stations/byname/Quote%20%22Radio%22"
both "byname with percent and underscore" "/json/stations/byname/%25_"
both "byname with all parameters" "/csv/stations/byname/radio?order=votes&reverse=true&hidebroken=true&offset=5&limit=17"
both "bytag as m3u" "/m3u/stations/bytag/rock?limit=15"
both "bycountrycodeexact as pls" "/pls/stations/bycountrycodeexact/de?limit=15"
both "byuuid in the path" "/json/stations/byuuid/$U0"
both "byuuid in the path, upper case" "/json/stations/byuuid/$(echo $U0 | tr a-f A-F)"
both "byuuid in the path, unknown" "/json/stations/byuuid/00000000-0000-0000-0000-000000000000"
both "byuuid parameter, list" "/json/stations/byuuid?uuids=$U0,$U7,%20,unknown"
both "byuuid parameter, upper case" "/json/stations/byuuid?uuids=$(echo $U7 | tr a-f A-F)"
both "byuuid parameter missing" "/json/stations/byuuid"
both "byuuid POST json list" "/json/stations/byuuid" -X POST -H "Content-Type: application/json" -d "{\"uuids\":[\"$U0\",\" $U7 \",\"\",5]}"
both "byuuid POST form" "/xml/stations/byuuid" -X POST -d "uuids=$U0,$U7"
both "byurl" "/json/stations/byurl?url=http%3A%2F%2Fexample.com%2Fstream5%3Fa%3D1%26b%3D2"
both "byurl unknown" "/json/stations/byurl?url=http://nothing"
both "byurl missing" "/json/stations/byurl"
both "byserveruuid" "/json/stations/byserveruuid?uuids=$U0"
both "search without parameters" "/json/stations/search"
both "search name" "/json/stations/search?name=radio&limit=30"
both "search name exact" "/json/stations/search?name=plain%20radio%20000&nameExact=true"
both "search country" "/json/stations/search?country=aust&limit=30"
both "search country exact" "/json/stations/search?country=Austria&countryExact=true&limit=30"
both "search countrycode" "/json/stations/search?countrycode=at&limit=30"
both "search state" "/json/stations/search?state=wie&limit=30"
both "search state exact" "/json/stations/search?state=Wien&stateExact=true&limit=30"
both "search language" "/json/stations/search?language=germ&limit=30"
both "search language exact" "/json/stations/search?language=german&languageExact=true&limit=30"
both "search tag" "/json/stations/search?tag=ro&limit=30"
both "search tag exact" "/json/stations/search?tag=rock&tagExact=true&limit=30"
both "search tagList" "/json/stations/search?tagList=rock,pop&limit=30"
both "search tagList exact" "/json/stations/search?tagList=rock,%20pop,&tagExact=true&limit=30"
both "search codec" "/json/stations/search?codec=mp3&limit=30"
both "search bitrate" "/json/stations/search?bitrateMin=100&bitrateMax=200&limit=30"
both "search bitrate nothing" "/json/stations/search?bitrateMin=500&limit=30"
both "search has_geo_info true" "/json/stations/search?has_geo_info=true&limit=30"
both "search has_geo_info false" "/json/stations/search?has_geo_info=false&limit=30"
both "search has_extended_info" "/json/stations/search?has_extended_info=false&limit=30"
both "search is_https true" "/json/stations/search?is_https=true&limit=30"
both "search is_https false" "/json/stations/search?is_https=false&limit=30"
both "search geo distance" "/json/stations/search?geo_lat=48.2&geo_long=16.3&geo_distance=1000&limit=30"
both "search geo without distance" "/json/stations/search?geo_lat=48.0&geo_long=16.0&limit=30&order=votes"
both "search geo invalid" "/json/stations/search?geo_lat=abc&geo_long=999&geo_distance=x&limit=30"
both "search many parameters" "/xml/stations/search?name=radio&countrycode=AT&tag=rock&hidebroken=true&order=votes&reverse=true&offset=2&limit=11"
both "search POST json" "/json/stations/search" -X POST -H "Content-Type: application/json" -d '{"name":"radio","tagList":["rock"," pop "],"hidebroken":true,"limit":9,"bitrateMin":"100","has_geo_info":true}'
both "search POST form" "/csv/stations/search" -X POST -d "name=radio&nameExact=false&limit=9&order=clickcount"
both "search as every format" "/ttl/stations/search?name=plain&limit=5"
both "wrong boolean is an error (search)" "/json/stations/search?has_geo_info=yes"
both "wrong boolean is an error (any station list)" "/json/stations/topvote?is_https=1"
both "wrong boolean is an error (all stations)" "/json/stations?has_extended_info=x"
both "unknown list" "/json/stations/nothing"
both "unknown list with search" "/json/stations/nothing/x"
both "unknown format of a list" "/foo/stations/topvote"
# a slash at the end is an empty part of the path
for u in /json/stations/ /json/stations/topvote/ /json/stations/topvote/5/ /json/stations/byname/ /json/stations/bycountry/austria/ \
         /json/stations/search/ /json/stations/byuuid/ /json/stations/changed/ /json/tags/ /json/tags/rock/ /json/countries/ \
         /json/states/Austria/ /json/checks/ /json/clicks/ /json/url/ /json/vote/ /json/config/ /json/stats/ /json/ /xml/stations/lastchange/ ; do
   both "slash at the end: $u" "$u"
done
both "servers (DNS lookup)" "/json/servers"
both "servers, xml" "/xml/servers"

echo "== all other endpoints, same answers as rouille"
q "insert into StationCheckHistory(StationUuid,CheckUuid,Source,Codec,Bitrate,Hls,CheckOK,CheckTime,InsertTime,UrlCache) select StationUuid, uuid(), 'test', 'MP3', 128, 0, 1, '2026-01-02 03:04:05', '2026-01-02 03:04:05', Url from Station limit 20" >/dev/null
expect "checks in the database" "$(q 'select count(*) from StationCheckHistory')" "20"
# more rows for the lists that are streamed: checks of a second source with
# metadata, older checks, clicks, and changes that are old enough to be offered
q "insert into StationCheckHistory(StationUuid,CheckUuid,Source,Codec,Bitrate,Hls,CheckOK,CheckTime,InsertTime,UrlCache,Name,Description,Tags,CountryCode,Homepage,Favicon,MetainfoOverridesDatabase,Public,ServerSoftware,Sampling,LanguageCodes,TimingMs,SslError,CountrySubdivisionCode,GeoLat,GeoLong) select StationUuid, uuid(), 'other \"source\" <x> & co', 'AAC', 64, 1, 0, UTC_TIMESTAMP() - INTERVAL 2 HOUR, UTC_TIMESTAMP() - INTERVAL 2 HOUR, Url, concat('Name; \"', Name, '\"'), 'Line 1, with comma', 'a,b', 'AT', 'http://example.com/', '', 1, 1, 'Icecast 2.4', 44100, 'de,en', 123, 1, 'AT-9', 48.2, 16.3 from Station limit 40" >/dev/null
q "insert into StationCheckHistory(StationUuid,CheckUuid,Source,Codec,Bitrate,Hls,CheckOK,CheckTime,InsertTime,UrlCache) select StationUuid, uuid(), 'test', 'MP3', 128, 0, 1, UTC_TIMESTAMP() - INTERVAL 5 MINUTE, UTC_TIMESTAMP() - INTERVAL 5 MINUTE, Url from Station limit 10" >/dev/null
q "insert into StationClick(StationUuid,ClickUuid,IP,ClickTimestamp,InsertTime) select StationUuid, uuid(), '10.0.0.1', '2026-01-02 03:04:05', '2026-01-02 03:04:05' from Station limit 50" >/dev/null
q "insert into StationClick(StationUuid,ClickUuid,IP,ClickTimestamp,InsertTime) select StationUuid, uuid(), '10.0.0.2', UTC_TIMESTAMP() - INTERVAL 5 MINUTE, UTC_TIMESTAMP() - INTERVAL 5 MINUTE from Station limit 15" >/dev/null
q "update StationHistory set Creation='2026-01-02 03:04:05'" >/dev/null
expect "checks, clicks and changes in the database" "$(q 'select concat_ws(" ", (select count(*) from StationCheckHistory), (select count(*) from StationClick), (select count(*) from StationHistory))')" "70 65 300"
C1=$(q "select CheckUuid from StationCheckHistory order by CheckID limit 1 offset 4"); H1=$(q "select ChangeUuid from StationHistory order by StationChangeID limit 1 offset 4")
C2=$(q "select CheckUuid from StationCheckHistory order by CheckID limit 1 offset 30"); K1=$(q "select ClickUuid from StationClick order by ClickID limit 1 offset 7")
UNKNOWN=00000000-0000-0000-0000-000000000000
both "health" "/health"
both "ping" "/ping"
both "docs page" "/" -H "X-Forwarded-Host: api.example.org"
both "favicon" "/favicon.ico"
both "robots.txt" "/robots.txt"
both "main.css" "/main.css"
both "unknown file" "/nothing.txt"
for f in json xml csv; do
   both "$f checks" "/$f/checks"
   both "$f checks with limit" "/$f/checks?limit=5"
   both "$f checks after a check" "/$f/checks?lastcheckuuid=$C1"
   both "$f checks of a station" "/$f/checks/$U0"
   both "$f changes" "/$f/stations/changed?limit=10"
   both "$f changes after a change" "/$f/stations/changed?lastchangeuuid=$H1&limit=10"
   both "$f changes of a station" "/$f/stations/changed/$U0"
   both "$f clicks" "/$f/clicks"
   both "$f clicks with limit" "/$f/clicks?limit=7"
   both "$f clicks after a click" "/$f/clicks?lastclickuuid=$K1"
   both "$f clicks after a click, with limit" "/$f/clicks?lastclickuuid=$K1&limit=3"
   both "$f clicks of the last hour" "/$f/clicks?seconds=3600"
   both "$f clicks of a station" "/$f/clicks/$U0"
   both "$f clicks of a station, last hour" "/$f/clicks/$U0?seconds=3600"
   both "$f clicks of an unknown station (empty)" "/$f/clicks/$UNKNOWN"
   both "$f clicks after an unknown click" "/$f/clicks?lastclickuuid=$UNKNOWN&limit=4"
   both "$f checks of the last hour" "/$f/checks?seconds=3600"
   both "$f checks after a check of the second source" "/$f/checks?lastcheckuuid=$C2&limit=20"
   both "$f checks of a station after a check" "/$f/checks/$U0?lastcheckuuid=$C1"
   both "$f checks of a station, last hour" "/$f/checks/$U0?seconds=3600&limit=1"
   both "$f checks of an unknown station (empty)" "/$f/checks/$UNKNOWN"
   both "$f checks with limit 0 (empty)" "/$f/checks?limit=0"
   both "$f all changes" "/$f/stations/changed?limit=100000"
   both "$f changes of a station after a change" "/$f/stations/changed/$U0?lastchangeuuid=$H1"
   both "$f changes of an unknown station (empty)" "/$f/stations/changed/$UNKNOWN"
   both "$f changes after an unknown change" "/$f/stations/changed?lastchangeuuid=$UNKNOWN&limit=4"
   both "$f changes by POST form" "/$f/stations/changed" -X POST -d "limit=6&lastchangeuuid=$H1"
   both "$f clicks by POST json" "/$f/clicks" -X POST -H "Content-Type: application/json" -d "{\"limit\":6,\"lastclickuuid\":\"$K1\"}"
   both "$f checks by POST, body wins over query" "/$f/checks?limit=2" -X POST -d "limit=6"
   both "$f checks of a station, uuid in upper case" "/$f/checks/$(echo $U0 | tr a-f A-F)"
   both "$f checksteps" "/$f/checksteps?uuids=$U0"
   both "$f streamingservers" "/$f/streamingservers"
done
both "checks by POST" "/json/checks" -X POST -H "Content-Type: application/json" -d '{"limit":3}'
both "changes in an unknown format" "/m3u/stations/changed"
both "checks in an unknown format" "/pls/checks"
both "clicks in an unknown format" "/foo/clicks/$U0"
# rouille ignored a body it could not read and answered 200
expect "POST with an unknown content type is not supported" "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: text/plain" -d "limit=3" "$A/json/checks")" "415"
both "clicks by PUT" "/json/clicks" -X PUT
both "streamingservers byserveruuid" "/json/streamingservers/byserveruuid?uuids=$U0"
both "streamingservers bystationuuid" "/json/streamingservers/bystationuuid?uuids=$U0"
for f in json xml m3u pls soundtouch csv; do
   both "$f url (click)" "/$f/url/$U0"
done
both "url of an unknown station" "/json/url/00000000-0000-0000-0000-000000000000"
both "clicks after the clicks" "/json/clicks?limit=1"
expect "clicks were counted" "$([ "$(q 'select count(*) from StationClick')" -ge 1 ] && echo yes)" "yes"
both "add without name" "/json/add" -X POST -d "url=http://example.com/new"
both "add with a known url" "/xml/add" -X POST -d "name=Dup&url=http://example.com/stream5?a=1%26b=2&countrycode=AT"
RA=$(curl -s -X POST "$A/json/add" -H "Content-Type: application/json" -d '{"name":"Added By Axum","url":"http://example.com/added-by-axum","countrycode":"at","tags":"Rock,POP","iso_3166_2":"at-9"}')
expect "add by axum" "$(echo "$RA" | python3 -c "import json,sys; d=json.load(sys.stdin); print(d['ok'], d['message'])")" "True added station successfully"
expect "added station is normalized" "$(q "select concat_ws('|',Name,CountryCode,CountrySubdivisionCode,Tags) from Station where Url='http://example.com/added-by-axum'")" "Added By Axum|AT|AT-9|pop,rock"
q "delete from Station where Url='http://example.com/added-by-axum'" >/dev/null
both "unknown endpoint" "/json/nothing"
both "unknown endpoint, 4 parts" "/json/nothing/x"
both "unknown endpoint, 5 parts" "/json/nothing/x/y"
both "PUT is not found" "/json/stats" -X PUT
both "DELETE is not found" "/json/checks" -X DELETE
opt(){ curl -s -D - -o /dev/null -X OPTIONS "$1/json/stations" | grep -i -E "^(HTTP|access-control-allow-(origin|headers|methods):)" | sed 's|HTTP/1.[01] ||' | tr 'A-Z' 'a-z' | tr -d '\r' | sort | tr '\n' ' '; }
expect "OPTIONS: status and headers" "$(opt $A)" "$(opt $O)"
expect "cross origin requests are allowed" "$(curl -s -D - -o /dev/null "$A/json/checks" | grep -i "^access-control-allow-origin:" | tr -d '\r' | cut -d' ' -f2)" "*"
expect "old form /v2/ is gone" "$(curl -s -o /dev/null -w "%{http_code}" "$A/v2/json/url/$U0")" "404"
expect "multipart is not supported" "$(curl -s -o /dev/null -w "%{http_code}" -X POST -F "limit=3" "$A/json/checks")" "415"
echo "== lists of countries, languages, tags, .., stats, config and vote"
sleep 3
for f in json xml csv; do
   for c in countries countrycodes languages codecs tags states; do
      both "$f $c" "/$f/$c"
      both "$f $c with parameters" "/$f/$c?order=name&reverse=true&hidebroken=true&offset=1&limit=3"
      both "$f $c filtered" "/$f/$c/a"
      both "$f $c by POST" "/$f/$c" -X POST -d "limit=2&order=name"
   done
   both "$f states of a country" "/$f/states/Austria/w"
   both "$f stats" "/$f/stats"
   both "$f config" "/$f/config"
done
# a second vote of the same address is rejected, so the first votes go to different stations
U8=$(python3 -c "import uuid; print(uuid.UUID(int=100008))"); U9=$(python3 -c "import uuid; print(uuid.UUID(int=100009))")
expect "first vote" "$(curl -s "$A/json/vote/$U9")" "$(curl -s "$O/json/vote/$U8")"
curl -s -o /dev/null "$O/json/vote/$U0"
both "vote again" "/json/vote/$U0"
both "vote again, xml" "/xml/vote/$U0"
both "vote for an unknown station" "/json/vote/00000000-0000-0000-0000-000000000000"
# The voter is the address in X-Forwarded-For on both servers. Behind a proxy
# all connections come from one address, which must not be the voter.
U10=$(python3 -c "import uuid; print(uuid.UUID(int=100010))")
V10=$(q "select Votes from Station where StationUuid='$U10'")
voted(){ curl -s -H "X-Forwarded-For: $2" "$1/json/vote/$U10" | python3 -c "import json,sys; print(json.load(sys.stdin)['ok'])"; }
expect "vote on axum, first forwarded address" "$(voted $A 1.1.1.1)" "True"
expect "vote on axum, second forwarded address" "$(voted $A 1.1.1.2)" "True"
expect "vote on axum, second address again is rejected" "$(voted $A 1.1.1.2)" "False"
expect "vote on rouille, address that voted on axum is rejected" "$(voted $O 1.1.1.1)" "False"
expect "vote on rouille, third forwarded address" "$(voted $O 1.1.1.3)" "True"
expect "vote on axum, address that voted on rouille is rejected" "$(voted $A 1.1.1.3)" "False"
expect "three votes were counted" "$(( $(q "select Votes from Station where StationUuid='$U10'") - V10 ))" "3"
expect "metrics" "$(curl -s -o /dev/null -w "%{http_code}" "$A/metrics")" "$(curl -s -o /dev/null -w "%{http_code}" "$O/metrics")"
stop
start -B 9.9.9.9 -M "go away"
both "blacklisted address" "/json/stations" -H "X-Forwarded-For: 9.9.9.9"
both "blacklisted address, other endpoint" "/json/checks" -H "X-Forwarded-For: 9.9.9.9"
both "blacklisted address, own endpoint of axum" "/json/tags" -H "X-Forwarded-For: 9.9.9.9"
both "other address" "/json/checks?limit=2" -H "X-Forwarded-For: 9.9.9.8"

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

echo "== list files (json and xml, written every 5 seconds)"
# answers from files have an own cache-control, rouille has none
HDRS="content-disposition"
# the reference must not write files into the same directory
REFARGS="--cache-type built-in" start --list-files-dir "$S/lists" --list-files-interval 5secs --list-files-formats json,xml --cache-type built-in
for i in $(seq 20); do [ "$(ls "$S/lists" 2>/dev/null | grep -c -v tmp)" -ge 8 ] && break; sleep 1; done
expect "8 files: 2 formats, 2 variants, each plain and gzip" "$(ls "$S/lists" | grep -c -v tmp)" "8"
fhits(){ curl -s $A/metrics | awk '/^[a-z_]*list_file_hits /{print $2}'; }
hdr(){ grep -i "^$1:" "$2" | head -1 | cut -d' ' -f2- | tr -d '\r'; }
F0=$(fhits)
for f in json xml; do
   both "$f complete list" "/$f/stations?limit=100000"
   both "$f complete list, only working" "/$f/stations?limit=100000&hidebroken=true"
done
both "limit exactly the number of stations" "/json/stations?limit=300"
both "complete list by POST" "/json/stations" -X POST -H "Content-Type: application/json" -d '{"limit":5000}'
expect "these 6 answers came from files" "$(( $(fhits) - F0 ))" "6"
F1=$(fhits)
both "limit cuts the list: database" "/json/stations?limit=299"
both "other order: database" "/json/stations?limit=100000&order=votes"
both "reverse: database" "/json/stations?limit=100000&reverse=true"
both "offset: database" "/json/stations?limit=100000&offset=1"
both "format without files: database" "/csv/stations?limit=100000"
expect "these 5 answers did not come from files" "$(( $(fhits) - F1 ))" "0"
both "default limit (1000) covers all 300 stations" "/json/stations"
expect "so it came from a file" "$(( $(fhits) - F1 ))" "1"
curl -s -D "$S/f1" -o "$S/fb1" "$A/json/stations?limit=100000"
ETAG=$(hdr etag "$S/f1")
expect "file answer has an etag" "$([ -n "$ETAG" ] && echo yes)" "yes"
expect "file answer has last-modified" "$([ -n "$(hdr last-modified "$S/f1")" ] && echo yes)" "yes"
expect "file answer has cache-control" "$(hdr cache-control "$S/f1" | grep -c "public, max-age=")" "1"
expect "file answer has its length" "$(hdr content-length "$S/f1")" "$(stat -c %s "$S/fb1")"
expect "database answer has no etag" "$(curl -s -D - -o /dev/null "$A/json/stations?limit=299" | grep -ci "^etag:")" "0"
expect "known etag: 304 without body" "$(curl -s -o /dev/null -w "%{http_code} %{size_download}" -H "If-None-Match: $ETAG" "$A/json/stations?limit=100000")" "304 0"
curl -s -D "$S/f3" -o "$S/fb3" -H 'If-None-Match: "other"' "$A/json/stations?limit=100000"
expect "other etag: 200 with body" "$(head -1 "$S/f3" | cut -d' ' -f2) $(cmp -s "$S/fb1" "$S/fb3" && echo same)" "200 same"
curl -s -D "$S/f4" -o "$S/fb4" -H "Accept-Encoding: gzip" "$A/json/stations?limit=100000"
expect "gzip accepted: compressed answer" "$(hdr content-encoding "$S/f4")" "gzip"
expect "compressed answer is smaller" "$([ "$(stat -c %s "$S/fb4")" -lt "$(stat -c %s "$S/fb1")" ] && echo yes)" "yes"
expect "unpacked it is the same" "$(gunzip -c "$S/fb4" | cmp -s - "$S/fb1" && echo same)" "same"
expect "same etag for plain and compressed" "$(hdr etag "$S/f4")" "$ETAG"
curl -s -o /dev/null "$A/json/stations?limit=100000"; curl -s -D "$S/f5" -o /dev/null "$A/json/stations?limit=100000"
expect "file answers are not taken from the cache (etag still there)" "$(hdr etag "$S/f5")" "$ETAG"
q "update Station set Name='Changed Name For File Test' where StationUuid='$(python3 -c "import uuid; print(uuid.UUID(int=100000))")'"
for i in $(seq 20); do curl -s -D "$S/f6" -o "$S/fb6" "$A/json/stations?limit=100000"; [ "$(hdr etag "$S/f6")" != "$ETAG" ] && break; sleep 1; done
expect "after a change the next file has another etag" "$([ "$(hdr etag "$S/f6")" != "$ETAG" ] && echo yes)" "yes"
expect "and the new content" "$(grep -c "Changed Name For File Test" "$S/fb6")" "1"
# the unknown parameter gives rouille a new cache key, so it asks the database
both "new file is what the database answers" "/json/stations?limit=100000&fresh=1"
sleep 12
expect "old files are removed (at most 2 generations)" "$([ "$(ls "$S/lists" | grep -c -v tmp)" -le 16 ] && echo yes)" "yes"
expect "no unfinished files are left" "$(ls "$S/lists" | grep -c tmp)" "0"
stop
start --list-files-dir "$S/lists" --list-files-interval 5secs --list-files-formats json
for i in $(seq 20); do [ "$(ls "$S/lists" | grep -c -v tmp)" -ge 4 ] && break; sleep 1; done
expect "files of an earlier run are removed at start" "$(ls "$S/lists" | grep -c xml)" "0"
stop

echo "== errors in log: $(grep -cE " ERROR |panicked" "$S/server.log")"
grep -E " ERROR |panicked" "$S/server.log" | cut -c1-240 | sort | uniq -c | sort -rn | head -5
echo "== result: $FAILED failed"
exit $FAILED
