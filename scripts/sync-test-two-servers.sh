#!/bin/bash
# End to end test with two servers that pull from each other and both check
# the same (fake) streams. Covers TODO.md CS-2, CS-3 and NORM-1.
#
# WARNING: drops ALL tables of the database "radio" on 127.0.0.1:3306 (server A)
# and 127.0.0.1:3307 (server B), user radiouser / password.
# Only use it with throwaway databases, see TODO.md.
# Needs: a built debug binary (cargo build), mariadb client, curl, python3.
# No internet access needed, the streams are served by test-helper-server.py.
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
S="$(mktemp -d)"
PA=18080; PB=18090; PH=18070
H="http://127.0.0.1:$PH"
FAILED=0
PIDA=""; PIDB=""; PIDH=""
qa(){ mariadb -h127.0.0.1 -P3306 -uradiouser -ppassword --skip-ssl radio -N -B -e "$1" 2>&1; }
qb(){ mariadb -h127.0.0.1 -P3307 -uradiouser -ppassword --skip-ssl radio -N -B -e "$1" 2>&1; }
cleanup(){ kill $PIDA $PIDB $PIDH 2>/dev/null; echo "log and test files: $S"; }
trap cleanup EXIT
ok(){ echo "  PASS: $1"; }
fail(){ echo "  FAIL: $1"; FAILED=$((FAILED+1)); }
expect(){ if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 (expected '$3', got '$2')"; fi; }

printf 'from;to\n"80'"'"'s";"80s"\n' > "$S/tag-replace.csv"
printf 'from;to\n' > "$S/language-replace.csv"
printf 'from;to\n"bayern";"Bavaria"\n' > "$S/state-replace.csv"
printf 'from;to\n"german";"de"\n' > "$S/language-to-code.csv"
printf 'from;to\n"AT-9";"Wien"\n' > "$S/iso.csv"; printf 'uuid\n' > "$S/delete.csv"; echo '[]' > "$S/update.json"

# start <name> <port> <db port> <extra args..>
start(){ local name=$1 port=$2 dbport=$3; shift 3
   mkdir -p "$S/$name"
   ( cd "$S/$name" && exec $REPO/target/debug/radiobrowser-api-rust -f "" -vvv \
   -d "mysql://radiouser:password@127.0.0.1:$dbport/radio" -p $port --static-files-dir $REPO/static --log-dir "$S/$name" \
   --replace-tag-file "$S/tag-replace.csv" --replace-language-file "$S/language-replace.csv" --replace-state-file "$S/state-replace.csv" \
   --language-to-code-file "$S/language-to-code.csv" --iso-3166-2-list "$S/iso.csv" \
   --stream-update-list "$S/update.json" --stream-deletion-list "$S/delete.csv" \
   --cleanup-interval 5secs --refresh-config-interval 3secs --mirror-pull-interval 3secs --backup-dir "" \
   --source "check$name" --pause 3secs --tcp-timeout 5secs --retries 1 \
   --recheck-stations true --recheck-interval 0secs "$@" ) >> "$S/$name/server.log" 2>&1 &
   local pid=$!
   if [ "$name" = "A" ]; then PIDA=$pid; else PIDB=$pid; fi
   for i in $(seq 60); do curl -sf http://127.0.0.1:$port/json/stats >/dev/null && return 0; sleep 1; done
   echo "SERVER $name DID NOT START"; tail -20 "$S/$name/server.log"; exit 1; }
stop(){ kill $PIDA $PIDB 2>/dev/null; wait $PIDA $PIDB 2>/dev/null; PIDA=""; PIDB=""; }
reset(){ $1 "SET FOREIGN_KEY_CHECKS=0; $($1 "select concat('DROP VIEW IF EXISTS \`',table_name,'\`;') from information_schema.views where table_schema='radio'") $($1 "select concat('DROP TABLE IF EXISTS \`',table_name,'\`;') from information_schema.tables where table_schema='radio' and table_type='BASE TABLE'")"; }
HIST="select StationUuid, ChangeUuid, Source, Name, Url, Tags, CountryCode, IFNULL(CountrySubdivisionCode,'NULL'), SubCountry, Language, IFNULL(LanguageCodes,'NULL'), Favicon from StationHistory order by StationUuid, StationChangeID"
# history without the order of arrival, to compare two servers
HISTCMP="select StationUuid, ChangeUuid, Source, Name, Url, Tags, CountryCode, IFNULL(CountrySubdivisionCode,'NULL'), Language, IFNULL(LanguageCodes,'NULL'), Favicon from StationHistory order by StationUuid, ChangeUuid"
same_history(){ qa "$HISTCMP" > "$S/hist-a.txt"; qb "$HISTCMP" > "$S/hist-b.txt"
   if diff "$S/hist-a.txt" "$S/hist-b.txt" > "$S/hist.diff"; then ok "$1: history of A and B is identical ($(wc -l < "$S/hist-a.txt") entries)"; else fail "$1: history of A and B differs"; cat "$S/hist.diff" | cut -c1-300; fi; }
count(){ $1 "select count(*) from StationHistory"; }
add(){ curl -s -X POST http://127.0.0.1:$PA/json/add "$@" | python3 -c "import json,sys; print(json.load(sys.stdin)['uuid'])"; }
wait_for(){ local what=$1 cmd=$2 want=$3; for i in $(seq 100); do [ "$(eval "$cmd")" = "$want" ] && return 0; sleep 1; done; fail "timeout: $what (got '$(eval "$cmd")', wanted '$want')"; }

python3 "$REPO/scripts/test-helper-server.py" $PH > "$S/helper.log" 2>&1 & PIDH=$!
reset qa; reset qb
echo "tables after reset: A $(qa "select count(*) from information_schema.tables where table_schema='radio'"), B $(qb "select count(*) from information_schema.tables where table_schema='radio'")"

echo "== phase 1: pull in both directions, no checks. Stations are added on A."
start A $PA 3306 -m http://127.0.0.1:$PB
start B $PB 3307 -m http://127.0.0.1:$PA
U1=$(add -d "name=Plain Radio" -d "url=$H/plain.mp3" -d "countrycode=at" -d "iso_3166_2=at-9" -d "tags=Rock" -d "languagecodes=FR")
U2=$(add -d "name=Wrong Name" -d "url=$H/owner.mp3" -d "countrycode=DE" -d "tags=news")
U3=$(add -d "name=Icon Radio" -d "url=$H/icon.mp3" -d "homepage=$H/home/" -d "favicon=$H/missing.png" -d "countrycode=AT" -d "iso_3166_2=")
# state replace table (TODO.md STATE): replaced when the station is added, without case and spaces
U4=$(add -d "name=State Radio" -d "url=$H/plain.mp3?state" -d "countrycode=DE" -d "state= BAYERN ")
U5=$(add -d "name=Tyrol Radio" -d "url=$H/plain.mp3?tyrol" -d "countrycode=AT" -d "state=Tyrol")
# country and state match an entry of the ISO 3166-2 list: the code is set
U6=$(add -d "name=Vienna Radio" -d "url=$H/plain.mp3?wien" -d "countrycode=at" -d "state= WIEN ")
U7=$(add -d "name=Not Vienna Radio" -d "url=$H/plain.mp3?notwien" -d "countrycode=DE" -d "state=Wien")
echo "  stations: $U1 $U2 $U3 $U4 $U5 $U6 $U7"
expect "code is set for country and state when the station is added" "$(qa "select concat_ws('|',Subcountry,CountrySubdivisionCode) from Station where StationUuid='$U6'")" "Wien|AT-9"
expect "no code for the same state in another country" "$(qa "select concat_ws('|',Subcountry,IFNULL(CountrySubdivisionCode,'NULL')) from Station where StationUuid='$U7'")" "Wien|NULL"
expect "state is replaced when the station is added" "$(qa "select Subcountry from Station where StationUuid='$U4'")" "Bavaria"
expect "state that can not be assigned in the country is removed" "$(qa "select Subcountry from Station where StationUuid='$U5'")" ""
expect "state of a known subdivision code comes from the code" "$(qa "select Subcountry from Station where StationUuid='$U1'")" "Wien"
wait_for "B has pulled 7 stations" "qb 'select count(*) from Station'" 7
same_history "after pull of new stations"
expect "language codes arrive on B" "$(qb "select LanguageCodes from Station where StationUuid='$U1'")" "fr"
expect "source 'new' arrives unchanged on B" "$(qb "select group_concat(distinct Source) from StationHistory")" "new"
stop

echo "== phase 2: no pull. Both servers check the streams and apply the static list on their own."
cat > "$S/update.json" <<J
[{"stationuuid":"$U1","name":"Plain Radio Corrected","url":"$H/plain.mp3","homepage":"","favicon":"","tags":"80's,rock","countrycode":"at","iso_3166_2":"at-9","languagecodes":null,"geo_lat":null,"geo_long":null}]
J
# a station with a code and another name for its state, like old data (written past the rules)
for db in qa qb; do $db "update Station set Subcountry='Vienna' where StationUuid='$U6'"; done
# old data that can be assigned with the new table, and old data that can not
for db in qa qb; do $db "update Station set Subcountry='Tyrol' where StationUuid='$U5'; update Station set Subcountry='Nowhere' where StationUuid='$U3'"; done
# new entries in the state replace table: one for an existing station, one for the name of a known code
printf 'from;to\n"bayern";"Bavaria"\n"tyrol";"Tirol"\n"wien";"Vienna"\n' > "$S/state-replace.csv"
# and a new entry in the ISO 3166-2 list, which fits to the replaced state of an existing station
printf 'from;to\n"AT-9";"Wien"\n"AT-7";"Tirol"\n' > "$S/iso.csv"
CHECK="--enable-check --recheck-existing-favicon --enable-extract-favicon"
start A $PA 3306 $CHECK
start B $PB 3307 $CHECK
wait_for "A has checked all stations" "qa 'select count(*) from Station where LastLocalCheckTime is not null'" 7
wait_for "B has checked all stations" "qb 'select count(*) from Station where LastLocalCheckTime is not null'" 7
sleep 12
echo "  history of A:"; qa "$HIST" | cut -f2- | sed 's/^/    /'
same_history "independent automatic changes (same change uuid on both servers)"
expect "static list entry" "$(qa "select Source from StationHistory where StationUuid='$U1' order by StationChangeID desc limit 1")" "static-db,tag-replace,country-normalize"
expect "stream headers of the owner" "$(qa "select Source from StationHistory where StationUuid='$U2' order by StationChangeID desc limit 1")" "stream-header,favicon-extract,tag-replace,language-code,state-code"
expect "owner station has the values of the headers" "$(qa "select concat_ws('|',Name,Tags,CountryCode,CountrySubdivisionCode,Language,LanguageCodes) from Station where StationUuid='$U2'")" "Owner Radio|80s,rock|AT|AT-9|german|de"
expect "state of an existing station is replaced by the check, then its code is set" "$(qa "select concat_ws('|',Subcountry,CountrySubdivisionCode,(select Source from StationHistory where StationUuid='$U5' order by StationChangeID desc limit 1)) from Station where StationUuid='$U5'")" "Tirol|AT-7|state-replace,state-code"
expect "the same on B" "$(qb "select concat_ws('|',Subcountry,CountrySubdivisionCode) from Station where StationUuid='$U5'")" "Tirol|AT-7"
expect "state of a station with a code gets the name of the code by the check" "$(qa "select concat_ws('|',Subcountry,CountrySubdivisionCode,(select Source from StationHistory where StationUuid='$U6' order by StationChangeID desc limit 1)) from Station where StationUuid='$U6'")" "Wien|AT-9|state-code"
expect "the same on B" "$(qb "select concat_ws('|',Subcountry,CountrySubdivisionCode) from Station where StationUuid='$U6'")" "Wien|AT-9"
expect "station that got its code when added gets no change" "$(qa "select count(*) from StationHistory where StationUuid='$U4'")" "1"
expect "state in another country: replaced, no code" "$(qa "select concat_ws('|',Subcountry,IFNULL(CountrySubdivisionCode,'NULL')) from Station where StationUuid='$U7'")" "Vienna|NULL"
expect "state that was replaced when added gets no change" "$(qa "select count(*) from StationHistory where StationUuid='$U4'")" "1"
expect "name of a known subdivision code is not replaced" "$(qa "select Subcountry from Station where StationUuid='$U1'")" "Wien"
expect "favicon removed and extracted, state that can not be assigned removed" "$(qa "select concat_ws('|',Source,(select concat('[',Subcountry,']') from Station where StationUuid='$U3')) from StationHistory where StationUuid='$U3' order by StationChangeID desc limit 1")" "favicon-check,favicon-extract,state-unknown|[]"
expect "extracted favicon" "$(qa "select Favicon from Station where StationUuid='$U3'")" "$H/home/icon.png"
NA=$(count qa); NB=$(count qb)
CA=$(qa "select count(*) from StationCheckHistory"); sleep 12
expect "more checks were done on A" "$([ "$(qa "select count(*) from StationCheckHistory")" -gt "$CA" ] && echo yes)" "yes"
expect "further checks write no further change on A" "$(count qa)" "$NA"
expect "further checks write no further change on B" "$(count qb)" "$NB"
stop

echo "== phase 3: pull in both directions again, checks stay on. Static entry for the station of the owner."
python3 - "$S/update.json" "$U2" "$H" <<'P'
import json,sys
path,uuid,base=sys.argv[1:]
l=json.load(open(path))
l.append({"stationuuid":uuid,"name":"Static Name For Owner Station","url":base+"/owner.mp3","homepage":"","favicon":"","tags":"static","countrycode":"FR","iso_3166_2":None,"languagecodes":None,"geo_lat":None,"geo_long":None})
json.dump(l,open(path,"w"))
P
start A $PA 3306 $CHECK -m http://127.0.0.1:$PB
start B $PB 3307 $CHECK -m http://127.0.0.1:$PA
# a change is offered to other servers when it is older than 60 seconds
sleep 75
same_history "after syncing the independent changes"
expect "no duplicated changes on A after sync" "$(count qa)" "$NA"
expect "no duplicated changes on B after sync" "$(count qb)" "$NB"
expect "static entry for owner station is skipped with a warning (A)" "$([ "$(grep -c 'is in the static update list' "$S/A/server.log")" -gt 0 ] && echo yes)" "yes"
expect "owner station keeps the values of the headers" "$(qb "select Name from Station where StationUuid='$U2'")" "Owner Radio"

echo "== phase 4: B also pulls from an old server without the field 'source', with lowercase codes"
kill $PIDB; wait $PIDB 2>/dev/null
start B $PB 3307 $CHECK -m http://127.0.0.1:$PA -m $H/old
OLD="0d0d0d0d-0000-4000-8000-000000000001"
wait_for "B has pulled the station of the old server" "qb \"select count(*) from Station where StationUuid='$OLD'\"" 1
wait_for "A has pulled it from B" "qa \"select count(*) from Station where StationUuid='$OLD'\"" 1
FIRST="select concat_ws('|',Source,CountryCode,CountrySubdivisionCode) from StationHistory where StationUuid='$OLD' order by StationChangeID limit 1"
expect "old server: source 'pull', codes uppercase (B)" "$(qb "$FIRST")" "pull|AT|AT-9"
expect "passed on to A unchanged" "$(qa "$FIRST")" "pull|AT|AT-9"
expect "station has uppercase codes (B)" "$(qb "select concat_ws('|',CountryCode,CountrySubdivisionCode) from Station where StationUuid='$OLD'")" "AT|AT-9"
sleep 75
same_history "at the end"

echo "== errors in logs (connection errors while the other server was down are not counted)"
for n in A B; do
   E=$(grep -E " ERROR |panicked" "$S/$n/server.log" | grep -v "Error pulling from" | grep -c .)
   expect "no errors in log of $n" "$E" "0"
   grep -E " ERROR |panicked" "$S/$n/server.log" | grep -v "Error pulling from" | head -5 | cut -c1-300
done
echo "== result: $FAILED failed"
exit $FAILED
