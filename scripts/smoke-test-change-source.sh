#!/bin/bash
# End to end smoke test for change sources, static list and derived change uuids.
#
# WARNING: drops ALL tables of the database "radio" on 127.0.0.1:3306
# (user radiouser / password). Only use it with a throwaway database, see TODO.md.
# Needs: a built debug binary (cargo build), mariadb client, curl, python3.
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
S="$(mktemp -d)"
PORT=18080
q(){ mariadb -h127.0.0.1 -P3306 -uradiouser -ppassword --skip-ssl radio -N -B -e "$1" 2>&1; }
PID=""
cleanup(){ [ -n "$PID" ] && kill $PID 2>/dev/null; echo "log and test files: $S"; }
trap cleanup EXIT
printf 'from;to\n"80'"'"'s";"80s"\n' > "$S/tag-replace.csv"
printf 'from;to\n' > "$S/language-replace.csv"
printf 'from;to\n' > "$S/state-replace.csv"
printf 'from;to\n"german";"de"\n' > "$S/language-to-code.csv"
printf 'from;to\n"AT-9";"Wien"\n' > "$S/iso.csv"; printf 'uuid\n' > "$S/delete.csv"; echo '[]' > "$S/update.json"
start(){ ( cd "$S" && exec $REPO/target/debug/radiobrowser-api-rust -f "" -vvv \
   -d "mysql://radiouser:password@127.0.0.1:3306/radio" -p $PORT --static-files-dir $REPO/static --log-dir "$S" \
   --replace-tag-file "$S/tag-replace.csv" --replace-language-file "$S/language-replace.csv" --replace-state-file "$S/state-replace.csv" \
   --language-to-code-file "$S/language-to-code.csv" --iso-3166-2-list "$S/iso.csv" \
   --stream-update-list "$S/update.json" --stream-deletion-list "$S/delete.csv" \
   --cleanup-interval 12secs --refresh-config-interval 6secs --backup-dir "" ) >> "$S/server.log" 2>&1 & PID=$!
   for i in $(seq 60); do curl -sf http://127.0.0.1:$PORT/json/stats >/dev/null && return 0; sleep 1; done; echo "SERVER DID NOT START"; tail -20 "$S/server.log"; exit 1; }
: > "$S/server.log"
# start from an empty database
q "SET FOREIGN_KEY_CHECKS=0; $(q "select concat('DROP VIEW IF EXISTS \`',table_name,'\`;') from information_schema.views where table_schema='radio'") $(q "select concat('DROP TABLE IF EXISTS \`',table_name,'\`;') from information_schema.tables where table_schema='radio' and table_type='BASE TABLE'")"
echo "tables after reset: $(q "select count(*) from information_schema.tables where table_schema='radio'")"
start
echo "== migrations"; q "select name from __migrations where name like '2026%'"; q "show columns from StationHistory like 'Source'"
echo "== config hash"; curl -s http://127.0.0.1:$PORT/json/config | python3 -c "import json,sys; print(json.load(sys.stdin).get('replace_tables_hash'))"
echo "== add station"; R=$(curl -s -X POST http://127.0.0.1:$PORT/json/add -d "name=Smoke Radio" -d "url=http://example.com/stream.mp3" -d "homepage=http://example.com/" -d "countrycode=at" -d "state=somewhere" -d "iso_3166_2=at-9" -d "tags=Rock,80's" -d "language=german" -d "languagecodes=EN"); echo "$R"
U=$(echo "$R" | python3 -c "import json,sys; print(json.load(sys.stdin)['uuid'])")
hist(){ q "select Source, ChangeUuid, Name, Tags, Language, IFNULL(LanguageCodes,'NULL'), CountryCode, IFNULL(CountrySubdivisionCode,'NULL'), SubCountry from StationHistory where StationUuid='$U' order by StationChangeID"; }
echo "== history after add (must be normalized at once: tags 80s,rock / de,en / AT / AT-9 / Wien)"; hist
curl -s "http://127.0.0.1:$PORT/json/stations/byuuid/$U" | python3 -c "import json,sys; [print(x['tags'],x['language'],x['languagecodes'],x['countrycode'],x['iso_3166_2'],x['state']) for x in json.load(sys.stdin)]"
sleep 16
echo "== entries after a cleanup run: $(q "select count(*) from StationHistory where StationUuid='$U'") (must be 1)"
echo "== static list entry (name change, tag that the replace table rewrites, lowercase codes)"
cat > "$S/update.json" <<J
[{"stationuuid":"$U","name":"Smoke Radio Corrected","url":"http://example.com/stream.mp3","homepage":"http://example.com/","favicon":"","tags":"80's,rock","countrycode":"at","iso_3166_2":"at-9","languagecodes":"de,en","geo_lat":null,"geo_long":null}]
J
sleep 32
echo "== history after static list was applied"; hist
N1=$(q "select count(*) from StationHistory where StationUuid='$U'")
sleep 26
N2=$(q "select count(*) from StationHistory where StationUuid='$U'")
echo "== entries after more cleanup runs: $N1 -> $N2 (must be equal)"
echo "== api output"; curl -s "http://127.0.0.1:$PORT/json/stations/changed/$U" | python3 -c "import json,sys; [print(x['source'],x['changeuuid'],x['name'],x['tags'],x['lastchangetime']) for x in json.load(sys.stdin)]"
curl -s "http://127.0.0.1:$PORT/xml/stations/changed/$U" | grep -o 'source="[^"]*"'
curl -s "http://127.0.0.1:$PORT/csv/stations/changed/$U" | head -1
echo "== owner sets stream headers: static entry must be skipped with a warning"
q "update Station set ExtendedInfo=1 where StationUuid='$U'"
sed -i 's/Smoke Radio Corrected/Static Name Again/' "$S/update.json"
sleep 30
hist | tail -1; echo "warnings: $(grep -c 'is in the static update list' "$S/server.log")"; grep "is in the static update list" "$S/server.log" | head -1 | cut -c1-330
echo "== owner removes headers: static entry applies again"
q "update Station set ExtendedInfo=0 where StationUuid='$U'"; sleep 16; hist | tail -1
echo "== rename of old source values by migration"
kill $PID; wait $PID 2>/dev/null; PID=""
q "delete from __migrations where name='20261121_200001_Rename_StationHistory_Source_Values'"
q "update StationHistory set Source='INITIAL' where Source='new'"
q "insert into StationHistory(Name,Url,Homepage,Favicon,Tags,Votes,StationUuid,ChangeUuid,Source,Creation) values('x','http://x','','','',0,'$U',uuid(),'AUTO',now()),('y','http://y','','','',0,'$U',uuid(),'PULL',now())"
echo "before:"; q "select Source,count(*) from StationHistory group by Source order by Source"
start
echo "after:"; q "select Source,count(*) from StationHistory group by Source order by Source"
echo "== errors in log"; grep -ciE " ERROR |panicked" "$S/server.log"; grep -iE " ERROR |panicked" "$S/server.log" | head -5 | cut -c1-300
