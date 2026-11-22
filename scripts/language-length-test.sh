#!/bin/bash
# Test for TODO.md LANG: a list of languages that is longer than 100
# characters, on every way into the database (/json/add, check with owner
# headers, pull), and that the API answers the same before and after the
# column `Language` is changed to TEXT.
#
# As long as the column is a VARCHAR, the script reports what happens with it
# (INFO lines, no failure), changes the column by hand and tests again.
#
# WARNING: drops ALL tables of the database "radio" on 127.0.0.1:3306 (server A)
# and 127.0.0.1:3307 (server B), user radiouser / password.
# Only use it with throwaway databases, see TODO.md.
# Needs: a built debug binary (cargo build), mariadb client, curl, python3.
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
S="$(mktemp -d)"
PA=18080; PB=18090; PH=18070
H="http://127.0.0.1:$PH"
FAILED=0
PIDA=""; PIDB=""; PIDH=""
qa(){ mariadb -h127.0.0.1 -P3306 -uradiouser -ppassword --skip-ssl --default-character-set=utf8mb4 radio -N -B -e "$1" 2>&1; }
qb(){ mariadb -h127.0.0.1 -P3307 -uradiouser -ppassword --skip-ssl --default-character-set=utf8mb4 radio -N -B -e "$1" 2>&1; }
cleanup(){ kill $PIDA $PIDB $PIDH 2>/dev/null; echo "log and test files: $S"; }
trap cleanup EXIT
ok(){ echo "  PASS: $1"; }
fail(){ echo "  FAIL: $1"; FAILED=$((FAILED+1)); }
info(){ echo "  INFO: $1"; }
expect(){ if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 (expected '$3', got '$2')"; fi; }

printf 'from;to\n' > "$S/tag-replace.csv"
printf 'from;to\n' > "$S/iso.csv"; printf 'uuid\n' > "$S/delete.csv"; echo '[]' > "$S/update.json"

CODES="ab,aa,af,ak,sq,am,ar,an,hy,as,av,ae,ay,az,bm,ba,eu,be,bn,bi,bs,br,bg,my,ca"
# the names of these languages, as the rules derive them from the codes
LONGLANG=$(python3 - "$REPO/etc/language-to-code.csv" "$CODES" <<'P'
import sys
names = {}
for line in open(sys.argv[1], encoding="utf-8"):
    parts = [p.strip().strip('"') for p in line.strip().split(";")]
    if len(parts) == 2 and not line.startswith("#") and parts[0] != "from":
        if parts[1] not in names or parts[0] < names[parts[1]]:
            names[parts[1]] = parts[0]
print(",".join(sorted(names[c] for c in sys.argv[2].split(","))))
P
)
echo "language list of the test: ${#LONGLANG} characters"

# start <name> <port> <db port> <extra args..>
start(){ local name=$1 port=$2 dbport=$3; shift 3
   mkdir -p "$S/$name"
   ( cd "$S/$name" && exec $REPO/target/debug/radiobrowser-api-rust -f "" -vvv \
   -d "mysql://radiouser:password@127.0.0.1:$dbport/radio" -p $port --static-files-dir $REPO/static --log-dir "$S/$name" \
   --replace-tag-file "$S/tag-replace.csv" --replace-language-file "$REPO/etc/language-replace.csv" \
   --language-to-code-file "$REPO/etc/language-to-code.csv" --iso-3166-2-list "$S/iso.csv" \
   --stream-update-list "$S/update.json" --stream-deletion-list "$S/delete.csv" \
   --cleanup-interval 5secs --refresh-config-interval 3secs --mirror-pull-interval 3secs --backup-dir "" \
   --source "check$name" --pause 3secs --tcp-timeout 5secs --retries 1 \
   --recheck-stations true --recheck-interval 0secs "$@" ) >> "$S/$name/server.log" 2>&1 &
   local pid=$!
   if [ "$name" = "A" ]; then PIDA=$pid; else PIDB=$pid; fi
   for i in $(seq 60); do curl -sf http://127.0.0.1:$port/json/stats >/dev/null && return 0; sleep 1; done
   echo "SERVER $name DID NOT START"; tail -20 "$S/$name/server.log"; exit 1; }
stopa(){ kill $PIDA 2>/dev/null; wait $PIDA 2>/dev/null; PIDA=""; }
stopb(){ kill $PIDB 2>/dev/null; wait $PIDB 2>/dev/null; PIDB=""; }
reset(){ $1 "SET FOREIGN_KEY_CHECKS=0; $($1 "select concat('DROP VIEW IF EXISTS \`',table_name,'\`;') from information_schema.views where table_schema='radio'") $($1 "select concat('DROP TABLE IF EXISTS \`',table_name,'\`;') from information_schema.tables where table_schema='radio' and table_type='BASE TABLE'")"; }
wait_for(){ local what=$1 cmd=$2 want=$3; for i in $(seq ${4:-100}); do [ "$(eval "$cmd")" = "$want" ] && return 0; sleep 1; done; return 1; }
coltype(){ $1 "select column_type from information_schema.columns where table_schema='radio' and table_name='$2' and column_name='Language'"; }
collation(){ $1 "select collation_name from information_schema.columns where table_schema='radio' and table_name='$2' and column_name='Language'"; }
# to_text <qa|qb>: change the column like the migration would, the collation stays
to_text(){ local t c start
   for t in Station StationHistory; do
      c=$(collation $1 $t); start=$(date +%s.%N)
      $1 "ALTER TABLE $t MODIFY COLUMN Language TEXT CHARACTER SET utf8mb4 COLLATE $c NULL"
      info "$t.Language changed to TEXT ($c), $(python3 -c "import time,sys; print('%.2f' % (time.time()-float(sys.argv[1])))" $start) seconds, $($1 "select count(*) from $t") rows"
   done; }
# add <port> <curl args..>: prints the answer of /json/add
add(){ local port=$1; shift; curl -s -X POST http://127.0.0.1:$port/json/add "$@"; }
field(){ python3 -c "import json,sys; print(json.load(sys.stdin).get('$1'))"; }
CHECK="--enable-check"
# Stations and their last change. Not the complete history: pull writes one
# history entry per station and batch, see TODO.md CS.
STATECMP="select s.StationUuid, s.ChangeUuid, s.Name, s.Url, s.Language, IFNULL(s.LanguageCodes,'NULL'), h.Source, h.Language from Station s join StationHistory h on h.ChangeUuid=s.ChangeUuid order by s.StationUuid"
# the three ways into the database. try_ways <label> <suffix for the urls>
try_ways(){ local label=$1 n=$2 r
   r=$(add $PA -d "name=Long Names $n" -d "url=$H/plain.mp3?long$n" -d "countrycode=AT" --data-urlencode "language=$LONGLANG")
   R_LONG_OK=$(echo "$r" | field ok); R_LONG_UUID=$(echo "$r" | field uuid)
   info "$label: /json/add with ${#LONGLANG} characters of languages: ok=$R_LONG_OK message=$(echo "$r" | field message | cut -c1-160)"
   r=$(add $PA -d "name=Many Codes $n" -d "url=$H/plain.mp3?codes$n" -d "countrycode=AT" -d "languagecodes=$CODES")
   R_CODES_OK=$(echo "$r" | field ok); R_CODES_UUID=$(echo "$r" | field uuid)
   info "$label: /json/add with 25 language codes and no language: ok=$R_CODES_OK message=$(echo "$r" | field message | cut -c1-160)"; }

python3 "$REPO/scripts/test-helper-server.py" $PH > "$S/helper.log" 2>&1 & PIDH=$!
reset qa; reset qb

echo "== phase 0: schema after all migrations"
start A $PA 3306 $CHECK
qa "select concat('  ', table_name, '.', column_name, ': ', column_type, ' ', IFNULL(collation_name,'')) from information_schema.columns where table_schema='radio' and table_name in ('Station','StationHistory') and column_name in ('Name','Country','Subcountry','Language','LanguageCodes','Tags') order by table_name, column_name"
info "table default: $(qa "select group_concat(concat(table_name,' ',table_collation) separator ', ') from information_schema.tables where table_schema='radio' and table_name in ('Station','StationHistory')")"
info "sql_mode: $(qa "select @@sql_mode")"
OLD=$(coltype qa Station)

echo "== phase 1: stations for the comparison, and the three ways with the column as it is ($OLD)"
i=0
for l in "german" "german,english" "french" "zulu" "" "english,french,german" "Zulu"; do
   i=$((i+1)); add $PA -d "name=Lang $i" -d "url=$H/plain.mp3?l$i" -d "countrycode=DE" --data-urlencode "language=$l" > /dev/null
done
try_ways "before" 1
r=$(add $PA -d "name=Owner With Many Codes" -d "url=$H/manylang.mp3" -d "countrycode=AT"); UOWN=$(echo "$r" | field uuid)
wait_for "first check of the owner station" "qa \"select count(*) from StationCheckHistory where StationUuid='$UOWN'\" | awk '{print (\$1>0)}'" 1 60
sleep 12
OWN_ROW="select concat_ws('|', Name, CHAR_LENGTH(IFNULL(Language,'')), CHAR_LENGTH(IFNULL(LanguageCodes,'')), IF(LastLocalCheckTime IS NULL,'never checked','checked')) from Station where StationUuid='$UOWN'"
OWN_SRC="select group_concat(Source order by StationChangeID separator ' / ') from StationHistory where StationUuid='$UOWN'"
if [ "$OLD" != "text" ]; then
   info "before: owner station (name|length of language|length of codes|state): $(qa "$OWN_ROW")"
   info "before: changes of the owner station: $(qa "$OWN_SRC")"
   info "before: checks of the owner station so far: $(qa "select count(*) from StationCheckHistory where StationUuid='$UOWN'")"
   info "before: errors in the log: $(grep -c ' ERROR ' "$S/A/server.log")"
   grep ' ERROR ' "$S/A/server.log" | sed 's/^[^ ]* [^ ]* //' | cut -c1-230 | sort | uniq -c | sort -rn | head -4 | sed 's/^/      /'
fi
stopa

echo "== phase 2: answers of the API before and after the change must be the same"
# values that differ only by case or accents, written past the rules
qa "create table LangSave as select StationUuid, Language from Station"
qa "update Station set Language='Deutsch,Français' where Name='Lang 3'; update Station set Language='deutsch,français' where Name='Lang 5'; update Station set Language='DEUTSCH' where Name='Lang 4'; update Station set Language='francais,zulu' where Name='Lang 7'"
URLS="/json/stations?order=language /json/stations?order=language&reverse=true /xml/stations?order=language /csv/stations?order=language
 /json/stations/bylanguage/deu /json/stations/bylanguage/DEU /json/stations/bylanguage/franc /json/stations/bylanguage/fran%C3%A7
 /json/stations/bylanguageexact/german /json/stations/bylanguageexact/GERMAN /json/stations/bylanguageexact/deutsch /json/stations/bylanguageexact/francais
 /json/stations/search?language=deutsch /json/stations/search?language=deutsch&languageExact=true /json/stations/search?language=Zulu&languageExact=true
 /json/languages /json/languages/deu /json/stations/byname/lang?order=language"
dump(){ local dir=$1 port n=0; mkdir -p "$S/$dir"
   for port in $PA $((PA+1)); do for u in $URLS; do n=$((n+1)); curl -s "http://127.0.0.1:$port$u" > "$S/$dir/$n.txt"; done; done; }
start A $PA 3306
sleep 8
dump before
info "requests per server: $(echo $URLS | wc -w), stations: $(qa "select count(*) from Station"), bytes: $(cat "$S"/before/*.txt | wc -c)"
stopa
if [ "$OLD" != "text" ]; then to_text qa; fi
expect "column of A is text" "$(coltype qa Station)/$(coltype qa StationHistory)" "text/text"
start A $PA 3306
sleep 8
dump after
if diff -r "$S/before" "$S/after" > "$S/api.diff"; then ok "all answers of rouille and axum are byte for byte the same"; else fail "answers differ"; head -20 "$S/api.diff" | cut -c1-200; fi
stopa
qa "update Station s join LangSave l on l.StationUuid=s.StationUuid set s.Language=l.Language; drop table LangSave"

echo "== phase 3: the three ways with the column as TEXT"
LINES=$(wc -l < "$S/A/server.log")
start A $PA 3306 $CHECK
try_ways "after" 2
expect "/json/add with a long list of languages" "$R_LONG_OK" "True"
expect "the list is stored complete" "$(qa "select Language from Station where StationUuid='$R_LONG_UUID'")" "$LONGLANG"
expect "/json/add with many language codes" "$R_CODES_OK" "True"
expect "the names of all codes are stored" "$(qa "select Language from Station where StationUuid='$R_CODES_UUID'")" "$LONGLANG"
if wait_for "languages of the owner station" "qa \"select Language from Station where StationUuid='$UOWN'\"" "$LONGLANG" 90; then ok "check: owner headers with many codes are applied"; else fail "check: owner station has language '$(qa "select Language from Station where StationUuid='$UOWN'")'"; fi
info "changes of the owner station: $(qa "$OWN_SRC")"
expect "history has the complete list" "$(qa "select Language from StationHistory where StationUuid='$UOWN' order by StationChangeID desc limit 1")" "$LONGLANG"
NA=$(qa "select count(*) from StationHistory"); sleep 12
expect "further checks write no further change" "$(qa "select count(*) from StationHistory")" "$NA"
expect "the list of languages contains a language of the long list" "$(curl -s "http://127.0.0.1:$PA/json/languages/abkhazian" | python3 -c "import json,sys; print(json.load(sys.stdin)[0]['stationcount'])")" "$(qa "select count(*) from Station where Language like 'abkhazian,%'")"
expect "no errors in log of A since the change" "$(tail -n +$((LINES+1)) "$S/A/server.log" | grep -c ' ERROR ')" "0"

echo "== phase 4: pull. First a server with the old column pulls from A, then with TEXT."
# a change is offered to other servers when it is older than 60 seconds
start B $PB 3307 -m http://127.0.0.1:$PA
NSTATIONS=$(qa "select count(*) from Station")
if [ "$(coltype qb Station)" != "text" ]; then
   sleep 90
   info "old column on B: $(qb "select count(*) from Station") of $NSTATIONS stations arrived, longest language $(qb "select IFNULL(MAX(CHAR_LENGTH(Language)),0) from Station") characters"
   info "old column on B: errors in the log: $(grep -c ' ERROR ' "$S/B/server.log")"
   grep ' ERROR ' "$S/B/server.log" | sed 's/^[^ ]* [^ ]* //' | cut -c1-230 | sort | uniq -c | sort -rn | head -4 | sed 's/^/      /'
   stopb
   to_text qb
   LINESB=$(wc -l < "$S/B/server.log")
   start B $PB 3307 -m http://127.0.0.1:$PA
else
   LINESB=0
fi
if wait_for "B has all stations" "qb 'select count(*) from Station'" "$NSTATIONS" 120; then ok "B has pulled all $NSTATIONS stations"; else fail "B has $(qb 'select count(*) from Station') of $NSTATIONS stations"; fi
sleep 5
qa "$STATECMP" > "$S/state-a.txt"; qb "$STATECMP" > "$S/state-b.txt"
if diff "$S/state-a.txt" "$S/state-b.txt" > "$S/state.diff"; then ok "stations and their last change are identical on A and B ($(wc -l < "$S/state-a.txt") stations)"; else fail "stations of A and B differ"; cut -c1-300 "$S/state.diff" | head; fi
info "history entries: A $(qa "select count(*) from StationHistory"), B $(qb "select count(*) from StationHistory")"
expect "long list arrived on B" "$(qb "select Language from Station where StationUuid='$UOWN'")" "$LONGLANG"
expect "no errors in log of B with TEXT" "$(tail -n +$((LINESB+1)) "$S/B/server.log" | grep ' ERROR ' | grep -v 'Error pulling from' | grep -c .)" "0"

echo "== result: $FAILED failed"
exit $FAILED
