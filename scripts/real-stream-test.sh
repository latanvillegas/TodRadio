#!/bin/bash
# Check a selection of REAL stations with a local server (TODO.md CS-2).
#
# Fetches a few stations of every category (playlists, HLS, redirects, codecs,
# headers of the owner, broken, ..) from a real radio-browser server, loads
# them into a local server by pull and lets the local server check them twice.
# Reports what the check found, compared to the real server, and which changes
# it wrote. The second round of checks should not write any further change.
#
# WARNING: drops ALL tables of the database "radio" on 127.0.0.1:3306
# (user radiouser / password). Only use it with a throwaway database, see TODO.md.
# Needs: internet access, a built debug binary (cargo build), mariadb client, curl, python3.
# Usage: real-stream-test.sh [dir with selection.json and changes.json from an earlier run]
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
S="$(mktemp -d)"
PORT=18080; PH=18070
API="${API:-https://de1.api.radio-browser.info}"
PID=""; PIDH=""
q(){ mariadb -h127.0.0.1 -P3306 -uradiouser -ppassword --skip-ssl --default-character-set=utf8mb4 radio -N -B -e "$1" 2>&1; }
cleanup(){ kill $PID $PIDH 2>/dev/null; echo "log and test files: $S"; }
trap cleanup EXIT

if [ $# -ge 1 ]; then cp "$1/selection.json" "$1/changes.json" "$S/"; else
   echo "== select stations from $API"; python3 "$REPO/scripts/real-stream-select.py" "$S" "$API" || exit 1; fi
N=$(python3 -c "import json; print(len(json.load(open('$S/changes.json'))))")
printf 'uuid\n' > "$S/delete.csv"; echo '[]' > "$S/update.json"
python3 "$REPO/scripts/test-helper-server.py" $PH "$S/changes.json" > "$S/helper.log" 2>&1 & PIDH=$!

q "SET FOREIGN_KEY_CHECKS=0; $(q "select concat('DROP VIEW IF EXISTS \`',table_name,'\`;') from information_schema.views where table_schema='radio'") $(q "select concat('DROP TABLE IF EXISTS \`',table_name,'\`;') from information_schema.tables where table_schema='radio' and table_type='BASE TABLE'")"
# replace tables of the repository, no static list
( cd "$S" && exec $REPO/target/debug/radiobrowser-api-rust -f "" -vvv \
   -d "mysql://radiouser:password@127.0.0.1:3306/radio" -p $PORT --static-files-dir $REPO/static --log-dir "$S" \
   --replace-tag-file "$REPO/etc/tag-replace.csv" --replace-language-file "$REPO/etc/language-replace.csv" --replace-state-file "$REPO/etc/state-replace.csv" \
   --language-to-code-file "$REPO/etc/language-to-code.csv" --iso-3166-2-list "$REPO/etc/iso_3166_2.csv" \
   --stream-update-list "$S/update.json" --stream-deletion-list "$S/delete.csv" \
   --cleanup-interval 30secs --mirror-pull-interval 5secs --backup-dir "" -m http://127.0.0.1:$PH/old \
   --source realtest --enable-check --pause 5secs --stations 100 --concurrency 10 --tcp-timeout 10secs --retries 2 \
   --recheck-stations true --recheck-interval 0secs --recheck-existing-favicon --enable-extract-favicon ) >> "$S/server.log" 2>&1 & PID=$!
for i in $(seq 60); do curl -sf http://127.0.0.1:$PORT/json/stats >/dev/null && break; sleep 1; done

wait_for(){ local what=$1 cmd=$2 want=$3 secs=$4; for i in $(seq $secs); do [ "$(eval "$cmd")" = "$want" ] && { echo "  $what: after ${i}s"; return 0; }; sleep 1; done; echo "  TIMEOUT: $what (got '$(eval "$cmd")', wanted '$want')"; }
echo "== $N stations, waiting for pull and two rounds of checks"
wait_for "stations pulled" "q 'select count(*) from Station'" $N 60
wait_for "round 1, every station checked" "q \"select count(distinct StationUuid) from StationCheckHistory where Source='realtest'\"" $N 900
sleep 3
q "select StationUuid, Source from StationHistory order by StationChangeID" > "$S/history-round1.txt"
q "select StationUuid, CheckOK, Codec, Bitrate, Hls, MetainfoOverridesDatabase, SslError, IFNULL(UrlCache,'') from StationCheckHistory where CheckID in (select min(CheckID) from StationCheckHistory group by StationUuid)" > "$S/checks-round1.txt"
wait_for "round 2, every station checked twice" "q \"select count(*) from (select StationUuid from StationCheckHistory where Source='realtest' group by StationUuid having count(*)>=2) x\"" $N 900
sleep 3
q "select StationUuid, Source from StationHistory order by StationChangeID" > "$S/history-round2.txt"
q "select StationUuid, CheckOK, Codec, Bitrate, Hls, MetainfoOverridesDatabase, SslError, IFNULL(UrlCache,'') from StationCheckHistory where CheckID in (select max(CheckID) from StationCheckHistory group by StationUuid)" > "$S/checks-round2.txt"
q "select StationUuid, Name, Url, Homepage, Favicon, Tags, CountryCode, IFNULL(CountrySubdivisionCode,''), Subcountry, Language, IFNULL(LanguageCodes,'') from Station" > "$S/stations-after.txt"

python3 - "$S" <<'P'
import json, sys, collections
S = sys.argv[1]
sel = {s["stationuuid"]: s for s in json.load(open(S + "/selection.json"))}
def rows(name):
    return [l.rstrip("\n").split("\t") for l in open(S + "/" + name)]
def history(name):
    h = collections.defaultdict(list)
    for uuid, source in rows(name):
        h[uuid].append(source)
    return h
h1, h2 = history("history-round1.txt"), history("history-round2.txt")
c1 = {r[0]: r for r in rows("checks-round1.txt")}
c2 = {r[0]: r for r in rows("checks-round2.txt")}
after = {r[0]: r for r in rows("stations-after.txt")}
FIELDS = ["name", "url", "homepage", "favicon", "tags", "countrycode", "iso_3166_2", "state", "language", "languagecodes"]
print("\n%-25s %-26s %-13s %-13s %s" % ("category", "name", "real server", "local check", "changes written by the local server"))
stats = collections.Counter()
second = []
for uuid, s in sel.items():
    c = c1.get(uuid)
    real = "%s %s%s" % ("ok " if s["lastcheckok"] else "bad", s["codec"], " hls" if s["hls"] else "")
    local = "not checked" if not c else "%s %s%s%s" % ("ok " if c[1] == "1" else "bad", c[2] if c[1] == "1" else "", " hls" if c[4] == "1" else "", " owner" if c[5] == "1" else "")
    changes = h1[uuid][1:]
    extra = h2[uuid][len(h1[uuid]):]
    if extra:
        second.append((s, extra))
    stats["stations"] += 1
    stats["local check ok"] += bool(c and c[1] == "1")
    stats["real server ok"] += s["lastcheckok"]
    stats["same result (ok/bad)"] += bool(c and int(c[1]) == s["lastcheckok"])
    stats["same codec (of those ok on both)"] += bool(c and c[1] == "1" and s["lastcheckok"] and c[2] == s["codec"])
    stats["ok on both"] += bool(c and c[1] == "1" and s["lastcheckok"])
    stats["stations changed in round 1"] += bool(changes)
    stats["result differs between round 1 and 2"] += bool(c and uuid in c2 and c[1] != c2[uuid][1])
    print("%-25s %-26s %-13s %-13s %s" % (s["categories"][0], s["name"].strip()[:26], real, local, " | ".join(changes) or "-"))
print("\n== what the changes of round 1 did change (real server -> local server)")
for uuid, s in sel.items():
    if not h1[uuid][1:]:
        continue
    a = after[uuid]
    for i, f in enumerate(FIELDS):
        old, new = (s.get(f) or ""), a[i + 1]
        if old != new:
            print("  %-26s %-13s '%s' -> '%s'" % (s["name"].strip()[:26], f, old[:60], new[:60]))
print("\n== changes written in round 2 (should be none)")
for s, extra in second:
    print("  %-26s %s" % (s["name"].strip()[:26], " | ".join(extra)))
if not second:
    print("  none")
print("\n== summary")
for key, value in stats.items():
    print("  %-40s %d" % (key, value))
sources = collections.Counter(x for uuid in sel for src in h2[uuid][1:] for x in src.split(","))
print("  sources of all changes: " + (", ".join("%s %d" % kv for kv in sources.most_common()) or "none"))
P
echo "== errors in log: $(grep -cE " ERROR |panicked" "$S/server.log")"
grep -E " ERROR |panicked" "$S/server.log" | cut -c1-300 | sort | uniq -c | sort -rn | head -10
