# TODO

Open work for radiobrowser-api-rust, written so that a new contributor (or a new
Claude Code session) can continue without re-asking questions that are already
decided. Everything under "Decided" was agreed with the maintainer. Everything
under "Open decision" must be asked before implementing.

State (2026-12-11):

- Everything that is marked as done below is on `master`. 0.8.0
  (2026-12-10) and 0.8.1 (2026-12-11) are released.
- Both servers run 0.8.2 since 2026-12-12 (the hotfix for RadioDroid,
  see below). 0.8.1: fi1 (new server) since 2026-12-11 about
  17:00 UTC, de1 (old server) since 2026-12-11 about 19:25 UTC. See
  ROLLOUT, "fi1: the shadow server" and "de1: before its upgrade".
- **V (votes with a time window) is built and tested and merged into
  `master`** (2026-12-11, merge commit `717f037`), not released. See
  V, "State".
- **The hotfix 0.8.2 is released** (2026-12-12, tag on `dd6f00e`,
  without V): since 0.8.0 RadioDroid could not load its lists of tags,
  countries and languages. fi1 and de1 run it since the morning of
  2026-12-12 (de1 since about 08:33 UTC) and answer the requests of
  the app. V is on
  `master`, not released, and becomes 0.8.3. See AXUM, "Found in
  production".
- The stream check library `av-stream-info-rust` and the Helm chart
  are own repositories of the maintainer. CHKSTUCK-2 is mostly work in
  the library. Proposal (2026-12-11): have both next to this
  repository when working on it.
- `.gitignore` and `radiobrowser-dev.toml` have local changes of the maintainer.
  Do not touch or commit them.

## Ground rules (apply to every work package)

- **The web server is axum** (`src/api_axum/`). The old one (rouille) was
  removed on 2026-11-22, see NOROUILLE. Text in older packages that says
  "rouille endpoint" or "do not change rouille" means the behaviour of the
  API as clients know it.
- **Do not change the behaviour of existing endpoints** without a decision
  of the maintainer. Purely additive output fields are fine (like `source`
  in `/json/stations/changed`).
- **Content types and encodings follow the standards**, see NOROUILLE.
- **No logins, no accounts.** Identity is an IP address or a key pair.
- **Every timeout and limit must be configurable.** A new option needs all of:
  `ConfigOptions` (clap arg + env) and `Config` in `src/config/config.rs`,
  `build_config_from_options` and `load_config_from_file` in `src/config/mod.rs`,
  an entry in `etc/config-example.toml`, and, if useful for other servers,
  a field in `src/api/data/api_config.rs` (`/json/config`).
- **Do not work on automatic deletion of stations.** The maintainer deletes
  broken stations manually at the moment because of an old bug and will change
  this himself.
- **Absolute security of votes is not a goal.** Manipulation must be costly,
  must decay by itself and must be visible in the open data. That is enough.
- **The check is always identifiable.** It sends its own, traceable user
  agent and never pretends to be a player or a browser. Blocking that user
  agent is the service for radios that do not want to be listed at all. Never
  work around such a block (see BOT).
- **The check sends as few requests to a station as possible.** A
  station is rechecked every 2 days (`recheck-interval`), not more
  often. **Decided by the maintainer on 2026-12-12: 2 days instead of
  4**, he prefers it. The default of the helm chart is `2days` and
  both servers are deployed again with it (fi1 has no own value
  anymore, its `1day` of the test is gone). Before, said by the
  maintainer on 2026-12-11: there were complaints about a check every
  day and some stations blocked the address of the server, so he
  promised 4 days. To know with it (2026-12-12): de1 and fi1 both
  check, from two addresses, so the owner of a station sees two
  checks in 2 days, one a day on average. That is the rate of the
  complaints. Whether both servers check is still open (ROLLOUT,
  "Open decisions"). Text below that speaks of 4 days was written
  before this decision. Requests that can not bring anything new (the same
  request again, more attempts to a host that does not connect) are a
  bug, see CHKSTUCK-2.
- **Pull means full trust.** A server that is pulled from can change any
  station. Today all servers are run by the maintainer. Decisions must never
  depend on what another server claims, only on what this server verified.
- **One bad item never stops a job.** A single problem in a single
  station (or change, check, click, server) must not stop the check,
  the pull or any other job. The item is logged, counted and put
  aside, so that it is not the first one again, and the job goes on
  (see CHKSTUCK and HARDEN).
- **All data from outside is maybe bad.** That is everything that this
  code did not make itself: `/json/add`, the headers and the content of
  a stream, a homepage, the status page of a streaming server. It is
  checked in the code before it is inserted:
  length against the column, control characters, ranges of numbers.
  Text that is only shown is cut, identity (uuid, url) is never cut
  but refused. Never rely on the database to refuse or cut it. The
  data of another server is the exception: it is taken as it is (pull
  means full trust), only the pull must go on if an item fails.
- Database changes go into `src/db/db_mysql/migrations.rs` with
  `add_migration(name, up, down)`. Names are sorted, use a timestamp prefix.
  One SQL statement per migration.
- Update `CHANGELOG.md` (section Unreleased) and `static/docs.hbs` with every
  change of the API or the config.
- Language in code, docs and changelog is English.
- **The name of a state is the one of the ISO 3166-2 list of the Debian /
  Ubuntu package `iso-codes`** (`etc/iso_3166_2.csv`, see ISOLIST and
  STATERULE). That list is the only source and it is right as it is: its
  names are taken with their additions (`Barcelona [Barcelona]`,
  `Alacant*`, `Madrid, Comunidad de`), nothing is cleaned or added. The
  field `state` is narrow: what can be assigned to an entry of the list
  for the country of the station is assigned, everything else is removed.
  Entries of the state replace table must end in a name of the list or be
  empty.
- **No politics.** Borders and names are those of the ISO standard and
  nothing else. No own decisions about disputed areas.

## How to build and test

```bash
cargo build --offline
```

```bash
cargo test --offline
```

Unit tests exist only in `src/rules/mod.rs`. Database tests are shell scripts
for now (see below and CS-3).

End to end test against a local database (creates and DROPS all tables in the
database `radio`, only use a throwaway database):

```bash
docker run -d -e MYSQL_DATABASE=radio -e MYSQL_USER=radiouser -e MYSQL_PASSWORD=password -e MYSQL_RANDOM_ROOT_PASSWORD=true -p 3306:3306 --rm --name dbserver mariadb:11 --character-set-server=utf8mb4 --collation-server=utf8mb4_unicode_ci
```

```bash
scripts/smoke-test-change-source.sh
```

The script starts the debug binary on port 18080 with short intervals, adds a
station, applies a static list entry and prints the station history. Build
first, the script does not build.

Test with two servers (needs a second throwaway database on port 3307, start
the same container again with `-p 3307:3306 --name dbserver2`; needs the
`mariadb` client):

```bash
scripts/sync-test-two-servers.sh
```

It prints PASS or FAIL per check and takes about 5 minutes.

All endpoints against the last version with rouille, the cache and the
list files (one database, about 4 minutes, 618 checks). **Can not run
since V is on `master`, the comparison with rouille is retired, see V,
"State".** Needs a binary of that version as reference, built once:

```bash
git worktree add /tmp/rb-reference 35d2592
```

```bash
(cd /tmp/rb-reference && cargo build --offline)
```

```bash
REFERENCE_BIN=/tmp/rb-reference/target/debug/radiobrowser-api-rust scripts/axum-stations-test.sh
```

A list of languages that is longer than 100 characters on every way into
the database, see LANG (both databases, about 4 minutes):

```bash
scripts/language-length-test.sh
```

The forms of requests that old clients send (RadioDroid 0.86), one
database, about 1 minute, 188 checks, see AXUM, "Found in production":

```bash
scripts/client-requests-test.sh
```

Test with real streams (needs internet access, one database, about 4 minutes):

```bash
scripts/real-stream-test.sh
```

## Overview of work packages

| Id | Title | State |
|---|---|---|
| ADDFLOOD | About 15,700 stations were added by one automatic source in 29 hours (2026-12-01/02): what to do with them, and limits for `/json/add` | limits decided, what happens with the import is open, not started |
| LISTS | The replace lists come from a central place. A server that can not load them must not damage data | LISTS-1 (no state is removed while the state replace list is missing) released with 0.8.1 (2026-12-11), the rest are proposals |
| CHKSTUCK | A station that can not be written blocks the check of all stations (de1 since 2026-12-04, fi1 next) | found on 2026-12-11, the stations are deleted on both servers and the check runs again (CHKSTUCK-0), decided (2026-12-11), CHKSTUCK-1 is released with 0.8.1 (2026-12-11, runs on both servers), the rest is not started. Two more findings from the log of fi1 and eight from the code of `playlist-decoder` and `av-stream-info-rust` (2026-12-12) are written under CHKSTUCK-2 (proposals) |
| HARDEN | Data from outside is checked before it goes into the database, and one bad item never stops a job | rules and the main points decided (2026-12-11), details are proposals, not started |
| ROLLOUT | Release what is implemented: a new server next to the old one, then replace it | 0.8.0 and 0.8.1 are released, fi1 ran as shadow server (phase 2), de1 is upgraded (phase 4, 2026-12-11), both run 0.8.1. Left: fi1 is set up again with IPv6 and goes into the pool (phase 3), it is still the install of the shadow server (2026-12-12) |
| MIGSTART | The start on a database of another version: the check of `no-migrations`, a failed start that does not end the process, the downgrade option in the image | found on 2026-12-12 while looking at what a deploy of `master` does, built on the branch `migstart` (2026-12-12), not merged. The way back from 0.8.3 to 0.8.2 is tested and written there |
| CS | Change source and sync fix | done, released with 0.8.0, runs on both servers. CS-6 (website) is done as WP-016. Left: CS-5, with CTRY |
| NORM | Normalize stations when they are added | done |
| V | Votes with time window | built and tested, was merged into `master` on 2026-12-11 and is taken out again on 2026-12-12 (revert `234dce6`): it lives on the branch `v-votes`, not released, its version is open again; the fetch of votes between the servers stays off in production until FAV and CLICKS are done (2026-12-12); `scripts/axum-stations-test.sh` without the comparison with rouille is decided and not started (see V, "State") |
| CLICKS | Local click numbers instead of the sync of single clicks | CLICKS-0 (counters per day, `clickcount`, `clicktrend` and a new score from them) decided on 2026-12-11, own release after 0.8.1, not started. The rest is a proposal, do it together with V |
| FAV | Favourite lists across devices | decided, not started |
| PREC | Precedence of value sources per field instead of per station | decided, details are proposals, not started |
| TAGV | Tag votes: tags of stations maintained by users | model decided, details are proposals, not started |
| HIDE | One parameter `hide` for everything that station lists can leave out | decided, not started |
| BEARER | Broadcast bearers of a station: fm, dab, internet only, with identifiers for devices | model decided, details are proposals, not started |
| CTRYV | Country votes: the country of a station maintained by users | model decided, details are proposals, not started |
| WIKIDATA | Wikidata id of a station, link to other open databases | wanted by the maintainer, details are proposals, not started |
| STREAMGROUP | Stream groups: the streams of one station belong together | model decided, details are proposals, not started |
| BROADCASTER | Broadcaster of a station (ORF for Ö1, Ö3, ...) with a list of broadcasters | model decided, details are proposals, not started |
| CTRY | Remove country name column | decided, not started |
| CHK | Explain why a station is marked as broken | reason per check and check step decided on 2026-12-11 (CHK-0 library, CHK-1 backend, website WP-018), not started; the other ideas are proposals |
| GEO | Detect geoblocking with several checkers | decided, details of detection are proposals, not started |
| BOT | Identifiable checker with a page for operators | decided, not started |
| HLS | Metadata and opt out for owners of HLS streams | decided, not started |
| PG | PostgreSQL and SQLite as database backends | decided except the driver, not started |
| MEM | Read only instances that hold everything in memory | dropped by the maintainer for now, see FILES |
| FILES | Pre generated files for big lists | done for the complete station list, off by default |
| AXUM | Port all endpoints of rouille to axum | done, axum is the only web server. Found in production on 2026-12-12: the lists of categories refuse text values in a json body, RadioDroid can not load tags, countries and languages. Fixed on the branch `catparam` (from the tag `0.8.1`), released as 0.8.2 on 2026-12-12 (tag on `dd6f00e`, without V), merged into `master`, runs on both servers |
| NOROUILLE | Remove rouille, axum becomes the main endpoint | done, released with 0.8.0, runs on both servers |
| STREAMLIMIT | Time limits for list streams, so that slow clients can not take all places | wanted by the maintainer, details are proposals, not started |
| DISKCACHE | Big answers of any endpoint in files | idea of the maintainer, assessed, not decided |
| SCHEME | http and https as features of a station | in discussion, not decided |
| BAK | Import of backups by CLI | decided, not started |
| MET | More metrics for Grafana | accepted, label `url` bounded (MET-0) done; `stations_extended_info` (from MET-2, asked by the maintainer on 2026-12-12) is built on the branch `met-2-extended-info`, not merged; rest not started |
| METUA | Metrics per client: who uses the API, by User-Agent | done, released with 0.8.0, runs on both servers; defaults and the value `browser` are proposals |
| TRUST | Trust levels for pull servers | idea, only when needed |
| DOC | Outdated documentation and FAQ | not started |
| DOCPAGE | New layout of the docs page, with recipes at the start | draft accepted by the maintainer, not started |
| API | Memory of big answers, limit and paging | station list streamed in axum and cache rebuilt, not routed yet |
| LANG | Language column as TEXT | done, released with 0.8.0, runs on both servers; the collation was checked on the dump of de1 before its upgrade (ROLLOUT) |
| STATE | State replace table, code from country and state | done, released with 0.8.0, runs on both servers; the list is live on `db.radio-browser.info` |
| STATE_AT | First state replace file, Austria | done, 9 entries, live on `db.radio-browser.info` |
| STATE_DE | State replace entries for Germany | done, 127 entries, live on `db.radio-browser.info` |
| STATE_CH | State replace entries for Switzerland | done, 21 entries, live on `db.radio-browser.info` |
| STATE_IT | State replace entries for Italy | done, 34 entries, live on `db.radio-browser.info` |
| STATE_FR | State replace entries for France | done, 60 entries and 6 general ones, live on `db.radio-browser.info` |
| STATE_ES | State replace entries for Spain | done, open points settled by STATERULE |
| STATE_PT | State replace entries for Portugal | done, 16 entries, live on `db.radio-browser.info` |
| STATE_BE | State replace entries for Belgium | done, open points settled by STATERULE |
| STATE_NL | State replace entries for the Netherlands | done, 114 entries, live on `db.radio-browser.info` |
| STATE_GB | State replace entries for the United Kingdom | done, London and the counties become England (STATERULE) |
| STATE_DK | State replace entries for Denmark | done, 37 entries, live on `db.radio-browser.info` |
| STATE_EU | State replace entries for the other 18 countries of the EU | done, open points settled by STATERULE |
| STATE_US | State replace entries for the United States | done, codes and patterns are rules now (STATERULE) |
| STATE_EUROPE | State replace entries for the other 14 countries of Europe | done, open points settled by STATERULE |
| STATE_WORLD | State replace entries for the rest of the world (88 countries) | done, 616 entries |
| ISOLIST | ISO 3166-2 list of iso-codes, state by rule instead of hourly SQL | done, released with 0.8.0, runs on both servers; the list is live on `db.radio-browser.info` (`iso_3166_2_new.csv`) |
| STATERULE | The state is always a name of the list: assign or remove | done, released with 0.8.0, runs on both servers |
| BATCH | Write in batches, split a failing batch | variant decided, details are proposals, not started |
| SEQ | Order of changes per station | idea, lowest priority, only when needed |
| CSV | csv that spreadsheet programs open correctly | decided, details are proposals, not started |
| NDJSON | Output format JSON Lines, one station per line | wanted by the maintainer, details are proposals, not started |
| GEOJSON | Output format GeoJSON for maps | wanted by the maintainer, details are proposals, not started |
| GEOVAL | Only valid positions in the database | decided, not started |
| FEED | Feed (RSS) for new stations | wanted by the maintainer, not started (it waited for CS, which is released) |
| OPENAPI | Machine readable description of the whole API (OpenAPI) | wanted by the maintainer, details are proposals, not started |
| JOBS | State of the background jobs in the database | wanted by the maintainer, details are proposals, not started |
| WORKER | Start the worker several times, with and without Kubernetes | way decided, details are proposals, split into two workers in discussion, not started |
| MISC | Smaller findings (MISC-7: the password of the database is in the log) | not started |
| COMPOSE | Docker Compose files: current Traefik, and the other old images | decided, not started |
| ORG | Organisation: the project should not depend on one person | small steps wanted by the maintainer, association is an idea for later |
| TLS | HTTPS for servers of other operators: own name and shared name | discussed, waits for the new DNS check (way B), not started |
| ACMEZONE | A small DNS zone only for the DNS challenge of Let's Encrypt, and a smaller key in the clusters | decided, at deSEC as `acme.radio-browser.info`, not started |
| POOL | How many servers, where, answers of the DNS by region, and what else has to be double so that the service counts as stable | order of the first DNS steps decided (2026-12-07), target Bunny DNS with deSEC is a direction, number of servers is a proposal, not started |
| CDN | A cache network (for example Bunny CDN) in front of the big lists: is it worth it | decided against for now (2026-12-07), kept as a record |

Suggested order: CS is released and V is merged, so next CLICKS (it
shares the endpoint and the table of V-3), then FAV. CTRY, DOC, MET and BAK are independent.
MET-0 and MET-1 are small and useful early.

The order of the maintainer (2026-12-07): first the zone as a file in
GitLab with deSEC and Bunny DNS (POOL-1), then ACMEZONE, and only then
the main zone is switched. ACMEZONE is best done before the second
server is set up (ROLLOUT), so that the new cluster never gets the big
key.

The update to 0.8.0 had priority (decided on 2026-12-09) and is done:
both servers run 0.8.1 since 2026-12-11. ADDFLOOD
did not hold it up: the limits in the code (ADDFLOOD-3 and following)
come after 0.8.0. Before it come only things that need no new code:
the deletion of the stations that do not work (decided), the quick
brake in Traefik (ADDFLOOD-3a), and best also the decision about the
rest of the import, as long as there is one database only.

CLICKS-0 (counters of clicks per day) is the release after 0.8.1 and
is tried on fi1 first.

HARDEN-0 (the list of columns and ways in) needs no code and can be
done at any time. HARDEN-1 is CHKSTUCK-1 and -2. HARDEN-4 is done
together with BATCH.

CHKSTUCK-0 (delete the test stations by hand) is done (2026-12-11). CHKSTUCK-1 (a station is always marked as checked, the
log of the steps is cut) is released with 0.8.1 (2026-12-11) and runs
on both servers. CHKSTUCK-2 needs a new version of
`av-stream-info-rust`.

BEARER-1 to BEARER-4 (field, filter, lookup, owner header) need nothing
else. BEARER-5 (votes) comes after TAGV, it uses the same machinery.

BROADCASTER-1 to BROADCASTER-3 (field, list, search) need nothing else.
BROADCASTER-5 (votes) comes after CTRYV.

CDN is not planned. It is kept so that the talk and the reasons are
not lost. It is looked at again only if the numbers of POOL-0 or a
server outside of Europe (POOL-5) give a reason.

COMPOSE-1 can be done at any time. It fits well together with the
release of 0.8.0, because the tag of the API image in the files has to
change then anyway.

CTRYV comes after TAGV and uses its machinery (see "Shared vote tables" in
BEARER). It is independent of CTRY and of BEARER.

NDJSON is independent of everything else and small. GEOVAL comes before
GEOJSON. FEED waited for CS, which is released with 0.8.0 and runs on
both servers, so it can start.

HIDE-1 (the parameter with the word `broken`) needs nothing else. The
other words come with BEARER-2 and STREAMGROUP-2.

JOBS comes before WORKER (WORKER-2 needs it) and before MET-1 (which gets
its numbers from it). It is useful alone.

POOL starts after the rollout of 0.8.0 (ROLLOUT), which brings the
second server. POOL-1 (the DNS) can be looked at before, it costs
nothing.

PREC comes before the packages that add value sources (TAGV, CTRYV,
BEARER, WIKIDATA, STREAMGROUP, BROADCASTER). All servers must switch
together.

STREAMGROUP-1 and STREAMGROUP-2 (field, endpoints) need nothing else.
STREAMGROUP-3 (votes) comes after CTRYV. STREAMGROUP-4 needs the server
check to read the list of streams.

STREAMLIMIT-1 and STREAMLIMIT-2 were meant to come before the new
server gets real clients (ROLLOUT, phase 3), because the problem is
new with the streams of 0.8.0. Since 2026-12-11 de1 runs 0.8.1, so
all clients use the list streams already and the package does not
depend on phase 3 anymore.

TAGV comes after V (it uses the voter hash of V-1 and the client IP of V-0)
and shares the exchange between servers with V-3 and CLICKS.

TLS is no condition for the rollout of 0.8.0. It becomes a topic when the
first server of another operator shall go into the public pool (ORG-5).
TLS-1 and TLS-2 are small and can be done at any time.

WIKIDATA-1 to WIKIDATA-3 (field, search, owner header) need nothing else
and touch the same places as BEARER-1, do the two together. WIKIDATA-4
(votes) comes after CTRYV.

---

## ADDFLOOD: A mass import over `/json/add`

Under "Decided" is only what the maintainer said himself. Everything
else is a proposal. The numbers are from the production database on
2026-12-09 (version 0.7.51).

### Problem

- One automatic source added about 15,700 stations in 29 hours. That
  is about 30 % more stations in the index, from one unknown sender.
- The server has nothing that slows such an import down, and nothing
  that tells who it was.
- The values are made by a machine and partly wrong (see "What was
  found").

### Decided

- **Radio Browser shall be a primary source** (2026-12-09). Automatic
  imports are what the maintainer does not want.
- **The best entries are from single people who add their favourite
  streams.** These were always the cleanest.
- **`/json/add` gets limits.** He finds that good.
- **First step: he deletes all stations that do not work**
  (2026-12-09).
- **The update to 0.8.0 has priority** (2026-12-09), because of the
  new features and the solved problems of the sync. It shall come as
  soon as possible.

Not decided yet: what happens with the rest of the import.

Said by the maintainer on 2026-12-09 before that:

- In Grafana the number of stations went up within a short time, by
  about as much as his deletion of duplicates had taken away. His
  first reading: somebody has undone the deletion.
- In November he deleted only duplicates with **exactly the same
  stream url**, and then changed the API so that such a station can
  not be added anymore.
- No upgrade was done yet. The database is still on 0.7.51. The
  upgrade would have been the next step.

### What was found

**It is not the deletion undone.** The protection of November works:

- Of 14,545 new stations with a resolved url (`UrlCache`), 14,543 are
  different from each other.
- Only 18 resolved urls exist both in the import and in an older
  station.
- Only 293 pairs of name and country exist both in the import and
  before it.
- That the size is close to the deletion (about 10,200 removed on
  2026-11-09, about 13,300 more in Grafana now) looks like chance.

**When**

- Start 2026-12-01 09:00, end 2026-12-02 14:00 (time of the database).
  Before and after: 2 to 10 new stations per hour, the normal rate.
- Up to 986 per hour, one every 3.6 seconds. Slow from 02:00 to 04:00
  (about 50 per hour), then fast again.
- About 15,700 of the stations created in this time still exist.
  Grafana shows about 13,300 more. The rest: to check (deleted in the
  same time?).
- Smaller peaks later: 2026-12-04 05:00 to 14:00 (about 480),
  2026-12-06 07:00 (65). They do not have the tags below, so they may
  be another source.

**The handwriting of the source**

- Tags are only geography, in a fixed form: code and name of the
  country and a region (`western-europe`, `rest-europe`, `rest-asia`,
  `south-america`, `central-america`). For the USA: code and name of
  the state and `united states,usa`. At least 10,766 stations have
  such tags (7,138 on 12-01, 3,628 on 12-02), and no station of any
  other day has them.
- The homepage is not a homepage. It is the host of the stream url
  (`https://amperwave.net/`, `https://tinyurl.com/`), or empty.
- Countries: USA about 5,840 (5,080 working, 760 not), Germany 1,036,
  Brazil 890, Colombia 734, Spain 543, and many more.
- Hosts of the stream urls: `stream.zeno.fm` 2,690,
  `playerservices.streamtheworld.com` 1,131, `live.amperwave.net` 714,
  `streaming.live365.com` 497, `listen.radioking.com` 396,
  `stream.laut.fm` 368, `tinyurl.com` 101, `somafm.com` 91.
- Almost all streams work. The cleanup of broken stations will not
  remove them.

**What this probably is** (a reading, not proven)

- A catalogue of another directory, written into Radio Browser by a
  script.
- Many entries are probably other stream urls (another bit rate,
  another format, another host name) of stations that exist already.
  91 urls at `somafm.com` are more than SomaFM has channels. The
  check for the same url can not see that. It is the subject of
  STREAMGROUP, not of a deletion of duplicates.
- A part are very small stations of free platforms (zeno.fm, live365,
  laut.fm, radioking).

### What exists

- `/json/add` refuses a url that exists already (the change of
  November).
- The server deletes broken stations by itself (the cleanup job): a
  station that never worked after `broken-stations-never-working-timeout`
  (default 3 days), a station that worked once after
  `broken-stations-timeout` (default 5 days without a good check). To
  check: the values in production. It deletes with a plain
  `DELETE FROM Station` and removes the history without a station
  afterwards.
- No limit for how many stations one client may add.
- The address of the sender is not stored. The column `IP` was
  removed from `Station` and `StationHistory` by an old migration. It
  is only in logs, if they are still there.
- `ip-blacklist` in the config.
- The address of a client is taken from `X-Forwarded-For` as it is
  (V-0 is open). A sender can write anything into it.
- When a station is deleted, its history is deleted too, and the
  reason is not kept (MISC-3). So the server does not know that a url
  was removed on purpose, and takes it again.
- MET-4 plans metrics for refused new stations.

### Proposed details (suggested, confirm when implementing)

**The decision: keep, repair, or delete**

With "primary source, no automatic imports" (decided), deleting is the
way that fits. The proposal below was "repair" before he said this.
New proposal:

1. First a brake, so that a deletion lasts (ADDFLOOD-3, or the quick
   one in the proxy, ADDFLOOD-3a).
2. Then mark, copy and delete the import.
3. To decide: stations of the import that users use already (clicks
   or votes, ADDFLOOD-0). Delete them too, or keep exactly these? A
   person who voted for a station has in a way added a favourite.
4. If the sender comes back with other addresses and slowly: the
   memory for deleted urls (ADDFLOOD-6).

The three ways, for the record:

- **Keep as it is.** No work. But: wrong homepages, tags that say
  nothing new, new tags like `rest-europe` with thousands of stations
  in the list of tags, stream urls behind a url shortener.
- **Repair** (proposal, if the numbers of ADDFLOOD-0 do not speak
  against it):
  - Empty the homepage where it is only the host of the stream url.
  - Remove the region tags of the import (`western-europe`,
    `rest-europe`, `rest-asia`, ...). Country and state are fields
    already.
  - Delete the stations whose stream url is a url shortener
    (`tinyurl.com`). The owner of the short link can point it
    anywhere later.
  - The streams stay. They work and they are different from what was
    there.
- **Delete the whole import.** Clean, but:
  - About 150 normal additions are in the same time and have to be
    left out (by the handwriting).
  - The same script can add everything again, because the urls are
    then free again. Without a limit or a memory for deleted urls
    (ADDFLOOD-6) the deletion does not last.
  - Users may use these stations already (ADDFLOOD-0).
- One more question for the decision: Radio Browser wants own, free
  and open data. If the source is the catalogue of another directory,
  is a copy of it wanted in the index? Not known where it is from.

**How to mark the import exactly**

- Not by the time alone. First write the uuids into an own table,
  then count, then act:
  - created from 2026-12-01 09:00 to 2026-12-02 15:00, and
  - homepage empty or equal to the host of the stream url, and
  - tags in the form of the handwriting (to complete: the list of
    region words, and forms like `florida,usa`).
- Compare the count with about 15,550 (15,700 minus the normal 150).
  Look at what is in the time but not marked, and at 50 marked ones
  by hand.
- Keep a copy of the marked rows in an own table before anything is
  changed or deleted.
- Repairs are changes of stations. On 0.7.51 direct SQL leaves no
  change entry. With several servers later this matters (they would
  differ). So: do it while there is one server, or do it after 0.8.0
  with the ways that write a change (CS).

**Limits for adding (decided: wanted)**

All values configurable, the numbers are guesses. The measure is what
was decided: a single person who adds favourite streams. Such a person
adds a few stations, not hundreds.

- **Per client address:** at most `add-max-per-hour` (10) and
  `add-max-per-day` (30) new stations. Above: status 429 with
  `Retry-After`. The addresses are kept only for the time of the
  window, in a small table like `IPVoteCheck`, and deleted after it.
  Nothing lasting is stored about a sender.
- **For the whole server:** at most `add-max-total-per-hour` (200).
  Normal are 2 to 10. This also holds when the sender changes its
  address. Above: 429 for everybody until the hour is over. To
  decide: is it fine that an honest user is refused for a short time
  during a flood?
- Both need the real address of the client behind the proxy. That is
  V-0 (trusted proxies). Without it the limit per address can be
  passed with a made up `X-Forwarded-For`. The limit for the whole
  server works without V-0.
- Decentral: every server counts for itself. A flood that one server
  lets in reaches all others with the sync. So the limits are on by
  default.
- Additions over the sync, the static lists and the import of a
  backup (BAK-1) are not counted.

**A quick brake in the proxy, without new code**

- Production is 0.7.51, the limits above are new code. Until they are
  released, Traefik can limit the add path with its `rateLimit`
  middleware, on a route of its own for all forms of the add path
  (every format, GET and POST).
- Per client address: Traefik knows the real address, so this works
  without V-0.
- For the whole server: `rateLimit` counts per source. To check: the
  source can be set to the host name of the request, then all
  requests fall into one count.
- The answer of Traefik is 429 without the message of the API. Fine
  for a start.
- Remove the route when the limits in the server are live, or keep
  it as a second net with higher numbers.

**Say it where people read it**

- One short text in the documentation of `/json/add` and in the FAQ:
  Radio Browser is a primary source. Stations are added by people,
  one by one. Automatic imports of catalogues are not wanted and are
  removed. Who wants to bring in many stations writes first.
- The same sentence, short, in the message of the 429 answer.
- Without this text a sender can not know the rule, and a deletion
  looks like an error to him.

**See it when it happens**

- One log line per added station: time, uuid, address, User-Agent.
  Only in the log, not in the database.
- Metrics: added stations and refused ones by reason (same url,
  invalid, limit per address, limit of the server, host not allowed).
  This extends MET-4, do it there.
- A panel "new stations per hour" in Grafana. The flood was a line
  from 5 to 986.

**Hosts that are not allowed as stream url**

- A list in the config, `add-blocked-hosts`, with a default of known
  url shorteners (`tinyurl.com`, `bit.ly`, ...). `/json/add` refuses
  them with a clear message.
- Not for existing stations. Those are a cleanup of their own.

**A homepage that is only the stream host**

- Rule in `rules::normalize_station` (as NORM): if the homepage is
  the same host as the stream url and has no path, store it empty.
  With an own source name for the change, for example
  `homepage-stream-host`.
- To decide: some small stations really have the page on the same
  host. With "no path" most of them are still hit. Maybe only for
  known streaming platforms (list in the config).

**A memory for urls that were deleted on purpose**

- Only needed if stations are deleted for a reason other than
  "broken".
- A table with the url (or its hash), the reason and the time.
  `/json/add` refuses a url that is in it. An end date, configurable,
  so that a url can come back some day.
- It has to be the same on all servers, so it has to be part of the
  sync. That makes it the biggest piece of this package. It also
  answers MISC-3 (deletions leave no trace).

### ADDFLOOD-0a: Delete the stations that do not work (decided, first step)

- Count first: the stations of the import with `LastCheckOK=0`, and
  those with an empty `UrlCache` (about 1,150 had none on
  2026-12-09).
- The cleanup job does the same by itself after some days (see "What
  exists"). The import is 8 days old, so the ones that never worked
  are probably gone already. What is left with `LastCheckOK=0` has
  worked at least once. Deleting by hand only makes it happen sooner.
- Keep a copy of the rows in an own table before deleting.
- Delete as the cleanup job does it. The history without a station
  is removed by the job afterwards.

### ADDFLOOD-0: Numbers before the decision

- Are the stations used already: how many of the import have clicks
  or votes
  (`SELECT SUM(clickcount>0), SUM(Votes>0) FROM Station WHERE ...`).
- The logs of the API pods (or Loki, or Traefik if its access log is
  on) for `/json/add` in the time: address and User-Agent. If the
  logs are gone: watch the next peak.
- Complete the list of region words in the tags, and count again.
- Why Grafana shows about 2,400 fewer than were created.
- What the peaks of 12-04 and 12-06 are.
- Take 50 stations of the import and look whether the station exists
  already with another stream url.

### ADDFLOOD-1: Decide

Keep, repair or delete. And: write to the sender, if the User-Agent or
the address gives a contact? A sender who wants to bring in a whole
catalogue could do it in a way that is agreed.

### ADDFLOOD-2: Carry out the decision

Mark (own table with the uuids), copy, then repair or delete. On one
server, before a second one gets the data.

### ADDFLOOD-3a: The quick brake in Traefik

Now, on 0.7.51. Before the import is deleted.

### ADDFLOOD-3: Limit for the whole server

`add-max-total-per-hour`. Small, needs nothing else. First of the
limits in the code.

### ADDFLOOD-3b: The text in the documentation and the FAQ

See "Say it where people read it".

### ADDFLOOD-4: Limit per client address

After V-0. With the table for the window and its cleanup.

### ADDFLOOD-5: Log line, hosts that are not allowed

The log line per added station. `add-blocked-hosts`. The metrics go
to MET-4.

### ADDFLOOD-6: Memory for deleted urls (only if needed)

Only if ADDFLOOD-1 says "delete", or when the next deletion on purpose
comes. Design it together with the sync.

### ADDFLOOD-7: Homepage rule (only if wanted)

See above.

### Open decisions

- The import that is there: delete it (the proposal now), and what
  about its stations that have clicks or votes (ADDFLOOD-1)?
- The numbers of the limits: 10 per hour and 30 per day per address,
  200 per hour for the server.
- The rest of the import: decide before a second server gets the
  data, or after the update? Before is one statement on one
  database. After, every server needs it, or a way that the sync
  carries.
- May the limit of the server refuse honest users for a short time?
- The homepage rule: wanted, and for which hosts?
- The memory for deleted urls: wanted now, or only when needed?

### Not part of it

- Several streams of the same station (STREAMGROUP).
- Changes of stations by users and votes on them (TAGV and the
  others).
- Duplicates with the same url. That is solved since November.
- An alarm. The panel in Grafana is enough for now.

---

## LISTS: The replace lists come from a central place

Talked about on 2026-12-11. Under "Decided" is only what the
maintainer said himself.

### What the maintainer said

- The big lists (state replace with some thousand entries, ..) are
  not packaged with the API. He puts them on a central location that
  he manages, all servers load them from there by url.
- Reason: they must be updated without a new release of the API, and
  he does not want a list with 5,000 entries in the package.
- The files in `etc/` of the repository are small defaults on
  purpose. `etc/state-replace.csv` was cleaned for 0.8.0 (`08ba560`)
  and only has values that are no state in any country.
- `tag-replace.csv` and `delete.csv` on the central location are
  empty on purpose, he cleaned them (2026-12-11). "loaded 0 items" in
  the log of a server is right for these two.

### Problem

- Since 0.8.0 a state that is not found in the ISO 3166-2 list of the
  country is removed (`align_state` in `src/rules/mod.rs`, source
  `state-unknown`). The state replace list is what translates
  "Bavaria" to "Bayern" before that. So the list is a part of the
  rule now: without it the rule removes states that are right.
- `load_all_extra_configs` (`src/config/mod.rs`): if a reload fails,
  the old list stays. That is fine. But if the server starts and can
  not reach the url, the list is empty until the next load that
  works, and there is only a warning.
- In that time every station that is checked and has a state that
  needs the list loses its state, as a normal change that the other
  servers pull. On fi1 about 12,000 changes had the source
  `state-replace` (2026-12-11), that is the size of it.
- An answer that is wrong but can be parsed (empty file after an
  upload that failed, error page with status 200) replaces the good
  list in the same way. Not solved, see below.

### Decided

- **No state is removed as unknown until the state replace list was
  loaded once** (2026-12-11). Done, see LISTS-1.
- The central location stays. The servers trust it, the maintainer
  manages it. Nothing refuses a list because it got smaller.

### LISTS-1: Keep states while the list is missing

**Done on 2026-12-11**, released with 0.8.1.

- `ReplaceTables` has `state_replace_missing`. `from_config` sets it
  if the table was never loaded in this process. `align_state` keeps
  a state then instead of removing it, and writes one warning.
- What is found in the ISO 3166-2 list directly (name, code, part of
  a text) is still assigned. Only the removal waits.
- A list that was loaded and is empty counts as loaded: that is the
  will of who manages it.
- A server that has no state replace file at all (wrong path) never
  removes a state. The warning in the log says so.
- Unit test `state_is_kept_while_the_state_replace_table_is_missing`.
  Not tried with a real server and a url that is down.

### Proposals, not decided

- Keep the last good download on disk and use it at start if the url
  can not be reached. Needs a directory the server may write to.
- Package the full list as a fallback that the central one replaces.
  The maintainer does not want to package it (see above), so only if
  that changes.
- The same question for the other lists that are loaded by url: tag
  replace, language replace, language to code, ISO 3166-2, the static
  update list and the deletion list. What does a server do wrong
  while one of them is empty? Not looked at. For the ISO list
  `align_state` is safe already (a missing list removes nothing).
- A list that arrives broken (empty file, error page). A minimum of
  content, or a line at the end of the file that says "complete".

---

## CHKSTUCK: A station that can not be written blocks the check

Found on 2026-12-11 on de1 (0.7.51) and fi1 (0.8.0), from the log of
the worker and the public API. Under "Decided" is only what the
maintainer said himself. Everything else is a proposal.

### Problem

- Since 2026-12-04 the check of de1 does nearly nothing: 48,132
  stations were checked on 12-02, 727 on 12-03, and 57 to 587 per day
  since then. About 63,000 stations have no check since 12-01/02.
- The reason are 4 stations with the url
  `https://httpbin.org/anything/...`. That url answers with the
  request as JSON. The check reads the JSON as a playlist and follows
  every line as a new url, which answers with JSON again, down to
  `max-depth` (5). One check makes some hundred requests and takes
  about 3 minutes. The log is full of "found self reference in
  playlist".
- The log of all these steps is written as one text into
  `StationCheckStep.Error` (`TEXT`, 64 KB). It is longer, the insert
  fails with `Data too long for column 'Error'`.
- `write_station_result` in `src/check/check.rs` writes in this
  order: the check (`insert_checks`), the steps
  (`insert_station_check_steps`), the station
  (`update_station_with_check_data`). The second fails, so the third
  never runs and `LastLocalCheckTime` stays `NULL`.
- `dbcheck` takes the stations that were never checked first
  (`get_unchecked_stations`), and only if there are none the ones
  that are due (`get_stations_to_check`). So every round is the same
  4 stations ("4 of 4 stations failed to be written"), about every 3
  minutes, forever. New stations are still checked, because they are
  in the same round. Nothing else is.
- Every round leaves a row in `StationCheckHistory` for each of the 4
  stations (the first insert works). The other servers pull these.
- fi1 has the same code. After the fill all its stations counted as
  never checked, it worked through them at random. When only the 4
  are left, it stops like de1 (expected for 2026-12-11, about 09:45
  UTC).

### What was found

- 13 stations with a name that starts with `ARTEX`, added between
  2026-12-03 and 2026-12-10. 11 point to `httpbin.org`, 2 to
  `http://127.0.0.1:9/`. The names and urls say what was tested:
  - `response-headers?...icy-name=...`: can stream headers overwrite
    the data of a station.
  - `redirect-to?url=...` and `127.0.0.1`: does the check follow to
    any address, also inside of the network of the server.
  - `anything/...LEAKKEY...`, `...CONTENTMARKER`: does the content of
    an answer show up in the API. `/json/checksteps` is empty for
    these stations, because the insert fails.
  - 10 of the 11 have 171 to 216 votes on de1. So the limit of one
    vote per address was passed. Probably over `X-Forwarded-For`
    (MISC-1, V-0), not tested.
- It looks like somebody who tests the check, not like an attack on
  the service. The stop of the check is a side effect of the bug
  above.
- The uuids of the 4 that block: `9921c13a-ee5c-49b3-9f65-e49be5097559`,
  `68b9cf15-320f-45c2-8871-d59530695289`,
  `e1266076-5827-4948-ac46-4e0865322233`,
  `a6bb10f1-9bca-4c0f-b111-a6b00796b92d`.

### Decided

- The 13 stations are deleted by hand on both servers (2026-12-11).
- The changes in the code get an own work package (this one).
- **CHKSTUCK-1 is released at once as 0.8.1** (2026-12-11), together
  with the fix of the category lists. It does not wait for
  CHKSTUCK-2.
- **Defaults: 16 KB for the log of a step, 20 requests per check**
  (2026-12-11), both as config options (`check-step-log-max-size`,
  `check-max-requests`).
- **Only a real playlist is followed** (2026-12-11): a playlist
  content type, or a content that starts like m3u, pls, asx or xspf.
  JSON, html and plain text are no playlists, the station is broken.
  The limit of requests stays as the safety net. Known risk: stations
  that send a bare list of urls as `text/plain` do not work anymore.
  Count them before the release (CHKSTUCK-2).
- **Private addresses are refused in the check and in `/json/add`**
  (2026-12-11). The check refuses loopback, link local and private
  ranges for the first url and for every redirect and playlist entry,
  after the name is resolved. `/json/add` refuses a url that is such
  an address itself. On by default, with an option to allow them for
  tests and private setups.
- **Nothing is done about the sender** (2026-12-11). No search in the
  logs, no block, no mail. The fixes in the code are the answer. If
  the four stations with `httpbin.org/anything` come back before
  0.8.1 is out, they are deleted by hand again
  (`delete-artex-stations.sql` was the statement, with the new
  uuids).

### What exists

- `dbcheck`, `dbcheck_internal`, `flatten_check_result` and
  `write_station_result` in `src/check/check.rs`. One station that
  fails does not stop the others of the same round already (0.7.51
  has this too).
- `flatten_check_result` makes one step per check, with the whole log
  of the library joined by line breaks as `error`.
- The check itself is `av_stream_info_rust::check` (crate
  `av-stream-info-rust` 0.13.2, by the maintainer). It gets
  `max-depth` and `retries`. It has no limit for the number of
  requests of one check and no limit for the number of entries of a
  playlist. To check in the crate.
- `get_unchecked_stations` and `get_stations_to_check` in
  `src/db/db_mysql/mod.rs`, both `ORDER BY RAND()`.
- `recheck-stations` and `recheck-interval` in the config.

### Proposed details (suggested, confirm when implementing)

**1. A station is always marked as checked**

- `update_station_with_check_data` must run also when the steps can
  not be written. Order: check, station, then the steps. An error of
  the steps is logged and counted, nothing more.
- If the check itself can not be written (`insert_checks` fails), the
  station still gets `LastLocalCheckTime`, with the result "broken".
  Otherwise the same loop comes back with another error.
- Rule behind it: whatever a stream answers, the station leaves the
  queue for one `recheck-interval`.

**2. The log of the steps has a length**

- Cut `error` before the insert. New option
  `check-step-log-max-size`, default 16 KB. Cut at a character
  border and end with a mark (`... (cut)`), so it can be seen.
- Url of a step: `StationCheckStep.Url` is `TEXT` too, cut the same
  way.
- No migration needed.

**3. One check has a limit for requests** (in `av-stream-info-rust`)

- A total number of requests per check, for example 20, as a
  parameter next to `max_depth`. When it is reached the check ends as
  broken with the reason in the log. New option `check-max-requests`.
- A playlist is only followed if it looks like one (decided): the
  content type or the first bytes (`#EXTM3U`, `[playlist]`, xml of
  asx / xspf). A JSON answer is not a playlist. This removes the case
  at the root, the limit of requests stays as the safety net.
- A limit for the size of an answer that is read as a playlist, if
  the crate has none.

**4. Never checked stations do not have the right of way alone**

- Today a full queue of never checked stations (after a fill by pull:
  all of them) keeps the due ones waiting. That is fine. But the
  round should not depend on one list: take the never checked ones
  first and fill the rest of the round with due ones.
- With point 1 this is not needed for the bug. It makes the check
  more even after a fill.

**5. See it**

- Metrics: `check_write_errors` (counter, label `step`: `check`,
  `steps`, `station`), `check_duration_seconds` per station
  (histogram), `checks_done` (counter). An alert in Grafana if
  `checks_done` stays near 0 for some hours. With these the stop of
  12-04 would have been seen on the first day. Fits to MET-1 and
  JOBS.
- A warning in the log if the same station is in the round for the
  third time in a row.

**6. Addresses the check does not go to**

- The check follows redirects and playlist entries to any address,
  also `127.0.0.1` and the addresses of the cluster. What comes back
  is partly visible in the API (`url_resolved`, `/json/checksteps`,
  headers that overwrite station data).
- Proposal: the check refuses loopback, link local and private
  ranges (IPv4 and IPv6), for the first url and for every further
  one, after the name is resolved. On by default, option
  `check-allow-private-addresses` for tests and for servers in a
  private network.
- `/json/add` refuses such urls at once (fits to `add-blocked-hosts`
  of ADDFLOOD-5). `httpbin.org` and similar echo services can go
  into that list.

### CHKSTUCK-0: Clean up by hand (no code)

- Delete the 13 stations on de1, then on fi1 (the maintainer has the
  SQL). First de1, so that it writes no new checks that fi1 pulls.
- Afterwards look at `stations_todo` of fi1 and at the number of
  checks per day of de1 (`/json/checks`).
- de1 needs about 1.5 days for one round of all stations. Many
  stations get their first result after 9 days then: expect more
  broken stations than usual, and changes by stream headers that
  waited.

**Done on 2026-12-11.** The 13 stations are deleted on de1 and fi1
(`StationHistory` and `Station`, the rest by the foreign keys). de1
checks about 3,200 stations per hour again, fi1 finished its first
round. Two of the stations (`ARTEX-6145-CHAIN`, `ARTEX6145UNIQ7F3A9Q`,
`http://127.0.0.1:9/..`) were added again 35 to 40 minutes later with
new uuids. They do not block. If the four with `httpbin.org/anything`
come back, the check stops again until CHKSTUCK-1 is released.

### CHKSTUCK-1: Mark as checked, cut the log

Points 1 and 2. Small, only this repository. Test: a station whose
steps can not be written (log longer than the limit, and a forced
error of the insert) is not in the next round.

**Done on 2026-12-11**, on master, for 0.8.1. Not released yet.

- `write_station_result` in `src/check/check.rs`. Order: changes of
  the station, check, check data of the station (this sets
  `LastLocalCheckTime`), steps. No error ends it early:
  - the changes of the station fail: logged, the check is written;
  - the check fails: a check with the result "broken" and the same
    uuid is written instead;
  - the check data fails: the data of a broken check is written
    instead (only the times and `LastCheckOk`, no codec, no url);
  - the steps fail: logged.
- Only if also the last of these fails (database away), the station
  is not marked. Then the log has "dbcheck: N of M stations could not
  be marked as checked" as error. A line to alert on.
- The writes go through the small trait `CheckResultWriter`, so the
  order and every error are unit tests without a database
  (`cargo test check::`).
- `cut_steps`: log and url of a step are cut to
  `check-step-log-max-size` bytes (`CHECK_STEP_LOG_MAX_SIZE`, default
  16384), at a character border, with `... (cut)` at the end. Never
  more than 65535, whatever the config says.
- `scripts/check-stuck-test.sh` with a real database (`DBPORT`), and
  `/echo/..` in `scripts/test-helper-server.py` that answers like
  `httpbin.org/anything`. 14 of 14 pass. With the code of 0.8.0 the
  same script fails in 11 points: the station is checked 10 times in
  a minute and never marked.
- Seen in the test: one check of the echo station makes about 6,000
  requests to the helper server (retries 1). That is what CHKSTUCK-2
  has to stop, the station does not block anymore but every check of
  it is still expensive for the other side.
- Not done here: the counter `check_write_errors` (CHKSTUCK-4), the
  option in `/json/config`.
- `cargo test` has one test that fails, also without this change:
  `rules::tests::state_replace_table_of_the_repository`. Not looked
  at.

### CHKSTUCK-2: Limit of requests and playlist detection

Point 3, in `av-stream-info-rust`, then the new version and the
options here. Test with a local server that answers like
`httpbin.org/anything` (extend `scripts/test-helper-server.py`): the
check ends after the limit and takes seconds, not minutes.

#### Found in the worker log of fi1 (2026-12-11, 0.8.1, proposals)

fi1 ran with `recheck-interval = "1day"` for a short test, so its
checker did full rounds. Both points are in 0.8.1 but not from 0.8.1:
the release changed only how results are written. de1 (0.7.51) has
rounds of the same length. Not compared line by line with 0.7.51.

Why it matters: the maintainer rechecks only every 4 days because
station owners complained about daily checks and some blocked the
address of the server (said on 2026-12-11). Every request to a
station that is not needed goes against that.

1. **A header value that is not ASCII costs 3 requests instead of 1.**
   - `av-stream-info-rust` 0.13.2, `src/request.rs:117`:
     `value.to_str()?` fails for every response header value with
     bytes outside of visible ASCII (a station name with umlauts or
     accents). In the log: `err1 .. ToStrError`, then
     `err2 .. ToStrError`.
   - The second attempt is the same request with tolerant header
     parsing and fails in the same way. The third (`new_fallback`,
     raw read) works, no `err3` follows. The check ends fine, but the
     station got three connections.
   - Round 1 on fi1: 7 of 100 stations.
   - Proposal: read the value tolerant in the library (lossy
     conversion) instead of failing. Then one request is enough. To
     check before: in which encoding the values come (UTF-8, Latin-1),
     and that the metadata of the station does not change in a bad
     way (rules of HARDEN for header values apply).
2. **One station that does not answer sets the length of the round.**
   - Example `https://s2.mexside.net/8314/;` in round 1: four attempts
     of 10 seconds (`tcp-timeout`), then the whole chain again because
     `retries` is 1. About 100 seconds and up to 8 requests for one
     station.
   - The other 99 stations were done after about 30 seconds. Results
     are written when the round is complete, so the round waited.
     Rounds took about 2 minutes (17:24:18 to 17:26:15), that is about
     3,000 stations per hour.
   - Proposals, not decided: a time limit per station for the whole
     check; no second pass of the chain when no attempt got any
     answer; fewer of the four attempts when the first error is a
     timeout or a refused connection (the other attempts differ only
     in how the answer is parsed). The limit of 20 requests of
     CHKSTUCK-2 does not help here, 8 is below it.
   - Is it a problem? Not for the speed: with 4 days about 700
     stations per hour must be checked (68,000 in 96 hours), the
     check does about 3,000. It is about requests that bring nothing.
   - Recommendation of Claude (2026-12-11, the maintainer asked
     whether more parallel checks or a timeout of 5 seconds help):
     1. Stop after the first attempt if nothing connected (timeout
        while connecting, refused, name not found). 10 seconds and 1
        request instead of 40 seconds and 4. Slow stations that
        answer are not touched. Do this one, in the library.
     2. Do not wait for the slowest station: a free slot takes the
        next station at once. More `concurrency` alone does not help,
        the round still waits. Bigger change, close to CHKSTUCK-3.
        Only if the speed becomes a problem.
     3. Two timeouts: a short one to connect (about 5 seconds), the
        10 seconds stay for the answer. Not checked whether the
        library can do that today.
     - Not: one timeout of 5 seconds for all. The maintainer saw
       stations that react really poorly, a working station marked
       as broken is worse than a long round.
     - Not: remove `retries`. The second pass protects against a
       short problem of the own network.
   - Decided on 2026-12-11: none of this is part of the library
     release 0.14.0 of CHK-0. That release gives a failed request a
     kind (name not found, refused, timeout while connecting, ...).
     "Nothing connected" of recommendation 1 can be built on it.

#### Found in the code of the two libraries (2026-12-12, proposals)

Read on 2026-12-12: `playlist-decoder` 0.10.1 (whole crate) and
`src/request.rs`, `src/streamcheck.rs`, `src/lib.rs` of
`av-stream-info-rust` 0.13.2. Both directories are the same as the
crates on crates.io. Points 1 to 5 were tried with
`playlist_decoder::decode` in a scratch project, points 6 and 7 are
from reading only. Nothing is changed.

`playlist-decoder`:

1. **There is no "this is not a playlist".** `decode` looks for
   `<playlist`, `<asx` and `[playlist]` anywhere in the content.
   Everything else is read as m3u, and m3u takes every line that does
   not start with `#` as a url (`src/m3u.rs`). JSON of 7 lines gives 7
   "urls" (`{`, `"args": {},`, ..), an html page the same.
   `av-stream-info-rust` joins them to the url of the answer, so they
   are requests to the same host. Together with `get_type`
   (`streamcheck.rs:131`: every answer with a `Content-Length` that is
   no known stream type is a playlist) this is the root of CHKSTUCK.
   - Proposal: the detection that is decided ("a content that starts
     like m3u, pls, asx or xspf") becomes a function of this crate
     (for example `detect(content) -> Option<PlaylistType>`), because
     the formats are known here. `av-stream-info-rust` asks it before
     it decodes. That makes CHKSTUCK-2 a change in three repositories
     with two releases on crates.io: `playlist-decoder` ->
     `av-stream-info-rust` -> backend.
   - Proposal for the known risk of the decision (a bare list of urls
     as `text/plain`): a content without a head is still a playlist if
     every line that is not empty and no comment is an absolute
     `http://` or `https://` url. JSON, html and text are refused all
     the same, the bare lists keep working. Not decided.
2. **The order of a playlist is lost, and it is another one on every
   run.** `decode` collects the urls in a `HashSet` (`lib.rs:43`),
   `pls::decode` in a `HashMap` (`pls.rs:14`). Six urls of an m3u came
   back as 1 3 2 5 4 6, then as 4 2 1 6 3 5.
   - `decode_playlist` in `av-stream-info-rust` takes the first 10 of
     this order and the check returns the first stream that works. So
     for a playlist with a main stream and fallback streams it is
     chance which one is checked: `url_resolved`, codec and bitrate
     can change from check to check without a change at the station,
     and dead entries can be tried before the one that works (more
     requests). Of a playlist with more than 10 entries a random part
     is checked.
   - Proposal: keep the order of the file (a `Vec`, a duplicate is
     left out; pls sorted by the number of `File<n>`). Not counted how
     many stations have a playlist with more than one entry.
3. **xspf: `identifier` is returned as a url** (`lib.rs:52`). In xspf
   it names the track (it can be a page of MusicBrainz), `location`
   is the address. The check sends a request to it, to a third party
   or as a relative path to the host of the station. Proposal: only
   `location`.
4. **Broken xml is no error.** `asx.rs:71` and `xspf.rs:81` print
   `Error at position ..` to stdout with `println!` and return what
   was found until then as `Ok`. In the worker this is a line without
   level and without station. Proposal: no `println!`, the error or
   the partial list is the choice of the caller.
5. **m3u does not trim and returns empty lines.** `av-stream-info-rust`
   filters the empty ones. Small.
6. Small: `xspf.rs` looks for `asx/entry/ref` in attributes (copied
   from `asx.rs`, never true). `src/bin/check.rs` tests
   `is_content_hls` with an empty string. No README, no changelog, 7
   tests, none with content that is no playlist. `repository` in
   `Cargo.toml` points to GitHub.

`av-stream-info-rust`, seen on the way, both count for CHKSTUCK-2:

7. **Every request that works is followed by a second one with the
   other scheme** (`request.rs:147`, `swap_scheme`, since `15d015c` of
   2025-06-01): `http://host:8000/x` is asked again as
   `https://host:8000/x`, to fill `HasHttp` / `HasHttps` of the
   result. The backend does not read these two fields. So a check
   that needs one request sends two, and the second waits for an
   answer on a port that often does not speak the other protocol.
   SCHEME, "What exists", says the check tests exactly one url per
   station: that is not what the library does.
   - To decide with CHKSTUCK-2: does this request count for
     `check-max-requests`, and is it sent at all as long as nothing
     reads the result (ground rule: as few requests as possible).
     Proposal: off by default, a parameter for SCHEME to switch it on.
8. **The size of an answer has a limit only without
   `Content-Length`.** `request.rs:123`:
   `max_bytes = content_length.unwrap_or(4096)`. With the header the
   whole body is read into memory, before the type is known, whatever
   it is: a file of 200 MB is read as far as `tcp-timeout` allows, per
   check and per parallel check. This is the "limit for the size of an
   answer" of point 3 above: the crate has none. Proposal: a fixed
   upper limit (for example 64 KB, a playlist is small), as a
   parameter.

### CHKSTUCK-3: Fill the round

Point 4.

### CHKSTUCK-4: Metrics and warning

Point 5, panels in `deployment/grafana-dashboard.json`.

### CHKSTUCK-5: Private addresses

Point 6 (decided).

### CHKSTUCK-6: Docs

`CHANGELOG.md`, `etc/config-example.toml`, `static/docs.hbs`.

### Open decisions

- The points decided on 2026-12-11 are under "Decided".
- New on 2026-12-11 from the log of fi1 (see CHKSTUCK-2): read header
  values that are not ASCII tolerant in `av-stream-info-rust`, yes or
  no, and what the station name becomes then.
- What to do with a station that does not answer: time limit per
  station, no second pass, fewer attempts. Which of them, and the
  values.
- New on 2026-12-12 from the code of the libraries (see CHKSTUCK-2,
  "Found in the code of the two libraries"):
  - Is a bare list of absolute urls without a head still a playlist
    (point 1)? It would take the known risk out of the decision of
    2026-12-11.
  - The playlist detection as a function of `playlist-decoder`, with
    an own release of that crate, or only in `av-stream-info-rust`.
  - The order of a playlist is kept (point 2), `identifier` of xspf
    is no url (point 3).
  - The second request with the other scheme (point 7): off until
    SCHEME needs it, or counted for the limit.
  - The value of the upper limit for the size of an answer (point 8).
- Asked on 2026-12-12, not answered yet: CHK-1 shows status, content
  type and final url per step, also for addresses inside of the
  network of the server as long as CHKSTUCK-5 is missing. Does the
  refusal of private addresses go into the library release 0.14.0
  (decided: only reasons and steps), or does CHK-1 wait for the
  library release after it?

### Not part of it

- Limits for `/json/add` (ADDFLOOD).
- Votes and the client address (V-0, MISC-1). The votes of the test
  stations are a reason to do V-0 soon.
- Which headers of a stream may overwrite station data (PREC).

---

## HARDEN: Data from outside is checked before it goes into the database

Asked for by the maintainer on 2026-12-11, after CHKSTUCK. Under
"Decided" is only what he said himself. Everything else is a proposal.
The list under "What was found" is from reading the code, nothing of
it was tried out.

### Problem

- CHKSTUCK: the answer of one stream was longer than a column. The
  insert failed, the station stayed first in the queue, the check of
  all stations stopped for a week. Nobody noticed.
- It is the third time the same kind of thing shows up: a list of
  languages longer than the column (LANG), a broken item that stops a
  batch of the pull (BATCH), and now the log of a check.
- Each one was repaired where it showed. There is no common place
  where data from outside is made to fit, and no rule that a job goes
  on when one item fails.

### Decided

- **A single problem in a single station must never stop all
  checks** (2026-12-11).
- **All data from outside is treated as maybe bad.** The code checks
  more before it inserts into the database (2026-12-11).
- Both are ground rules now, see the start of this file.
- **Pulled data is taken as it is** (2026-12-11). No cutting and no
  cleaning of what another server sends. Only: the pull must not stop
  when an item can not be written (BATCH). Reason: pull means full
  trust, and the servers shall not drift apart.
- **`/json/add` refuses a value that is too long, a stream header
  is cut** (2026-12-11). Same lengths for both ways in.
  - `/json/add` answers `ok: false` with a message that names the
    field and the limit, as it does for urls today (`check_max_len`:
    "name is longer than 400 chars"). Who adds a station shall be
    told what is wrong and not get a station that was cut silently.
  - A value from a stream header is cut to the limit. The header is
    not ignored. Nobody reads an answer there.
  - The rule behind it: where somebody can read the answer the value
    is refused, where nobody can it is cut.
  - On the same day the maintainer first said "cut in `/json/add`
    too" and took it back. Do not open it again.
- **A homepage or favicon from a stream header that is too long is
  not used, and the check shows an error for it** (2026-12-11). Only
  this one value is left out, the other headers of the check still
  apply and the station keeps the value it had. The owner of the
  stream shall get the information that is needed to repair it:
  which header, how long it was, which limit.
- **A single tag has no limit of its own** (2026-12-11). Only the
  whole list of tags is limited (1000). A long tag is stored and
  stays out of `/json/tags` as today (`max-cache-item-len`).
- **The counter of failures in a row is a column of `Station`**
  (2026-12-11), not an own table.
- **The limits are just above the data of today** (2026-12-11): name
  400 characters, tags 1000 in total (a single tag has no limit),
  language
  250, state 250, urls 1000 as today (`max-url-len`). All as config
  options. They apply to `/json/add` and to values from stream
  headers. Measured on fi1 on 2026-12-11 (68,078 stations): longest
  name 399, tags 891, language 117, state 44, url 932. Over the
  limit today are only 2 homepages (longest 1,514) and 9 favicons
  (longest 7,795). They came in before the limit or by pull and stay
  as they are until something writes the field again.

### What exists

- `/json/add`: `check_max_len` for url, homepage and favicon
  (`src/db/db_mysql/mod.rs`), `fix_url`, `fix_multi_field`, the
  normalizers of NORM.
- The check writes station by station, one failing station does not
  stop the others of the round (`dbcheck` in `src/check/check.rs`).
  But the failing one is not marked (CHKSTUCK).
- `sanitize_remote_source` for the source of a pulled change
  (`src/rules/mod.rs`).
- `scripts/language-length-test.sh`: a value that is too long on
  every way into the database, for one field (LANG). The pattern for
  the tests of this package.

### What was found

**Ways in** (everything that is not written by this code itself):

| Way in | Who controls the data | Where it is written |
|---|---|---|
| `/json/add` | anybody | `Station`, `StationHistory` |
| The check: http headers, icy headers, playlists, redirects of a stream | the owner of any url that somebody added | `StationCheckHistory`, `StationCheckStep`, `Station` (codec, bitrate, `UrlCache`, and all station fields if the headers overwrite them) |
| Favicon search: the html of the homepage | the owner of the homepage | `Station.Favicon` |
| Status pages of streaming servers (`check-servers`) | the owner of the server | `StreamingServers` |
| Pull from other servers | the other server, and through it everything above (an old server does not check what a new one checks) | all tables |
| Clicks and votes: the address of the client from a header | anybody | `StationClick.IP`, `IPVoteCheck.IP` |
| Files loaded by url: replace tables, static list | the maintainer | memory, then `Station` |

**Columns that are narrower than what can come in** (to check one by
one in HARDEN-0, the widths are from `migrations.rs`):

- `StationCheckStep.Error`, `Url`: `TEXT` (64 KB). The case of
  CHKSTUCK.
- `Station.Codec`, `StationCheckHistory.Codec`: `VARCHAR(20)`, from
  the content type of the stream.
- `StationCheckHistory`: the fields from the stream headers (name,
  description, tags, homepage, favicon, country code, subdivision
  code, server software, language codes). Some are `VARCHAR` with a
  few characters.
- `StreamingServers`: `Error VARCHAR(50)`, `Url VARCHAR(300)`,
  `Admin VARCHAR(200)`, `Software VARCHAR(200)`,
  `Location VARCHAR(500)`, all from the status page of a foreign
  server. `update_streaming_servers` writes a whole batch with one
  statement.
- `StationClick.IP VARCHAR(50)`, `IPVoteCheck.IP VARCHAR(15)` in the
  first migration: what happens with a long `X-Forwarded-For`
  (MISC-1, V-0).
- `Station.Name`, `Tags`, `Url`, .. are `TEXT`: 64 KB is the only
  limit for most of them on the way in by pull.

**Loops where one item stops the rest:**

- The check: solved for the round, not for the queue (CHKSTUCK-1).
- The pull (`pull_server` in `src/pull/mod.rs`): every write ends
  the pull of this server with `?`, and the last id is not moved. The
  next pull gets the same batch and fails again. This is the same
  loop as CHKSTUCK, for the sync (BATCH).
- `checkserver::do_check`: to check.
- The cleanup jobs: to check.

### Proposed details (suggested, confirm when implementing)

Points 1 and 2 are for `/json/add`, the check and the streaming
servers. Pulled data is not fitted (decided).

**1. One place where a record is made to fit**

- A module (for example `src/limits.rs`) with one function per record
  that is written: check, check step, station, change, streaming
  server, click. It gets the record and returns it fitted, or an
  error that says which field.
- The limits are constants next to the function, one per column, and
  a unit test compares them with the schema (reads the widths from a
  test database), so that a migration can not forget them.
- Every insert of data from outside goes through it. The functions of
  `DbConnectionWrite` call it themselves, so no caller can skip it.

**2. Cut or refuse, by the kind of the field**

- Text that is only shown (log of a step, server software, admin,
  description from a header): cut at a character border, with a mark
  at the end.
- Text that means something (name, tags, language, state): the
  limits of "Decided", the same for `/json/add` and for values from
  stream headers. `/json/add` refuses a value that is too long and
  says which field and which limit, a stream header is cut
  (decided).
- This changes what `/json/add` does today: name, tags, language and
  state are stored in any length now, only url, homepage and favicon
  have a limit (`max-url-len`). It is a change of an existing
  endpoint, decided by the maintainer. It goes into `CHANGELOG.md`
  and `static/docs.hbs` with the release that brings it, and the
  docs get the list of limits.
- Identity (uuid, url, change uuid): never cut. Refuse the item. A
  cut url is another url.
- Control characters and line breaks are removed from every text
  field (see the note about VLC in ROLLOUT).
- Numbers (bitrate, coordinates): range checks (GEOVAL for the
  coordinates).

**3. Every job goes on**

- Rule for every loop over items: an item that fails is logged with
  its id and counted, the loop goes on, and the item is put aside so
  that it is not the first one again. "Put aside" depends on the job:
  - check: `LastLocalCheckTime` is set (CHKSTUCK-1).
  - pull: the batch is split, the item that fails alone is skipped
    and the last id moves on (BATCH).
  - server check: `UpdatedAt` is set.
- No job may read "the next items" by a rule that gives the same
  items again after a failure.
- A counter of failures in a row per station (a column of `Station`,
  decided, for example `CheckFailCount`, 0 after a success), and from
  3 on the station waits longer each time. So a station
  that always fails costs one try per day, not one per round.

**4. Limits for the work itself, not only for the data**

- Time and number of requests per check (CHKSTUCK-2), size of an
  answer that is read into memory (playlist, html of a homepage,
  status page, favicon), size of a pulled batch in bytes.
- A time limit for one whole round, so that a round that hangs is
  seen and ended.

**5. See it**

- `rejected_items{job,reason}` and `cut_fields{table,field}` as
  counters, `job_last_success_seconds{job}` as gauge (fits to JOBS
  and MET-1). An alert if a job had no success for some hours.
- With the last one alone the stop of 2026-12-04 would have been seen
  on the same day.

**6. Tests**

- One script like `scripts/language-length-test.sh`, but for every
  way in and every text field: a value that is too long, one with
  control characters, one that is not UTF-8, an empty one. Expected:
  the item is cut or refused, the job goes on, the next item is
  written.
- A stream of `scripts/test-helper-server.py` that answers badly on
  purpose: endless headers, a playlist that points to itself, an
  echo like `httpbin.org/anything`, a body that never ends.
- Two servers: the old one sends an item the new one refuses. The
  pull goes on.

### HARDEN-0: The list (no code)

Complete the two lists of "What was found": every column with its
width, the source of the value, and what happens today if it is too
long (cut silently by the database, error, checked before). Needs
the `sql_mode` of production: with strict mode a long value is an
error, without it is cut silently.

### HARDEN-1: The check

CHKSTUCK-1 and CHKSTUCK-2. They are the first use of the rules and
stay in their own package.

### HARDEN-2: The module and the check tables

Point 1 and 2 for `StationCheckHistory`, `StationCheckStep` and the
fields of `Station` that the check writes.

### HARDEN-3: Streaming servers

Point 1 to 3 for `StreamingServers` and `checkserver::do_check`.

### HARDEN-4: The pull

Together with BATCH: the pull goes on after an item that can not be
written. No fitting of pulled data (decided).

### HARDEN-5: Counter of failures and waiting

Point 3, the last part.

### HARDEN-6: Metrics, alert, tests, docs

Points 5 and 6, `CHANGELOG.md`.

### Open decisions

- The limits for the fields that are only shown (log of a step,
  server software, admin, description): proposals in HARDEN-0.
- Where the owner of a stream sees what the check did with his
  headers. Proposal: a list of notes per check (header, problem,
  limit), stored with the check and given out by `/json/checks` and
  `/json/checksteps` as a new field. Also a note when a value was
  cut, not only when a url was left out. Fits to CHK ("explain why a
  station is marked as broken") and to the page for operators (BOT).

### Not part of it

- Who may add stations and how many (ADDFLOOD).
- Which addresses the check may reach (CHKSTUCK-5).
- Which source wins for a field (PREC).
- Votes (V).

---

## ROLLOUT: Release what is implemented, with a new server next to the old one

**Result of a discussion with the maintainer (2026-12-06). The next thing
he wants to do when he is back from holiday.** Under "Said by the
maintainer" is only what he said himself. The rest is collected from the
code, the changelog and the other sections of this TODO. Points marked
"to check" were not verified.

### Said by the maintainer

- He wants to release the state that is committed now.
- He wants to check that the behaviour of the server is still the same.
- Plan: leave the old server as it is, set up a second server with the
  new code as a mirror, enter it in the DNS too, and watch it for a while.
  When that works for some time, replace the main server too.
- He expects problems with the sync at the beginning, because a lot has
  changed, and wants the problem cases written down.
- Open for him: implement some more packages first, and only then run the
  test server in parallel?
- **It is fine that the three old forms of requests do not work
  anymore** (see B1): parameters as `multipart/form-data`, a POST with
  another content type, and `/v2/<format>/url/<uuid>`. Decided on
  2026-12-06.
- **METUA (metrics per client) is part of 0.8.0.** `/metrics` is public
  in production, and that is fine. Decided on 2026-12-07.
- **Plan: the second server runs at Scaleway.** The first one is at
  Hetzner. Said on 2026-12-07 as a plan, not as a final decision.
  **The region is France.** There he wants to use Kubernetes, and the
  managed offer of the hoster, not an own installation. At Hetzner he
  used `hetzner-k3s`. **MariaDB runs in the cluster,** not as a managed
  database (managed databases are too expensive). **The smallest of
  both:** the shared control plane and the smallest load balancer. At
  the moment the server is only a test server, so the smallest is
  enough.
- **The update to 0.8.0 has priority and shall come as soon as
  possible** (2026-12-09), because of all the new features and the
  solved problems of the sync. Nothing new is put in front of it.
  The mass import of 2026-12-01/02 is handled around it, see
  ADDFLOOD.

- **He can not reach the developers of the apps.** Many apps exist that
  he does not know, and often he has no mail address. He would like to
  tell everybody "test your app against the new test server", but there
  is no way to do that today.

### How big the step is

The part "Unreleased" of `CHANGELOG.md`, on top of 0.7.51:

- The old web server (rouille) is gone, axum answers everything. Lists are
  sent as streams. Content types changed. Some old forms of requests are
  not supported anymore.
- Stations are normalized when they are added. Automatic changes have a
  source and a change uuid that every server calculates the same way.
- The state of a station follows the ISO 3166-2 list (5046 entries
  instead of 25) and the state replace table. Many stations get a change
  with their first check.
- Columns are wider (`Language` TEXT, `Subcountry` 250 characters).
- The static list writes regular changes instead of rewriting the history.

This is already a big step. See "More packages first?".

### Proposed way, in phases

Each phase can be stopped without harm to the old server until phase 3.

**Phase 0: look at production, change nothing**

- The version in production is 0.7.51 (confirmed by the maintainer on
  2026-12-06, the server reports it and it was released recently). So the
  step is exactly the part "Unreleased" of `CHANGELOG.md`.
- Optional, from the access log of some days: how often the old forms of
  requests are called (see B1). The maintainer accepts that they stop
  working, the numbers are only good to know.
- `SHOW CREATE TABLE Station` and `StationHistory`: collation of the
  language column (see LANG), width of `Subcountry` and `Language`.
- Does the proxy in front of the servers send `X-Forwarded-For` (see B4).
- Empty the static list of station corrections (see PREC, the maintainer
  wants to remove its entries anyway). It removes a whole group of
  problem cases (A3).
- The list of User-Agents by number of requests (see "Reaching the
  developers of the apps").

**Phase 1: compare old and new on the same data, offline**

- Restore one dump of production into two databases. Run the migrations
  of the new code on one of them. This is also the rehearsal of the real
  upgrade: how long do the migrations take, do they run through.
- Start the old binary on the first and the new binary on the second,
  both without worker (no checks, no pull), so the data does not move.
- Replay the GET requests of a day from the access log against both and
  compare status code, body and the important headers. Leave out what
  must differ: `/json/stats`, `/json/config`, lists with `order=random`,
  the field `source`, content types (B2).
- Every other difference is a finding. The comparisons that exist
  (`scripts/axum-stations-test.sh`) used test data, real requests of real
  clients find other things.
- Test by hand with an old style client: `curl --http1.0`, and a request
  without `Accept-Encoding` (see B3).

**Phase 2: shadow server**

- The new server pulls from the old one. It is not in the DNS, and the
  old server does not pull from it. So everything the new server writes
  stays on the new server. It is a sandbox with real data.
- Let it check all stations at least twice.
- Watch:
  - Changes per day by source (`SELECT Source, COUNT(*) FROM
    StationHistory ... GROUP BY Source`). Expected: a wave in the first
    check round (A1), then nearly nothing. If the number does not go
    down, two rules work against each other.
  - Errors in the log, memory and CPU.
  - Check results against the old server: the share of stations with the
    same `lastcheckok` on both.
- Look at a sample of the changes by hand, per source. Above all
  `state-unknown`: it removes states.

**Phase 3: mirror in the pool**

- Before: the points of A2 and A4 on the old server.
- The old server gets the new one in `mirror`, then the new one gets its
  DNS name. From here on the changes of the new server reach the old one
  and can not be taken back.
- Short TTL for the DNS entry, so that it can be taken out quickly.
- Watch for some weeks: changes per day on both servers (ping-pong, A5),
  errors of clients (status codes by endpoint), mails from users.

**Phase 4: replace the old server**

- Upgrade the old server with the same migrations as in phase 1.
- After that all servers run the same code, which the later packages need
  (PREC, the vote packages).

### Problem cases

#### A. Data and sync

**A1. A wave of changes with the first check round of the new server.**
Calculated for ISOLIST: about 11848 stations get a code for their state
(`state-code`). On top: `state-replace`, `state-unknown` (a state that is
not in the list of the country is removed), `tag-replace` for unsorted
tags, `country-normalize`, `language-code`. Wanted, but in phase 3 all of
it flows to the old server at once. Look at it in phase 2 first.

**A2. Long values can not be stored by the old server (to check, likely a
blocker).** The new server writes states of up to 250 characters and
language lists longer than 100. The old database has `Subcountry`
VARCHAR(50) and `Language` VARCHAR(100). A pulled change with a longer
value fails on the old server, and a failing change can stop the pull
there (see BATCH and LANG, "All servers must have the new column before
long values spread"). Way out: widen the two columns in the database of
the old server by hand before phase 3. To check on a copy: that the old
code works with the wider columns.

**A3. Static list.** The old code applies it with every cleanup and
rewrites the history, the new code writes a regular change once and
normalizes the values. Stations in the list would be changed by the two
servers in different ways. With an empty list (phase 0) this is gone.
Also gone then: the open race of CS (new station with owner headers and a
static entry).

**A4. The files with the tables.** The new ISO 3166-2 list has a third
column and 5046 lines, and there is a new state replace table. If the old
server loads its list from the same address, replacing the file changes
the old server too, and its parser may not read the new format (to
check). Offer the new files under new names and leave the old ones as
they are until phase 4.

**A5. Rules that disagree between old and new.** The old server still has
the hourly SQL that sets the name of the state from the old list, without
a change entry. The new server sets the name of the new list with a
change. As long as the old server writes no change for such a station,
the two only show different values. When the old server writes a change
for another reason, it sends its old name along, the new server corrects
it with the next check, and so on. Not an endless loop, but noise in the
history, and clients see different values depending on the server they
reach. Ends with phase 4. Keep phase 3 short for this reason.

**A6. Two history entries for the same event.** Both servers check the
same streams. For a change by owner headers the new server calculates the
change uuid, the old one invents a random one. After the pull both have
two entries for one event. Harmless, ends with phase 4.

**A7. What the new server gets from the old one.** No `source` (stored as
`pull`), lowercase codes (stored uppercase without a change entry). Both
tested (CS-2 and CS-3).

**A8. The first fill of the new server.** Two ways: start empty and pull
everything (slow, the whole history comes in batches), or restore a dump
and migrate (fast, and it is the rehearsal of phase 4). With a dump: the
new server needs its own name (`server-url`), otherwise its checks have
the same source as the ones of the old server (see WORKER-0).

**A9. Old bug on the old side.** If several changes of one station are
pulled at once, the old code writes only the last one to its history. The
wave of A1 makes this more likely. The data of the stations is right,
only the history of the old server has gaps.

#### B. What clients see (they reach both servers through the DNS)

**B1. Requests that the new server refuses.** Parameters as
`multipart/form-data` (status 415), a POST with another content type
(415, the old server ignored the body), the old form
`/v2/<format>/url/<uuid>` (404). Accepted by the maintainer (see above). On the new server they show up
as status 415 and 404 in the metrics.

**B2. Content types.** CSV is `text/csv` instead of `text/plain`, JSON
has no charset anymore. A client that compares the content type exactly
would break. A browser downloads CSV instead of showing it.

**B3. Answers as a stream.** Lists are sent in pieces, without a length
at the start. To check: what an HTTP/1.0 client gets, and whether old
devices (ESP32 radios, receivers, set top boxes) can read it. These are
the clients that can not be updated.

**B4. Address of the client.** `vote` and the access log take the address
from `X-Forwarded-For` now, not from `Forwarded`. If the proxy does not
send it, all votes come from one address and block each other.

**B5. Many lists at the same time.** `api-max-parallel-streams` is 16 by
default. To check: whether the default fits production. The module of
VLC asks for whole countries.

What the code does (`stream_response` in `src/api_axum/stations.rs`):

- Every stream keeps a database connection, a thread and one of the 16
  places until the client has received everything.
- Further requests wait. They are not refused, and no time limit was
  found.
- The lists that other servers pull (changes, checks, clicks, in
  `rows.rs`) use the same 16 places. The complete station list from
  files (`list-files-dir`) does not use a place.

**So the proxy in front decides how long a place is taken:**

- A proxy that takes the whole answer first (Nginx by default: memory,
  then a file on disk) frees the place fast. Slow clients are then the
  problem of the proxy. This protects the server.
- A proxy that passes the answer through (Traefik by default) keeps the
  place as long as the client downloads. 16 slow downloads, by chance
  or on purpose, and every list waits, also the pull of the other
  server.
- On the old server this did not exist in this form, so it is a new
  kind of failure.

**How to test it** (phase 1, once direct, once through every proxy in
use; `$S` is the address, `$L` a big list, for example
`/json/stations/bycountrycodeexact/US`):

1. Complete and the same: `curl -s $S$L | sha256sum` direct and through
   the proxy, with and without `--compressed`, and with `--http1.0`
   (B3).
2. Does the answer start early: `curl -s -o /dev/null -w
   '%{time_starttransfer} %{time_total}\n' $S$L`. If the first number
   is close to the second, the proxy collects.
3. **Slow clients:** start 16 times `curl -s --limit-rate 20k -o
   /dev/null $S$L &`, then measure a small list: `time curl -s
   $S/json/stations/topvote/5`. If it hangs, the places are taken by
   the slow clients. This is the test that counts.
4. Leaving early: start a download, stop curl after a second, repeat
   17 times, then the small list again. It must answer at once.
5. During test 3 through Nginx: look at the size of its directory for
   temporary files and at its memory.

**What can be done if test 3 hangs** (to decide):

- Traefik: the `buffering` middleware can take the answer first
  (`memResponseBodyBytes`: from this size on disk,
  `maxResponseBodyBytes`: above it the client gets status 500, so set
  it far above the biggest list). To check: that it really frees the
  place, with test 3.
- Traefik: `respondingTimeouts.writeTimeout` at the entry point limits
  the time of a whole answer (default: none). It frees places, but
  also cuts honest slow clients.
- Switch on `list-files-dir`, so that the biggest answer needs no
  place.
- Best in the end: a limit in the server itself, so that it does not
  depend on the proxy. For example: a stream ends if the client does
  not take a piece within a set time, and waiting requests get an
  answer "try later" after a set time. **Wanted by the maintainer,
  see the package STREAMLIMIT.**

Other find: `docker-compose-traefik.yml` uses the image `traefik:v2.3`
(from 2020). Who installs this way gets a very old proxy. **Shall be
fixed, see the package COMPOSE.**

**B6. Different values on the two servers.** During phase 3 the same
station can have a different state or other tags, depending on the server
(A5). `source` and `replace_tables_hash` exist only on the new one.

**B7. Requests nobody thought of.** Real clients send odd things:
parameters twice, wrong types, paths with a slash at the end. The replay
of phase 1 is there to find them.

#### C. Operation

**C1. The second port is gone.** Routing of single urls to axum in the
helm chart must be removed, everything goes to `listen-port`.
Done on 2026-12-11: commit `d683d40` in `helm-charts` removes
`service.axum` from the values and the templates. It was off on both
servers, what they render did not change.

**C2. Cache.** Old and new use different keys and formats. If both use
the same Redis: to check that they do not disturb each other.

**C3. Metrics.** The label `url` has other values. Dashboards and alarms
must be adapted, otherwise phase 3 is watched with broken panels.

**C4. `threads`** means something else now (threads of the web server).
Set it on purpose.

**C5. DNS and certificate.** The new server needs its name, the reverse
entry (clients look up the names of the servers) and a certificate, like
the other servers had.

**C5a. Certificate for the shared name.** Some clients use
`https://all.api.radio-browser.info/` directly (VLC does by default).
So every server in the pool needs a certificate that is valid for the
shared name too, not only for its own name. With one server this is no
topic. With two servers at two hosters it is:

- The check of Let's Encrypt over HTTP or TLS goes to the shared name
  and lands on any server of the pool, from several places at once. The
  server that asked for the certificate often does not get the request,
  and the check fails.
- Ways: the DNS challenge (needs access to the DNS zone on every
  server, so only for servers of the maintainer himself), or all
  servers pass `/.well-known/acme-challenge/` on to one of them, or one
  place gets the certificate and the others copy it.
- **How the maintainer does it: the DNS challenge.** At the very
  beginning he copied the files by hand. Now the DNS challenge is used,
  and it works very well. So for his own servers this is solved.
- For the new server this means:
  - The same DNS challenge runs there too, in the cluster (C8). A load
    balancer in front does not disturb it, because the check goes over
    the DNS and not to the server.
  - The access to the DNS zone then lies at a second hoster. It belongs
    into the emergency access (ORG-2). If the DNS provider allows it,
    limit the access to the entries of the challenge.
  - Give each server a certificate with its own name and the shared
    name. Then the lists of names differ, and the limit of Let's
    Encrypt for the same certificate is not touched.
- For servers of other operators later this is an open design
  question: they should not hold a key for the shared name of the
  project. Package of its own, see TLS when it is written.

**C6. Load on the stations.** Two servers check every stream. That was so
with several servers before, but it is twice the load of today.

**C7. Another hoster (Scaleway).** Good for the project: an outage or a
problem with the account at one hoster does not stop the service. What
it changes for the rollout:

- **Two things change at once: the code and the place.** The new server
  checks the streams from another network and maybe another country.
  Stations with geo-blocking, and stations that block the addresses of
  a hoster, give other check results there. So a difference in the
  check results of phase 2 does not have to come from the new code.
  Phase 1 (same machine, same dump) is the only clean comparison of the
  code. In phase 2 compare the check results per station and look at
  the country of the station before blaming the code.
- **Traffic.** By the price list of Scaleway (read on 2026-12-07)
  outgoing traffic is included in the price of an instance, the
  bandwidth depends on the type. A public IPv4 address and the storage
  cost extra, IPv6 is included. Look up the traffic and the peak of the
  old server first and choose the type by that. Prices were raised
  lately, read the current list.
- **Address that stays.** Use a flexible IP, so that the address in the
  DNS pool survives a new instance.
- **Reverse entry (see C5).** Can be set for flexible IPs in the
  console. For a single IPv6 address it needs their IPAM API. The
  forward entry must exist first, and the change can take up to a day.
  Do it some days before phase 3.
- **Name of the server.** Proposal: like the servers before, by the
  country of the data centre, so `fr1`. To check: if a server with this
  name was in the pool before, old apps that have the name fixed in
  their code reach the new server at once, also in phase 2, before it
  is in the pool. Good for them, but then phase 2 is not hidden. If
  that is not wanted, use the name only from phase 3 on.
- **Check results from France.** Stations that only answer inside
  France work from there, stations that only answer inside Germany may
  not. Expect this group in the comparison of phase 2.
- **In front of the server.** If a load balancer or an ingress of the
  hoster is in front: `X-Forwarded-For` (B4) must be right, otherwise
  all votes and clicks come from one address.
- **Access.** A second account at a second company. It belongs into the
  emergency access (ORG-2) and into the written operation (ORG-3).

- **The old server at Hetzner keeps its old price only as long as it
  is not changed.** Hetzner raised the prices on 2026-04-01 and on
  2026-06-15. The new prices apply to new orders and to a change of the
  size of a server. Servers ordered before keep their price. For
  phase 4 this means: update the old server in place if possible. New
  nodes or a new size cost the new price. For a new order the same
  setup at Hetzner would be about 16 to 30 € per month before tax
  (small server, IPv4, smallest load balancer, 50 GB volume), depending
  on which type of server can be ordered. Read on 2026-12-07, partly
  from pages of others, to check at Hetzner.

- **Other hosters the maintainer knows:** netcup, Exoscale,
  DigitalOcean, Vultr. For a later third place, or if Scaleway does not
  fit. Read on 2026-12-07, partly from pages of others, to check:
  - Exoscale, DigitalOcean and Vultr have managed Kubernetes with a
    free control plane. netcup has servers only.
  - Load balancer: DigitalOcean from 12 $ per month, Vultr from 10 $,
    Exoscale about 25 $.
  - **Traffic is the difference.** Scaleway does not count it.
    DigitalOcean: 2,000 GiB per node and month are free, then 0.01 $
    per GiB. Vultr: an amount per plan, then 0.01 $ per GB. Exoscale:
    1 TiB per instance, then about 20 $ per TB.
  - So the number that decides is the outgoing traffic of the old
    server per month (phase 0).
  - Places: Exoscale has a zone in Austria. DigitalOcean and Vultr are
    companies from the USA, Scaleway and Exoscale from Europe.
  - netcup was not billed by the hour when he used it. A comparison
    site says there is an hourly option now.
  - **Exoscale: the maintainer likes the place in Austria and that it
    comes from Switzerland, but finds it rather expensive.** Estimate
    for the same test setup, their price list of 2026-12-06, before
    tax, 730 hours: load balancer 25.35 €, one node with 4 GB and 2
    cores 34.06 €, 50 GiB disk of the node 5.11 €, 50 GiB block volume
    5.11 €, small control plane free. Sum about 70 € per month.
    With a node with 8 GB, as the maintainer wants it, about 104 €
    (Scaleway: about 59 €), because 8 GB come with 4 cores there. Traffic above 1 TiB per month costs 0.02 €
    per GiB, so every further TiB about 20 €. Same price in all zones.
    Two zones in Vienna. Today Exoscale is owned completely by A1
    Digital, which belongs to the A1 Telekom Austria Group.
  - Idea, not decided: ask Exoscale whether they support an open
    project from Vienna with credits (ORG-7). Asking costs nothing.

**C7a. Comparison: one server with the Debian package, no load
balancer.** Asked for by the maintainer on 2026-12-07 as a comparison,
not a decision. One server with at least 8 GB, a public IPv4 address,
everything on it (server, MariaDB, web server with the certificate).
Prices per month before tax, read on 2026-12-06 and 2026-12-07 from the
price lists of the hosters. Dollar prices are not converted.

| Hoster | Server | Price | Traffic |
|---|---|---|---|
| Hetzner | CX33, 4 cores, 8 GB, 80 GB | 8.49 € + 0.50 € IPv4 = about 9 € | 20 TB included |
| netcup | VPS 1000 G12.5, 4 cores, 8 GB, 128 GB | about 14 to 17 €, by length of contract | included |
| Scaleway | BASIC2-A2C-8G, 2 cores, 8 GB, plus 50 to 80 GB block volume and IPv4 | about 35 to 38 € | not counted |
| Hetzner | CPX32, 4 cores, 8 GB, 160 GB | 35.49 € + 0.50 € = about 36 € | 20 TB included |
| Vultr | 4 cores, 8 GB, 160 GB | 40 $ | 4 TB, then 0.01 $ per GB |
| DigitalOcean | 4 cores, 8 GB, 160 GB | 48 $ | 5,000 GiB, then 0.01 $ per GiB |
| Exoscale | Large, 4 cores, 8 GB, plus 50 to 80 GiB disk | about 73 to 76 € | 1 TiB, then 0.02 € per GiB |

- To check: whether the cheap line of Hetzner (CX) can be ordered at
  the moment. In October 2026 a page of others said the smallest type
  could not. The sizes of the Hetzner types are from memory.
- To check: the price of netcup. The page showed 14.50 € for a contract
  of 12 months and 16.68 € with tax, which does not fit together.
  Contracts of 1, 12 or 24 months. netcup has a place in Vienna.
- To check: whether Vultr and Exoscale include the IPv4 address of the
  server.
- Scaleway from 2027-01-01: server 26.32 €, IPv4 3.65 €, block volume
  0.104 € per GB.
- What is simpler without a load balancer: the server sees the address
  of the client directly (B4 is no topic), the reverse entry is set on
  the address of the server, and no load balancer limits the bandwidth.
- What is missing: the certificate and the web server in front are
  done by hand again, as with the Debian package before. The address
  belongs to the server. Use an address that can be moved (primary IP
  at Hetzner, flexible IP at Scaleway) so that a new server keeps it.
- Compared with managed Kubernetes at Scaleway (about 59 €) the single
  server there saves the load balancer, about 24 €.

**C8. Managed Kubernetes at Scaleway (Kapsule).** Facts from their
price list and docs, read on 2026-12-07. Check them again before
ordering.

- **Control plane.** The shared one ("mutualized") is free and has no
  service level. A dedicated one starts at about 80 € per month, with
  99.5 %. Decided: the shared one. If the control plane is away, the
  pods that run keep running.
- **The address in the DNS pool is the address of the load balancer,**
  not of a node. Reserve a flexible IP and give it to the Service of
  the ingress controller. Otherwise a new Service gets a new address.
  The reverse entry (C5, C7) is set on this address.
- **The load balancer limits the bandwidth, not the node.** Types:
  200 Mbit/s and 20,000 connections at once (about 17 € per month),
  500 Mbit/s (about 39 €), 1 Gbit/s (about 69 €). Traffic is not
  counted. Decided: the smallest one, because the server is only a
  test server for now. The type can be changed later. As long as the
  server is not in the pool (phases 1 and 2), the size does not matter.
  **Before phase 3 the size is decided again,** for the load balancer
  and for the nodes. So that it does not become a hidden limit then:
  - Phase 0: read the peak of the outgoing traffic and of the open
    connections of the old server. In the pool the new server gets
    about half of it.
  - Phase 3: watch the bandwidth and the connections of the load
    balancer, not only the metrics of the server. If the load balancer
    is full, answers get slow while the server looks idle.
  - Write down at which value the next type is ordered.
- **IPv6.** A load balancer can have one IPv6 address next to the IPv4
  address. To check: that it works with the Service of Kapsule, if the
  old server is in the pool with IPv6 too.
- **Address of the client (B4).** Without PROXY protocol the server sees
  only the address of the load balancer. Then all votes and clicks come
  from one address. Switch on PROXY protocol v2 by the annotation of
  the Service and in the ingress controller. Their page:
  https://www.scaleway.com/en/docs/kubernetes/reference-content/lb-ingress-controller/
  Test in phase 2: the access log must show real addresses, and two
  votes from two addresses must count as two.
- **What k3s brought along** (ingress controller, storage class, the
  way to a load balancer) is different there. The helm chart needs a
  second set of values. The volume of MariaDB is bound to one zone.
- **MariaDB in the cluster** (decided). What to take care of:
  - The data must lie on a block volume of the hoster, not on the local
    disk of a node. A managed cluster replaces nodes, and a local disk
    is gone then.
  - Set the reclaim policy of the volume to `Retain`, so that deleting
    the claim or the helm release by mistake does not delete the data.
  - The volume is bound to one zone. Keep the node pool in this zone.
  - Storage is billed extra, by size.
  - A dump to a place outside of the cluster, as on the old server. If
    all is lost, the server can also be filled again from the other
    server. That is the advantage of the mirrors, but it takes long and
    was never tested with the new code: phase 2 is this test.
- **Outgoing address.** The stream checks leave from the address of a
  node, not from the address of the load balancer. It changes when a
  node is replaced.
- **Upgrades.** A managed cluster replaces nodes at upgrades. With one
  copy of the server and of MariaDB that is a short outage. Set the
  time window for it. The other server in the pool answers meanwhile,
  if clients try the next address.
- **Costs of the test server, estimate.** Prices of Scaleway from
  2027-01-01 (they were raised in June 2026 and are raised again then),
  before tax, 730 hours per month. Read on 2026-12-07.

  | Part | Per month |
  |---|---|
  | Shared control plane | 0 € |
  | Smallest load balancer (0.0274 €/h) | 20.00 € |
  | IPv4 address of the load balancer (0.005 €/h) | 3.65 € |
  | One node with 8 GB and 2 cores, BASIC2-A2C-8G (0.036053 €/h) | 26.32 € |
  | IPv4 address of the node (0.005 €/h) | 3.65 € |
  | Block volume for MariaDB, 50 GB (0.000143 €/GB/h) | 5.22 € |
  | **Sum** | **about 59 €** |

  - **The maintainer wants about 8 GB.** 4 GB is too little for the
    database and the pods of the API together.
  - Other types with 8 GB: DEV1-L with 4 cores (34.87 €, sum about
    67 €), PLAY2-MICRO with 4 cores (42.02 €, sum about 75 €). To
    check: which types can be chosen for a node pool, and whether
    BASIC2 can still be ordered.
  - Not all of the 8 GB are for the pods. Kubernetes keeps a part for
    the system. Set the memory of MariaDB (`innodb_buffer_pool_size`)
    and the limits of the pods by what the node really offers.
  - Guesses of this estimate: one node, 50 GB for the database, the
    node has a public IPv4 address. Take the real numbers from the old
    server. The system disk of the node can add a little, depending on
    the type.
  - Tax comes on top if the bill goes to a private person.
  - The load balancer with its address is almost half of the sum. That
    is the fixed price of this way.
  - Billing is by the hour. The load balancer and the addresses cost as
    long as they exist, also when the node is switched off.
- **Two ways to run it.** More to write down (ORG-3). But it shows that
  the chart runs on a managed cluster too. That lowers the step for
  other operators (ORG-5), and it fits the talk.

### fi1: the shadow server, state of 2026-12-11

fi1 runs 0.8.0 since 2026-12-10, about 14:40 UTC. It was filled by
pull from an empty database and pulls from de1. de1 does not pull
from it and it is not in the DNS. So this is phase 2, without phase 1.
Everything here is from the public API of both servers.

**Fine**

- 68,078 stations on fi1, 68,081 on de1. A change of de1 is on fi1
  after 2 minutes.
- 133,729 pulled changes and 37,794 own ones, exactly one per
  station. No ping-pong.
- The wave of A1 as expected: 12,709 states renamed, 8,703 removed,
  558 added. Samples look right (`Bavaria` to `Bayern`, `Sydney NSW`
  to `New South Wales`, removed are mostly names of countries in the
  field state: `Germany` 950, `Brazil` 849).
- `lastcheckok` is the same as on de1 for all but 40 stations.
- 3.5 % of the requests end with 4xx, nearly all are `/json/url` for
  stations that do not exist (de1 answers 404 too). One 415 and two
  413 from the old forms of requests (B1).

**Found, and what was decided (2026-12-11)**

- **Votes are missing**: 964 stations with votes on fi1, 52,052 on
  de1. `pull_stations` (`src/pull/mod.rs`) asks for `/json/stations`
  without `limit` and gets 1,000 stations from de1. **Decided: no
  fix, it waits for V**, which removes this sync. Until then
  `topvote` and `order=votes` are wrong on a server that was filled
  by pull. To remember before phase 3.
- **`clickcount` is higher than on de1** (about 1.8 times on the
  first day). `update_stations_clickcount` counts all rows of
  `StationClick`, so the number depends on `clicks-timeout`: 7 days
  on fi1, 1 day on de1. **Decided: 7 days is what the maintainer
  wants, on all servers.** He needs several days of clicks for the
  click trend. de1 gets the setting after its upgrade. Until then the
  two servers show different numbers. And until then `clicktrend` of
  de1 is the same as its `clickcount`, see CLICKS.
  - **Decided: `clickcount` follows `clicks-timeout`.** The code
    stays as it is, the number covers the clicks that the server
    keeps. No own window of 24 hours.
  - Later on the same day decided: with the counters per day
    (CLICKS-0, own release after 0.8.1) `clickcount` gets an own
    window of 7 days and does not follow `clicks-timeout` anymore.
  - The docs said "Clicks within the last 24 hours". Changed to
    "clicks within the time the server keeps them" (done, 2026-12-11).
  - To know: when de1 is set to 7 days, every `clickcount` grows to
    about 7 times within a week. Clients that sort by it see the
    same order, clients that show the number see a jump.
- **fi1 deletes stations by itself**: broken ones after 15 days
  (`broken_stations_timeout`), ones that never worked after 1 day.
  de1 has 0 (off) and 20 days. **Decided: the values of fi1 are the
  ones the maintainer wants, de1 follows with its upgrade.** Until
  then fi1 can have fewer stations than de1.
- **fi1 has real clients** though it is not in the DNS: about
  170,000 requests and 10,600 clicks in the first 19 hours
  (radiohubfm, browsers, radiologoharvester, xtreamplayer, ..).
  Their clicks, votes and new stations stay on fi1. **Decided: that
  is accepted for the test phase.**
- **The category lists are cut at 100 rows** without `limit`
  (`/json/countries` gives 100 of 234). Fixed on master, goes out
  with 0.8.1.
- **The check stopped on de1 and nearly on fi1**: see CHKSTUCK.
- 3 stations were only on de1 (two RadioCmp3, one RadioPlay). Not
  traced. Probably fi1 took a new url from the stream headers and
  removed the duplicate.
- de1 answered one request for `/json/stations?limit=500000` with
  502 after 2 seconds. Not traced.

**After the update to 0.8.1 (2026-12-11, about 17:00 UTC)**

- fi1 runs 0.8.1. Seen from outside: status OK, 68,041 stations, the
  category lists are complete (234 countries), clicks and pull work.
- The check of fi1 works. With `recheck-interval` of 4 days it had
  nearly nothing to do, because fi1 checked all its stations itself
  in the first day. For a test the maintainer set it to `1day` at
  17:23 UTC: rounds of 100 stations in about 2 minutes, the stations
  are marked (`lastlocalchecktime`), no error while writing. **To do:
  set it back to 4 days** (ground rules).
- Two findings from the log of that test are under CHKSTUCK-2.
- **How to read the checks of fi1 from outside** (a mistake was made
  here on 2026-12-11): `/json/checks` of fi1 also shows the checks
  that were pulled from de1. They have the name of the worker of de1
  as `source` (then `rb-radiobrowser-api-worker-f74dd56b8-s5f8k`,
  both servers name their pods alike) and arrive every 5 minutes.
  They set `lastchecktime` of a station but not `lastlocalchecktime`.
  Only checks with the name of a pod of fi1 are its own. To know
  which pod belongs to which server, ask `/json/checks` of de1.
- The line `STATS:` in the log of the worker showed stations that
  were not checked as "Checks/Hour" and "Checks/Day". Renamed on
  master after 0.8.1 (`8b30b58`).

### de1: before its upgrade, checked on 2026-12-11

**Decided by the maintainer (2026-12-11): de1 is updated to 0.8.1 as
soon as possible.** No 0.7.52. This was the open decision how de1
gets the fix of the check (CHKSTUCK-1): until the upgrade one station
with a very long answer can stop the check of de1 again. fi1 stays a
shadow server meanwhile, so phase 4 comes before phase 3. A2, A5 and
A6 do not arise then: they need an old server that pulls from a new
one.

**One thing had to be changed: the ISO 3166-2 list of de1.**

- The values of de1 do not set `iso_3166_2_file`. The default of the
  helm chart was the old file `iso_3166_2.csv`: 193 entries for 20
  countries, partly with other names than the new list (`Vienna` and
  not `Wien`, `Tuscany` and not `Toscana`). fi1 had the new file
  `iso_3166_2_new.csv` in its values.
- 0.8.1 removes a state that it does not find in the list, for every
  country that has entries in the list (`align_state` in
  `src/rules/mod.rs`). With the old list that is up to about 17,400
  stations of these 20 countries in the dump of 2026-12-10, 6,425 of
  them in the US (the old list knows 13 states of the US). Counted by
  comparing the states of the dump with the names of both lists,
  without the state replace table, so it is an upper limit. de1 would
  write these as changes and fi1 would pull them.
- Done: the default of the chart is the new file now (helm chart,
  commit `4fcf673`, not pushed, the chart is not packaged). Rendered
  with the values of de1 and of fi1: both get `iso_3166_2_new.csv`.
  The line in the values of fi1 is removed, it is not needed anymore.
- The directory `test/` with the values of the servers is not in git
  (`.gitignore` of the helm chart).
- The old file must stay at `db.radio-browser.info` until de1 is
  updated, 0.7.51 loads it (A4).
- **A check after the upgrade:** `/json/config` shows
  `replace_tables_hash`. It covers the ISO 3166-2 list too. fi1 had
  `7064c287c86c5102` on 2026-12-11. de1 must show the same value as
  fi1 once it has loaded its lists.

**Rehearsal of the upgrade (phase 1, the small form).** Local, with
the images `segleralex/radiobrowser-api-rust:0.7.51` and `:0.8.1` from
Docker Hub and MariaDB 11.8. Data: `backup.sql` of 2026-12-10 (schema
of 0.7.51 with 98 migrations, 68,001 stations, 146,247 history
entries, about 285,000 clicks), taken as a dump of de1.

- To restore the dump: as root, and the user `radio` must exist. The
  view `StationCheck` has `radio` as definer, another user can not
  create it. The restore takes 9 seconds.
- **The migration** from 98 to 104 migrations runs in 3 seconds
  without an error, started like the job of the helm chart
  (`cli migrate` with `DATABASE_URL`).
- **Collation (LANG):** `Language` is `utf8mb4_bin` before and after,
  in `Station` and `StationHistory`. `Subcountry` is
  `utf8mb4_unicode_ci` in `Station` and `utf8mb4_bin` in
  `StationHistory`, before and after.
- **Old pods while the new ones come.** The migration job is a
  `pre-upgrade` hook, so pods of 0.7.51 still run when the schema is
  new. Tried in this order: 0.7.51 runs, migration, requests to the
  same process. `/json/stats`, a search, `/json/url`, `/json/vote` and
  `/json/add` work. No downtime is needed.
- A station that an old pod adds in this time gets the old value
  `INITIAL` as `Source` in `StationHistory` (the old worker would
  write `AUTO`). A few rows at most. They can be renamed with the
  statement of the migration `20261121_200001`. Not checked: how 0.8.1
  shows such a row.
- **Corrected on 2026-12-12, see MIGSTART: the next point is wrong
  for `no-migrations`.** Tried again with the images 0.7.51 and
  0.8.1 on a database migrated by `master`: with `no-migrations =
  true` (what the helm chart writes) both start and answer. Only
  without `no-migrations` the start panics, and then the process
  stays. So an old pod that restarts during a rollout comes back,
  and the old version can be started on the migrated database.
- **No way back by starting the old version.** A 0.7.51 that starts on
  the migrated database panics with "Database downgrade would be
  neccessary" (`simple_migrate.rs`), also with `no-migrations`. The
  process stays but does not answer. So an old pod that restarts
  during the rollout is gone, and the way back is the dump: take one
  directly before the upgrade.
- **0.8.1 on the migrated data** starts and gives the same number of
  rows as 0.7.51 for: a search with `limit=200`, the stations of AT
  (437), `/json/countries` (235), `/json/tags?limit=500`,
  `/json/languages` (620), `lastchange` with `limit=50`. Only the
  numbers of rows were compared, not the content.
- **Redis (C2):** the keys of 0.8.1 start with `cache2:`
  (`src/api_axum/cache.rs`), the ones of 0.7.51 do not. Old and new
  pods can use the same Redis.

**What changes on de1 with the chart, all decided above:**
`clicks-timeout` 7 days instead of 1 (every `clickcount` grows to
about 7 times within a week), broken stations are deleted after 15
days and ones that never worked after 1 day (was: off and 20 days),
`recheck-interval` 4 days instead of 5, the state replace table is
loaded. The first check round writes the wave of A1, as on fi1.

**Not checked:**

- B4 on de1, not seen in its log but very likely fine: 0.7.51 takes
  the address for clicks and votes from `X-Forwarded-For` too (the
  rouille part, `src/api/mod.rs`), and de1 counted 289,377 clicks in a
  day for 68,066 stations (2026-12-11). With one address for all
  clients a station gets one click per day at most
  (`click-valid-timeout`), so de1 sees different addresses.
  **Confirmed by the maintainer (2026-12-11): the access log of de1
  shows different addresses.** B4 is fine for the upgrade of de1.
- **B4 on fi1 was broken and is fixed** (log of the maintainer,
  2026-12-11). Before the fix every
  request had the address `10.42.0.1`, also the probes of the
  kubelet. That is the address of the node in the pod network, so
  Traefik itself does not see the clients and writes this address
  into `X-Forwarded-For`. The backend is not the cause. What it means
  on fi1 until it is fixed: a station gets at most one own click and
  one vote per day, from all clients together, the rows of
  `StationClick` and `IPVoteCheck` hold this one address, and
  `ip-blacklist` can not block a single client. The clicks pulled
  from de1 are not touched. The setup of fi1 (maintainer,
  2026-12-11): one host, the basic install of k3s with the Traefik
  that comes with it, no load balancer of Hetzner.
  **Fixed by the maintainer on 2026-12-11, about 18:25 UTC:**
  `externalTrafficPolicy: Local` on the Service of Traefik, set with
  a `HelmChartConfig` named `traefik` in `kube-system` (file
  `/var/lib/rancher/k3s/server/manifests/traefik-config.yaml`,
  `valuesContent` with `service.spec.externalTrafficPolicy: Local`).
  `Cluster`, the default, hides the client. Checked in the log of the
  API after a reboot of fi1: in 5 minutes 6,563 requests with a
  public IPv4 address, 120 probes of the kubelet with `10.42.0.1`
  (that stays, they do not pass Traefik) and 91 requests with
  `10.42.0.125`, all from one client (RadioHubFM).
  - To know: `10.42.0.125` is the pod `svclb-traefik` of k3s. The
    setting counts for new connections only. A client that keeps its
    connections open stays on the way it had when it connected:
    before the reboot on the old way (`10.42.0.1`), after the reboot
    some connections went through the `svclb` pod, probably made in
    the seconds before the direct way was set. They end when the
    client closes them or when Traefik is restarted. To check: that
    the address is gone from the log then.
  - The rows of `StationClick` and `IPVoteCheck` on fi1 from before
    the fix hold `10.42.0.1`. Clicks lose the address after
    `click-valid-timeout`, the rows of votes are deleted after a day,
    so nothing has to be cleaned.
  - **Found on the way: fi1 does not answer over IPv6.** The name
    `fi1.api.radio-browser.info` has an IPv6 address in the DNS, the
    node has this address, but a request over IPv6 from the machine
    of the maintainer gets no connection (2026-12-11, IPv4 from the
    same machine works). The cluster is IPv4 only (the Service of
    Traefik has the family IPv4 only, the `svclb` pod has an IPv4
    address only), so nothing takes port 443 on the IPv6 address.
    Not known: whether it ever worked on fi1. Clients that try IPv6
    first have to fall back to IPv4. Before fi1 goes into the pool
    (phase 3) either the IPv6 address is taken out of the DNS or
    IPv6 works. Ways (proposals): remove the AAAA entry of fi1 now.
    For working IPv6: by the docs of k3s a cluster can be dual-stack
    only from its first start (to check), so a new install with IPv6
    ranges, or Traefik on the network of the host. de1 is fine
    (maintainer, 2026-12-11): a load balancer of Hetzner with an IPv6
    address is in front of it, and its log shows IPv6 addresses of
    clients.
  Not a way out: `forwardedHeaders.insecure` in Traefik, then every
  client can send its own `X-Forwarded-For` and the server takes the
  text as it is (`client_ip` in `src/api_axum/other.rs`, see V-0).
- B5: de1 gets all real clients on the list streams of 0.8.x and
  STREAMLIMIT is not built. Until then Traefik is the only protection.
- The wave of state changes was not run, only counted (see above).
- fi1 ran 0.8.1 for one day when this was decided.

**Done: de1 runs 0.8.1 since 2026-12-11, about 19:25 UTC.** The
maintainer took a dump directly before
(`backup-de1-20261211201900.sql`, 98 migrations, 68,137 stations,
checked: complete) and did the helm upgrade. Seen from outside right
after it:

- `/json/stats`: 0.8.1, status OK, 68,067 stations.
- `replace_tables_hash` is `7064c287c86c5102` on de1 and on fi1, so
  de1 has the same lists, the new ISO 3166-2 list too.
- `/json/config` shows the new settings: `clicks-timeout` 7 days,
  broken stations 15 days, never working 1 day.
- The new worker checks: 100 checks in its first minutes, and the
  stations changed last have a state with its code from the new list
  (`New Mexico` with `US-NM`, which the old list did not have).
- json, xml, csv, m3u, the docs page and `/metrics` answer with 200.
- The maintainer sees the real addresses of clients in the log of the
  API pods (B4).
- A request over IPv6 from the machine of the maintainer gets 200
  with 0.8.1 (HTTP/2, 19:27 UTC).
- `/json/countries` of de1 has 239 rows, fi1 has 234: de1 still has
  stations with the codes `au`, `bg`, `cz`, `it` in lowercase and one
  with `EU`. Expected (A7), the first check round writes the codes in
  uppercase. To check after 4 days: that de1 has 234 too, and what
  happens with `EU`.

**Still to do:** push the commit of the helm chart (`4fcf673`) and
package the chart, watch the first check round of de1 (changes per
day by source, errors in the log of the worker), remove the old file
`iso_3166_2.csv` from `radio-database` when no server before 0.8.0
uses it anymore (de1 and fi1 do not, servers of other operators are
not known). `recheck_interval` of fi1 is out of its values again
(maintainer, 2026-12-11).

### fi1: new install and into the pool, after the upgrade of de1

**State (maintainer, 2026-12-12): not done yet.** fi1 is still the
install of the shadow server of 2026-12-10. From outside: both servers
run 0.8.1, fi1 pulls from de1, de1 pulls from no server, and
`/json/servers` lists de1 only.

**Decided by the maintainer (2026-12-11): directly after the upgrade
of de1, fi1 is set up again from scratch and becomes part of the
pool.** IPv6 is not optional for a server of the pool (maintainer).
The steps below are a proposal, in this order.

**The new install**

1. k3s as dual-stack from the first start, it can not be switched on
   later (docs of k3s). In `/etc/rancher/k3s/config.yaml` both
   ranges for `cluster-cidr` and `service-cidr` (for example
   `10.42.0.0/16,fd00:42::/56` and `10.43.0.0/16,fd00:43::/112`) and
   `flannel-ipv6-masq: true`, so that pods reach the outside over
   IPv6 (the check can then reach stations that have IPv6 only).
2. The `HelmChartConfig` for Traefik with
   `externalTrafficPolicy: Local` from the start (see "de1: before
   its upgrade", B4 on fi1).
3. The firewall of Hetzner in front of fi1 lets in ssh, http, https
   and 8443 (maintainer). To check: that the rules for http and
   https name IPv6 as source too (`::/0`).
4. Values of fi1: done on 2026-12-12 by the maintainer, the `1day` of
   the test is gone, the default of the chart counts (2 days since
   that day).
5. Check after the install with a client over IPv4 and one over
   IPv6: both get an answer, and the log of the API shows their
   public addresses. Not tested: that `externalTrafficPolicy: Local`
   keeps the address over IPv6 too.

**The data**

**Decided by the maintainer (2026-12-11): fi1 is filled by the sync
(pull from de1), from an empty database. No restore of a dump, and
this is not to be proposed again.** The sync has to do this work,
also for every later server.

- What the sync brings: stations with their history, checks and
  clicks. On 2026-12-10 the first fill of fi1 worked this way (see
  "fi1: the shadow server").
- **What the sync does not bring today: the votes.** `pull_stations`
  (`src/pull/mod.rs`) asks the other server for `/json/stations`
  without `limit` in every round and takes the votes from the answer
  (`sync_votes`). The answer has `api-default-limit` stations, 1,000
  by default. So only 1,000 stations get their votes, on the first
  fill and in every later round, in both directions. The decision of
  2026-12-11 was "no fix, it waits for V", with the note to remember
  it before phase 3. In the pool it means: `topvote` and
  `order=votes` of fi1 are wrong, and a vote given on one server
  does not reach the other one for most stations. **Open, for the
  maintainer:** leave it until V, or a small fix before fi1 is set
  up again (ask with `limit`, `api-max-limit` is 100,000 by default
  and there are about 68,000 stations, or ask in pages), as 0.8.2 on
  both servers. Proposal (2026-12-11): the small fix, because
  without it the sync does not do this part of its work.
- **Overtaken (2026-12-12):** V is merged and becomes a release itself
  (0.8.3, see V, "State"). It removes `sync_votes` and this request, so the
  small fix is not needed as an own release.
- **Decided by the maintainer (2026-12-12): votes are no criterion
  for the rollout.** Wrong vote numbers on fi1 do not keep it out of
  the pool and are not repaired, no small fix. fi1 goes into the
  pool when it is set up again, the release with V is no condition. The reason
  is under V, "State": votes as a number can not be used today.
- **Checked again on 2026-12-12** (the maintainer expected that the
  votes are pulled for all stations), both servers with 0.8.1, from
  the public API:
  - `/json/stations` without `limit` answers with exactly 1,000
    stations on de1 and on fi1, the first 1,000 by name (from
    `\tBlasmusikradio mit Bernd` to `0nlineradio KARNEVAL`). The helm
    chart does not write `api-default-limit`, so it is the default
    of the code.
  - In these 1,000 the votes are the same on both servers for 999
    stations (961 have votes on each).
  - Behind them they are missing on fi1. 200 stations each from
    offset 1,000, 30,000 and 60,000: on de1 186, 180 and 123 of them
    have votes, on fi1 1, 0 and 0.
  - `topvote` of de1 starts with 833,897 votes, of fi1 with 57,007 (a
    station of the first 1,000).
  - It did work for all stations once: until 0.7.32 a request without
    `limit` got 999,999 rows. Since 0.7.33 (commit `00464d7e`,
    2025-04-16, `api-default-limit`) it gets 1,000. `pull_stations`
    was not changed with it.

**Into the pool (phase 3)**

- Fine already, seen from outside on 2026-12-11: the certificate of
  fi1 is a wildcard (`*.api.radio-browser.info`), so it is valid for
  the shared name (C5a). On a new install it has to be issued again,
  which needs the key for the DNS in the new cluster. The reverse
  entries of both addresses of fi1 give `fi1.api.radio-browser.info`
  (C5).
- de1 gets fi1 in `mirror`, then fi1 gets into the shared name with
  its IPv4 and its IPv6 address, with a short TTL. A2, A4 and A5 are
  gone, both servers run the same version.
- **Open, for the maintainer:**
  - Size: by the DNS fi1 gets about half of the requests. de1 runs
    12 copies of the API, fi1 ran 2 on one host. Read the number of
    requests per second of de1 before, and decide the size of fi1.
  - Do both servers check the stations (see "Open decisions": two
    checks in 2 days for the owner of a station, since the interval
    is 2 days from 2026-12-12 on)?
  - The order of 2026-12-07 was: first the zone as a file (POOL-1),
    then ACMEZONE, then the pool. Does it still hold, or does fi1 go
    into the pool before?
  - STREAMLIMIT is not built. With de1 on 0.8.1 all clients are on
    the list streams anyway, so it is no question of phase 3 anymore.

### Reaching the developers of the apps

The maintainer can not ask them to test (see above). Three things help.

**1. Their requests test for them.**

- The access log has the User-Agent of every request
  (`src/api_axum/logs.rs`), and the docs ask clients to send a
  descriptive one.
- In phase 3 a part of the requests of every app reaches the new server.
  Compare per User-Agent the share of answers with an error status on the
  old and on the new server. An app that breaks shows up there, without
  anybody having tested on purpose.
- This is another reason for the short TTL of phase 3: the new server can
  be taken out quickly if a big app breaks.

**2. Find the important ones.**

- In phase 0: the list of User-Agents by number of requests, from the
  access log of some days. It shows which apps exist and how big they
  are, also the ones nobody told the maintainer about.
- For the biggest names: find the project (repository, issue tracker)
  and write there. Most open projects have no mail address but an issue
  tracker.
- See `radio-browser-users-found.md` for projects found by a web search.

**3. A channel for the future.**

- A permanent name for a test server that always runs the next version,
  e.g. `test.api.radio-browser.info`. Then "test your app against the
  next version" is one sentence in the docs, at any time.
- One place for announcements that people can subscribe to (a feed, a
  list or an issue to follow), only for changes that can break clients.
- Point to both where developers look anyway: at the top of the docs
  page of every server, on the website, on the users page.
- Optional: a field or header in the answers of the API that points to
  the announcements. A developer who looks at an answer sees it.
- Who wants to be listed on the users page gives a way to be contacted.
  Over time this becomes the list of contacts that is missing today.
- See ORG-5, "People who already depend on the project".

### More packages first?

Proposal: no. Release what is there, with one exception that is
decided: METUA.

- The step is big already. Every further package makes it harder to tell
  which change caused a difference.
- The packages that add fields and votes (BEARER, WIKIDATA, STREAMGROUP,
  BROADCASTER, TAGV, CTRYV) and PREC need all servers on the same code.
  They belong after phase 4.
- What would help the rollout itself and can be done before:
  - Empty the static list (phase 0).
  - Make sure that no field of a station contains a line break (see the
    notes about VLC), if it is not done already.
  - A way to see the changes per day by source without SQL, if wanted
    (MET).
- **METUA is built first** (decided). It changes nothing for clients and
  shows on the new server at once which app gets errors. It has to be
  finished before phase 1, so that the comparison of old and new runs
  with the code that is released. The old server does not have the
  metric, so the list of User-Agents of phase 0 still comes from its
  access log.
- **STREAMLIMIT-1 and -2 before phase 3** (proposal). The problem is
  new with the streams of 0.8.0. Until it is built, the proxy has to
  protect the server (B5).
- BATCH (a broken item must not stop a batch) protects the pull of the
  new server. Useful, but not a condition.

### Way back

- Phase 1 and 2: stop the new server, nothing else is touched.
- Phase 3: take the new server out of the DNS and out of `mirror` of the
  old one. The changes it sent stay on the old server. That is why phase
  2 comes first.
- Phase 4: restore the dump taken before the upgrade. The migration of
  the language column has no way back once long values exist (LANG).

### Open decisions

- ~~Shadow phase before the DNS entry (proposal), or into the DNS at once
  as the maintainer first said?~~ Settled: fi1 ran as shadow server
  from 2026-12-10, de1 was upgraded on 2026-12-11.
- ~~Fill the new server from a dump (proposal) or by pull?~~ Decided
  (2026-12-11): by pull, from an empty database, no dump.
- How long each phase runs. Left of it: how long fi1 is watched in the
  pool.
- What to do if old devices can not read the answers sent as a stream
  (B3).
- **Does fi1 check stations in the test phase?** Today both servers
  check, each every 2 days (4 days until 2026-12-12), from two
  addresses. An owner of a station sees two checks in 2 days, one a
  day on average. Is that fine (ground rules), or does fi1 run
  without own checks or with a longer interval until it replaces
  de1?

---

## MIGSTART: The start on a database of another version

### State (2026-12-12): built on the branch `migstart`, not merged

Found on 2026-12-12 while the maintainer and I looked at what a
deploy of `master` (the release 0.8.3) does. One commit on the
branch `migstart` (`d3e1ecc`, from `master`), 8 lines of code. He
merges.

**The first version was too big and is gone** (`63c371f`, only
local): it rewrote the check with a new struct and added a guard
that ended the process with the thread. The maintainer (2026-12-12):
a fault is fixed in the line where it is, a change that is not
necessary is not made. What is built now is that.

**None of the three faults is in the migrations themselves.** The
6 migrations of V run up and down without an error. Nothing here
has to be done before 0.8.3 can be deployed. The faults are about
the way back and about a start that fails.

### What was tried

With throwaway MariaDB 11, the binary of `master` and the images
`segleralex/radiobrowser-api-rust:0.8.1` and `:0.7.51`. 0.8.2 was
not tried itself (no image here). It has the same migrations and
the same check as 0.8.1 (read at the tag).

| Case | Result |
|---|---|
| `cli migrate` of `master` on an empty database | 110 migrations, exit 0 |
| 0.8.1 and 0.7.51 with `no-migrations = true` on that database | start, `/json/stats` answers 200, `/json/add` works |
| A vote on that 0.8.1 | `ok: false`, the message is the SQL error (`Table 'radio.IPVoteCheck' doesn't exist`) |
| 0.8.1 without `no-migrations` on that database | panic "Database downgrade would be neccessary", the process stays and answers nothing |
| `master` with `no-migrations` on the tables of 0.8.1 (104) | panic "Migrations are needed", the process stays and answers nothing |
| `cli migrate` of 0.8.1 on the database of `master` | exit 101 |
| The same with `ALLOW_DATABASE_DOWNGRADE=true` or `-a` | ignored, exit 101 again |
| The same with an own config file with `allow-database-downgrade = true` | the 6 down migrations run, 104 migrations, exit 0 |
| A vote on 0.8.1 after that | works, `IPVoteCheck` is the same table as before (`SHOW CREATE TABLE`) |
| `cli migrate` of `master` on it again | 110 migrations, exit 0 |

### The three faults and what is built

**1. The check for a newer database never found anything.**
`migrations_needed` (`src/db/db_mysql/simple_migrate.rs`) had two
loops. The second one, for migrations of the database that the
binary does not know, compared `applied.name == applied.name`: the
inner loop variable had the name of the outer one. Since the commit
`a7741a6` (2025-06-07, first release 0.7.34). So with
`no-migrations` an older version starts on a newer database.

Built: the inner loop variable is `wanted` again (2 lines). With
it an older version with `no-migrations` does not start on a newer
database anymore, as the check was meant from the beginning. The
message is the old one for both directions ("Migrations are needed
but not allowed by parameter!").

To know with it: old pods that restart during a rollout do not come
back, and the gentle way back below works for 0.8.2 only because
0.8.2 still has the fault. To start on a newer database and only
log it was my proposal, it needs the bigger change and is not
built.

**2. A start that fails did not end the process.** The server runs
in a thread, the main thread waits for `SIGHUP`. A panic or an
error ended the thread only. Kubernetes saw a running pod. The
`startupProbe` of the chart catches it for the API after 150
seconds, the worker has no probe.

Built: the two places that refuse the start because of the
migrations (`src/main.rs`, `mainloopitem`, and `do_migrations` in
`simple_migrate.rs`) log their text as an error and end the process
with exit code 1 instead of a panic. Not covered, the process still
stays there: a port that is in use, a migration statement that
fails at the start (`apply_migration` panics), a panic in the loop
of `cli clean-up-worker`.

**3. The downgrade could not be switched on in the image.**
`etc/config-example.toml` is the config file of the Docker image
(`Dockerfile`). It set `allow-database-downgrade = false` and
`no-migrations = false`, the only two settings in it that were not
comments (since the same commit `a7741a6`). A value of the config
file wins over the environment and the command line.

Built: both lines are comments.

**Tests (2026-12-12):** `cargo test` 94 passed, as before (no new
unit tests). By hand with a throwaway database and the binary of
the branch:

| Case | Result |
|---|---|
| Empty database, `no-migrations` | exit 1 after 1 second, the message is in the log |
| Complete database, `no-migrations` | runs, 200 |
| Database with one unknown migration, `no-migrations`, `cli api` and `cli clean-up-worker` | exit 1, the message is in the log |
| The same database without `no-migrations`, `cli api` and `cli migrate` | exit 1, "Database downgrade would be neccessary" is in the log |
| Downgrade with `ALLOW_DATABASE_DOWNGRADE=true`, the example config | the down migration runs, exit 0 |

There is no script for these cases. Proposal (2026-12-12):
`scripts/migration-start-test.sh` with them, one database.

### The way back from 0.8.3 to 0.8.2

**The fixes change nothing here**: the way back goes to 0.8.2, and
0.8.2 has the faults 1 and 3. They work from the version on that
has them. Tried with 0.8.1 in the place of 0.8.2 (see above):

1. `helm rollback`. The migration job does not run (it is a hook
   for install and upgrade). 0.8.2 starts on the migrated database
   and reads as always. A vote answers `ok: false` with the SQL
   error.
2. A job or pod with the image 0.8.2, `cli migrate`, and an own
   config file at `/etc/radiobrowser/config.toml` with `database`
   and `allow-database-downgrade = true`. The variable and `-a` do
   nothing in that image. It runs the 6 down migrations (2026-12-12:
   in less than a second on an empty database). After it votes work
   again.

To know with it:

- The vote numbers stay 0. `20261211_220004_Reset_Station_Votes`
  has no way back.
- The other order (downgrade first) is worse: the pods of 0.8.3
  select the column `LocalVotes` in every list of stations
  (`COLUMNS` in `src/db/db_mysql/mod.rs`), so they fail until the
  rollback is through. Read from the code, not tried.
- `helm upgrade` to the old chart instead of `helm rollback` runs
  the migration job of the old version. It ends with exit 101 and
  is started again up to 50 times (`backoffLimit`).
- Between 1 and 2 the old worker of fi1 pulls from de1 with the old
  `sync_votes` (`GREATEST`), see V, "Mixed versions".

### Not done, proposals (2026-12-12)

- **A migration and its row in `__migrations` are not one step.**
  `apply_migration` runs the statement and then inserts the row, in
  a transaction, but MariaDB commits at every DDL statement. If the
  process ends between the two, the next run applies the migration
  again and fails ("Table already exists"), with every start. Seen
  in the test by accident: a row deleted by hand, the table still
  there, `cli migrate` stays at 109. The repair is the row by hand.
  Not changed.
- `ignore-migration-errors` writes the row also if the statement
  failed.
- The worker of the helm chart has no probe. With fault 2 fixed it
  is not needed for a start that is refused because of the
  migrations.
- `helm-charts`, `values.yaml`: the comment of `logging.level` says
  "0(WARN)", in the code 0 is errors only and 1 is warnings.

---

## CS: Change source and sync fix

### What is done

Code is in `src/rules/mod.rs` (rules + unit tests), used by
`src/check/check.rs` and `src/cleanup/mod.rs`.

- Column `StationHistory.Source` (VARCHAR 200) tells what triggered a change.
  Values: `new`, `stream-header`, `static-db`, `favicon-check`,
  `favicon-extract`, `language-replace`, `tag-replace`, `language-code`,
  `url-normalize`, `country-normalize` (NORM), `state-replace`,
  `state-code` and `state-unknown` (STATE, STATERULE), `pull`, `auto`
  (legacy). One history entry per check,
  multiple triggers are joined by comma in a fixed order.
- `/json/stations/changed` (json, xml, csv) has the field `source`.
- Pull keeps the source of the other server (sanitized, display only).
- Order of precedence for values: stream headers of the owner (own check,
  flag `Station.ExtendedInfo`) > static list (db.radio-browser.info) >
  automatic corrections. Precedence of headers over the static list is per
  station, not per field.
- Static list creates a regular change (only if something differs) instead
  of rewriting the history. Its values run through the same normalizers
  before they are compared, so there is no flapping with the replace tables.
- Warnings in the log (once per reload of the lists): static entry ignored
  because of stream headers; favicon from headers or static list not loadable.
- Change uuid of automatic changes is derived (SHA-256 over previous change
  uuid + station uuid + content, formatted as UUID version 8). Two servers
  with the same starting state calculate the same uuid, existing change
  uuids are skipped on pull (`insert_station_by_change_internal`).
- `/json/config` has `replace_tables_hash`.
- Migrations rename old values: INITIAL -> new, AUTO -> auto, PULL -> pull.

### CS-1: Merge

Done. CS is on `master`, released with 0.8.0 (2026-12-10) and runs on
both servers.

### CS-2 and CS-3: Tests with two servers (done)

`scripts/sync-test-two-servers.sh` runs two servers with two databases that
pull from each other, and `scripts/test-helper-server.py` serves fake
streams and plays an old server. No internet access needed. Verified:

- source `new` and the language codes arrive unchanged on the other server
- both servers check the same streams and apply the same static list
  without pulling: they write the same changes with the same change uuids
  (`static-db`, `stream-header`, `favicon-check`, `favicon-extract`). After
  the pull is switched on again, no server gets a second entry.
- further checks of the same stations write no further change
- a static entry for a station with owner headers is skipped with a warning
- an old server without `source` results in `pull`, and its lowercase
  codes arrive uppercase (NORM)

Found and fixed by the test:

- pull did not store the language codes of a change
- a missing `iso_3166_2` arrived as empty text on the pulling server. A
  static entry without the code then caused a change on that server only.
  Missing and empty are treated as equal now, new rows store NULL.

### CS-2: Test with real streams (done)

`scripts/real-stream-test.sh` fetches a few stations of every category from
the real API (`scripts/real-stream-select.py`: owner headers, HLS, pls and
m3u playlists, redirects, http, https, own ports, codecs, ssl errors,
broken, without favicon, ..), loads them into a local server by pull and
lets it check them twice. Needs internet access and one throwaway database.

Run of 2026-11-21 with 55 stations of 19 categories:

- 54 of 55 had the same result (ok or broken) as the real server, all 52
  that work on both had the same codec. HLS, playlists and redirects work.
- 9 stations got a change by the first round of checks, no station got a
  further change by the second round. No errors in the log.
- Stream headers of a real owner were applied (`stream-header`). 5 other
  stations with owner headers got no change, their values were already
  equal.

Seen in the data of the real server, relevant for the rollout:

- Some stations have unsorted tags and uppercase language codes (`DE`,
  `EN`) on the real server, e.g. both Deutschlandfunk streams. The new code
  normalizes them with the first check (`tag-replace`). Guess, not checked:
  these stations are in the static list, which did overwrite the normalized
  values with every cleanup of the old code. Expect one change for each such
  station after the rollout.
- Pull lowercases language codes when it stores a change (like `/json/add`
  did always), so `DE` of the real server is `de` on the pulling server
  without a change entry.

Limits of this test: it ran inside a sandbox behind a proxy, from a
different location and at a different time than the real check. The 3
stations with `ssl_error` on the real server had no ssl error here, which
can be caused by the proxy. One station was broken on the real server and
worked here, one worked in round 1 and failed in round 2.

Still open:

- **Race for a new station that has owner headers and an entry in the
  static list.** If the cleanup runs before the first check, the static
  entry is applied first, because the owner headers are not known yet. Two
  servers can do this in a different order and write different changes.
  Not seen in the test (the test adds the static entry after the first
  check), only found by reading the code. Possible fix: do not apply static
  entries to stations that were never checked.
- **Real tests in the repository** (`cargo test`): the two scripts need
  running databases. Idea of the maintainer: `testcontainers` /
  `testcontainers-modules` (needs network for cargo).
- Changes are offered to other servers when they are older than 60 seconds
  (`get_changes` in `src/db/db_mysql/mod.rs`). Tests must wait that long.
- **Pull writes one history entry per station and batch.** If several
  changes of one station arrive in the same batch,
  `insert_station_by_change_internal` applies all of them to the station
  and `backup_stations_by_uuid` then copies the final state to the history
  once. The pulling server has only the last change of that station, the
  earlier change uuids are missing in its history. Seen in the test of LANG
  (A had 11 history entries, B 10 after pulling everything at once). Not
  seen in `scripts/sync-test-two-servers.sh`, because there the changes
  arrive in different batches.
  **Fixed (2026-11-22)**: `insert_station_by_change` splits the changes
  into rounds with one change per station at most, every round writes its
  history entries. It became visible in the test with two servers when
  the state became a rule (ISOLIST): a pulled station gets a change by the
  first check, and the next server pulls both changes at once.
- Pull lowercases the languages of a change (`fix_multi_field`), the rules
  do not. A language with uppercase letters that is already in the database
  of one server arrives lowercase on the other, without a change entry. Same
  kind of difference as with the language codes (see above).

### CS-4: Bug in resethistory (done)

`resethistory()` in `src/db/db_mysql/mod.rs` did insert the literal text `{}` as
source. It writes `new` now, tested with `cli reset-history`. Rows that were
written with `{}` before are not repaired, run the reset again if needed.

### CS-5: country-normalize

`calc_country_field` / `calc_country_subdivision_field` change stations and
history directly by SQL without a change entry. Not covered by CS. Becomes
obsolete with CTRY, do it there. The uppercase of the codes moves into the
rules with NORM, the direct SQL and the rewrite of the history stay until CTRY.

Update: `calc_country_subdivision_field` is removed, the state is a rule
with a change entry now (ISOLIST). `calc_country_field` is left.

### CS-6: Show the source on the website

Done (WP-016 and WP-017 of the website). Other repository
(`radiobrowser-web-angular`): show `source` in the change
history of a station. The list of values and their meaning is in
`static/docs.hbs`, section "Old versions of stations".

---

## NORM: Normalize stations when they are added

### Problem

`/json/add` (`add_station_opt` in `src/db/db_mysql/mod.rs`) stores the values
nearly raw. Only `countrycode` is uppercased and the urls run through
`fix_url`. Everything else is corrected later, in two different places:

- `iso_3166_2` (`at-9` -> `AT-9`) and the name of the state (`Subcountry`)
  by the hourly cleanup with direct SQL (`calc_country_subdivision_field`),
  without a change entry (see CS-5). Seen in production by the maintainer.
- tags (lowercase, replace table, sorted), languages and language codes by
  the first check (`rules::normalize_station`), which writes a second change
  right after `new`.

`normalize_station` does not know the codes at all. An entry of the static
list with a lowercase `iso_3166_2` would flap: the static list sets `at-9`,
the SQL makes `AT-9`, the next run is a change again.

### Decided

- `countrycode` and `iso_3166_2` are always uppercase, from the beginning,
  on every way into the database (add, stream headers, static list, pull).
- `languagecodes` stay lowercase (convention of ISO 639, no change of the
  API output, no migration), but are normalized when the station is added
  too.
- A station is normalized from its first history entry (`new`). The rules
  exist in one place only, `src/rules/mod.rs`.
- Response and parameters of `/json/add` do not change, only the stored
  values are normalized at once instead of later. Accepted for this rouille
  endpoint.

### What is done

- `src/rules/mod.rs`: `normalize_code` (trim + uppercase) for `countrycode`
  and `iso_3166_2` as a step of `normalize_station`, reported as source
  `country-normalize`. `normalize_language_fields` and
  `normalize_new_station_fields` are shared between the add path and
  `normalize_station`.
- `add_station_opt` normalizes tags, languages, language codes and
  `iso_3166_2` before the insert. If the code is in the ISO 3166-2 list, the
  name of the state comes from the list, otherwise the free text of the user
  is kept.
- `insert_station_by_change_internal` uppercases `countrycode` and
  `iso_3166_2` of pulled changes. Change uuid and source of the other server
  stay untouched. The import of backups (BAK-1) will use the same path.
  Tested with two servers, see CS-2 and CS-3.
- Unit tests in `src/rules/mod.rs`, and `scripts/smoke-test-change-source.sh`
  adds a station with lowercase codes and checks that it is normalized at
  once and gets no second change by the cleanup.

### Not part of NORM

The hourly SQL (`calc_country_field`, `calc_country_subdivision_field`) stays
as a safety net. Removing it and the rewrite of the history is CTRY-2.
(`calc_country_subdivision_field` was removed later, see ISOLIST.)

---

## V: Votes with time window

### State (2026-12-12): built, on the branch `v-votes`, not in `master`, not released

**Taken out of `master` on 2026-12-12** (maintainer): he is not sure
anymore whether V shall be released before FAV, and with V in
`master` nothing else could be released without it. The merge
`717f037` is reverted on `master` (`234dce6`). The four commits are
picked onto the new branch `v-votes`, on top of the revert
(`cd8111f`, `bb39697`, `f1f5207`, `68ab490`). The code of that
branch is the same as `master` before the revert (`ace9fd2`, `git
diff` is empty). **A normal merge of `v-votes` brings V back.**
Text below that says "merged into `master`" or "0.8.3" was written
before this. In MIGSTART, "0.8.3" means the release with V.

V-0 to V-4 are done (the 4 commits of the branch `v-votes`: V-0, V-1,
V-2 with V-3, V-4). The maintainer merged the branch into `master` on
2026-12-11 (merge commit `717f037`). He releases. What is under
"Decided" below is built as it stands there,
with these details that were decided while building. **Decided by
the maintainer on 2026-12-12: they stay as built.**

| What | Built as |
|---|---|
| Option for the proxies | `trusted-proxies`, default 1 (see "Default 1" below) |
| Options for the votes | `vote-window` (90 days), `vote-fetch-interval` (1 day), `vote-peer-timeout` (7 days). 0 means never, for each |
| Endpoint | `/{format}/stations/local` (json, xml, csv), fields `stationuuid` and `local_votes`. Always the complete list, `limit` and `offset` do not apply |
| Tables | `StationVote`, `ServerSecret` (name and value, the salt is the entry `vote-salt`), `StationPeerNumbers` (one column per number, for the clicks later) |
| Field of a station | `local_votes`, the last field, so the new csv column is the last one |
| `/json/config` | `vote_window_seconds` |
| Which servers are added up | the pull servers (`servers_pull`). Numbers of a server that is not in the list anymore are removed |

How it behaves:

- A vote is visible at once (`votes` and `local_votes` plus 1). The
  cleanup counts again from the table, so a number can never drift.
- The fetch runs at the start of the worker and then every
  `vote-fetch-interval`. After a fetch the sums are calculated at
  once.
- Expired votes are deleted also if `delete` is off. Reason: the
  window is what `votes` means, and how long a voter hash is kept.
- The salt is made at the first vote (two random uuids, 32 bytes) and
  never leaves the database. It is not in the backup: the backup is
  the station list as JSON, no tables.
- The same client voting on two servers counts on both, like a click
  does. The hash of one client is different on every server (own
  salt), so the servers could not compare voters even if they wanted.
- Clicks still use the full address. For IPv6 that is weak in the
  same way as it was for votes (a device changes its address by
  itself). Proposal: use the /64 for clicks too, with CLICKS.

**Default 1 for `trusted-proxies`:** until now the header
`X-Forwarded-For` was used whenever it was there. With the default 0 a
server behind a proxy would see all clients as one after the upgrade,
without any error. With 1 a normal setup (one reverse proxy) keeps
working. A server without any proxy must set 0, it is in the README
and the example config.

**To check before the release, on fi1 (maintainer):** the access log
must show the same client addresses as with 0.8.1. If a second proxy
appends its own address to `X-Forwarded-For` (a load balancer in http
mode), all clients would be that proxy with the value 1, and the
value must be 2. From the logs of 2026-12-11 it is one entry on both
servers, so 1 is expected to be right. Not verified on de1 with this
version.

**Tests (2026-12-11):**

- `cargo test`: 87 passed (80 before). New: the client address (5
  tests, they replace 1), the voter network, the voter hash, the
  list in all formats.
- `scripts/vote-test.sh` (new, two servers, about 2 minutes, 55
  checks): all passed. One vote per voter, invented header entries,
  IPv6 /64, the sums on both servers, no number counted twice after
  more rounds, a wrong number is corrected, a server that does not
  answer (its numbers stay, then expire, then come back), expiry of
  votes and a renewed vote that stays.
- `scripts/sync-test-two-servers.sh`: 0 failed.
- Migration on the dump of de1 of 2026-12-11 (68,137 stations,
  52,142 of them with votes, sum 20.3 million, 18,125 rows in
  `IPVoteCheck`): 98 to 110 migrations in 2.8 seconds, exit 0. After
  it all `Votes` are 0, a vote works, `topvote` shows it first.
- The count of the cleanup on that data with 15,000 votes and 3,000
  numbers of another server: 0.24 seconds, 0.17 when nothing changes.

**`scripts/axum-stations-test.sh` can not run anymore since V is on
`master`.** It starts the last version with rouille on the same
database, and that version does not start on a database with newer
migrations. Its 618 checks were not run for V. **Decided by the
maintainer on 2026-12-12: the comparison with rouille is retired.**
The checks that need no reference are kept, the rest is removed from
the script, and "How to build and test" is changed with it. Not
started.

**Which servers add up their votes: the pull servers, as built**
(decided by the maintainer on 2026-12-12). de1 has no pull server
today, so de1 does not count the votes of fi1 until it pulls from
fi1. For the pool both servers take writes and must pull from each
other anyway (changes, checks, clicks), then it fits. No own option
for the vote servers.

**Said by the maintainer (2026-12-12):** votes as a number can not be
used today, because people game the system. A sync of votes between
the servers makes no sense until all work packages for the
calculation of the votes are done. He switches the sync of votes on
again himself then, not before. So the missing votes of a server
that was filled by pull (ROLLOUT, fi1) are nothing to repair and no
criterion for the rollout (confirmed, 2026-12-12).

For the release with V it means (decided by the maintainer on 2026-12-12): the
default of `vote-fetch-interval` in the code stays 1 day, and the helm
chart writes the option, so that he can switch the fetch of
`local_votes` off on de1 and fi1 (`votes.fetch_interval: "0secs"` in
the values of a server) and on again later. With the fetch off,
`votes` of a station is the number of that server alone. Entered in
the values of de1 and fi1 on 2026-12-12 (asked by the maintainer,
`helm-charts/test/`, not in git): `votes.fetch_interval: "0secs"`.
Rendered: `vote-fetch-interval = "0secs"` and the checksum of the
config, nothing else changes. It takes effect with the next
`helm upgrade` of each server, 0.8.1 ignores it.

The packages that have to be done before he switches the fetch on
(decided by the maintainer on 2026-12-12): **FAV** (public favourite
lists count into `local_votes`) and **CLICKS** (CLICKS-0 and the
exchange of the click numbers between the servers). V in a release
alone is not enough.

**For the release (order):**

1. Merge `v-votes`: done by the maintainer (2026-12-11, `717f037`).
   The details in the table and the servers that add up their votes
   are decided (2026-12-12), `scripts/axum-stations-test.sh` too
   (the comparison with rouille is retired). The check on fi1 is
   still to do.
2. Version: 0.8.3. The maintainer decided on 2026-12-12 for the next
   patch number and against the proposal 0.9.0 (`votes` changes its
   meaning for every client). That was 0.8.2 until the hotfix
   `catparam` came on the same day: the hotfix goes out first as 0.8.2
   (see AXUM, "Found in production"), V follows as 0.8.3.
3. Helm chart: the template must write `trusted-proxies`,
   `vote-window`, `vote-fetch-interval`, `vote-peer-timeout`.
   - `trusted-proxies` is done (2026-12-11, asked by the maintainer):
     value `api.trusted_proxies`, default 1, commit `d8f158c` in
     `helm-charts`. Rendered with the values of de1 and fi1: one new
     line in `config.toml`, nothing else changes. 0.8.1 ignores the
     option (the config file is read key by key).
   - The three vote options are done (2026-12-12, asked by the
     maintainer): values `votes.window`, `votes.fetch_interval`,
     `votes.peer_timeout` with the defaults of the server, commit
     `b8e09ee` in `helm-charts`. Rendered with the values of de1 and fi1:
     three new lines in `config.toml` and the checksum of the config,
     nothing else changes. `--set votes.fetch_interval=0secs` gives
     `vote-fetch-interval = "0secs"`, which the worker reads as never
     (`src/main.rs`). 0.8.1 ignores the options.
   - de1 and fi1 need no entry in their values: 1 is right for both.
     de1 has a load balancer of Hetzner in front of Traefik that
     passes the address of the client with the PROXY protocol
     (maintainer, 2026-12-11). So Traefik sees the client and writes
     the only entry of the header, and the access log of de1 shows
     the addresses of the clients. If the load balancer is ever
     changed to HTTP mode the value becomes 2 and Traefik must trust
     the load balancer (`forwardedHeaders.trustedIPs`).
4. Both servers need the version, see "Mixed versions".
5. Tell the users before: `votes` of all stations goes to 0, `topvote`
   and `order=votes` start empty. Website: the text next to the vote
   button, and what it shows for `ok: false` (own `TODO.md` there).

**Mixed versions** (one server new, one old):

- The new one does not count the votes of the old one (the old one
  does not have `/json/stations/local`, the fetch logs an error).
- An old one that pulls from a new one still takes `votes` of the
  first 1,000 stations with `GREATEST`, so it keeps its old numbers.
- During the upgrade of one server (old pods still running on the
  migrated database): a vote on an old pod fails, `IPVoteCheck` is
  gone. A few minutes.

**The way back from 0.8.3** (tested on 2026-12-12): see MIGSTART,
"The way back from 0.8.3 to 0.8.2". The vote numbers stay 0.

**Found on 2026-12-12, open:** `topvote` does not start empty, other
than the changelog says ("start empty"). The query is `ORDER BY
Votes DESC LIMIT n` without a filter (`sink_stations_topvote`), so
with all votes 0 it returns n stations in the order the database
gives them, also in the tab of RadioDroid
(`json/stations/topvote/100`). Asked to the maintainer on
2026-12-12, not answered yet: leave it (the list fills within days,
the dump of de1 had 18,125 votes of one day), or return only
stations with `votes > 0`. Until then the changelog text is wrong.

### Problem

- `votes` only ever increases. One station has more than 800000 votes with
  about 1000 clicks a day.
- Limit today: 1 vote per IP and station in 24 hours (`IPVoteCheck` table,
  `vote_for_station` in `src/db/db_mysql/mod.rs`). The docs wrongly say
  10 minutes.
- The "IP" is the raw text of the header `X-Forwarded-For`, in rouille
  (`src/api/mod.rs`) and in axum (`client_ip` in `src/api_axum/other.rs`).
  If the proxy appends instead of replaces, a client gets a new "IP" with
  every invented value. Until 2026-11-22 `vote` of axum did read the header
  `Forwarded` instead, see AXUM.
- `sync_votes` takes `GREATEST(Votes, :votes)` from the other server, so
  votes can never go down. It also pulls the complete station list for that.

### Decided

- Keep the field `votes`, give it a new meaning: number of distinct
  supporters within a time window.
- Votes table similar to the click table, but with a salted hash instead of
  the IP, one row per (station, voter hash), not synced between servers.
- Voting again inside the window returns the same rejection message as
  today, but refreshes the timestamp. A vote stays valid as long as it is
  renewed from time to time.
- Window is configurable (`vote-window`), default 90 days.
- rouille and axum vote endpoints call the same database function and behave
  the same ("variant A"). This is the agreed exception to the rouille rule.
- Votes are no longer synced. Every server sums up what it stores locally
  (votes, and later public favourite lists) into a new exported field
  `local_votes`.
- Once a day a server fetches `local_votes` of the other servers and adds
  them to its own number. That sum is `votes`. Sums are never exported, so
  nothing is counted twice.
- **V is built alone for now** (maintainer, 2026-12-11), without the
  click numbers of CLICKS. The endpoint and the table of V-3 are made so
  that the click numbers can be added later.
- **The old vote numbers are set to zero at the switch** (maintainer,
  2026-12-11). `topvote` and `order=votes` are nearly empty at first and
  fill with the votes of the following weeks.

### V-0: Client IP for axum

Done. `client_ip` in `src/api_axum/other.rs` for all
endpoints and the access log, `voter_network` in `src/api/voter.rs`
for the /64. (The old question about the second port is gone, the
server has one port since 0.8.0.)

One function used by all axum endpoints: configurable number of trusted
proxies, parse to an IP address, IPv6 reduced to its /64 network. Use it in
`src/api_axum/vote.rs`.

### V-1: Votes table

- Migration: new table, e.g. `StationVote(StationUuid, VoterHash BINARY(32),
  VoteTime DATETIME, UNIQUE(StationUuid, VoterHash))`. Drop `IPVoteCheck`.
- Voter hash = SHA-256(salt + normalized IP). The salt is created at first
  start and stored in the database, it must be stable for the whole window.
- Config `vote-window`, default `90days`.
- Rewrite `vote_for_station` (used by rouille and axum): upsert, same
  messages as today.

### V-2: Calculate local_votes and votes

- In the cleanup worker (see `update_stations_clickcount` for the pattern):
  delete expired votes, then
  `local_votes = count of votes in window`.
- New column `Station.LocalVotes`, exported as `local_votes` in the station
  struct (additive field).
- `Station.Votes = LocalVotes + sum of the last known local_votes of every
  other server + ListVotes (see FAV-5)`.

### V-3: Exchange local_votes between servers

- New small axum endpoint that returns only station uuid and `local_votes`,
  only for stations with at least one. Independent from the change sync,
  which has known problems.
- Daily fetch from every configured server, stored per source server in an
  own table (e.g. `StationVotePeer(Server, StationUuid, LocalVotes,
  FetchedAt)`). Values of a server that does not answer for a configurable
  time expire.
- Every server must fetch from all others, because nobody forwards sums.
- Only sum values from trusted servers (today: all configured pull servers).
- Remove `sync_votes` and the full station list pull that only exists for it
  (`src/pull/mod.rs`, comment "we need it to keep votes in sync").
- The same endpoint and the same table are meant to carry the local click
  numbers too, see CLICKS. Plan them together.

### V-4: Docs

Fix the text of `votes` in `static/docs.hbs` ("only ever increases"), document
`local_votes`, the window and the new endpoint. Say clearly that the numbers
are hints for popularity, not verified voting results.

### Open decision

- Decided by the maintainer (2026-12-11): the old
  vote numbers are set to zero at the switch. They are not saved in an own
  column.
- IP hashes are kept for the whole window (today IPs are kept 24 hours). The
  maintainer accepted 90 days as configurable default, mention it in the docs.

---

## CLICKS: Local click numbers instead of the sync of single clicks

**Proposal after an idea of the maintainer (2026-11-22), not decided in
detail.** Ask about the points under "Open decisions" before implementing.
No code yet.

### Idea of the maintainer

Is the sync of clicks still needed? Or should it work like the votes (V):
every server exports a field with its local clicks, every server fetches
that from all others and adds the numbers up.

### What exists

- A click (`/{format}/url/{uuid}`) writes a row into `StationClick` with
  the IP (`increase_clicks` in `src/db/db_mysql/mod.rs`). The same IP
  counts for the same station only once within `click-valid-timeout`
  (default 1 day). After that time the IP of the row is removed
  (`remove_unused_ip_infos_from_stationclicks`), after `clicks-timeout`
  (default 5 days) the row (`delete_old_clicks`).
- The cleanup calculates three values per station from these rows
  (`update_stations_clickcount`):
  - `clickcount`: number of stored clicks of the station
  - `clicktrend`: clicks of the last 24 hours minus clicks of the 24 hours
    before
  - `clicktimestamp`: the last click
  They feed `topclick`, `lastclick` and `order=clickcount`.
- Sync: the pull fetches every single click of the other server
  (`pull_clicks` in `src/pull/mod.rs`, `/json/clicks?lastclickuuid=..`,
  options `enable-click-sync`, default on, and `chunk-size-clicks`,
  position in `PullServers.lastclickuuid`) and stores it without IP in the
  own `StationClick` (`insert_clicks`).
- `/json/clicks` is public: station uuid, click uuid and time of single
  clicks, no IP.
- About 260000 clicks per day (see MEM). Today there is one server, the
  sync has nothing to do.

**The docs and the code disagreed about `clickcount`**: `static/docs.hbs`
said "Clicks within the last 24 hours", the code counts all stored clicks,
which is the window `clicks-timeout` (5 days by default). Decided on
2026-12-11: the code stays, the docs are changed (done). de1 has 1 day,
fi1 7 days, de1 gets 7 days after its upgrade.

**`clicktrend` on de1 is not a trend** (found on 2026-12-11, public API
of both servers, about 09:10 UTC). de1 keeps clicks for 1 day, so the
"24 hours before" are always empty:

| | de1 (clicks kept 1 day) | fi1 (7 days) |
|---|---|---|
| stations with clicks | 39,312 | 48,389 |
| `clicktrend` equal to `clickcount` | 39,301 | 12,132 |
| negative `clicktrend` | 0 | 14,943 |

- `order=clicktrend` is the same list as `order=clickcount` on de1.
- `clicks-timeout` must be 2 days or more. 7 days on de1 repair it.
  The server warns at start now if it is less (done, 2026-12-11).
- fi1 was filled by pull on 2026-12-10 and only got the one day of
  clicks that de1 keeps. Its trend is right from 2026-12-12 on. The
  same will happen to every server that is filled by pull.

**Weaknesses of the formula** (opinion of 2026-12-11, for the talk
about another formula, nothing decided):

- It is an absolute difference, so it ranks size and not change. The
  top 4 by trend on fi1 are 4 of the biggest stations by count. From 5
  to 50 clicks is far below from 5,000 to 5,100.
- Most values are noise: 29,584 of 41,592 values that are not 0 on fi1
  are 1 or 2 (plus or minus).
- Day against day has the week in it: Saturday against Friday is a
  trend for all stations at once.
- It is easier to push than `clickcount`: a new station needs no
  history, 200 clicks from 200 addresses put it near the top. And the
  address of the client can be forged (MISC-1, V-0).
- A new formula changes what an existing field means. Needs a
  decision, maybe a new field next to the old one.

### clicktrend: what the maintainer wants (2026-12-11)

Said by the maintainer. The first two are the rule, the third is
thinking and no decision:

- **`clicktrend` must always work, with any `clicks-timeout`.** With
  24 hours and with 7 days. A feature that does not work at all is the
  bad thing.
- **Less clicks kept means less quality, not no quality.** How long
  clicks are kept costs performance. The owner of a small server may
  keep fewer clicks for that reason, and shall still get a trend.
- He is not sure that a trend makes sense at all with a very short
  time.

Asked which way to go, he first chose "only write it down". After way
2 was explained he decided the points below, one by one (2026-12-11).

### clicktrend: decided (2026-12-11)

1. **Way 2: counters per station and day in an own table.** The numbers
   are calculated from it and do not depend on how long single clicks
   are kept. Way 1 (halves) is not built.
2. **One row per station and UTC day.** No hours.
3. **The counters are kept by an own config option, default 30 days.**
4. **Two values:**
   - clicks: last complete day minus the average of the 6 days
     before. A number of clicks, an integer.
   - score: `(a - b) / sqrt(b + 1)`, `a` = last complete day, `b` =
     the average of the 6 days before. Says how far a change is beyond
     chance.
5. **`clicktrend` changes to the new clicks formula, the score is a new
   field** with its own `order`. It is a change of an existing field,
   decided by the maintainer. It goes into `CHANGELOG.md` and
   `static/docs.hbs`.
6. **With less than 7 days of counters the average is taken from the
   days that exist.** One older day: day against day. No older day:
   0. Always a value, coarser with a short history.
7. **`clickcount` comes from the counters too, with an own window**: the
   sum of the last N days, N as a config option, default 7. It
   includes the running day. This replaces the decision of the same
   day that `clickcount` follows `clicks-timeout`, from the release on
   that has the counters. Until then that decision holds.
8. **Pulled clicks count into the day of their time, like local
   ones**, for now. Whether single clicks are synced at all stays a
   question of this package (not final).
9. **Own release after 0.8.1** (0.8.2 or 0.9.0), tried on fi1 first.
   0.8.1 goes out before with the fixes.

### CLICKS-0: Counters per day, `clickcount` and `clicktrend` from them

The first step of this package. Decided above, the details here are
proposals to confirm when implementing. Not started.

- Table, for example `StationClickDay (StationUuid CHAR(36), Day DATE,
  Clicks INT UNSIGNED, PRIMARY KEY (StationUuid, Day))`, with
  `ON DELETE CASCADE` to `Station` like `StationClick`. One migration
  per statement (ground rules).
- Write: `increase_clicks` and `insert_clicks` (pull) add 1 to the row
  of the station and the day of `ClickTimestamp` (`INSERT .. ON
  DUPLICATE KEY UPDATE`), in the same transaction as the click.
- First start: fill the table once from `StationClick`, so that a
  server has as many days as it has single clicks.
- Options (names are proposals): `click-counters-timeout` (default
  "30days", the cleanup deletes older rows), `clickcount-days`
  (default 7). Both in `/json/config`.
- `update_stations_clickcount` reads the counters instead of
  `StationClick`.
- `ClickTimestamp` of the station (`clicktimestamp` in the API):
  today the same statement sets it every time to the newest row of
  the station in `StationClick`. A station whose last click is older
  than `clicks-timeout` gets NULL. With a short `clicks-timeout` that
  loses the time of the last click. Proposal (Claude, 2026-12-11):
  set it when a click is written and never calculate it again from
  the rows, so it does not depend on `clicks-timeout`.
- "The days that exist" (point 6), proposal: the older days are the up
  to 6 days before the last complete day, but not before the oldest
  day in the table and not before the day the station was added. A
  day in that range without a row is a day with 0 clicks.
- The score has decimals. Proposal: a new column `ClickScore` as
  `FLOAT`, the field `clickscore` in the API with 2 decimals, and
  `order=clickscore`.
- `clicktrend` changes once a day (complete days). `clickcount` moves
  during the day, because it includes the running day.
- With this the warning at start (`clicks-timeout` shorter than 2
  days) is removed, and `clicks-timeout` is only the time single
  clicks are kept. A small server can set it to 1 day (the minimum is
  `click-valid-timeout`, the rule of one click per address and day
  needs the rows that long).
- Docs: the texts of `clickcount` and `clicktrend` in
  `static/docs.hbs` change again, `clickscore` is new.
- Test: unit tests for the formula with a short and a full history, a
  script with a real database that writes clicks with times over 8
  days and compares the three numbers, and the pull between two
  servers (`scripts/sync-test-two-servers.sh`).
- Open: the new field and options need names. Whether a station
  younger than some days gets no score (pushing, see below).

### clicktrend: what was looked at

The two ways and the formulas, as they were before the decisions.

**Way 1: halves of the kept time**

- `clicktrend` = clicks of the newer half minus clicks of the older
  half of the time that clicks are kept.
- Whole days when the time allows it: 7 days are 3 against 3, 2 days
  are the formula of today. Else half of the time: 24 hours are 12
  against 12.
- Clicks are never deleted (`delete` off or `clicks-timeout` 0): a
  fixed window, 2 days as today.
- The server has less data than the window (filled by pull): the time
  from the oldest click to now is the window.
- The catch below 2 days: 12 hours against 12 hours is partly day
  against night, every station swings with the clock. Help: scale the
  older half by the clicks of all stations in both halves (or of all
  stations of the country), so that only a station that moved
  differently from the rest shows a trend.
- Quality with 24 hours: a real number for stations with some hundred
  clicks, noise for small ones, and the rhythm of a region stays in it
  if the scale is the whole traffic. That is "less quality, not none".
- Small: the one statement in `update_stations_clickcount`, the window
  as a parameter (callers: cleanup and pull).
- The size of the number grows with `clicks-timeout`, like
  `clickcount` does (decided for `clickcount` on 2026-12-11).

**Way 2: clicks per station and day in an own table**

- The trend does not need single clicks, only "clicks of this station
  on this day". One row per station and day, only for stations that
  had a click: about 40,000 rows per day on de1.
- With it a trend over 7 days costs nearly nothing, also on a server
  that deletes single clicks after 24 hours (it needs them one day for
  the rule "one click per address and station and day"). The quality
  of the trend does not depend on `clicks-timeout` then.
- More work: a table, a migration, the click writes the counter too,
  and a decision what pulled clicks do. Near to the counters of the
  proposal below, plan it together.
- This is the answer to "keeping clicks costs performance": it takes
  the trend out of that cost.

**Formulas that were looked at** (`a` = clicks of the newer time, `b` =
what is normal for the same length of time)

| Formula | What it ranks | Weakness |
|---|---|---|
| `a - b` (today) | size | big stations are always on top, small ones are noise |
| `(a - b) / b` | growth in percent | 1 to 3 clicks is +200 %, not defined for `b = 0` |
| `(a - b) / (b + k)`, `k` about 10 | growth, damped for small stations | `k` must be picked |
| `(a - b) / sqrt(b + 1)` | how unusual the newer time is | harder to explain |

- For `b`: the time before (today), or the average of all older days
  that are kept. The second is calmer and has less of the weekday in
  it, and needs way 2 or a long `clicks-timeout`.
- Opinion of Claude, not decided: the last formula with the average as
  `b`. A count that is `b` normally moves by about `sqrt(b)` by chance,
  so the result says how many times bigger than chance the change is.
  From 5 to 50 gives about 18, from 5,000 to 5,100 about 1.4, from 1 to
  3 about 1.4. And as a new field next to `clicktrend`, so that the old
  field keeps its meaning.
- No formula solves: pushing a new station with clicks from forged
  addresses (`b = 0`; a minimum age of the station helps, a client
  address that can not be forged solves it, MISC-1), and a server that
  was filled by pull and has no older days yet.

### Assessment

The sync of single clicks is not needed for what the numbers are used for.
The model of the votes fits, even better than for votes:

- Only sums are used. No server needs the single clicks of another one.
- The protection against double clicks is local anyway (IP and station on
  the server that takes the click). The sum of local numbers is right. A
  listener who clicks the same station on two servers within the time
  window counts twice, that is the case today too.
- Much less data: a short list of stations with numbers instead of some
  100000 rows per day and server.
- More robust: no position in a stream of clicks that can get stuck, and
  the numbers of a server that is down simply expire.
- IPs and single clicks do not leave the server that saw them.

What is lost:

- `/json/clicks` only has the clicks of the own server.
- The numbers of the other servers are as old as the fetch interval.

### Proposal

- Per station three local values, calculated by the cleanup like today
  and stored in own columns: the local clicks of the window, the two
  counters of 24 hours that the trend needs, the last local click.
- Export in the same small endpoint as `local_votes` (V-3): per station
  that has at least one value `stationuuid`, `local_votes`,
  `local_clickcount`, the two counters for the trend,
  `local_clicktimestamp`. As a stream with `RowWriter`
  (`src/api_axum/rows.rs`).
- Fetch from every configured server with a configurable interval.
  Proposal: 1 hour, clicks move faster than votes. One interval for both
  is simpler than two. Stored per source server in the table of V-3,
  values of a server that does not answer for a configurable time expire.
- Adding up in the cleanup: `clickcount` = local + sum of the others,
  `clicktrend` from the summed counters, `clicktimestamp` = the latest of
  all. Sums are never exported, so nothing is counted twice.
- Remove the sync of single clicks: `pull_clicks`, `insert_clicks`,
  `get_pull_server_lastclickid` / `set_pull_server_lastclickid`, the
  options `enable-click-sync` and `chunk-size-clicks`.
- `/json/clicks` stays and answers with local clicks. Say so in the docs.
- Docs: meaning of `clickcount` (see above), the new fields, the endpoint.

### Open decisions

- **Does anybody use `/json/clicks` across servers?** The metrics show how
  often it is called from outside (label `url`, see MET-0). If yes, what
  for.
- **One interval for votes and clicks, or two?**
- **Window of `clickcount`**: decided (2026-12-11): the sum of the
  counters of the last N days, default 7, see "clicktrend: decided".
  For the exchange between servers the window must be the same on all
  of them, otherwise the sum mixes windows. With counters per day that
  can be exchanged per day, so each server sums its own window.
- **Pulled clicks and the counters**: they count like local ones for
  now (decided, not final). Final with the question of this package
  whether single clicks are synced at all.
- **Transition** with servers of the old and the new version side by
  side: an old server keeps pulling single clicks, a new one only offers
  its local ones. As long as only the maintainer runs servers they can be
  updated together.
- **Trust**: only add up the numbers of trusted servers, like V-3 (see
  TRUST). A server could report any number.

### Not part of it

- The sync of checks stays. GEO needs the single results of every checker.
- Do it together with V-2 and V-3, not alone before: the endpoint and the
  table are the same.

---

## FAV: Favourite lists across devices

### Goal

Users want the same favourites on the website, in RadioDroid and other apps,
without a login. Second goal: public lists count as votes.

### Decided

- Identity is a key pair. A list is addressed by its public key. A client
  can hold several lists (one key each), the server has no concept of a user.
- Transfer between devices by QR code. The QR code must contain the secret,
  otherwise the second device can only read. Recommended: a link with a
  32 byte seed after the `#` (never sent to the server).
- Two kinds of lists, chosen **explicitly when the list is created, no
  preselected default**, with pros and cons shown to the user:
  - **public**: everybody can read it, only the key owner can change it.
    Counts for votes.
  - **private**: encrypted on the client, the server stores an opaque blob.
    Does not count for votes.
- **Every list is on every server (2026-12-04).** Lists are synced between
  the servers. Reasons: a client gets a random server, so the second device
  often asks a server that did not get the list from the first one. And a
  server that is switched off and taken out of the group must not take its
  lists with it.
- **The sync is open, servers do not log in to each other (2026-12-04).**
  It is accepted that anybody can find out which lists exist. Nobody can
  change or forge a list, the signatures prevent that. This replaces the
  earlier decision "public means unlisted, no endpoint that enumerates
  lists".
- **Public lists contain only station uuids, no name and no stream url
  (2026-12-04).** With an open sync any free text in a public list would be
  an anonymous store for any text with an audience. Name and url come from
  the database when the list is read. Price: a public list can not show a
  station that was deleted on the server.
- Private lists keep station uuid plus name and stream url. The server can
  not read them anyway.
- **Votes of lists are not part of `local_votes` (2026-12-04).** Every
  server has the same lists, so every server counts them itself. Summed
  over the servers they would count once per server.
- Lists are not part of the backup export. Who wants to keep them through a
  total loss uses a dump of the database (see BAK).
- **Lists have no title (2026-12-04).** The format does not define one. A
  client can give a list a name locally, that name does not travel to the
  second device.
- Lists are deleted when they are not used for a configurable time, default
  90 days.
- **Deleting must happen the same way on all servers (2026-12-04).** So
  only signed actions of the owner count as use: a write or a keep-alive.
  Reads by others do not count anymore. They happen on random servers and
  can not be passed on with a signature, server A would delete a list that
  is still read on server B. This replaces the earlier rule "last change
  and last read access".
- The server is a sync cache, not the source of truth. Clients keep a local
  copy and upload it again with the same key if the server does not know the
  list anymore.
- Crypto must be easy in many languages and in the browser: Ed25519
  signatures, HKDF-SHA256 for key derivation from the seed, AES-256-GCM for
  private lists. Sign the payload as bytes, never as re-serialized JSON.
  Version byte in the format, test vectors in the docs.
- Multiple lists per user are fine (comes for free). **No directory and no
  ranking of public lists by the project** for now: popular lists are a new
  target for manipulation. Sharing happens by link. With the open sync
  somebody else could build a directory, that is accepted.
- Only own lists count for votes, not subscribed ones.
- **A list can be brought from the phone into a browser on a desktop
  (2026-12-04).** A desktop usually has no camera, so the transfer link as
  QR code only works from the browser to the phone. For the other
  direction the browser shows a QR code with a request and the phone
  scans it (pairing, see below). In both directions the phone scans.
- **Every limit is an option of the config with a sane default
  (2026-12-04).** This is the ground rule, the maintainer repeated it for
  the limits of lists.
- **A renewal is accepted and spread to the other servers only when the
  last one is old enough (2026-12-04).** How old is an option. If it is
  not set, it is half of the life time of a list (45 of 90 days).
- **A few bad actors must not be able to overload the servers
  (2026-12-04).** The servers are there to deliver lists. A single request
  must not turn into work that is spread to all servers again and again.
- Endpoints only in axum.

### Proposed details (suggested, maintainer did not object, confirm when implementing)

**Limits and format**

- All limits with proposed defaults. The numbers marked with (guess) have
  no measurement behind them, check them against real numbers after the
  start:

  | Option | Default | Meaning |
  |---|---|---|
  | `list-timeout` | 90 days | life time of a list after the last signed action of the owner |
  | `list-renew-after` | half of `list-timeout` | a renewal is accepted when the last signed action is at least this old |
  | `list-vote-min-age` | 14 days | a list counts for votes after this time |
  | `list-max-entries` | 500 | stations per list |
  | `list-max-bytes` | 32 KB | size of an envelope, see open decisions |
  | `list-write-limit-per-day` | 20 (guess) | accepted writes per list |
  | `list-create-limit-per-day` | 5 (guess) | new lists per IP (/64 for IPv6) |
  | `list-create-limit-net-per-day` | 50 (guess) | new lists per /48 (IPv6) or /24 (IPv4) |
  | `list-create-limit-total-per-day` | 50000 (guess) | new lists per server, then no new lists until the next day |
  | `list-max-total` | 1000000 (guess) | stored lists per server |

- The start checks the options and refuses to run with a clear message if
  they do not fit together, e.g. `list-renew-after` not smaller than
  `list-timeout` (no list could ever be renewed).
- `list-timeout` must be the same on all servers, otherwise they delete
  different lists. Put it into a hash in `/json/config`, like
  `replace_tables_hash`. The other limits may differ between servers.
- When the apps start to support lists, many users create a list within a
  few days. The limits in total must be high enough for that wave.
- Timestamps with day precision only.
- Private blobs padded to fixed size steps, so the size does not reveal the
  number of favourites.
- Switching the kind later: private to public is unproblematic. Public to
  private must warn that copies may exist. The maintainer mentioned switching
  as nice to have, the explicit choice at creation is the firm requirement.

**Sync between servers**

- Every server gives every envelope it accepts a local running number. An
  endpoint returns the envelopes after a given number, in that order. Other
  servers pull from it with a position per source, like the pull of changes
  (`PullServers`).
- A server pulls only from the servers in `mirror`. Lists of a foreign
  server only arrive if that server is configured there.
- Every server verifies the signature of every envelope itself, also of
  pulled ones. This fits the ground rule that a server only believes what
  it verified.
- Which envelope wins, the same rule on every server:
  - higher counter wins
  - same counter and other content: the greater signature wins (compare
    the bytes). Without this rule servers would keep different versions.
  - lower counter: ignore
- Deleting is synced: a signed delete is kept as a small entry without
  content and travels like a list. Otherwise a server with an old state
  brings the list back.
- The signed keep-alive of the owner is synced the same way.
- Private lists are synced like public ones. For the servers they are
  blobs, nothing is counted.
- From sync a server accepts station uuids it does not know (the station
  may arrive later). From a client it accepts only existing ones (FAV-3).

**The second device must not wait for the sync**

- A user creates a list on server A and scans the QR code with a second
  device seconds later. That device may ask server B, which pulls only
  every hour or every 3 hours.
- The client solves it, not the server: if a server does not know the
  list, the client asks the other servers itself. It knows them from the
  DNS list anyway. The transfer link can name the server the list was
  written to, then the first try is the right one.
- Not proposed anymore: a server that asks the other servers on a miss.
  Every request for a list that does not exist would cause several requests
  between servers, a tool to load them.

**Pairing: from the phone into the browser**

- The browser creates a key pair only for this transfer (X25519) and a
  random id, and opens a mailbox on the server it happens to talk to. The
  server answers with its own public name (from `server-url`) and the time
  the mailbox expires.
- The browser shows a QR code with: name of the server, id, its temporary
  public key.
- The app scans it, encrypts the seed of the list for that key and puts it
  into the mailbox on exactly that server. Not on a server from the DNS
  list: `all.api.radio-browser.info` has several addresses, phone and
  desktop would talk to different servers.
- The browser fetches the content once and decrypts it. Fetching deletes
  it.
- The server only stores a small encrypted block for some minutes. It
  never learns the seed. It can not swap the key either, the QR code goes
  from the screen into the camera without passing the server.
- What the backend needs, and nothing more:
  - a small table in the database (id, block, expiry, hash of the IP that
    opened it). In the database and not in the memory of the process:
    several API processes run behind one name.
  - three calls, all `POST`, all on the uncached router with
    `Cache-Control: no-store`: open, put (once), fetch (once, deletes)
  - limits as options: `list-mailbox-timeout` (5 minutes),
    `list-mailbox-max-bytes` (512), mailboxes opened per IP and hour,
    open mailboxes in total
  - the cleanup deletes expired mailboxes
  - CORS for the website, also for the other endpoints of lists
  - without `server-url` the server does not offer pairing
- No sync between servers, no change of the format of lists. It can be
  added after the first version without breaking anything.
- Fallback without any code on the server: the app shows the transfer link
  to share, the user sends it to himself. The secret then passes mail or a
  messenger, the app should say so.
- The transfer link in the other direction should name the server the
  list was written to as well, so the phone finds it without waiting for
  the sync.

**Protection against load by a few actors**

- Rule: a request of a client causes work on other servers only through
  the sync, and the sync transfers states, not events. A server has one
  row per list. However often a list is written between two pulls, the
  other servers get one envelope.
- So the work of the sync per interval is at most: number of lists that
  changed, times `list-max-bytes`. The limits below cap both.
- **Writes per list**: `list-write-limit-per-day` per public key
  (proposal: 20). Without it the owner of one list could write it many
  times per second, every write a signature check and a database write.
- **New lists per IP**: `list-create-limit-per-day`, as before.
- **New lists per larger network**: the same kind of limit per /48 for
  IPv6 and per /24 for IPv4. A /48 contains 65536 networks of size /64,
  the limit per /64 alone does not stop somebody who has one.
- **New lists in total**: `list-create-limit-total-per-day` per server.
  When it is reached, nobody can create a list on this server for the rest
  of the day. Existing lists keep working. An attack can then block new
  lists for a day, it can not fill the disks of all servers.
- **Lists in total**: a maximum number of stored lists per server as the
  last line of defence, with a metric and an alert before it is reached.
- **Renewals**: at most one per list in half of `list-timeout`, see below.
  A copied renewal of somebody else changes nothing.
- **Cheap checks first**: size, format, counter, day and the limits are
  checked before the signature is verified.
- **Plain reads** cause no work on other servers. The usual protection of
  the API applies (limits, IP blacklist).
- `list-max-bytes` multiplies everything above. Choose it as small as the
  format allows.
- Metrics for all of it: lists created, writes, renewals, rejections by
  reason, lists in total, envelopes and bytes per sync.

**A day inside the signed envelope**

- With the open sync anybody can copy an envelope and upload it again
  later. The counter makes that harmless as long as the server knows the
  newer one. After a list was deleted or expired, an old envelope would
  bring it back.
- So the envelope contains the day it was signed. Servers reject envelopes
  that are older than `list-timeout` or more than one day in the future.
  Entries of deleted lists only need to be kept for `list-timeout`.

**Expiry**

- A list lives as long as the day of its newest signed envelope or
  keep-alive is inside `list-timeout`. That is calculated from synced,
  signed data only, so every server deletes the same lists.

**Two kinds of read (idea of the maintainer, 2026-12-04)**

- A read of the owner proves the ownership and counts as use. A read of
  anybody else is a plain read and does not count.
- The proof is the keep-alive: the owner signs the public key and the
  current day and sends it along with the read. One request reads the list
  and keeps it alive, a client needs no extra call.
- It must be a signature over the day, not an answer to a challenge of the
  server. A challenge would only convince the one server that asked. The
  signed day can be stored and synced, and every other server can verify
  it. Only that keeps the deletion the same on all servers.
- The keep-alive has no counter. Two devices that sign the same day produce
  the same bytes, so they never conflict.
- **Renew at half of the life time (idea of the maintainer, 2026-12-04).**
  Not every read of the owner should lead to something that all servers
  have to sync. The client sends the proof only when the last signed
  action is at least `list-renew-after` old. A write renews the list
  anyway, so a list that is changed now and then never needs an own
  renewal.
- Every read returns two days: the day the list expires and the day from
  which a renewal is accepted. A client never has the 45 days in its code,
  so the option can be changed without new versions of the apps.
- The server protects itself against clients that send the proof always:
  it looks at the stored day first. If the last signed action is younger
  than `list-renew-after`, it ignores the proof without verifying, writes
  nothing and syncs nothing.
- `list-renew-after` only applies to requests of clients. A renewal that
  arrives by sync is accepted whenever its day is newer. Otherwise two
  servers with different settings would end with different days and delete
  at different times.
- Worst case: the owner uses the list on day 44 (no renewal yet) and then
  not for 46 days. The list expires 46 days after its last use instead of
  90. That is harmless for the owner, the client uploads its local copy
  again at the next start. In between a second device or somebody with the
  share link does not find the list, and it does not count for votes.
- The read also carries the counter the client knows. The server answers
  "unchanged" or with the newer version, so an unchanged list is not
  transferred again.
- Volume with 100000 starts with a list per day (an assumption, the real
  number is unknown, and 100000 lists): about 100 MB of requests per day,
  about 2200 stored keep-alives per day of about 150 bytes each (one per
  list every 45 days). Writing the whole list with
  every start would be about 300 MB per day and 100000 envelopes per day
  to sync, and the counters of two devices would collide much more often.

**Votes**

- `ListVotes` per station: number of living public lists that contain the
  station, each list once, only lists that this server has known for at
  least `list-vote-min-age`.
- The age counts from the day the server saw the list first, not from a
  day the client signed. A client could sign any day.
- `Station.Votes` = votes by IP of all servers (V-2, V-3) + `ListVotes` of
  the own count. `ListVotes` is not exchanged between servers.
- Export `list_votes` as an own additive field. Then manipulation by many
  lists is visible in the open data, as the ground rules ask.
- Until the next sync two servers can show slightly different numbers.

### FAV-1: Protocol specification

Byte format of the signed envelope (version, kind, counter, day, payload),
the kinds (list, keep-alive, delete), which envelope wins, key derivation,
QR link format, the pairing (QR code of the request, how the seed is
encrypted for the browser), how a client merges before it uploads (see
open decisions),
test vectors generated by a Rust test. Write it before the server code,
third party developers need it.

### FAV-2: Server storage

Tables: list (public key, kind, version counter, day, signed payload,
signature, local running number, first seen, hash of creator IP) and list
items for public lists (public key, station uuid) for counting. New
dependency for Ed25519 verification, e.g. `ed25519-dalek` (needs network
for cargo). The server only verifies signatures and sizes, it can never
decrypt.

### FAV-3: Endpoints

Under a new prefix, e.g. `/v1/lists/{pubkey}`: signed write (create/update,
counter must increase), read for anybody, read of the owner with a signed
day that counts as keep-alive, signed delete. A read can name the counter
the client knows and gets "unchanged" as answer. Uncached router, body size
limit. Public lists: only station uuids, and from a client only uuids of
existing stations.

### FAV-4: Sync between servers

- Endpoint that returns the envelopes after a running number, as a stream.
- Pull job with a position per source server. Interval like the other
  exchange between servers (1 to 3 hours).
- The pull is a job that must run alone (WORKER-2) and has a row in the
  job table (JOBS).
- Test with two servers (extend `scripts/sync-test-two-servers.sh`): a list
  written on one server can be read on the other one after the pull. Many
  writes of one list between two pulls arrive as one envelope. A delete
  arrives. An old
  envelope uploaded again does not bring a deleted list back. Two versions
  with the same counter end as the same version on both servers. A forged
  envelope is rejected by the pulling server.

### FAV-5: Expiry and votes

Cleanup worker deletes expired lists and old entries of deleted lists, and
calculates `ListVotes` (new column of `Station`, exported as `list_votes`).

### FAV-6: Clients (other repositories)

Website first (`radiobrowser-web-angular`), then RadioDroid and the Rust
client crate. The text at the creation of a list must say that a public
list can be read by everybody.

### FAV-7: Pairing

The mailbox as described above: table, three calls, limits, cleanup,
CORS. Test: open, put, fetch works once. A second fetch gets nothing. A
second put is refused. An expired mailbox is gone. A block that is too
large is refused. The limits per IP and in total hold. Then the website
and the apps (FAV-6).

### Open decisions

- **Two devices change the same list at the same time.** Both upload with
  the same counter, one version loses and a favourite disappears. The
  specification needs a rule how a client merges the version of the server
  with its own before it uploads. This is the most common trouble of any
  sync.
- **Two kinds of links.** The link for transfer contains the secret, the
  link for sharing only the address. Who passes on the first one by
  mistake gives away the right to write. The clients must separate them
  clearly, the specification should name both.
- **A new or restored server** sees all lists for the first time and would
  not count them for `list-vote-min-age`. Take the first seen day of the
  source server for the first fill?
- **The limits count per server.** With several servers somebody can use
  them on each. Accepted, or lower defaults?
- **Defaults of the limits**: the numbers marked as guess in the table
  under "Limits and format".
- **`list-max-bytes`**: 32 KB was proposed before public lists were reduced
  to station uuids. 500 uuids need about 8 KB as bytes. A smaller limit for
  public lists?
- **Foreign servers.** Everybody can pull the lists now, also mirrors of
  other operators. They get lists from the main servers, the main servers
  get lists from them only if they are in `mirror`. Wanted that way?

---

## PREC: Precedence of value sources per field

**Result of a design discussion with the maintainer (2026-12-06). No code
yet.** Under "Decided" is only what the maintainer said himself. Everything
under "Proposed details" was suggested, confirm it when implementing. Ask
about the points under "Open decisions" before implementing.

### Problem

- The order of the value sources is: stream headers of the owner, then
  the static list, then automatic corrections. Today it is decided per
  station: as soon as an owner sets any header, the static list is skipped
  for the whole station (MISC-2).
- If the owner only sets name and genre, nobody else can fix the
  coordinates.
- The new packages add sources (votes, files of the maintainer) and
  fields (`bearers`, `wikidata`, `broadcaster`, `streamgroup`). Hardly
  any owner will send headers for the new fields. Per station, one header
  of an owner would close all of them.

### Decided

- **Precedence is per field, for all fields.** Not only for the new ones:
  the maintainer wants it consistent. An owner only locks the fields that
  he sets by a header himself.
- The maintainer considers the risk very low and does not expect that
  something breaks.
- **An owner who does not want others to set a field can send it empty.**
- **All servers are switched together.** At the moment there is only one
  server. More servers come back only after this work, because only then
  it makes sense again.
- **The static list of station corrections is a stopgap, not a regular
  tool.** It was only meant to solve something for a short time. Its
  entries are in the database already, so the maintainer will remove
  them: it makes no sense to apply and check them again and again.
- **The code for the static lists stays.** The maintainer does not know
  what will come in the future and may need it again. It is a tool for
  emergencies, not for regular maintenance. Do not remove it.

### What exists

- `apply_value_sources` in `src/rules/mod.rs`: applies the header, then
  the static entry. `header_owned || header.is_some()` skips the static
  entry completely (`static_skipped`).
- `apply_stream_header` sets only the fields for which the check found a
  value. So the check knows per field what comes from the owner.
- `Station.ExtendedInfo` (API: `has_extended_info`) is the one switch per
  station. The check writes it with every check.
- `src/cleanup/mod.rs` writes a warning for every station whose static
  entry is skipped, with the information whether the values differ
  (`static_entry_differs`).
- Unit tests for the current rule in `src/rules/mod.rs`.

### Proposed details (suggested, confirm when implementing)

**Which fields the owner sets**

- A new column next to `ExtendedInfo` that holds the names of the fields
  the owner set in the last check that found his headers, as a short list
  in a fixed order.
- The check writes it together with `ExtendedInfo`. `has_extended_info`
  stays and is true when the list is not empty.
- One helper answers for a station and a field: does it belong to the
  owner?

**Who asks**

- `apply_static_entry`: skips the fields of the owner, applies the rest.
- Votes (TAGV, CTRYV and the others), the files of the maintainer
  (STREAMGROUP, BROADCASTER) and automatic sources ask the helper before
  they change a field.
- The order stays what it is: owner header, then what the maintainer
  sets, then votes, then automatic sources. Only the unit changes from
  station to field.

**Empty header**

- A header with an empty value means "this field is empty and it is
  mine". The field is cleared and locked.
- A header that is missing means "I say nothing about this field".
- The check must be able to tell the two apart, see PREC-0.

**What changes for existing stations**

- A station with owner headers and an entry in the static list: today the
  entry does nothing. With the new rule it would set the fields that the
  owner does not send, also the url, which could be outdated.
- This only matters as long as the static list has entries. The
  maintainer removes them anyway (see "Decided"). With an empty list the
  switch changes no existing station.
- So the order is: empty the static list first, then switch.

**All servers together**

- Decided, and simple with one server. For later: a server with the old
  rule and one with the new rule must not run side by side, they would
  write changes against each other.

### PREC-0: Before the switch (no code)

- Empty the static list of station corrections. The values stay in the
  database, they were written as regular changes.
- If entries should stay for a while: the warnings of the cleanup about
  skipped static entries name the stations the switch would change.
- Check whether `av-stream-info-rust` delivers an empty header as an
  empty value or as "not there".

### PREC-1: Fields of the owner

Migration, the check writes the list, the helper with unit tests.

### PREC-2: Rules

`apply_value_sources` and `apply_static_entry` per field. `static_skipped`
and the warning change their meaning: a warning only makes sense when an
entry has no field left that it may set.

### PREC-3: Tests

- Change the unit tests of the current rule.
- Two servers: a station with owner headers and a static entry gets the
  same change with the same uuid on both.

### PREC-4: Docs

`CHANGELOG.md`, and the documentation page for owners on the website
(other repository): which header locks which field, and that an empty
header locks the field as empty.

### Open decisions

- **A check that does not find the headers once** (stream down, another
  node of a CDN): keep the last known list of fields (proposal), or clear
  it? Clearing would open the fields for one check and then close them
  again.
- **Show the list in the API?** A client could then show "set by the
  owner" and hide the vote for that field.
- **Favicon**: `favicon_pinned` is a rule per field already. Check that it
  fits the helper.

### Effect on other packages

- TAGV and CTRYV say "per station, like today". With PREC a verdict is
  not applied only when the owner sets that field.
- BEARER, WIKIDATA and BROADCASTER had this as an open decision. It is
  settled here.

---

## TAGV: Tag votes, tags of stations maintained by users

**Result of a design discussion with the maintainer (2026-12-03). No code
yet.** Under "Decided" is only what the maintainer said himself. Everything
under "Proposed details" was suggested and he did not object, confirm it
when implementing. Ask about the points under "Open decisions" before
implementing.

### Problem

- The edit function was switched off years ago. A few people broke entries,
  others repaired them, and it went back and forth in waves.
- Since then corrections arrive by mail: people send JSON, the maintainer
  checks every field himself and puts it into the static list
  (db.radio-browser.info). Anybody can send such a mail, the JSON need not
  be right. The maintainer wants to get rid of these mails.
- Owners can set values with stream headers. Many can not (their software
  or platform does not allow it) or do not know the index at all. Their
  entries must be maintained by others.
- What non owners want to change most: tags, favicon, name. Tags can not be
  found automatically for most stations, the headers are often not set.

### Decided

- **Editing comes back step by step, tags first and alone.** Favicon, name
  and url are later packages (see "Not part of it").
- **Owner and non owner are separate ways.** This package is the way of the
  non owner. What the owner sets has priority.
- **A tag is voted, not edited.** There is a vote per station and tag.
  Nobody overwrites the tag list of a station, so a single person can not
  destroy an entry and there is nothing that goes back and forth.
- **The vocabulary stays open.** No fixed whitelist. New tags stay
  possible, tags in the own language stay possible. Spellings and
  translations of the same thing should lead to one tag (aliases). The
  introduction deletes no existing tag.
- **Decentral.** No server decides for the others. Several servers must
  work side by side without flapping, like everything else.
- **Exchange between servers every hour, or at least every 3 hours.** Not
  once a day. This is meant for the exchange between servers in general
  (see V-3 and CLICKS).
- The ground rules apply as they are: no accounts, identity is an IP
  address or a key pair, absolute security is not a goal.

### What exists

- `Station.Tags` is one text, tags separated by comma. The tag search in
  `src/db/db_mysql/mod.rs` is `LIKE` on that text. `TagCache` is counted
  from it (`refresh_cache_items` in `src/refresh/mod.rs`) and feeds
  `/json/tags` (`src/api_axum/tags.rs`).
- `normalize_tags` in `src/rules/mod.rs`: lowercase, tag replace table,
  empty ones removed, sorted, duplicates removed. Used when a station is
  added and with every check (source `tag-replace`).
- The tag replace table (`replace-tag-file`, `tag-replace.csv`) is the
  alias table already: `from;to`, an empty `to` removes the tag. The file
  in the repo is empty, production loads it from db.radio-browser.info.
- Value sources and their precedence (`apply_value_sources`): stream
  headers of the owner > static list > automatic corrections. Precedence is
  per station, not per field (MISC-2). Both sources set the tags of a
  station (`apply_stream_header`, `apply_static_entry`).
- Every change has a source (`ChangeSource`). The order of the variants is
  the order in the history.
- `derive_change_uuid`: two servers with the same previous change and the
  same new content calculate the same change uuid. The change is skipped
  when it is pulled. This is what makes a decentral decision possible.
- `replace_tables_hash` in `/json/config` shows whether servers use the
  same tables.
- V (not started): voter hash instead of IP, IPv6 as /64, time window,
  local numbers per server, exchange by a small endpoint (V-3).

### Proposed details (suggested, maintainer did not object, confirm when implementing)

**`Station.Tags` stays as it is.** No new relation between stations and
tags. The votes live in own tables next to it. The result of the votes is
written as a regular change of the station with the new source `tag-vote`.
History, pull, search and the output of the API do not change.

**Votes**

- A vote is: station, tag, value (+1 "fits" or -1 "does not fit"), voter
  hash, time. One row per (station, tag, voter hash). Voting again replaces
  the value and refreshes the time.
- Voter hash, salt and client IP are the ones of V (V-0, V-1).
- The tag of a vote runs through `normalize_tags` before it is stored, so
  aliases are counted together.
- A vote counts for `tag-vote-window` (default 90 days, like V).
- Limits per voter hash, all configurable: votes per day, and how many
  tags that no station has yet may be introduced per day.

**Local numbers and slots**

- Time is cut into slots of `tag-vote-slot` (default 3 hours), aligned to
  UTC: slot number = unix time / slot length.
- At the end of a slot every server freezes its local numbers: per
  (station, tag) with at least one vote in the window the count of +1 (`up`)
  and of -1 (`down`). A frozen slot never changes again.
- Every server exports its frozen slots and fetches the ones of every
  server in `mirror`. Only local numbers are exported, never sums, so
  nothing is counted twice (same rule as V).
- The numbers are states, not differences. A server that missed slots does
  not catch up, it takes the newest slot it has from all servers.

**Decision**

- A slot is complete on a server when it has the frozen numbers of that
  slot from itself and from every server in `mirror`. If a server does not
  deliver within `tag-vote-wait` (default 2 slots), the slot is decided
  without it.
- The decision is a pure function of the sums of one complete slot. Per
  (station, tag): score = sum of `up` - sum of `down`.
  - score >= `tag-vote-add` (default 2): verdict "add"
  - score <= -`tag-vote-remove` (default 2): verdict "remove"
  - otherwise: no verdict
- A tag without votes has score 0 and stays. Votes only trigger a change.
  A tag that was added stays when its votes expire. It is only removed by
  votes against it. Otherwise every voted tag would disappear after the
  window.
- Cooldown: every server keeps the last verdict per (station, tag) with
  its slot. A verdict that is the opposite of the last one is ignored for
  `tag-vote-cooldown` (default 7 days). The verdicts come from the sums
  only, so every server keeps the same list.
- New tags of a station = current tags + "add" - "remove", then
  `normalize_tags`. If that differs from `Station.Tags`, a regular change
  with source `tag-vote` and `derive_change_uuid` is written. One change
  per station and slot.
- Same sums give the same change with the same uuid on every server.
  Whoever calculates first, the others come to the same result or get it by
  pull and have nothing to do.
- If the sums differ once (a server failed and only some of the others got
  its slot), the distance between "add" and "remove" and the cooldown keep
  the servers from undoing the change of each other. Until the next slot
  the servers may show different tags, then they converge. This is the
  same as for the other automatic changes.

**Precedence**

- Order: stream headers of the owner > static list > `tag-vote` >
  automatic corrections. New variant `ChangeSource::TagVote` after
  `StaticDb`.
- Per station, like today: for a station whose owner sets headers, or that
  has an entry in the static list, verdicts are not applied. Otherwise the
  two sources would overwrite each other with every check.

**Vocabulary**

- A fixed list is not needed for the decision. The threshold is the same
  for every tag, so the decision does not depend on local tables.
- Protection against junk is at the vote: limit for tags that no station
  has yet, length limit, and an answer that names similar existing tags
  ("did you mean hip-hop"), so clients can offer them.
- Aliases are entries of the tag replace table. First fill: once, from the
  frequency of the tags in production (see TAGV-0).
- Tags that describe something that only exists in one culture
  (`schlager`, `fado`) are own tags in their language. Translations of the
  same thing (`nachrichten`, `news`) are aliases.

**Visible in the open data**

- The frozen slots are public anyway (the export endpoint).
- An endpoint per station that shows for every tag with votes the sums
  `up` and `down` and the last verdict.

**All servers need the same settings**

- Slot length, window, thresholds, wait, cooldown and the list of servers
  must be the same on all servers. A hash of them in `/json/config`, like
  `replace_tables_hash`. A warning in the log and a metric if the hash of
  another server differs.

### TAGV-0: Numbers first (no code)

From production (`/json/tags`): how many tags are used by 1, by 2, by less
than 5 stations, how many by more. How many differ only by space, hyphen or
apostrophe. Decide the defaults and the first entries of the tag replace
table with these numbers. A script in `scripts/` that prints candidates for
aliases.

### TAGV-1: Vote table and endpoint

- The tables are shared with other fields, see "Shared vote tables" in
  BEARER. It changes the table proposal here.
- Needs V-0 (client IP) and V-1 (voter hash, salt).
- Migration: table for votes, e.g. `StationTagVote(StationUuid, Tag,
  VoterHash BINARY(32), Value TINYINT, VoteTime DATETIME,
  UNIQUE(StationUuid, Tag, VoterHash))`.
- Endpoint only in axum, uncached, write connection, answers that forbid
  caching like `vote`. Parameters: station uuid, tag, value.
- Rejections with a clear message: unknown station, tag too long, limit
  reached, tags of this station are set by its owner.
- Cleanup deletes votes that are older than the window.

### TAGV-2: Freeze and export slots

- The tables are shared with other fields, see "Shared vote tables" in
  BEARER. It changes the table proposal here.
- Cleanup worker freezes the local numbers at the end of a slot, table
  e.g. `StationTagSlotLocal(Slot, StationUuid, Tag, Up, Down)`. Keep the
  last slots for a configurable time.
- Export endpoint for one slot, as a stream with `RowWriter`
  (`src/api_axum/rows.rs`). The answer must tell "frozen, no votes" from
  "not frozen yet".

### TAGV-3: Fetch the slots of the other servers

- The tables are shared with other fields, see "Shared vote tables" in
  BEARER. It changes the table proposal here.
- Fetch from every server in `mirror` some minutes after the end of a
  slot, repeat if a slot is not frozen there yet.
- Stored per source server, e.g. `StationTagSlotPeer(Server, Slot,
  StationUuid, Tag, Up, Down)`.
- Completeness and `tag-vote-wait` as described above.
- Plan it together with V-3 and CLICKS: one fetch with one interval for
  votes, clicks and tag votes is simpler than three.

### TAGV-4: Decision and change

- The decision as a pure function in `src/rules/mod.rs`: sums of a slot,
  current tags, last verdicts in, new tags and new verdicts out. Unit
  tests there.
- Table for the last verdict per (station, tag).
- `ChangeSource::TagVote`, change with `derive_change_uuid`, precedence
  per station.

### TAGV-5: Open data, config hash, metrics

- Endpoint per station with sums and last verdict.
- Hash of the settings in `/json/config`.
- Metrics (see MET-7): votes accepted and rejected by reason, slots
  complete and decided without a server, changes with source `tag-vote`.

### TAGV-6: Tests

- Unit tests of the decision: thresholds, cooldown, tag limit, order does
  not matter.
- Two servers (extend `scripts/sync-test-two-servers.sh`): votes on both
  servers give one change with the same uuid on both. A server that does
  not deliver delays the decision by the wait and not longer. Votes for and
  against on different servers do not flap. A station with owner headers
  or a static entry is not changed.

### TAGV-7: Docs

`static/docs.hbs` (endpoints, meaning of the numbers, that the servers may
differ for one slot), `CHANGELOG.md`, the page for users that replaces the
answer to mails about tags.

### TAGV-8: Clients (other repositories)

Website first (`radiobrowser-web-angular`): tags of a station with "fits"
and "does not fit", input for a new tag with suggestions. Then the apps. A
listener who is hearing the station is the best voter.

### Open decisions

- **A wrong tag that got through stays** until it is voted down. That is
  the price for tags that do not disappear after the window. The damage of
  a wrong tag is small. Accepted, or should voted tags need a renewal?
- **Thresholds**: `tag-vote-add` 2 and `tag-vote-remove` 2 are guesses.
  Decide after TAGV-0.
- **Slot length**: 1 hour or 3 hours as default. One interval for V-3,
  CLICKS and TAGV?
- **Stations with an entry in the static list**: verdicts are not applied
  (proposal). Alternative: remove `tags` from the static list step by step,
  so that the mails are really not needed anymore.
- **Votes for a station whose owner sets headers**: reject with a message
  (proposal), or store them without effect?
- **May everybody vote against a tag?** -1 is what removes the old junk
  tags, and it is the way to grief. Proposal: yes, with the same limits.
- **Maximum number of tags per station**, and which ones win if it is
  reached (proposal: highest score, then alphabet, so every server takes
  the same).
- **Stricter normalization in `normalize_tags`** (several spaces, Unicode
  form): it changes existing tags of many stations at once with source
  `tag-replace`. Wanted? Space against hyphen (`hip hop`, `hip-hop`) can
  only be solved by the table, a rule would break other tags.
- **Hide rare tags in `/json/tags`**: thousands of tags are used by one or
  two stations. Hiding them would change an existing endpoint. Own
  parameter or leave as it is?
- **Old IP data**: tag votes keep a voter hash for the whole window, like V.
- **Transition** with servers of the old and the new version side by side:
  an old server does not export slots, the others would wait for it with
  every slot. As long as only the maintainer runs servers they can be
  updated together.
- **Trust**: only the numbers of trusted servers are summed, like V-3 (see
  TRUST). A server could report any number.

### Not part of it

- **No sync of single votes.** The salt is per server, and V and CLICKS go
  away from the sync of single events.
- **No weights per voter** in the first version. Store everything that is
  needed to calculate them later. Later idea: a vote that is signed with
  the key of a favourite list (FAV) that is older than `list-vote-min-age`
  counts more than a bare IP.
- **No translations of tags** (labels per language) and **no votes about
  merging two tags**. Aliases are maintained in the tag replace table for
  now.
- **No automatic candidates** (genre of the stream header, text of the
  homepage as a first +1). Later.
- **Favicon, name, url** are own packages after this one. What was
  discussed for them:
  - Rule for fields with low risk: take a change at once if nothing is
    destroyed (field empty or broken), slow down only when a working value
    is replaced.
  - Favicon: accept automatically if it is on the domain of the homepage,
    store a hash of the image because the image behind an url can be
    replaced later.
  - Name and url: proposals for a single field, reviewed by voters that
    get the proposals assigned at random (idea of the maintainer: 9 of 10
    from different IPs, only 2 or 3 proposals per IP).
  - Owners without headers: proof by a code in the stream metadata, by
    mail to the domain of the homepage or by a token on the homepage.

---

## HIDE: One parameter for everything that station lists can leave out

**Result of a design discussion with the maintainer (2026-12-06). No code
yet.** Under "Decided" is only what the maintainer said himself or
accepted explicitly. Everything under "Proposed details" was suggested,
confirm it when implementing.

### Problem

- Clients want lists without internet stations or without terrestrial
  stations (BEARER), and lists that show a station once instead of once
  per stream (STREAMGROUP). More such wishes will come.
- Each of them as a parameter of its own, next to `hidebroken`, makes the
  number of parameters grow and grow.

### Decided

- **Leaving out works like `hidebroken`.** A switch removes what is known
  to be of a kind. Stations where nothing is known stay visible. This is
  why the maintainer built `hidebroken` this way. Nothing disappears only
  because nobody entered data yet.
- **One parameter `hide` with a list of words** instead of a new
  parameter per wish, e.g. `hide=broken,internet`. It is open enough for
  things that will be hidden in the future: a new filter is a new word.
- **Nothing is hidden by default.** The default of `hide` is empty, the
  answer without the parameter is the same as today.
- **`hidebroken` stays exactly as it is** and means the same as
  `hide=broken`.
- **No collisions: hidden is everything that is asked for anywhere.** The
  two parameters are added up. `hidebroken=false` only means "I do not ask
  for it", like a missing parameter. Nobody needs to show something
  again, because nothing is hidden by itself.
- **The strict filters stay parameters of their own**, e.g. "only
  stations with `fm`" (BEARER). The rule in one sentence: `hide` removes
  what is known, "only" shows what is known.

### What exists

- `hidebroken`: default `false` in the code (`get_bool("hidebroken",
  false)` in `src/api/all_params.rs`, `unwrap_or(false)` in
  `src/api_axum/`) and in the tables of `static/docs.hbs`.
- The cache key is made from path, query and body
  (`src/api_axum/cache.rs`).

### Proposed details (suggested, confirm when implementing)

**Words**

| Word | Leaves out | Comes with |
|---|---|---|
| `broken` | stations whose last check failed | HIDE-1 |
| `internet` | stations known to be internet only | BEARER-2 |
| `broadcast` | stations known to be terrestrial | BEARER-2 |
| `variants` | the other streams of a stream group, every group is shown once | STREAMGROUP-2 |

**Rules**

- Words separated by comma. The order does not matter.
- No word is ever on by default. If one was, there would have to be a way
  to switch it off and a rule who wins.
- An unknown word is refused with a clear message that names the valid
  words. Otherwise a typo silently gives the unfiltered list.
- Cache: sort the words and add `hidebroken=true` as `broken` before the
  key is made, so that the same request has one entry.

**Where**

- All station lists and the advanced search, as parameter of the query
  and of a POST body, like `hidebroken`.

### HIDE-1: The parameter

- Parse `hide` in the common parameters, merge with `hidebroken`.
- Word `broken` only. Tests that every combination of the two parameters
  gives the same answer as `hidebroken` gives today, and that the answer
  without both is unchanged.
- Unknown words, cache key.

### HIDE-2: Docs

`static/docs.hbs`, OpenAPI file (OPENAPI), `CHANGELOG.md`. One table of
the words in one place, the endpoints point to it.

### Open decisions

- **Lists of categories** (`countries`, `tags`, `languages`, `codecs`,
  `states`) have `hidebroken` too, there it means "do not count broken
  stations". Should `hide` work there as well? Counting without internet
  stations would need new numbers in the caches. Proposal: station lists
  first.
- **Docs**: the OpenAPI package says one documented way per endpoint and
  nothing deprecated. Proposal: document `hide`, and keep `hidebroken`
  documented as it is.

---

## BEARER: Broadcast bearers of a station

**Result of a design discussion with the maintainer (2026-12-06). No code
yet.** Under "Decided" is only what the maintainer said himself. Everything
under "Proposed details" was suggested and he did not object, confirm it
when implementing. Ask about the points under "Open decisions" before
implementing.

A bearer is the way a programme reaches the listener: FM, DAB, an internet
stream. The word comes from broadcast engineering and from the standard
ETSI TS 103 270 (RadioDNS). It has nothing to do with bearer tokens.

### Problem

- The index does not know whether a station is on air (FM, AM, DAB) or
  exists only as a stream. For the maintainer the "real" radio stations
  are the ones that are also broadcast terrestrially. An internet station
  is typically somebody who streams a playlist from a data centre.
- Clients can not filter one kind or the other.
- A device that receives a station over the air (car radio, SDR software,
  self built hardware) has no open way to find the stream of that station
  as a fallback when reception gets bad. The signal carries an identifier
  (RDS PI code on FM, service identifier on DAB), but no free database
  links these identifiers to streams.
- First idea was a country named "Internet". It was withdrawn, see
  "Decided" and CTRYV.

### Decided

- **Radio Browser builds its own data, free and open for everybody.**
  Nothing is taken over from licensed or foreign collections (FMLIST and
  others).
- **It only makes sense as long as no fully open database of these
  identifiers exists.** A search on 2026-12-06 found none: FMLIST licenses
  its data, the NRSC database covers only the United States and needs an
  API token, RadioDNS is a lookup per broadcaster and holds no station
  data, the rest are hobby lists per country.
- **A start has to be made.** Few stations will have the data at first, as
  it was with the geo positions. What matters is a structure that stays
  maintainable and is communicated clearly.
- **The default is NULL.** No data means unknown.
- **An identifier that gives devices a fallback to the internet stream is
  wanted.**
- **Refer to the standard, and name the fields after the standard**, so
  that people see where the notation comes from.
- **No overlap.** No second field that repeats what the first one says,
  and no fields that can contradict each other and need cleanup jobs.
- **There is no country "Internet".** Internet only is not a country. The
  country says where a station comes from, or it is empty.
- **Unknown is a state of its own.** A station without a country never
  counts as an internet station automatically.
- **Filtering matters.** A client must be able to ask for station lists
  without internet stations or without terrestrial stations. The default
  is both, as today.
- **Values for the kind of bearer**: `fm`, `dab`, `drm`, `amss`, `hd` from
  the standard, plus `am` and `internet` as own values. The docs say which
  ones are own values.
- **No frequencies for now.** Where the notation has a frequency, only
  the wildcard `*` is accepted.
- **Identifiers by vote need a higher threshold than tags**, at least 5
  people.
- **Owners should be able to supply the data by a stream header**,
  automatically (idea of the maintainer).
- The ground rules apply as they are: decentral, every limit configurable
  with a sane default, no accounts.

### What exists

- Nothing about broadcast in the data model. `Station` has `CountryCode`
  (VARCHAR(2), empty means unknown), state, position, tags.
- Owner headers: `icy-index-metadata: 1` plus `icy-country-code`,
  `icy-language-codes`, `icy-geo-lat-long` and others. They are parsed by
  the crate `av-stream-info-rust` (own repository), arrive as
  `StationCheckItemNew` and are applied by `apply_stream_header` in
  `src/rules/mod.rs`. HLS has the same names with the prefix
  `info.radio-browser.` (see HLS).
- Value sources and their precedence (`apply_value_sources`), per station,
  not per field (MISC-2).
- Station lists share parameters like `hidebroken`. The routes
  `/{format}/stations/{command}/{search}` exist (`bycountrycodeexact`,
  `bytag`, ...). The cache key is made from path, query and body.
- The tag search is a text match on `Station.Tags`.
- TAGV (not started): votes per (station, tag), slots, deterministic
  decision on every server.

### Proposed details (suggested, maintainer did not object, confirm when implementing)

**One field: `bearers`**

- New column `Station.Bearers` TEXT NULL, the same in `StationHistory`.
  Field `bearers` in every station output. JSON `null` when unknown, empty
  in the other formats. In CSV the new column goes to the end.
- Entries separated by comma, like tags. An entry has one of two
  precisions:

  | Entry | Meaning |
  |---|---|
  | `fm` | is on FM, identifier not known |
  | `fm:ce1.c479.*` | is on FM, with identifier |
  | `internet` | internet only, always alone |

- Three states, like everywhere else:

  | `bearers` | Meaning |
  |---|---|
  | NULL | unknown |
  | `internet` | known: no terrestrial broadcast |
  | anything else | known: terrestrial, on these bearers |

- Every combination with the country is valid. A web radio from Vienna has
  country `AT` and `internet`. Nothing can contradict, no cleanup job.

**Notation**

- Entries with identifier follow the bearer notation of ETSI TS 103 270
  (clause 5.1):
  - FM: `fm:<gcc>.<pi>.<frequency>`. `gcc` is three hex characters (first
    character of the PI code plus the extended country code of RDS), `pi`
    is the four hex characters of the PI code. For the frequency only `*`
    is accepted.
  - DAB: `dab:<gcc>.<eid>.<sid>.<scids>`.
  - `drm`, `amss`, `hd`: as defined there.
  - `am` and `internet` have no identifier.
- Take the exact patterns from the standard when implementing, do not
  guess them (BEARER-0).

**Normal form**

- A pure function `normalize_bearers` in `src/rules/mod.rs`, next to
  `normalize_tags`: lowercase, trim, split, empty entries removed, every
  entry checked against the patterns, sorted, duplicates removed. An empty
  result is NULL.
- An entry that does not match is refused where it is entered (`add`,
  vote) with a clear message. When it comes from a header it is dropped
  and reported as a problem of the check, so the owner sees it on the
  station details page of the website (see STREAMGROUP-9).
- Limit `bearers-max-entries` (default 20, guess).

**Filter on station lists**

- Two ways, decided together with HIDE. The rule in one sentence: `hide`
  removes what is known, "only" shows what is known.
- Leaving out, with the parameter `hide` (see HIDE): `hide=internet`
  removes the stations known to be internet only, `hide=broadcast` the
  ones known to be terrestrial. Stations with NULL stay visible. This is
  the filter the maintainer asked for at the beginning: no internet
  stations, or no terrestrial stations, and both by default.
- Strict, with a parameter of its own for all station lists and the
  advanced search. Proposal for the name: `bearer`.

  | Value | Result |
  |---|---|
  | not set | everything, as today |
  | `internet` | only stations with `internet` |
  | `broadcast` | only stations with at least one terrestrial bearer |
  | a kind, e.g. `fm` | only stations with an entry of that kind, with or without identifier |

- Stations with NULL are never in the result of the strict filter.
- First version: text match on the column, like the tag search. No second
  stored field. A table with an index only if it is measured to be slow.

**Lookup by identifier**

- `/{format}/stations/bybearer/{bearer}`: a device sends the bearer it
  receives and gets the stations with that entry.
- For FM the device may send the real frequency (`fm:ce1.c479.09580`), it
  is accepted and ignored.
- Exact match of the identifier. The answer is a list: one identifier may
  be at several entries, because a broadcaster often has several streams.
- The usual list parameters apply. Proposal for the default order of this
  endpoint: working stations first, then by `clickcount`.
- This is an own offer of Radio Browser. It is not part of the RadioDNS
  lookup, it only uses the same notation.

**Owner header**

- `icy-bearers`, value is the same comma list. Works together with
  `icy-index-metadata: 1` like the other headers. For HLS
  `info.radio-browser.bearers`.
- Needs a change in `av-stream-info-rust`, then `StationCheckItemNew`,
  `apply_stream_header`.
- Static list: optional field `bearers`. An entry without it must not
  clear the value.

**Votes**

- Same model as TAGV: a vote per (station, entry) with +1 or -1, voter
  hash, window, slots, deterministic decision, source `bearer-vote`.
- The syntax is closed, junk can not be entered.
- Thresholds, all configurable:
  - entries without identifier: `bearer-vote-add` and
    `bearer-vote-remove` (default 2, like tags, guess)
  - entries with identifier: `bearer-id-vote-add` (default 5, the
    maintainer said at least 5) and `bearer-id-vote-remove` (default 5,
    guess)

**Shared vote tables (changes the proposals of TAGV-1 to TAGV-3)**

- TAGV, BEARER and CTRYV vote about different fields with the same
  machinery. Build the tables of TAGV with a column for the field from the
  start, e.g. `StationValueVote(StationUuid, Field, Value, VoterHash,
  Vote, VoteTime)` and `Field` in the slot tables.
- One export endpoint and one fetch for all fields.
- The decision is a function per field: `tags` and `bearers` are sets
  (add and remove per entry), `countrycode` is a single value (see CTRYV).

**Sync**

- `bearers` is a regular field of the station: part of the history, of
  `/json/stations/changed`, of the pull and of the content that
  `derive_change_uuid` hashes.

**Docs and legal (advice, the maintainer agreed)**

- The docs name the standard and link to it, and explain the notation in
  own words. No text copied from the standard.
- The name and logo of RadioDNS are a trademark, the logo is only for
  certified implementations. Do not use the logo, do not present the
  endpoint as RadioDNS.
- RadioDNS states that its standards can be used without fees, licence or
  membership.
- Single identifiers are technical values that every station broadcasts.
  What must not be copied are collections of others.

### BEARER-0: Check first (no code)

- Read clause 5.1 of ETSI TS 103 270 and write down the exact patterns for
  `fm`, `dab`, `drm`, `amss`, `hd`.
- Check once more that no open database of these identifiers exists (the
  condition of the maintainer).
- Wikidata in particular: is there a property for the RDS PI code or for
  the DAB service identifier, and how many items of radio stations carry
  it? Not settled on 2026-12-06. If it exists and is well filled, ask the
  maintainer before going on. If it exists and is nearly empty, linking to
  each other (see WIKIDATA) is probably better than giving up.
- Fix the names: field, parameter, endpoint, header.

### BEARER-1: Field and normal form

- Migration for `Station` and `StationHistory`.
- `normalize_bearers` with unit tests.
- Output in all station formats, parameter `bearers` of `add`.
- History, `stations/changed`, pull (`StationChangeItemNew`),
  `derive_change_uuid`.
- `StationExport` of the backup (see BAK).

### BEARER-2: Filter on station lists

The words `internet` and `broadcast` of `hide` (needs HIDE-1) and the
strict parameter, on every station list and the advanced search. Tests
that the answer without the parameters is unchanged.

### BEARER-3: Lookup endpoint

`stations/bybearer`, with the frequency of FM ignored.

### BEARER-4: Owner header

`av-stream-info-rust` first, then the check and `apply_stream_header`.
Static list field. Documentation page for owners on the website (other
repository).

### BEARER-5: Votes

After TAGV. Field `bearers` in the shared vote tables, thresholds by kind
of entry, `ChangeSource::BearerVote`.

### BEARER-6: Tests

- Unit tests of the normal form and of the decision.
- Two servers (`scripts/sync-test-two-servers.sh`): the field arrives by
  pull with the same change uuid, votes on both servers give one change.

### BEARER-7: Docs

`static/docs.hbs`, OpenAPI file (OPENAPI), `CHANGELOG.md`. A page for the
people this is made for: what a PI code is, how to read it from a radio or
SDR software, how to enter it.

### BEARER-8: Clients (other repositories)

Website first: show the bearers of a station, a switch "internet only" for
lists, input with checks.

### Open decisions

- **Names**: `bearers`, `bearer`, `bybearer`, `icy-bearers`.
- **`internet` together with a terrestrial entry.** Proposal: the
  terrestrial entry wins, the normal form drops `internet`.
- **`fm` next to `fm:...`.** Proposal: the normal form drops the entry
  without identifier when one with identifier of the same kind exists.
  When a vote removes the last identifier of a kind, the entry without
  identifier takes its place: the identifier was wrong, the station is
  still on FM.
- **Precedence per field** is settled by PREC: an owner only locks the
  fields he sets himself.
- **Devices without the extended country code** can not build the `gcc`.
  The standard derives it from the PI code and the country of the
  receiver. Offer a lookup by PI code and ISO country code as well?
- **Regional variants of a PI code.** Proposal: exact match only.
- **Defaults** of the thresholds and of `bearers-max-entries`.
- **Transition**: a server of the old version drops the field when it
  pulls, and calculates change uuids without it.

### Not part of it

- **Frequencies with a place.** A big station has hundreds, every change
  of one would distribute the whole station again. Later an own package:
  own table (station, kind, frequency, place, position) with its own
  exchange between servers, filled by owners (a link to a file, a header
  would be too long) and by users. `bearers` does not depend on it and
  stays valid.
- **No import** from FMLIST, from lists of authorities or from call signs.
- **No country "Internet"**, no reserved country code.
- **No data from the RadioDNS files of broadcasters** (logos,
  descriptions, programme schedule). Decided on 2026-12-06: the
  maintainer leaves it. The files are on the web servers of the
  broadcasters, the content stays theirs, the standard terms of RadioDNS
  are written for manufacturers of radio devices, and a website that
  collects such metadata into a portal is named there as a case that the
  standard licence does not cover. Only the notation of the identifiers
  is used.
- For the same reason dropped: the idea to confirm an identifier
  automatically by reading the file of the broadcaster.
- **Other links that were discussed and left** (2026-12-06): podcast
  feed (interesting, not now), programme schedule, a link to support a
  station, Fediverse account, OpenStreetMap. What Wikidata knows about a
  station is reachable by the field `wikidata` (WIKIDATA).

---

## CTRYV: Country votes, the country of a station maintained by users

**Result of a design discussion with the maintainer (2026-12-06). No code
yet.** Under "Decided" is only what the maintainer said himself. Everything
under "Proposed details" was suggested and he did not object, confirm it
when implementing. Ask about the points under "Open decisions" before
implementing.

### Problem

- The edit function is switched off (see TAGV). A wrong country can only
  be corrected by mail to the maintainer.
- Many internet stations are assigned to a country although they should
  have none: somebody streams a playlist from a data centre, and the
  country was picked at random or is the one of the data centre.

### Decided

- **Users can change the country of a station the way they change tags**,
  by votes.
- **It must be possible to vote that a station has no country.**
- **There is no country "Internet"** and no reserved country code for it.
  The first idea was withdrawn on 2026-12-06. Whether a station is
  internet only is told by `bearers` (see BEARER), not by the country.
- **Unknown stays a state of its own.** A station without a country never
  counts as an internet station automatically.
- **State and position are not deleted when a station loses its country.**
  Somebody entered them for a reason, even if it is only the position of
  the data centre.
- The ground rules apply as they are: decentral, no server decides for the
  others, every limit configurable with a sane default.

### What exists

- `Station.CountryCode` is VARCHAR(2). `normalize_code` in
  `src/rules/mod.rs` trims and uppercases it, nothing checks whether the
  code exists. Empty means unknown.
- `/json/countries` groups by the code and skips the empty one. The name
  comes from the crate `celes` (`Country::from_alpha2`). `XK` (Kosovo)
  occurs in the data.
- Owner header `icy-country-code`, field `countrycode` of the static list.
- The state rules (STATE, STATERULE) work per country: a state that does
  not belong to the country is removed with source `state-unknown`.
- TAGV (not started): votes, slots, deterministic decision on every
  server.
- CTRY removes the country name column. It does not touch this package.

### Proposed details (suggested, maintainer did not object, confirm when implementing)

**A country is one value, tags are a set.** The model of TAGV does not fit
one to one. Voters do not say "fits" or "does not fit", they name the
value they think is right.

**Votes**

- A vote is: station, value, voter hash, time. The value is a country code
  or the word `none` for "this station has no country".
- One row per (station, voter hash). Voting again replaces the value. A
  voter has one opinion per station.
- Who thinks the current country is right votes for it. These votes
  defend the current value.
- Closed vocabulary: only codes of the list are accepted, junk can not be
  entered. Proposal for the list: the codes that `celes` knows, plus the
  ones that are in use and missing there (check `XK`).
- Voter hash, window (`country-vote-window`, default 90 days), limit per
  voter hash and day: as in TAGV and V.

**Slots and exchange**

- As in TAGV: every server freezes its local numbers per slot, here the
  count of voters per (station, value), exports them and fetches the ones
  of the other servers. Tables and endpoint are shared, see "Shared vote
  tables" in BEARER.

**Decision**

- A pure function of the sums of one complete slot, per station:
  - `n(v)` = sum of the votes for value `v` over all servers.
  - Winner `w` = the value with the highest `n`. Two values at the top:
    no verdict.
  - `w` is the current value: nothing to do.
  - Otherwise the verdict is "set `w`" if `n(w)` >= `country-vote-min`
    (default 5, guess) and `n(w)` is ahead of every other value, the
    current one included, by at least `country-vote-lead` (default 3,
    guess).
- The threshold is higher than for tags on purpose. A known station in the
  wrong country does more damage than a wrong tag.
- Cooldown: after a verdict for a station, a verdict that changes it again
  is ignored for `country-vote-cooldown` (default 7 days, as TAGV).
- The verdict is written as a regular change with source `country-vote`
  and `derive_change_uuid`. Same sums give the same change with the same
  uuid on every server.
- A country that was set stays when its votes expire. Votes only trigger a
  change.

**"No country"**

- The verdict "set `none`" empties `CountryCode`.
- State and position stay as they are (decided).
- In the output of the API a station that was voted to have no country
  looks like one where nobody entered a country. The difference is in the
  open data of the votes (last verdict).

**Change to another country**

- Nothing new: the existing state rules run with the next check and
  remove a state that does not belong to the new country. The position
  stays.

**Precedence**

- Stream headers of the owner > static list > `country-vote` > automatic
  corrections. New variant `ChangeSource::CountryVote` after `StaticDb`.
- Per field (see PREC): a verdict is not applied when the owner sets the
  country by a header or when the static list has an entry for the
  station.

**Visible in the open data**

- The frozen slots (export endpoint).
- An endpoint per station with the sums per value and the last verdict.

**All servers need the same settings**

- Window, thresholds, lead, cooldown and the list of codes are part of
  the hash of settings in `/json/config` (TAGV-5).

### CTRYV-0: Numbers first (no code)

From production: how many stations have no country, how many have a code
that `celes` does not know, which codes. Decide the list of valid codes
with these numbers.

### CTRYV-1: Votes

- After TAGV-1. Field `countrycode` in the shared vote table, one row per
  (station, voter hash) for this field.
- Endpoint only in axum, uncached, like the one of TAGV. Parameters:
  station uuid, value.
- Rejections with a clear message: unknown station, unknown code, limit
  reached, country of this station is set by its owner.

### CTRYV-2: Decision and change

- The decision as a pure function in `src/rules/mod.rs` with unit tests:
  sums of a slot, current value and last verdict in, new value and new
  verdict out.
- `ChangeSource::CountryVote`, change with `derive_change_uuid`.

### CTRYV-3: Open data and metrics

Endpoint per station, metrics as in TAGV-5: votes accepted and rejected by
reason, changes with source `country-vote`.

### CTRYV-4: Tests

- Unit tests: minimum, lead, tie, votes for the current value, `none`,
  cooldown.
- Two servers: votes on both servers give one change with the same uuid.
  A station voted to `none` keeps state and position. A station with owner
  headers or a static entry is not changed.

### CTRYV-5: Docs

`static/docs.hbs`, OpenAPI file (OPENAPI), `CHANGELOG.md`.

### CTRYV-6: Clients (other repositories)

Website first: on the page of a station "country is right", "other
country", "no country". A list of stations without country helps voters to
find work.

### Open decisions

- **Defaults**: `country-vote-min` 5, `country-vote-lead` 3 and the
  cooldown are guesses.
- **"No country" and "unknown" look the same in the API.** Accepted, or
  should the output tell them apart? That would be a new field.
- **Stations with an entry in the static list**: an entry is a complete
  record, so it sets the country too and verdicts are not applied
  (proposal). Many wrongly assigned stations may be in the static list.
  Owner headers are settled by PREC.
- **List of valid codes**: `celes` plus exceptions, or an own file like
  the replace tables? An own file must be the same on all servers.
- **Votes for a station whose owner sets the country**: reject with a
  message (proposal), or store them without effect?
- **Trust and transition**: as in TAGV.

### Not part of it

- **No country "Internet".**
- **CTRY** (remove the country name column) is independent.
- **State and language by vote.** Later, with the same machinery: state is
  a single value like the country, language is a set like tags.
- **No automatic proposals** (country from the domain, from the IP of the
  stream or from the language). Later.

---

## WIKIDATA: Wikidata id of a station

**Result of a design discussion with the maintainer (2026-12-06). No code
yet.** Under "Decided" is only what the maintainer said himself. Everything
under "Proposed details" was suggested, confirm it when implementing. Ask
about the points under "Open decisions" before implementing.

### Problem

- A station in the index stands alone. Nothing connects it to what other
  open databases know about the same station: names in other languages,
  the broadcaster, the logo, the Wikipedia article.
- Clients that want this have to guess by the name.
- Several entries of the same station (one per stream) have nothing in
  common that a program could rely on.

### Decided

- **Links to other open databases are wanted.** Radio Browser should be a
  friendly neighbour that connects as many things as possible and links to
  others.
- **The Wikidata id gets its own work package.** The maintainer expects it
  to be simple and to add real value.

### What exists

- No field that points outside, except `homepage` and `favicon`.
- Value sources, owner headers, static list, history and pull: as
  described in BEARER under "What exists".
- CTRYV (not started): votes about a field with one value.

### Proposed details (suggested, confirm when implementing)

**Why Wikidata**

- Its data is in the public domain (CC0), which fits the project.
- It is a hub: an item of a station carries the identifiers of other
  databases and the links to Wikipedia in every language. One id gives a
  client all of them.
- Wikidata has radio stations as a class of its own (`Q14350`) and a
  property for the stream url (`P963`). The two projects complement each
  other: Wikidata describes the station as a thing (broadcaster, founding,
  names), Radio Browser describes the streams (checked, codec, bitrate,
  clicks, an API for players). Stream urls at Wikidata are sparse and
  nobody checks them.

**Field**

- New column `Station.Wikidata` VARCHAR NULL, the same in
  `StationHistory`. Field `wikidata` in every station output, `null` when
  unknown.
- The value is the id of an item: `Q` followed by digits, e.g. `Q12345`.
  No url.
- One value per station.
- The item must describe the station itself (the programme). Not the
  broadcaster, not the owner, not the city. The docs say this clearly,
  because a wrong kind of item is the most likely mistake.
- All streams of the same station carry the same id.

**Normal form**

- A pure function `normalize_wikidata` in `src/rules/mod.rs`: trim,
  uppercase `Q`, an url of wikidata.org is reduced to the id. Anything
  else is refused where it is entered (`add`, vote) and dropped when it
  comes from a header.

**Search**

- `/{format}/stations/bywikidata/{id}`: exact match, answers a list.
- Parameter `wikidata` of the advanced search.
- A filter for "has a Wikidata id" on station lists, so that voters and
  tools find the stations that still need one.

**Owner header and static list**

- `icy-wikidata`, for HLS `info.radio-browser.wikidata`. Needs
  `av-stream-info-rust`, then `StationCheckItemNew` and
  `apply_stream_header`.
- Optional field `wikidata` of the static list. An entry without it must
  not clear the value.

**Votes**

- One value per station, so the model of CTRYV: voters name the id they
  think is right, or `none`. Minimum and lead as there, own settings
  `wikidata-vote-min` and `wikidata-vote-lead` (defaults 3 and 2, guess).
- Source `wikidata-vote`.
- The syntax is closed, but every existing id is accepted. A vote for a
  wrong item is possible, see "Open decisions".

**The server does not ask Wikidata**

- The server stores the id and nothing else. Clients fetch what they need
  from Wikidata themselves.
- Reasons: no dependency on a foreign service, and with several servers
  every one of them would ask.

**Sync**

- `wikidata` is a regular field of the station: history,
  `/json/stations/changed`, pull, the content that `derive_change_uuid`
  hashes, `StationExport` of the backup.

### WIKIDATA-0: Check first (no code)

- Does Wikidata already have a property for the station uuid of Radio
  Browser? Not found on 2026-12-06, check again.
- From production: for how many of the most clicked stations is there an
  item at Wikidata? A sample of 100 is enough.
- How many items of radio stations does Wikidata have today (class
  `Q14350`, 17,904 in January 2015), and how many of them carry a stream
  url (property `P963`, "streaming media URL")? Two counts with the query
  service are enough. The numbers tell how much the link is worth and how
  many stations could get an id.

### WIKIDATA-1: Field and normal form

Migration, `normalize_wikidata` with unit tests, output in all station
formats, parameter `wikidata` of `add`, history, pull,
`derive_change_uuid`, backup export. Same places as BEARER-1.

### WIKIDATA-2: Search and filter

`stations/bywikidata`, parameter of the advanced search, filter on station
lists.

### WIKIDATA-3: Owner header

`av-stream-info-rust` first, then check and rules. Static list field.

### WIKIDATA-4: Votes

After CTRYV. Field `wikidata` in the shared vote tables,
`ChangeSource::WikidataVote`.

### WIKIDATA-5: Tests

Unit tests of the normal form. Two servers: the field arrives by pull with
the same change uuid.

### WIKIDATA-6: Docs

`static/docs.hbs`, OpenAPI file (OPENAPI), `CHANGELOG.md`, documentation
page for owners on the website (other repository). Explain which item is
the right one.

### WIKIDATA-7: Clients (other repositories)

Website first: link to the item, names in the language of the visitor,
link to Wikipedia. A page that lists popular stations without an id.

### WIKIDATA-8: The link back

Propose a property at Wikidata for the station uuid of Radio Browser, so
that the link goes both ways. This is a process of the Wikidata community,
not code.

### Open decisions

- **Wrong items by vote.** Proposal for the first version: accept the
  risk, the threshold and the vote against it are the protection. Later a
  job could check that the item exists and is a radio station.
- **Precedence per field** is settled by PREC: an owner only locks the
  fields he sets himself.
- **Defaults** of the thresholds.
- **One field per database, or a general list of links?** The maintainer
  wants links to more open databases. Proposal: `wikidata` as a single
  field now, because it is the hub. Decide about a general list when the
  second database comes up.
- **Transition**: a server of the old version drops the field when it
  pulls (same as BEARER).

### Not part of it

- **No copy of Wikidata content** in the database (names, logos,
  descriptions). Only the id.
- **Grouping the streams of one station** is an own topic. The same id at
  several entries is a strong hint for it, see the discussion about
  variants.
- **Links to other databases** than Wikidata. Later.
- **No automatic matching** (compare the stream urls of Wikidata with the
  ones in the index and propose the id). A good source of candidates for
  voters, later.

---

## STREAMGROUP: The streams of one station belong together

**Result of a design discussion with the maintainer (2026-12-06). No code
yet.** Under "Decided" is only what the maintainer said himself. Everything
under "Proposed details" was suggested and he did not object, confirm it
when implementing. Ask about the points under "Open decisions" before
implementing.

### Problem

- An entry of the index is one stream. A station like Ö1 has several: 128
  kbit, 256 kbit, HLS. They are separate entries that only differ in how
  somebody named them.
- A client that found one of them can not find the others. Switching
  between bitrates is not possible.
- Lists show the same station several times.

### Decided

- **The streams of one station can be put into a group.** Who has one
  stream can fetch all streams of the same group, for example to switch
  the bitrate.
- **No main entry.** The streams are equal in reality. Taking the stream
  with the highest bitrate as the main one was considered and not liked.
- **The group is a field of the station, without rank.** Its name is
  `streamgroup`.
- **The id of a new group is the smaller station uuid of its first two
  streams.** Not the stream that was there first: the smaller uuid is
  unambiguous on every server.
- **An owner header for the group is a real risk.** It is the first place
  where an operator could do harm to others, or attach himself to a
  station of somebody else. "Only among streams of the same server" is a
  solution for some, but not enough: there are broadcasting networks where
  every stream has its own DNS name. How operators distribute their
  streams differs a lot from country to country.
- **The owner header works by mutual claims.** Every stream names all the
  other streams of its group. A claim that is not returned does not
  count.
- **Owners see problems with their headers on the station details page
  of the website.** That page shows the last checks and their problems
  already. Extending it is wanted. The documentation page for owners on
  the website is documentation only.
- **The maintainer can set stream groups himself, in a file of its
  own.** The file comes from its own url, like the other files from
  db.radio-browser.info. It only puts station uuids together to groups,
  nothing else. For the start he wants to group the stations he knows
  himself, first the ones of ORF, without waiting for votes.
- **The file is a tool for the start and for emergencies, not for regular
  maintenance.** The code stays, like the code of the other static lists
  (see PREC). Regular maintenance is done by owner headers and votes.
- **A group stays when its line is removed from the file.** Removing a
  line dissolves nothing, the group stays until something else changes
  it.
- **The maintainer can take a stream out of its group by the file**, the
  same way as he can delete a broadcaster (BROADCASTER). It will not
  happen often, but it must be possible.
- **The precedence is the same as for all other values**, so that it is
  consistent what counts more: owner header, then what the maintainer
  sets, then votes, then automatic sources.
- **The operator of several stations (ORF for Ö1, Ö3, ...) is another
  kind of group.** See BROADCASTER.

About the status pages of streaming servers, which this package uses:

- The code can ask Icecast and Shoutcast compatible servers for their
  status in JSON. It was tested once and works. It is switched off in
  production.
- The maintainer finds it a pity that this data exists and is not used.
  It comes from the operator, which makes it credible, but many operators
  enter wrong values or nothing, so it is hard to draw conclusions.
- His long standing idea: somebody enters one url of a server, and the
  other streams of that server follow automatically. Not solved, see "Not
  part of it".

### What exists

- `src/checkserver/mod.rs`: asks the status url of a server (crate
  `icecast_stats`) and stores admin, location and software in
  `StreamingServers`. The list of streams in the answer is not used.
  `Station.ServerUuid` links a station to its server. Config
  `server-info-check` (off), `server-info-check-chunksize`. Endpoints
  `/json/streamingservers`.
- The check stores the header `icy-pub` of a stream (column `Public` of
  `StationCheckHistory`).
- SCHEME (in discussion): http and https variants of the same stream. The
  same kind of question.
- CTRYV (not started): votes about a field with one value.

### Proposed details (suggested, maintainer did not object, confirm when implementing)

**What belongs into one group**

- The same programme at the same time, only technically different:
  bitrate, codec, HLS.
- Not: regional windows, time shifted streams, other stations of the same
  operator.

**One field, no new table**

- A stream is in one group at most. So the assignment is a column, not a
  table: `Station.StreamGroup` CHAR(36) NULL, the same in
  `StationHistory`. Field `streamgroup` in every station output, `null`
  when the stream is alone.
- All streams with the same value belong together. There is no order
  among them.
- The value is a uuid. It is only the name of the group.

**Where the id of a group comes from**

- Nobody invents an id, so all servers come to the same one:
  - one of the two streams has a group: the other one joins it
  - none has a group: the id is the smaller of the two station uuids
    (decided). Both get the field set.
  - both have a group: the groups are merged, the smaller id stays.
- The id stays valid when the stream that gave it is deleted.
- A group with one member left is no group: the field of the last member
  is cleared by the same decision that removed the other one.

**Votes**

- One value per station, so the model of CTRYV. A voter says "this stream
  belongs to the same station as that one" and names any stream of the
  other station, or `none`.
- The server maps the named stream to its group when it decides.
- Settings `streamgroup-vote-min` and `streamgroup-vote-lead` (defaults 3
  and 2, guess). Source `streamgroup-vote`.
- A wrong member does real damage: a foreign stream would show up when a
  listener of Ö1 switches the quality. So a new member only counts after
  it is confirmed. Until then it is a normal single entry, as today.

**Measured data counts as confirmation**

- Rule for data from status pages: take what the server software
  measures, treat what the operator typed as a proposal.
  - Measured: which streams exist on a server, bitrate, format, that two
    streams are on the same machine.
  - Typed: name, genre, description, homepage.
- Two entries of the index on the same server that report the same name
  are very likely streams of the same station. Proposal: this counts as a
  vote of the server that measured it, in its local numbers. Several
  servers that measure the same reach the threshold together. The decision
  stays the same on all servers.
- Default values of the server software are no data (Icecast:
  "Unspecified name", genre "various"). Check the exact values when
  implementing.

**File of stream groups**

- New config option, e.g. `stream-group-file`, a url or a path, loaded
  like `replace-tag-file` (at the start and with the reload of the
  config). In production from db.radio-browser.info.
- One line is one group: the station uuids of its streams, separated by
  `;`. Nothing else in the file. Lines starting with `#` are comments, so
  the maintainer can write the name of the station above a line.
- The id of the group is the smallest uuid of the line, the usual rule.
- The file sets only `streamgroup`. It does not touch the other fields of
  a station and does not close the station for votes about them. This is
  the difference to an entry of the static list, which is a complete
  record (name, url, tags, ...).
- Own source `streamgroup-static`. Precedence (decided, same order as
  in `apply_value_sources`): owner header > file > votes > measured data.
- Removing a line changes nothing (decided). The stations keep the group
  and are open for votes about it again.
- A line written with exactly one uuid means "this stream belongs to no
  group" (decided). The field of that station is cleared, source
  `streamgroup-static`. What counts is how many uuids are written in the
  line, not how many of them are known.
- As long as such a line is in the file, votes can not put the stream
  into a group, because the file comes before votes. To take it out once
  and leave it to votes again: add the line, wait until it is applied,
  remove the line.
- If the removal leaves a group with one member, the field of that
  member is cleared too (the usual rule).
- A stream that is not in the file can still join such a group by votes.
  A stream that is in the file can not be moved by votes.
- Rules for mistakes, the same on every server:
  - a uuid in two lines: the first line counts, the mistake goes to the
    log and to a metric
  - a uuid that no station has: ignored
  - a line written with several uuids of which less than two belong to
    a station: does nothing. It is not read as a removal.
- The file is part of `replace_tables_hash`, so servers with different
  files are visible.
- There is no field `streamgroup` in the static list. One way to set it
  by hand is enough.

**Owner header: only mutual claims count**

- The rule must not depend on host names (see "Decided").
- Every stream of the group names the other streams of the group in a
  header, by their urls. The owner can send the same list in all his
  streams.
- Two streams are linked only when each of them names the other one
  (decided: every stream must name all the others).
- Simple way to check it: the list of a stream plus the stream itself is
  a set. Streams with the same set form a group. A stream whose list
  misses one of the others is not part of it.
- A foreign stream can name Ö1, but Ö1 does not name it, so nothing
  happens. Nobody can attach himself to a group, and nobody can pull a
  foreign stream into his own.
- Details to settle when implementing: the name of the header, whether
  the urls are compared with `url` or with the resolved url, a limit for
  the number of urls.
- Streams of an owner who sends no header are grouped by votes and by
  measured data, as described above.

**API**

- `/{format}/stations/bystreamgroup/{uuid}`: all streams of a group.
- A call that takes any station uuid and answers all streams of its
  group, ordered by bitrate. This is the one clients use to switch.
- Station lists that show every group once: the word `variants` of the
  parameter `hide` (see HIDE), no parameter of its own. Which stream
  stands for the group is a rule for the display only: working first,
  then most clicks.
- `add` gets a parameter that names an existing stream of the same
  station. The new entry is created as today, and the parameter is the
  first vote.

**How a user does it on the website**

1. On the page of a station: "Add another stream of this station". The
   form is filled with name, homepage, country and tags, the user enters
   only the new url.
2. In the normal form: after name and homepage are entered, the site
   looks for similar entries and asks "is this another stream of Ö1?".
   This also prevents duplicates.
3. For existing entries: "belongs to another entry", with a selection.

The user always points to any stream of the station. The server finds the
group.

**Proposals for voters**

- The same Wikidata id (WIKIDATA) or the same identifier in `bearers`
  (BEARER) at two entries is a strong hint. It is offered to voters, it is
  not a second truth.

**Sync**

- `streamgroup` is a regular field of the station: history, pull,
  `derive_change_uuid`, backup export.

### STREAMGROUP-0: Numbers first (no code)

From production: how many pairs of entries have the same homepage and a
similar name, how many are on the same server (`ServerUuid`). The numbers
tell how many groups to expect and whether the measured data is worth it.

### STREAMGROUP-1: Field and endpoints

Migration, output, `bystreamgroup`, the call by station uuid, history,
pull, `derive_change_uuid`.

The file of stream groups belongs here too: config option, loading, the
rule for the id of a group as a pure function in `src/rules/mod.rs`,
source `streamgroup-static`, `replace_tables_hash`. Then the maintainer
can group the stations he knows before votes exist.

### STREAMGROUP-2: Every group once in lists

The word `variants` of `hide` (needs HIDE-1) and the rule for the stream
that is shown.

### STREAMGROUP-3: Votes

After CTRYV. Field `streamgroup` in the shared vote tables, the rules for
the id of a group as a pure function in `src/rules/mod.rs`,
`ChangeSource::StreamGroupVote`, parameter of `add`.

### STREAMGROUP-4: Measured data

- `checkserver` reads the list of streams of the status answer.
- Match them with the entries of the index, write the vote of the server.
- Needs an identifiable checker (see BOT) and a low rate per server.

### STREAMGROUP-5: Candidates

An endpoint that lists pairs that probably belong together and are not in
a group yet (same Wikidata id, same bearer, same server), for the website
and for voters.

### STREAMGROUP-6: Tests

- Unit tests: join, new group, merge, leave, last member.
- Two servers: votes on both give the same group id and the same change
  uuid. A foreign stream without confirmation stays alone.

### STREAMGROUP-7: Docs

`static/docs.hbs`, OpenAPI file (OPENAPI), `CHANGELOG.md`.

### STREAMGROUP-8: Clients (other repositories)

Website: the three ways described above, list of the streams on the page
of a station. Apps: switch of the quality, fallback to another stream of
the group when one is broken.

### STREAMGROUP-9: Feedback for owners

- The check records problems with owner headers as problems of the check,
  next to what it records today: a claim of a stream group that is not
  returned (with the url that does not answer it), a value that was
  dropped because it is not valid (`icy-bearers`, `icy-wikidata`, ...).
- An owner who forgets one stream in one list would never notice it
  otherwise: with the strict rule that stream is simply outside the
  group.
- The data is there after the check. Needed is the output per station
  (see CHK and `/json/checksteps`) and the display on the station details
  page of the website (other repository).
- Add the new headers to the documentation page for owners on the
  website.

### Open decisions

- **Weight of measured data**: one vote per server (proposal), or
  confirmation at once?
- **Votes and clicks of a group** in lists that show every group once:
  the numbers of the shown stream, or the sum?
- **http and https variants** (SCHEME): the same group, or solved there?
- **Tags, country and the other fields** can differ between the streams
  of a group. Leave it, or offer the values of the others to voters?
- **Defaults** of the thresholds.

### Not part of it

- **A table of groups.** Only needed when a group gets properties of its
  own. Name, tags, country and Wikidata id belong to the station, url and
  bitrate to the stream. Two levels would be the clean model and a big
  change. The field does not block it.
- **Streams of a server that are not in the index.** What was discussed:
  - Show them as candidates in a list of their own, not as stations. A
    person takes them over or votes for them.
  - Automatic import only under conditions: the stream wants to be listed
    (`icy-pub`), passes the normal check and has a real name. Own source
    with the lowest precedence, limits per server and day.
  - Hard parts: every server would create the same station, so the
    station uuid must be calculated from the url. Relays show a stream
    under several urls. Test and private streams are on the status page
    too. The load on foreign servers.
  - Advice given: build the candidates first and look at the quality of
    the data, decide about the import after that.
- **The genre of a stream as a first vote for a tag** (see "Not part of
  it" in TAGV).

---

## BROADCASTER: Broadcaster of a station

**Result of a design discussion with the maintainer (2026-12-06). No code
yet.** Under "Decided" is only what the maintainer said himself. Everything
under "Proposed details" was suggested and he did not object, confirm it
when implementing. Ask about the points under "Open decisions" before
implementing.

### Problem

- Nothing tells that Ö1 and Ö3 are both stations of ORF. A client can not
  list the stations of one broadcaster.
- Today the broadcaster is in the name or in a tag, in many spellings.

### Decided

- **The broadcaster is a field of its own**, e.g. ORF for the stations of
  ORF.
- **It is another kind of group than the stream group.** See STREAMGROUP.
- **No hard dependency on Wikidata.** A link to Wikidata is optional. A
  broadcaster that does not exist at Wikidata must work like any other.
- **The maintainer can set the broadcaster himself, in a file of its
  own.** The file holds the broadcasters, and the link to Wikidata of a
  broadcaster can be added there. For the start he wants to do this for
  the stations he knows himself, first the ones of ORF.
- **The file is a tool for the start and for emergencies, not for regular
  maintenance.** The code stays, like the code of the other static lists
  (see PREC). Regular maintenance is done by owner headers and votes.
- **One CSV file with two kinds of lines**, as proposed below. JSON was
  considered, CSV is easier to read. No split into two files. Several
  other spellings in one line are separated by `|`.
- **The maintainer can delete the broadcaster of a station by the file**:
  a `station` line with an empty name. It must be visible in the file
  that the broadcaster is deleted on purpose.
- **The optional link of a broadcaster goes to its Wikidata entry, not to
  a Wikipedia page.** A Wikipedia page is per language, the Wikidata entry
  leads to all of them.

### What exists

- Replace tables for tags, languages and states: files, loaded in
  production from db.radio-browser.info, applied by the rules in
  `src/rules/mod.rs` with a source value each (`tag-replace`,
  `language-replace`, `state-replace`). `replace_tables_hash` in
  `/json/config` shows whether servers use the same tables.
- `/json/countries`, `/json/tags`: lists with the number of stations.
- CTRYV (not started): votes about a field with one value.

### Proposed details (suggested, maintainer did not object, confirm when implementing)

**Not the group field.** A station needs both at the same time: the 128
kbit stream of Ö1 is in the stream group of Ö1 and belongs to ORF. The
rules differ too: inside a stream group a client switches the quality,
between stations of a broadcaster that would be a mistake.

**Field**

- New column `Station.Broadcaster` TEXT NULL, the same in
  `StationHistory`. Field `broadcaster` in every station output, `null`
  when unknown. The name follows schema.org (`broadcaster`).
- The value is the name, e.g. `ORF`. One value per station.
- Open vocabulary, like tags. A name that is not in the file of
  broadcasters is valid.
- What it means: the organisation that owns and runs the station. Not a
  network that only supplies programmes, not the company that hosts the
  stream. The docs say so.

**File of broadcasters**

- One file for everything the maintainer sets about broadcasters. New
  config option, e.g. `broadcaster-file`, a url or a path, loaded like
  `replace-tag-file`. In production from db.radio-browser.info.
- Two kinds of lines in one CSV file (decided, see "Decided"):

  ```
  # one line per broadcaster: name, Wikidata, homepage, other spellings
  broadcaster;ORF;Q...;https://orf.at;Österreichischer Rundfunk|Orf
  # one line per station that the maintainer assigns
  station;ORF;01234567-89ab-cdef-0123-456789abcdef
  ```

- Lines starting with `#` are comments, so the name of the station can
  stand above its uuid.
- A line `broadcaster`:
  - the valid spelling of the name
  - optional: Wikidata, as id or as url, stored as id (see WIKIDATA for
    the normal form)
  - optional: homepage
  - optional: other spellings. The rules replace them by the valid one,
    source `broadcaster-replace`. Comparison without regard to case, the
    spelling of the file is what is stored.
- A line `station` sets the broadcaster of one station, source
  `broadcaster-static`. It sets only this field. It does not touch the
  other fields of the station and does not close it for votes about them
  (the difference to an entry of the static list, see STREAMGROUP).
- The link is stored once per broadcaster, not at every station. At the
  station it would be repeated for every station of ORF and could
  contradict the name.
- Nothing in the server depends on the Wikidata id. A line without it is
  complete.
- Precedence, the same order as for all other values (decided for
  STREAMGROUP, applied here): owner header > file > votes > automatic
  sources.
- Removing a `station` line changes nothing, the station keeps its
  broadcaster and is open for votes about it again (same rule as in
  STREAMGROUP).
- A `station` line with an empty name clears the broadcaster of that
  station (decided). Both spellings of an empty field are accepted:

  ```
  station;;01234567-89ab-cdef-0123-456789abcdef
  station;"";01234567-89ab-cdef-0123-456789abcdef
  ```

  Source `broadcaster-static`, like any other `station` line. As long as
  the line is in the file, votes can not set a broadcaster for this
  station, because the file comes before votes. To clear the value once
  and leave it to votes again: add the line, wait until it is applied,
  remove the line.
- Rules for mistakes, the same on every server: a station in two lines,
  the first one counts and the mistake goes to the log and to a metric. A
  uuid that no station has is ignored. A `station` line with a name that
  has no `broadcaster` line is valid.
- The file is part of `replace_tables_hash`.
- There is no field `broadcaster` in the static list. One way to set it
  by hand is enough.

**API**

- `/{format}/broadcasters`: name, number of stations, Wikidata id,
  homepage. A broadcaster that is only at stations and not in the file is
  listed too, without links.
- `/{format}/stations/bybroadcaster/{name}` and `bybroadcasterexact`,
  parameter `broadcaster` of the advanced search.
- The number of stations can be counted with `GROUP BY`, like the
  countries. No cache table.

**Owner header**

- `icy-broadcaster`, for HLS `info.radio-browser.broadcaster`. Needs
  `av-stream-info-rust`, then `StationCheckItemNew` and
  `apply_stream_header`.

**Votes**

- One value per station, so the model of CTRYV: voters name the
  broadcaster they think is right, or `none`.
- The value of a vote runs through the file first, so other spellings are
  counted together.
- Protection against junk as in TAGV: a limit for names that no station
  has yet, a length limit, and an answer that names similar existing
  broadcasters.
- Settings `broadcaster-vote-min` and `broadcaster-vote-lead` (defaults 3
  and 2, guess). Source `broadcaster-vote`.

**Relation to WIKIDATA**

- Independent. The Wikidata id of a station (WIKIDATA) also leads a
  client to the owner that Wikidata knows. The field `broadcaster` works
  without it.

**Sync**

- `broadcaster` is a regular field of the station: history, pull,
  `derive_change_uuid`, backup export.

### BROADCASTER-0: Numbers first (no code)

From production: the most frequent candidates (tags and parts of names
that are broadcasters). Write the first lines of the list with them.

### BROADCASTER-1: Field

Migration, output in all station formats, parameter `broadcaster` of
`add`, history, pull, `derive_change_uuid`. Same places as BEARER-1 and
WIKIDATA-1.

### BROADCASTER-2: File of broadcasters

Config option, file format, loading, the two rules with the sources
`broadcaster-replace` and `broadcaster-static` and unit tests,
`replace_tables_hash`. With this the maintainer can set the broadcaster
of the stations he knows before votes exist.

### BROADCASTER-3: Endpoints

`broadcasters`, `stations/bybroadcaster`, `bybroadcasterexact`, advanced
search.

### BROADCASTER-4: Owner header

`av-stream-info-rust` first, then check and rules.

### BROADCASTER-5: Votes

After CTRYV. Field `broadcaster` in the shared vote tables,
`ChangeSource::BroadcasterVote`.

### BROADCASTER-6: Tests

Unit tests of the replace rule. Two servers: the field arrives by pull
with the same change uuid, a different list is shown by the hash.

### BROADCASTER-7: Docs

`static/docs.hbs`, OpenAPI file (OPENAPI), `CHANGELOG.md`, documentation
page for owners on the website (other repository).

### BROADCASTER-8: Clients (other repositories)

Website: the broadcaster on the page of a station as a link to its
stations, a page per broadcaster with the link to Wikidata when there is
one.

### Open decisions

- **Which level is the broadcaster** when a company belongs to a group of
  companies? Proposal: the organisation that listeners know.
- **Names in other scripts**: one valid spelling per broadcaster, the
  others as other spellings? Names per language would come from Wikidata.
- **The streams of one stream group** should have the same broadcaster.
  Enforce it, or leave it to voters?
- **Precedence per field** is settled by PREC: an owner only locks the
  fields he sets himself.
- **Defaults** of the thresholds.

### Not part of it

- **A table of broadcasters in the database** with votes about its links.
  The file is enough for now.
- **Networks** that supply programmes to stations of others (schema.org
  `broadcastAffiliateOf`). Later, if wanted.
- **A link to Wikipedia.** The Wikidata entry leads there.

---

## CTRY: Remove the country name column

### Decided

The maintainer wants only the country code in the database, the name is
calculated when the API answers. The partial search by name must keep working.

### How

The column `Station.Country` is filled every hour from the crate `celes`
(`calc_country_field`). `StationHistory` and `/json/countries` already work
without it. Places that use the column today:

- search: advanced search parameter `country`, `bycountry`, `bycountryexact`
- sorting: `order=country`
- states: country filter of `/json/states`
- stats: number of countries
- output: field `country` of every station
- pull: `change.country` from other servers

Partial search: resolve the search term against the list of country names in
code (about 250 entries) and query the database with `CountryCode IN (...)`.
For `order=country` pass the codes in name order to the query.

### CTRY-1: Switch search, sorting and output to the code

Keep the column for now. All affected endpoints are in rouille, so the result
must be identical. Write tests that compare old and new behaviour first.
Possible difference: case sensitivity of the search. The column `Country`
is `utf8mb4_bin` (exact comparison) after all migrations, checked with a
local database, see LANG.

### CTRY-2: Uppercase the code when a station is added

Then the hourly `UPDATE ... SET CountryCode=UPPER(CountryCode)` and the source
value `country-normalize` are not needed (see CS-5).

Update: the uppercase when a station is added is part of NORM, and NORM does
introduce `country-normalize` for values that arrive by stream headers or the
static list. What is left here is to remove the hourly SQL.

Update: done for the subdivision code and the state (ISOLIST). Left is
`calc_country_field`: `UPPER(CountryCode)` and the country name.

### CTRY-3: Drop the column

Later, by migration, after CTRY-1 ran in production for a while.

Not possible for `state` (`Subcountry`): it is free text for most stations,
only about 3% have an ISO 3166-2 code.

---

## CHK: Explain why a station is marked as broken

### State (2026-12-11): point 1 decided, not started

Point 1 of the ideas (a reason per check that a program can read) is
decided and split into CHK-0 (library), CHK-1 (backend), CHK-2 (docs)
and WP-018 of the website. Points 2 to 5 are still proposals, see
"Ideas that are not decided" at the end. Ask before implementing them.

Order: CHK-0 -> release of the library on crates.io -> CHK-1 and
CHK-2 -> release of the backend -> WP-018 of the website
(`radiobrowser-web-angular/TODO.md`).

### Problem

Users do not understand why a station is marked as broken. The
station only has `lastcheckok` 0/1. The check steps
(`/json/checksteps`) are meant to say more, but for a failed check
they hold only this (real answer of de1, 2026-12-11):

```
Checking 'http://uniradio.edu.uy:8443/uniradio' (retry 0)
Checking 'http://uniradio.edu.uy:8443/uniradio' (retry 1)
```

No reason: not "name not found", not "HTTP 404", not "answers with a
web page". The website prints this text on the details page and in
"My stations".

### Findings (2026-12-11)

Read in `av-stream-info-rust` 0.13.2, the backend 0.8.1 and the
website. Nothing was built or run for it, except small reads of the
public API of de1.

**Library: the reason exists and is thrown away.**

- `streamcheck::check()` returns a `StreamCheckResult` per url with a
  typed error (`src/streamcheckerror.rs`): `IllegalStatusCode(code)`,
  `UnknownContentType(type)`, `MissingContentType`, `PlaylistEmpty`,
  `PlayListDecodeError`, `MissingLocationHeader`, `ConnectionFailed`
  and more.
- `check_async()` (`src/lib.rs:87`), the function the backend calls
  through `check()`, looks only at `Ok` results. An `Err` is dropped
  without a log line. It returns `StreamResult { url, info, log }`,
  and the log holds only "Checking ..", "Found playlist ..", "Adding
  url ..".
- The most common failures (name not found, refused, timeout, TLS)
  are all `ConnectionFailed()` without detail. `Request::new()`
  (`src/request.rs:31`) makes up to 4 attempts, the errors of the
  first three go to `warn!`, the last one to `trace!`. `RequestError`
  (`src/request_error.rs`) is only a text (`"reqwest::Error .."`),
  it has no kind.
- A certificate that is not valid does not fail a check: the second
  attempt accepts it and the check is ok with `ssl_error` 1. A TLS
  failure as reason means the handshake itself did not work.
- Redirects are followed inside `reqwest` (its default, up to 10).
  The url that answered in the end is not kept (`response.url()` is
  not read). A chain "redirect -> playlist -> stream" can not be
  shown today.
- The library has no tests.
- Seen on the way, not part of this package: `check_async()` waits
  between retries with `thread::sleep` inside an async function, and
  `for depth in 1..max_depth` makes one pass less than `max-depth`
  says.

**Backend: one step per check, text only.**

- `flatten_check_result()` (`src/check/check.rs`) writes exactly one
  row into `StationCheckStep` per check: `UrlType` `STREAM` if it
  worked, else `Error` = the log lines joined.
- The table already has `StepUuid`, `ParentStepUuid` and `UrlType`.
  It was made for a tree of steps (the call `check_tree` of an older
  library version is still there as a comment). No redesign needed.
- A check (`StationCheckHistory`, `/json/checks`) has `ok` and no
  reason.
- Checks travel between servers (`src/pull/mod.rs`), check steps do
  not: they exist only on the server that checked. The website asks
  all servers for the steps.
- `source` of a check is the host name of the worker pod
  (`rb-radiobrowser-api-worker-f74dd56b8-s5f8k`), not a name an owner
  knows. That belongs to BOT.
- Checks and their steps are kept 5 days (`checks-timeout`). de1 had
  52 broken stations of 68,075 on 2026-12-11.

**Website.**

- Details page: `<pre>{{ step.error }}</pre>` in "Stream check
  steps", per server. "My stations" (`added-stations.service.ts`,
  `loadErrorReason`) shows the same text as the reason.
- The header of the details page shows the badge "broken" without a
  reason.
- The way to explain a code exists since WP-017
  (`src/app/components/change-history/change-history.ts`: a table
  code -> sentence, texts in five languages, an unknown code is shown
  as it is).

**Conclusion.** Nothing useful can be done in the website or the
backend alone: the information does not leave the library.

### Decided

By the maintainer on 2026-12-11:

- **The reason is on checks and on check steps.** A check
  (`/json/checks`) gets the reason code and carries it to the other
  servers. Every check step (`/json/checksteps`) gets its own. No new
  field on the station (`lastcheckerror` of the first idea is not
  built).
- **A check step shows:** url, reason code, HTTP status, content
  type, the url that answered after redirects, duration, and a short
  detail text (for TLS the error of the handshake). No other response
  headers and no body.
- **The library release for this (0.14.0) has only the reasons and
  the steps.** The proposals of CHKSTUCK-2 are not part of it.
- **Website: WP-018**, written in its `TODO.md`, waits for the
  backend release.

Follows from the ground rules: recording the steps must not cause a
single request more to a station than today.

Names of fields, columns and codes below are proposals of Claude
(2026-12-11). The maintainer can change them until the first release
that has them.

### Reason codes (proposal)

A short lower case text, stable, for programs. One per failed step,
and the one that decided the check on the check.

| Code | When | Today in the library |
|---|---|---|
| `invalid-url` | The url can not be read, or is not http/https | `UrlParseError` |
| `dns` | The host name was not found | `ConnectionFailed` |
| `connect-refused` | The host refused the connection | `ConnectionFailed` |
| `connect-timeout` | No connection within `tcp-timeout` | `ConnectionFailed` |
| `connect` | Another failure to connect (no route, reset) | `ConnectionFailed` |
| `tls` | The TLS handshake failed, also with an invalid certificate accepted | `ConnectionFailed` |
| `timeout` | Connected, but no answer within `tcp-timeout` | `ConnectionFailed` |
| `not-http` | The answer is not HTTP, also not for the raw fallback | `ConnectionFailed` |
| `http-<status>` | Status that is not 2xx or 3xx, for example `http-404`, `http-403`, `http-503` | `IllegalStatusCode` |
| `redirect-no-location` | A redirect without the header `Location` | `MissingLocationHeader` |
| `too-many-redirects` | More than 10 redirects in a row | `ConnectionFailed` |
| `no-content-type` | The answer has no header `Content-Type` | `MissingContentType` |
| `not-a-stream` | The content type is no audio, no video and no playlist (a web page). The type is in the field of the step. | `UnknownContentType` |
| `playlist-empty` | A playlist without an entry | `PlaylistEmpty` |
| `playlist-decode` | A playlist that can not be read | `PlayListDecodeError`, `PlaylistReadFailed` |
| `playlist-url` | An entry of a playlist is not a url | `UrlJoinError` |
| `max-depth` | The chain of redirects and playlists is longer than `max-depth` | ends without an error |
| `error` | Everything else, with the detail text | `NoResult` and others |

A client must show a code it does not know as it is: new codes can
come with every release.

### CHK-0: Reasons and steps in `av-stream-info-rust` (0.14.0)

In the repository `av-stream-info-rust/`, directly on `master` (rule
of the workspace). Breaking for users of the library, therefore
0.14.0.

1. **Try first:** can "name not found", "refused" and "timeout while
   connecting" be told apart reliably through `reqwest`
   (`is_timeout()`, `is_connect()`, `is_redirect()`, and the chain of
   `source()` down to `std::io::Error` and the error of the
   resolver)? Write down what the errors look like. If one of them
   can only be found by its text, say so in the code and in this
   package, and let the code fall back to `connect`.
2. `RequestError` gets a kind (an enum, the rows `dns` to
   `too-many-redirects` of the table) next to its text. The raw
   fallback (`fetch_with_limit`) sets it from `std::io::Error`.
3. Of the up to 4 attempts of `Request::new()` the error of the
   attempt that got furthest counts (an answer before a connection,
   a connection before nothing). With equal progress the first one.
   The number of attempts is kept.
4. `StreamCheckError::ConnectionFailed` carries the kind and the
   text. Every `StreamCheckError` has `code()` with the code of the
   table.
5. Steps: `StreamResult` gets `steps()`. One entry per url that was
   requested, in the order of the requests, with: the url, the entry
   it came from (playlist or redirect), the number of the retry, what
   it was (stream, playlist with its urls, redirect with its target,
   error with the `StreamCheckError`), HTTP status, content type, the
   url that answered if redirects were followed (`response.url()`),
   the duration, the number of attempts. The request for the MP4
   header of an HLS stream is a step too.
6. `log()` stays as it is and gets a line for every error, so a user
   of the old field sees the reason as text.
7. No request more than today. Redirects stay with `reqwest`.
8. Tests (the library has none): a local server in the tests that
   answers with 404, with a web page, without content type, with an
   empty playlist, with a playlist that points to a stream, with a
   redirect, with a redirect loop, that closes the connection, that
   never answers; a port that refuses; a host name that does not
   exist (`.invalid`). Expected: the code and the steps.
9. `examples/cli.rs` prints the steps. `CHANGELOG.md` of the library,
   version 0.14.0 in `Cargo.toml`. The maintainer publishes on
   crates.io.

Not part of it: the proposals of CHKSTUCK-2, the two things seen on
the way (see "Findings").

### CHK-1: Steps and reason in the backend

On a branch `chk-1`, after 0.14.0 of the library is on crates.io. For
work before that: `[patch.crates-io]` with the path, never commit it.

1. `Cargo.toml`: `av-stream-info-rust` 0.14.0.
2. Migration:
   - `StationCheckStep`: new columns `Reason` (short text),
     `HttpStatus`, `ContentType`, `FinalUrl`, `DurationMs`, all
     optional. `Error` stays and holds the detail text.
   - `StationCheckHistory`: new column `Reason`, optional.
   - Old rows keep empty values. Measure the migration on a dump of
     de1 like for V (throwaway MariaDB), both tables are deleted
     after `checks-timeout` and are small.
3. `flatten_check_result()` in `src/check/check.rs` writes one row
   per step of the library, with `ParentStepUuid` of the step it came
   from. `UrlType`: `STREAM`, `PLAYLIST`, `REDIRECT`, empty for an
   error. The values come from foreign servers: cut them to the size
   of the column with `cut_text` / `cut_steps` that are already
   there (HARDEN).
4. The reason of the check (`StationCheckItemNew::broken`): of the
   last retry, the failed step that is deepest in the chain, the
   first one of them. Example: a playlist with three entries that all
   fail gives the reason of the first entry. A check that is ok has
   no reason.
5. A limit for the steps of one check, as an option (ground rule:
   every limit is configurable). Proposal: `max-check-steps`, default
   50, the rest is cut and the last stored step says so. With all the
   parts an option needs (see "Ground rules").
6. API, additive only:
   - `/json/checksteps` (`src/api/data/station_check_step.rs`): new
     fields `reason`, `http_status`, `content_type`, `final_url`,
     `duration_ms`. json, xml (attributes) and csv (new columns at
     the end).
   - `/json/checks` (`src/api/data/station_check.rs`): new field
     `reason`. Same three formats.
   - Database functions: `insert_station_check_steps`,
     `select_station_check_steps_by_stations` and the insert of a
     check in `src/db/db_mysql/mod.rs`.
7. Sync: `src/pull/mod.rs` takes `reason` of a pulled check
   (`From<StationCheck> for StationCheckItemNew`), with a default for
   servers that do not send it. A pulled reason is only shown, no
   decision of this server depends on it (ground rule "Pull means
   full trust").
8. Tests: unit tests next to the ones of `write_station_result` in
   `src/check/check.rs` (steps with parents, the reason of the check,
   cut values, the limit).

### CHK-2: Docs

- `static/docs.hbs`: the new fields in "Struct check step" and
  "Struct check", a table of the reason codes with the sentence that
  new codes can come. Fix the description of the field `error` of a
  check step: it is a copy of the homepage description.
- `CHANGELOG.md` (Unreleased), `etc/config-example.toml` for the
  option of CHK-1.5.

### How to test

- Library: `cargo test` in `av-stream-info-rust/`.
- Backend: `cargo test --offline`. Then a throwaway MariaDB and
  `scripts/test-helper-server.py`, extended by the answers of CHK-0.8:
  add one station per kind, let the check run, and
  `/json/checksteps` and `/json/checks` show the expected code for
  each. A new script `scripts/check-reason-test.sh` in the style of
  `scripts/vote-test.sh` (takes `RB_BIN`).
- Count the requests the helper server got per station before and
  after: the number must not grow.
- Two servers (`scripts/sync-test-two-servers.sh` as a model): the
  reason of a check arrives on the second server, and a pull from a
  server without the field works.
- Never against de1 or fi1.

### Open decisions

- The names: `reason` for the field, the codes of the table, the
  option `max-check-steps` and its default.
- Version of the backend release that gets CHK-1 (with V in 0.9.0, or
  after it).
- Whether failed checks per reason become a metric for Grafana
  (belongs to MET, not built here).

### Ideas that are not decided

**Proposals only.** The maintainer asked what could be improved
(before 2026-12-11). Point 1 of that list is what is decided above.
Ask before implementing the others.

2. **Separate "broken" from "not reachable from our check server"**.
   Checks run from a datacenter in Germany. Three states: working /
   not reachable from the check servers (403, 451, or still gets
   clicks) / dead (DNS error or 404 for several days). Always say
   from where it was checked. The reason codes of CHK-1 are what this
   would decide on.
3. **Do not switch on the first failure**, only after several failed
   checks in a row, and show since when it fails.
4. **Website**: a rate limited "check again" button. (The chain of
   steps and a sentence per reason are WP-018 now.)
5. **More check locations** (see GEO). The code merges checks of
   several sources and a station is ok if at least one check is ok,
   but there is only one location now. A pure check agent would not
   need to be a full API server.

---

## GEO: Detect geoblocking with several checkers

**Decided by the maintainer, see "Decided".** The section "Proposal" was not
confirmed in detail, ask before implementing the points under "Open".

### Problem

Some stream servers block the checks of the maintainer. Such a station is
shown as broken, although listeners can play it. Example from the test with
real streams (CS-2): a station was broken on the real server and worked from
another location at the same time. This is the reason why the maintainer
wants several mirrors again, which check independently from different
countries.

The opposite case exists too: a stream that only answers in one country is
not broken, but most users can not play it.

### Decided

- Several checkers in different countries check independently.
- Geoblocking is detected: checks of a station are permanently ok at one
  checker and permanently not ok at others.
- **Full mirrors, no pure check agents.** Every checker is a complete server
  with database, API and pull. Reason: if a single data center or provider
  is attacked, radio-browser must not be down completely. Use different
  providers, not only different countries.
- **Wording is "not reachable from checker X"**, not "geoblocked". The
  server can not know whether a country, a data center or a single address
  is blocked, so the API only says what was measured.
- **`lastcheckok` means: at least one checker delivered ok.** This is what
  the code does today (`MAX(CheckOk)`), it stays.

### What exists

- Every check has a `source` (name of the checking server), checks are
  transferred by pull (`enable-check-sync`).
- View `StationCheck` holds the last check of every source per station.
  `update_station_with_check_data` (`src/db/db_mysql/mod.rs`) sets
  `LastCheckOk` to `MAX(CheckOk)` over these: a station is ok if at least one
  source reached it. With one server there is one source.
- Config `server-location` and `server-country-code`, shown in
  `/json/config`. They are not stored with a check. The source name is free
  text.
- CHK (ideas 2 and 5) describes the same topic from the view of the user,
  do both together.

### Proposal: how to detect it

- A check must know where it was made: store the country code of the
  checker with every check (new column in `StationCheckHistory`, exported in
  `/json/checks`, additive), filled from `server-country-code`.
- Per station and checker, look at the checks of a configurable period
  (proposal: 7 days, at least 3 checks). A checker is "permanently ok" or
  "permanently not ok" if all of them have the same result. Everything else
  is unstable and says nothing.
- A station is geoblocked if at least one checker is permanently ok and at
  least one is permanently not ok.
- Calculate it in the cleanup worker and store the result at the station.
  Exported fields, names open: the checkers (name and country code) from
  where the station is reachable and from where it is not. A station with
  an empty "not reachable" list is ok everywhere.
- The failure must be a blockade, not a dead stream: a station that fails
  everywhere is broken, not geoblocked. The failure reason of CHK idea 1
  (`http-403`, `http-451`, `connect`, ..) would make this more exact, but is
  not needed for a first version.

### Open

- **Filter in the search.** Proposal: a parameter to hide stations that
  are not reachable from every checker. Not answered.
- **Identity of a checker.** Checks are grouped by `source`, which is free
  text and defaults to the host name. Two servers with the same name would
  be seen as one checker. Proposal: document that it must be unique, and
  show name plus `server-country-code` in the API.
- **Deletion.** A station that is ok at one checker must never be deleted
  as broken. The deletion is done manually by the maintainer at the moment
  (see ground rules), this package does not change it.
- **Automatic changes with several full mirrors.** Favicon check and
  favicon extract can have different results per location, two servers
  would then write different changes for the same station. Stream headers
  and the normalizers are deterministic. Needs a rule now that full mirrors
  are decided, e.g. only one server does the favicon steps
  (`recheck-existing-favicon`, `enable-extract-favicon` are options per
  server already), or a favicon is only removed if no checker can load it.
- **Other sync topics come back with mirrors**: votes (see V, `local_votes`
  was designed for several servers), replace tables on all servers (MISC-5),
  the race of static list and owner headers (CS), the outdated FAQ about
  servers and DNS discovery (DOC).
- **Check sync is not tested.** The test with two servers (CS-3) verified
  the sync of changes. That the results of two checkers are merged to one
  station state was only read in the code.

### Suggested split

1. (dropped) Checking with the user agent of a player was suggested to
   measure how many blocks depend on the user agent. The maintainer decided
   that the check always keeps its own user agent, see BOT. A block of the
   user agent hits every checker the same way, such a station is not
   reachable from any checker and counts as broken, which is intended.
2. Store the country of the checker with every check, test the merge of
   checks from two servers (extend `scripts/sync-test-two-servers.sh`, the
   helper server can answer differently per checker).
3. Detection in the cleanup worker, fields in the API, docs.
4. Metrics: stations by state (ok everywhere, geoblocked, broken), checks by
   checker and result (see MET-2).

---

## BOT: Identifiable checker with a page for operators

### Decided

- The check keeps its own, traceable user agent. It is never replaced by
  the user agent of a player or browser, also not for tests.
- Blocking the checker is the way for a radio to not be listed at all. This
  is a service for operators, not a problem to solve.
- Medium term: an own web page that explains the check to the operator of
  a stream server, and its url inside the user agent.
- There are two ways for an operator to leave the index, both stay and
  both must be documented:
  1. the header `icy-do-not-index: 1`
  2. blocking the user agent of the check, for operators that can not set
     headers on their stream server
- For HLS streams the header does not work today, see HLS.

### What exists

- The stream check sends the option `useragent` (default
  `stream-check/0.1`). What production uses is not visible in this repo.
- The favicon steps of the check (`src/check/check.rs`) and the pull
  (`src/pull/mod.rs`) send `radiobrowser-api-rust/<version>`, a different
  name, not configurable.
- A stream can send the header `icy-do-not-index: 1` together with
  `icy-index-metadata: 1`. `update_station_with_check_data`
  (`src/db/db_mysql/mod.rs`) then deletes the station. Read in the code, not
  tested. This is the explicit way for an operator to leave the index.

### BOT-1: One user agent with an url

- Usual form for crawlers: `name/version (+https://url-of-the-page)`.
  Proposal: build it from a fixed name, the version of the server and a
  configurable url, e.g. `radiobrowser-check/0.7.51 (+https://...)`.
- Use the same user agent for every request that goes to servers of
  others: stream check, favicon check, favicon extract from the homepage.
- A changed name breaks rules of operators that allow or block the current
  one. Proposal: keep the current name of production at the start of the
  user agent and only add the url. Ask the maintainer for the current value.

### BOT-2: Page for operators

Other repository (website). Content: who checks, how often and from where
(the list of checkers, see GEO), what is read (headers, the start of the
stream), how to correct the own entry (owner headers), contact.

Both ways to leave the index, with examples:

- `icy-do-not-index: 1`, with example configuration for common stream
  servers
- blocking the user agent, with the exact name to match and examples for
  common web servers and proxies. Say what happens then: the station is
  shown as broken, and when it is removed (depends on the deletion rules of
  the maintainer).

Also document both ways in `static/docs.hbs` of this repository (there is a
page for owners with the `icy-` headers already), and fix the copy and
paste error of `icy-language-codes` there (see DOC).

### BOT-3: Tests for both ways

Neither way is tested. Extend `scripts/test-helper-server.py` with a stream
that sends `icy-do-not-index: 1` (station must be removed) and one that
answers 403 to the user agent of the check (station must become broken,
no other request with a different user agent may reach the helper).

### BOT-4: Show that a station does not want to be listed

Proposal, not decided: a station that blocks the checker looks the same as
a dead one today. With the failure reason of CHK (e.g. `http-403` on every
checker) the API could say "blocked by the operator", and such stations
could be removed earlier than dead ones. Touches the deletion, which the
maintainer does himself.

---

## HLS: Metadata and opt out for owners of HLS streams

**Options A and B are decided.** The options were not verified against
real HLS server software.

### Decided

- Option A (http headers of the playlist) and option B (tags inside the
  multivariant playlist) are both implemented.
- Option C (file) would only make sense if the file is at least on the same
  domain as the stream. The maintainer thinks this is too complicated: not
  planned.
- Option D (DNS TXT record): no.
- If headers (A) and tags in the playlist (B) differ, the playlist wins.
- Names for option B: the `DATA-ID` (the key of a `EXT-X-SESSION-DATA`
  line, in reverse DNS notation as the specification asks) is the prefix
  `info.radio-browser.` plus the name of the header without `icy-`:

  | Icecast header | DATA-ID in the HLS playlist |
  |---|---|
  | `icy-index-metadata` | `info.radio-browser.index-metadata` |
  | `icy-name` | `info.radio-browser.name` |
  | `icy-genre` | `info.radio-browser.genre` |
  | `icy-country-code` | `info.radio-browser.country-code` |
  | `icy-do-not-index` | `info.radio-browser.do-not-index` |

  The same rule applies to every other `icy-` header that the check reads
  (`icy-url`, `icy-logo`, `icy-language-codes`,
  `icy-country-subdivision-code`, `icy-geo-lat-long`, `icy-description`,
  `icy-main-stream-url`, `icy-version`).

### Problem

The owner of an Icecast or Shoutcast stream can send `icy-` headers: to
supply name, tags, country and so on (`icy-index-metadata`), and to leave
the index (`icy-do-not-index`, see BOT). For HLS streams none of this works
today:

- `av-stream-info-rust` (0.13.2, `handle_playlist` in `streamcheck.rs`)
  creates the result for a HLS stream with all metadata fields empty
  (`Name`, `Genre`, `CountryCode`, `OverrideIndexMetaData`, `DoNotIndex`,
  ..). Headers of the playlist response are not read.
- So a HLS operator can neither correct the entry nor leave the index by a
  header. The only way out is blocking the user agent.

About 10% of the 4000 most clicked stations are HLS (418, counted on
2026-11-21).

### What HLS is, for this question

A HLS stream is a set of plain files served by a normal web server or a
CDN: a multivariant ("master") playlist `.m3u8` that lists the variants, a
media playlist per variant, and the audio segments. There is no stream
server that could send `icy-` headers with the audio, but there are three
places where an operator can put information.

### Option A: http headers of the playlist

The playlist is an ordinary http response, so the same `icy-` headers can be
sent with it (`add_header` in nginx, `Header set` in Apache, response header
rules of a CDN).

- Pro: same names and same documentation as for Icecast, smallest change:
  the library only has to read the headers of the first playlist response.
- Con: operators on a hosted platform often can not set headers, the same
  problem as with Icecast.

### Option B: inside the multivariant playlist

The HLS specification (RFC 8216, 4.3.4.4) has a tag for arbitrary session
metadata, `EXT-X-SESSION-DATA`, with a `DATA-ID` in reverse DNS notation and
a `VALUE` (or a `URI` to a json file):

    #EXT-X-SESSION-DATA:DATA-ID="info.radio-browser.name",VALUE="My Radio"
    #EXT-X-SESSION-DATA:DATA-ID="info.radio-browser.country-code",VALUE="AT"
    #EXT-X-SESSION-DATA:DATA-ID="info.radio-browser.do-not-index",VALUE="1"

- Pro: standard conforming, players ignore ids they do not know. Works on
  every static file hosting and survives CDNs, no access to the server
  configuration needed. Good for operators whose master playlist is a hand
  written file (common with ffmpeg setups).
- Con: only allowed in the multivariant playlist. A stream that is
  published as a single media playlist can not use it. Operators whose
  packager generates the playlist may not be able to add lines. The
  dependency `hls_m3u8` must expose the tag (not checked).

### Option C: a file next to the stream or on the homepage

`av-stream-info-rust` already has `extract_from_homepage`
(`http_config.rs`): it loads `<homepage>/streaminfo.json` with the same
fields as the headers (`icy-index-metadata`, `icy-name`, ..). The server
does not use it.

- Pro: works for every kind of stream, also for operators that can change
  neither headers nor the playlist. Exists in the library.
- Con: **who is allowed to speak for a stream?** The homepage of a station
  is entered by whoever added it. A file on the homepage proves control over
  the homepage, not over the stream. Safer variants: the file must be on the
  host of the stream (e.g. next to the playlist), or the file on the homepage
  must list the stream url and the homepage must be the one that the stream
  itself names. `icy-do-not-index` is missing in the file format.
- Costs one more request per check.

### Option D: DNS TXT record (idea of the maintainer, rejected)

The operator publishes a TXT record for the host name of the stream, e.g.

    _radiobrowser.stream.example.com. TXT "do-not-index=1"

- Pro: proves control over the domain of the stream. Needs no access to
  the stream server, the playlist or a web server, so it also works for
  Icecast operators that can not set headers. One cheap lookup per check.
- Con: needs a new dependency. The crate `dns-lookup` that the project
  uses can only resolve addresses and names, not TXT records.
- Con: it speaks for a host name, not for a single stream. A host with many
  streams (`/station1`, `/station2`) can only be handled as a whole, unless
  the record contains the path, which makes it complicated again.
- Con: does not help operators whose stream is on the domain of a hosting
  company or CDN, they do not control that DNS. Same limit as a file on
  the same domain.
- Con: a TXT string is limited to 255 bytes, and many values need many
  records. Tags or a logo url do not fit well.

### Open

- Streams that are published as a single media playlist can only use A.
- Which HLS servers and packagers do the stations really use, and what do
  they allow? Not known. Could be estimated from the `Server` headers and
  hosts of the HLS stations in the database.
- Does the dependency `hls_m3u8` expose `EXT-X-SESSION-DATA`? Not checked.

### Steps

1. `av-stream-info-rust` (other repository of the maintainer): read the
   `icy-` headers of the first playlist response, read the session data
   tags, fill the same fields of `StreamInfo` as for Icecast, including
   `OverrideIndexMetaData` and `DoNotIndex`.
2. This server: nothing new in the rules, the check result runs through
   `apply_stream_header` like for every other stream. Update the dependency.
3. Tests: fake HLS playlists in `scripts/test-helper-server.py`, with
   headers, with tags, with both, with `do-not-index`.
4. Docs: page for owners in `static/docs.hbs` and the page for operators
   (BOT-2), with examples for nginx, Apache and a hand written playlist.

---

## PG: PostgreSQL and SQLite as database backends

**Decided except the choice of the driver library.** Ask about that before
implementing.

### Decided

- PostgreSQL should be possible as database of the backend.
- The maintainer wants to run it with CloudNativePG (CNPG), the Kubernetes
  operator for PostgreSQL.
- **Both databases stay supported**, MariaDB/MySQL and PostgreSQL, not only
  for a transition period.
- **Search and filters must behave exactly as today** on PostgreSQL (case
  insensitive comparison, sort order). Verified by tests that run the same
  cases against both databases.
- **First the same schema and the same behaviour.** Optimizations that only
  PostgreSQL has (arrays, `pg_trgm`, partitioning, PostGIS, ..) come later
  and are not part of this package.
- **SQLite is wanted as third database**, for people who want to test the
  server at home and for small use cases. No database server needed.
- The maintainer leans towards an abstraction layer (a library that talks
  to several databases) instead of a second hand written driver. Which one
  is open, see below.

### What exists

- Driver: crate `mysql` (synchronous, own pool). All SQL is in
  `src/db/db_mysql/mod.rs` (about 2850 lines) and
  `src/db/db_mysql/migrations.rs` (100 migrations, written for MySQL:
  `ENGINE`, charsets, collations).
- Traits `DbConnection` and `DbConnectionWrite` (`src/db/db.rs`, 79
  functions) describe the database. But `src/main.rs`, `src/cli.rs` and
  `src/api_axum/` use the type `MysqlConnection` directly, and `db.rs`
  imports a type of `db_mysql`. The abstraction is not complete.
- Option `database-readonly-url` (`DATABASE_READONLY_URL`): read requests can
  go to a different address than writes.
- Packaging assumes MySQL or MariaDB: `docker-compose.yml`, `init.sql`,
  `debian/`, `ansible/`, README.
- There are no database tests in `cargo test`, only shell scripts with a
  running MariaDB (see CS-2, CS-3).

### Advantages of PostgreSQL for this project

- **Operation with CNPG**: automatic failover to a replica, rolling
  updates, continuous backup of the write ahead log to object storage with
  restore to a point in time, metrics for Prometheus out of the box. CNPG
  creates separate services for writes (`-rw`) and reads (`-ro`), which
  fits the existing option `database-readonly-url`. This is the strongest
  argument, and it fits the wish for several mirrors (GEO).
- **Transactional DDL**: a migration either happens completely or not at
  all. The rule "one statement per migration" exists because MySQL can not
  roll back DDL.
- **Search**: index for substring search (`pg_trgm`), today the name search
  is `LIKE '%..%'` without index. Arrays with GIN index for tags and
  languages instead of comma separated text. Full text search.
- **Geo**: distance search with an index (PostGIS or `earthdistance`),
  today `ST_Distance_Sphere` is calculated for every row.
- **SQL**: `INSERT .. ON CONFLICT`, `RETURNING`, partial indexes,
  materialized views (candidates: the caches for tags, languages and
  countries), table partitioning for checks and clicks, so old data is
  dropped by partition instead of deleted row by row.
- Stricter with types and invalid data, single upstream project (no
  differences like between MySQL and MariaDB).

### Disadvantages and risks

- **Size of the port**: every query must be read and many must be
  rewritten. Seen in `src/db/db_mysql/mod.rs`: `UTC_TIMESTAMP()` (45),
  `LIMIT offset,limit` (31), `INTERVAL n HOUR` (17), `DATE_FORMAT`, `IFNULL`,
  `ORDER BY RAND()`, `ST_Distance_Sphere`, named parameters and batches of
  the crate `mysql`. The 100 migrations can not be reused, PostgreSQL needs
  an own schema.
- **Different behaviour, the biggest risk**: the collation decides how text
  is compared, and it is mixed per column today (checked with a local
  MariaDB 11.8 after all migrations, see LANG; check against the real
  database before porting): the tables are `utf8mb4_bin` (exact
  comparison), but `Station.Name` and `Station.Subcountry` are
  `utf8mb4_unicode_ci`, which ignores case **and accents** (`u` equals
  `ü`). `Station.Country` and `Station.Language` were created as
  `utf8mb4_unicode_ci` too, but are `utf8mb4_bin` now: their migrations of
  2020 and 2021 (`MODIFY COLUMN` without `COLLATE`) reset them to the
  default of the table. `Tags` was changed to `utf8mb4_bin` on purpose.
  In `StationHistory` every column is `utf8mb4_bin`. PostgreSQL and SQLite
  compare exactly by default.
  - PostgreSQL: `citext` and `ILIKE` ignore case but not accents. Ignoring
    both needs an ICU collation that is not deterministic, and `LIKE` with
    such a collation only works in new versions of PostgreSQL (not
    verified which), or the extension `unaccent`.
  - SQLite: `NOCASE` and `LIKE` only know ASCII. Unicode needs the ICU
    extension or own functions and collations registered by the server.
  - Also different: sort order of text, position of NULL in `ORDER BY`.
  Search, filters, unique checks and sort order would change silently.
  This collides with the ground rule that existing endpoints must not change
  their behaviour, so every text column needs a test with upper case,
  lower case and accents on all databases.
- **Two backends are double work** for one maintainer: every new query,
  every migration and every test twice, as long as both are supported.
- **Vacuum**: tables with many deletes and updates (clicks, checks, click
  counters of stations) grow until autovacuum cleans up. Needs tuning or
  partitioning. MariaDB (InnoDB) is more forgiving here.
- **Connections** are processes and more expensive, with many API threads
  a pooler is needed (CNPG can deploy PgBouncer).
- **Migration of the production data** from MariaDB, with a downtime or a
  period where both run.
- **Other operators** of the software use the Debian package, ansible or
  docker compose with MariaDB. CNPG only helps on Kubernetes.
- No gain for the sync between servers: it stays in the application
  (pull), with either database.

### First assessment

The gain is mainly operation (CNPG) and later search and geo. The cost is
a port of about 3000 lines of SQL, with a real risk of changed search
results. Supporting both databases for ever is the most expensive variant,
the maintainer decided for it anyway. So every new query, migration and
test exists twice from now on, which makes the database tests and a query
builder more important.

### Open: which abstraction

The maintainer asked whether an abstraction layer would also allow other
databases. Answer: the driver is the small part, the SQL dialect is the big
one.

- `sqlx` (async): one API for MySQL/MariaDB, PostgreSQL and SQLite. It does
  not translate SQL, every query that differs between the databases is
  still written once per database. Async fits axum, the workers and rouille
  are synchronous and would need a bridge.
- A query builder (`sea-query`, or an ORM like `diesel` / SeaORM) creates
  the SQL for the chosen database from one description. That is a real
  abstraction of the dialect, and the dynamic search queries (built by
  string concatenation today) would gain most. Things like date functions,
  random order and geo distance still need a case per database.
- Proposal: `sqlx` as driver and a query builder for the queries, behind the
  existing traits `DbConnection` / `DbConnectionWrite`, which stay the
  border to the rest of the code. Not confirmed.

### Other databases (asked by the maintainer, first assessment)

The data is small: about 53000 stations, some 100000 clicks and checks per
day, mostly read requests. Every relational database can do this.

- **SQLite**: wanted, see "Decided". One file, supported by `sqlx`.
  Limits: one writer at a time (API and workers are separate processes),
  no replicas over the network, a third SQL dialect. It can also keep the
  whole database in memory, see MEM.
- **Rewrite of SQLite in Rust** (asked by the maintainer, looked up online
  on 2026-11-21): this is "Turso Database", first announced as "Limbo", by
  the company Turso. According to its README it is not production ready
  (beta), concurrent writes are still in development. The features for
  several servers are in a different product of the same company:
  **libSQL**, a fork of SQLite written in C, production ready, with a
  server and "embedded replicas" (a local copy of the database inside the
  application that follows one primary server; all writes go to the
  primary). Other projects of this kind: rqlite (several servers with
  consensus, access over http), LiteFS (copies the log of one writer to
  replicas). All of them have exactly one writer. None is needed for this
  project now: plain SQLite covers "test at home" and small use cases, and
  the servers of this project sync by pull anyway. Look again when Turso
  Database is stable.
- **S3 / object storage**: not a database, it stores files and can not
  search or filter. Useful next to the database: target for backups (CNPG
  writes its backups there), public dumps of the station list (BAK), maybe
  the blobs of favourite lists (FAV).
- **Distributed SQL** (CockroachDB, YugabyteDB, TiDB, MariaDB Galera): one
  logical database over several data centers. Sounds like mirrors, but it is
  one cluster that all locations depend on, with more latency and much more
  operation. The independent servers with pull are more robust against the
  loss of a data center, which is the goal of the maintainer.
- **Document and key value stores** (MongoDB, Redis, ..): no advantage, the
  data is relational and the API filters and sorts by many columns.
- **Everything in memory**: see MEM.

### Open decisions

- **Driver and abstraction**, see above.
- **Order**: PostgreSQL first or SQLite first? SQLite is the smaller step
  to prove the abstraction (no server for the tests), PostgreSQL is what the
  maintainer wants to run.
- **Migration of production** from MariaDB to PostgreSQL: tool (e.g.
  `pgloader`) or export and import by the software itself. The backup (BAK)
  does not contain history, votes, clicks and checks.

### Suggested split

1. Finish the abstraction: no use of `MysqlConnection` outside of
   `src/db/`, choose the backend by the scheme of `database-url`
   (`mysql://` or `postgres://`).
2. Database tests in `cargo test` that run against a real database (see
   CS-3, `testcontainers`), first for MariaDB. They are the acceptance test
   of the port.
3. PostgreSQL schema as one initial migration, then the implementation of
   the traits, read functions first (the API can be compared with the real
   data), then the write functions and the workers.
4. Run the tests and the scripts (`scripts/`) against both databases.
5. Packaging and docs: docker compose, example manifest of a CNPG cluster,
   README. Then the migration of production.

---

## MEM: Read only instances that hold everything in memory

**Dropped by the maintainer for now** (2026-11-21): that a complete
snapshot would be needed instead of the backup made the idea unattractive.
He prefers to extend the cache, see FILES. The text below is kept for the
case that the idea comes back.

A ram disk was called not possible by the maintainer because the server
runs in Kubernetes (k3s). Note: Kubernetes has volumes in memory
(`emptyDir` with `medium: Memory`), which should also work in k3s. Not
tested.

### Idea

A read only instance of the API loads all stations at start (the
maintainer thought of the backup) and answers every request from memory,
without an own database server. The maintainer also pointed out that SQLite
has an in memory database.

### Why it fits

- The data is small: about 53000 stations, the station list as json has a
  few 10 MB.
- Nearly all requests are reads. Read only instances can be started in any
  number and at any place, and keep answering when the database or the main
  server is down or under attack (same goal as the mirrors in GEO).
- No state: an instance can be thrown away and started again at any time.

### Two ways to build it

- **SQLite in memory** (proposal): the instance fills a SQLite database in
  memory at start and uses the same query code as a normal SQLite server
  (PG). Search, filter, sort and paging exist once, and the behaviour is
  the same by construction. One implementation serves three wishes: test
  at home, small use cases, read only instances.
  Notes: an in memory database belongs to one connection unless the shared
  cache mode is used, which locks more. A database file on a ram disk or
  local disk in WAL mode is nearly as fast and allows many readers. The
  text comparison of SQLite needs work, see PG.
- **Own data structures in Rust**: fastest, but every search and filter of
  the API must be written and tested a second time and must behave exactly
  like the database. Not recommended as long as SQLite is fast enough.

### What the backup does not contain

The backup (`StationExport`, 12 fields) is made for restoring stations. A
station of the API has 39 fields. Missing in the backup: `votes`,
`clickcount`, `clicktrend`, check results (`lastcheckok`, `codec`,
`bitrate`, `hls`, `url_resolved`, `ssl_error`, times), `changeuuid`,
`state` and `language` (see BAK-0). The lists of tags, languages, countries
and codecs can be calculated from the stations, history, checks and clicks
are not available at all.

So the source should be a complete snapshot, not the backup of today:

- the existing endpoint `/json/stations` of another server returns every
  station with all fields, or
- a new snapshot file that the cleanup worker writes next to the backup
  (could be put on S3 or a CDN, so that instances do not load the main
  server at start).

### Open

- **Source**: backup extended by the missing fields, own snapshot file, or
  `/json/stations` of a server?
- **How fresh?** Load again every n minutes, or load once and then follow
  with the existing pull of changes, checks and clicks. Check results and
  click counts change all the time.
- **Writes**: what does a read only instance do with a click
  (`/json/url/..`), a vote and a new station? Forward to a main server,
  collect and send in batches, or reject. Clicks are the important case,
  about 260000 per day, and apps call the same server for reading and
  clicking.
- **Endpoints that need history**: `/json/stations/changed`, `/json/checks`,
  `/json/clicks`. Not available on such an instance, so other servers can
  not pull from it.
- **Discovery**: how do clients find these instances, and do they know
  that they are read only (`/json/config`, DNS)?
- Depends on SQLite support (PG), if the first way is chosen.

---

## FILES: Pre generated files for big lists

**Basic design decided by the maintainer**, see "Decided". The points under
"Open" are not answered.

### Decided

- The files are written to a directory on the local disk. First idea of
  the maintainer for the default: a temp folder below `/var/radiobrowser`.
- Configurable: the directory, and whether files are generated at all
  (off must be possible).
- axum delivers the files by streaming them from disk, without loading
  them into memory.
- Optional, for who wants it: the ingress routes these paths to an own
  nginx that points to the same directory. The server does not depend on
  it.

### Idea

Instead of read only instances (MEM): generate complete answers for some
urls regularly as files (json, xml, ..) and put them somewhere, from where
they are delivered. The paths of the API stay the same, only that some
urls do not reach the API anymore but a file.

### How the cache works today

- rouille (`handle_cached_connection` in `src/api/mod.rs`) and axum
  (`src/api_axum/cache.rs`) build a key from path and parameters and store
  the finished answer in the cache (`cache-type`: none, builtin, redis,
  memcached; `cache-ttl`, default 600 seconds).
- Every request still passes the API process: parse parameters, ask the
  cache, copy the answer into memory, send it. The first request after the
  TTL pays the full price of the database query.
- `src/api/cache/redis.rs` opens a new connection to redis for every get
  and every set. Not measured, but an avoidable cost per request (a
  connection pool would fix it, independent of this package).
- Size: a station has about 1.2 KB of json, so `/json/stations` with all
  53000 stations is about 64 MB (gzip compresses to about 20%). With redis
  such an answer is copied from redis into the API process and then to the
  client, for every request.

### Assessment

No measurement was done, the following is reasoning. A measurement is the
first step, see below.

- **Big answers: clear gain.** A web server or CDN sends a file without
  touching the API, the database or redis, compressed once in advance
  (gzip, brotli) instead of for every request, with `ETag` /
  `Last-Modified` so that clients that ask again get a short "not
  modified". Nobody pays the price of the first request after the TTL.
  It would also solve the 502 of `/json/stations?limit=100000`, which is
  most likely a memory problem (measured, see API).
- **Small answers: hardly a gain.** For answers of a few KB the difference
  between redis and a file is some milliseconds at most. The gain there is
  only that the API does not have to run for them.
- **Robustness**: the files stay available when the API or the database
  is down, a part of what the read only instances (MEM) were meant for.
- It only works for a **finite set of urls**: lists without parameters.
  Everything with free parameters (search, `offset`, `limit`, `order`,
  `hidebroken`, names in the path) stays in the API with the cache.

Candidates, in every output format: `/json/stations`, `/json/countries`,
`/json/countrycodes`, `/json/languages`, `/json/tags`, `/json/codecs`,
`/json/states`, the top lists with their usual sizes
(`topclick`, `topvote`, `lastclick`, `lastchange`), maybe the stations per
country code (about 220 files per format).

### Decided later (2026-11-22)

- From files comes the **complete station list in two variants**: all
  stations, and only the working ones (`hidebroken=true`).
- **Formats are configurable, default only json.** Formats without files
  are streamed from the database like before.
- Written **regularly in advance**, the **interval is configurable**.
- The default limit of 1000 stays (asked by the maintainer, who set it
  because the answers got too long). Files make the complete list cheap for
  the server, not for the client: about 65 MB, compressed still some MB. A
  default that returns everything without being asked hits mobile apps.

### Done: complete station list from files

`src/api_axum/list_files.rs`, used by `src/api_axum/stations.rs`.

- **When does a request get the file?** `/json/stations` without
  parameters only returns 1000 stations, the complete list always has a
  parameter. So "file only without parameters" does not work. axum decides
  by the evaluated parameters (`is_complete_list`): `order` is missing or
  `name`, no `reverse`, `offset` 0, and the limit in effect is at least the
  number of stations in the file. Then the file is byte for byte what the
  database would answer. Everything else goes to the database like before.
- Options: `list-files-dir` (empty = off, the default),
  `list-files-interval` (default 10 minutes), `list-files-formats` (default
  `json`).
- A thread of the API process writes the files: at start, then every
  interval. It is the API process and not the cleanup worker, because a
  worker in an own pod does not share the disk.
- One pass through the database writes the file, its gzip variant and the
  hash for the `ETag` at once (`FileSink`), with the same `ListWriter` as
  the stream. The files get their final name when they are complete. The
  name contains the time, so an answer that is still running keeps its
  file. Files of the generation before the last one are removed, also files
  of an earlier run at start.
- If writing fails, the old file is used for up to 3 intervals, then the
  database answers again.
- Answer: `ETag`, `Last-Modified`, `Cache-Control: public, max-age=<time
  until the next file>`, `Vary: Accept-Encoding`, `Content-Length`. `304 Not
  Modified` for a known `ETag` (`If-None-Match`). The gzip file if the
  client accepts gzip.
- File answers are never stored in the cache (`DoNotCache`), the cache
  would not keep these headers.
- Metric `list_file_hits`.
- `static/docs.hbs`: how to get the complete list, `ETag` and gzip.

### Measured (2026-11-22)

56000 stations, debug build, same data as in the package API:

| Complete list as json (65 MB) | Duration | Memory (peak) |
|---|---|---|
| rouille, from the database | 3.2 s | 206 MB |
| axum, streamed from the database | 3.0 s | 48 MB |
| axum, from the file | 0.02 s | 44 MB |
| axum, from the gzip file (4 MB) | 0.002 s | 44 MB |
| axum, known `ETag` (304) | 0.001 s | |
| 16 at the same time, from the database | 5.6 s | 109 MB |
| 16 at the same time, from the file | 0.12 s | 55 MB |

- Writing one json variant (file, gzip, hash) takes about 7.5 seconds,
  one xml variant about 12 seconds, in a debug build. The memory of the
  process stays at about 43 MB.
- The gzip file of the test data is very small (4 MB) because the data is
  the same 4000 stations 14 times. Real data compressed to about 20% in an
  earlier test, so expect about 13 MB.
- The files are the same as the answer of rouille, both variants.

### Tests

`scripts/axum-stations-test.sh`, phase "list files" (34 of the 107 checks):
complete list as json and xml in both variants and by POST is the same as
rouille and counted as file hit. Limit that cuts, other order, reverse,
offset and a format without files go to the database. Headers, 304, gzip
(smaller, unpacked the same, same `ETag`), not taken from the cache. After
a change in the database the next file has a new `ETag` and the new
content. Old files and unfinished files are removed. Unit tests in
`list_files.rs`.

### Still open

- **Not routed, off by default.** Set `list-files-dir` and route
  `/{format}/stations` to axum in the helm chart (see API).
- **Every API pod writes its own files.** Pods can differ for one
  interval, and every pod does the database query for every file every
  interval (two per format). Fine for some pods, with many pods a shared
  directory would be better.
- **What do apps really ask?** The file is only used for the default order.
  If apps ask the complete list with `order=votes` or similar, they do not
  benefit. Check with the metrics which parameters come with high limits
  (see MET-0 for the label `url`).
- `If-Modified-Since` is not evaluated, only `If-None-Match`.
- Range requests (to continue an aborted download) are not supported.
- The new options are not in `/json/config`.
- Other lists as files: stations per country code, top lists.
- nginx or the ingress directly on the directory: possible, the names are
  `stations-all-<time>.<format>` and `stations-working-<time>.<format>`
  plus `.gz`. The time in the name and the decision by parameters would
  have to be handled there. With Kubernetes nginx must be a second
  container in the pod of the API with a shared `emptyDir`.
- Not tested: a full disk, a directory that can not be written, a database
  that is down while files exist.

---

## AXUM: Port all endpoints of rouille to axum

### Decided

- All endpoints of rouille are implemented in axum. rouille will be removed
  afterwards (NOROUILLE).
- **`multipart/form-data` is not implemented in axum.** The maintainer saw
  in the metrics in Grafana that it is never used in practice. It
  disappears with rouille.
- **The old form `/v2/<format>/url/<uuid>` is not ported.** According to
  the maintainer it is not used in practice anymore. It disappears with
  rouille too.

### Done (2026-11-22): every endpoint answers from axum

Three kinds of endpoints exist in axum now:

- **Own implementation, small answers** (written by the maintainer
  before): `metrics`, `vote`, `config`, `stats`, `countries`,
  `countrycodes`, `languages`, `codecs`, `tags`, `states`.
- **Own implementation, streamed** (`src/api_axum/stations.rs`): every
  list of stations. `/stations`, `/stations/search`, `byuuid`, `byurl`,
  `byserveruuid`, all `by..` with a search term in the path, `topvote`,
  `topclick`, `lastclick`, `lastchange`, `broken` (with and without the
  number of rows in the path). All formats, GET and POST.
- **Everything else through the function of rouille**
  (`src/api_axum/other.rs`): `health`, `ping`, the docs page and the static
  files, `checks`, `clicks`, `checksteps`, `stations/changed`, `url`, `add`,
  `servers`, `streamingservers`. axum collects the parameters and calls
  `do_api_calls` of `src/api/mod.rs`, the same function that rouille
  calls. So the logic exists once and the answers are the same. The answer
  is built in memory like in rouille.

How it is built:

- Database (`src/db/db_mysql/mod.rs`): every query for a list of stations
  exists once as `sink_stations_..`, which hands the rows to a callback.
  The old functions `get_stations_..` collect them, the new
  `stream_stations(StationQuery, callback)` passes them on. `StationQuery`
  (`src/db/db.rs`) describes the list, so the web server does not know SQL.
- Parameters: `AllParameters::from_request_parameters`
  (`src/api/all_params.rs`) is used by both servers. The station lists of
  axum use `LooseValue` (`src/api_axum/paramtype.rs`).
- Before every endpoint (`other.rs`): ip blacklist with status 403,
  `OPTIONS` with 204 and the same headers as rouille. A known path with
  another method than GET or POST answers 404 like rouille.
- The address of the client is determined like in rouille (text of
  `X-Forwarded-For`, otherwise the address of the connection) in one
  function, `client_ip`. V-0 replaces this one function.
- Not ported as decided: `multipart/form-data` (status 415) and
  `/v2/<format>/url/<uuid>` (status 404).

### Tests

`scripts/axum-stations-test.sh` sends the same request to rouille and axum
and compares status, body and the headers content type, content
disposition, cache control, expires and pragma. 547 checks, all pass:

- all stations: 58 requests (formats, orders, POST, invalid values)
- other station lists: about 250 requests (every `by..` with 14 search
  terms, top lists, `byuuid`, `byurl`, search with every parameter, wrong
  boolean values, unknown lists)
- all other endpoints: about 60 requests (`health`, docs page, static
  files, `checks`, `clicks`, `checksteps`, `changed`, `streamingservers` in
  json, xml and csv, `url` in every format, `add`, unknown paths, other
  methods, `OPTIONS`, blacklist)
- endpoints that were in axum before: 80 requests, status and body
- cache and list files as before
- 20 paths with a slash at the end, `/json/servers`, 7 votes with
  different addresses in `X-Forwarded-For` on both servers

### Found by the comparison

- **The endpoints that were in axum before send other content types than
  rouille**: `application/json; charset=utf-8` instead of
  `application/json`, `text/xml; charset=utf-8` instead of `text/xml`,
  `text/csv; charset=utf-8` instead of `text/plain; charset=utf-8`. And
  `vote` has no `Cache-Control: no-cache, no-store, must-revalidate`,
  `Expires` and `Pragma` like in rouille. Status and body are the same. Not
  changed, these endpoints may be in use already. Decide which content
  types are wanted, the new endpoints follow rouille for now.
- An empty list as csv is an answer without bytes (was 500 at first).
- `broken` is in random order, only the number of stations can be
  compared.
- Lists ordered by `stationcount` are not stable if counts are equal, two
  requests can differ. Not a difference between the servers.
- `has_geo_info`, `has_extended_info` and `is_https` with a value that is
  not `true` or `false` answer status 500 on **every** endpoint of rouille,
  not only on search. axum does the same for the endpoints that were ported
  now. A 400 would be more correct, kept for the comparison.

### Done: changes, checks and clicks as streams (2026-11-22)

`src/api_axum/rows.rs`. The lists that other servers pull
(`/{format}/stations/changed`, `/{format}/checks`, `/{format}/clicks`,
each also with the uuid of a station in the path, GET and POST, json, xml
and csv) are sent as streams like the lists of stations.

- Database: `stream_changes`, `stream_checks`, `stream_clicks` hand every
  row to a callback. The old `get_..` functions collect through them, so
  the SQL exists once (pull and the paths with a slash at the end still
  use `get_..`).
- Output: the part for one entry was taken out of the list functions in
  `src/api/data/` (`xml_write_change`, `xml_write_check`,
  `xml_write_click`). The list functions call it, `RowWriter` calls it, so
  the output is the same by construction.
- `stream_response` in `stations.rs` is the stream of the station lists
  made general (limit of parallel streams, own thread, the first piece
  decides about the status). `read_parameters` in `other.rs` collects the
  parameters of a request for both.
- `checks` without a uuid reads the last check of every source, with a
  uuid all checks of the station, as before.

Measured with 30000 rows per table, debug build, peak memory of the
process (idle about 32 MB):

| Request | Size | Before | After |
|---|---|---|---|
| checks of a station, json, 10000 rows | 7.3 MB | 54 MB | 35 MB |
| changes of a station, json, 10000 rows | 6.1 MB | 69 MB | 40 MB |
| checks, xml, 30000 rows | 19.5 MB | 122 MB | 44 MB |
| all changes, json, 30000 rows | 18.2 MB | 140 MB | 48 MB |
| 4 times checks with 30000 rows at the same time | | 343 MB | 65 MB |

The requests of one column were made one after the other in the same
process. The duration is the same or a bit shorter.

Tests: `scripts/axum-stations-test.sh` got rows for these lists (70
checks of two sources, 65 clicks, changes that are old enough to be
offered) and 71 more requests: `last..uuid`, `seconds`, `limit`, a
station in the path, unknown uuids, empty lists in every format, POST as
form and json, unknown formats. All are the same as the reference with
rouille, 618 checks in total. Unit tests compare `RowWriter` with the
list functions.

Found by the test: a POST with a content type that is neither form nor
json (`text/plain`) is answered with 415 on every endpoint. rouille
ignored the body and answered 200. Kept, 415 is what the standard says.

### Fixed after the comparison (2026-11-22)

- **`vote` of axum did read the address of the client from the header
  `Forwarded`**, everything else from `X-Forwarded-For`. An ingress that
  only sets `X-Forwarded-For` makes every voter the same address: after
  the first vote for a station everybody else is rejected for 24 hours.
  Not verified which headers the production ingress sets. `vote` and the
  access log of axum use `client_ip` now, like every other endpoint and
  like rouille. Tested: votes with different `X-Forwarded-For` count on
  both servers, and an address that voted on one server is rejected on the
  other. This is not V-0 (trusted proxies, /64 for IPv6).
- **Paths with a slash at the end** are an empty search term or id in
  rouille: `/json/tags/` lists all tags, `/json/stations/byname/` all
  stations, `/json/stations/topvote/` no station. axum answered 404 for
  11 of 20 tested paths. Such paths go to the function of rouille now
  (`do_api_calls`, routes `/{format}/{command}/` and
  `/{format}/{command}/{p1}/`), for every endpoint. So they are built in
  memory and not streamed, like in rouille.
- `/json/servers` (DNS lookup) is part of the comparison and the same.

### Still open

- **Nothing is routed.** Route endpoint by endpoint to axum in the helm
  chart and watch the metrics, or all at once. `api_calls` and `timer`
  have the label `server` (`rouille` / `axum`) for that, see MET.
- (done 2026-11-22) **Streaming for `changed`, `checks` and `clicks`**,
  see "Done: changes, checks and clicks as streams".
- (done) `do_api_calls` and its helpers are in `src/api/calls.rs`, apart
  from the rouille server, see NOROUILLE.
- **Which paths does the ingress route to axum today?** Not known here
  (asked in V-0 too). `vote` of axum was changed, see "Fixed after the
  comparison".

---

## NOROUILLE: Remove rouille, axum becomes the main endpoint

**Done (2026-11-22).** The sections "Decided", "Steps" and "Before" below
are the plan as it was, "Done: rouille is removed" is what happened.

### Found in production (2026-12-12): the lists of categories refuse text values

Reported by the maintainer: since the upgrade of de1 (0.8.1,
2026-12-11) RadioDroid can not load its lists of tags, countries and
languages anymore, the rest of the app works.

**Cause.** RadioDroid 0.86 sends the parameters of every list as a json
body with text values, `{"hidebroken":"true"}`
(`FragmentBase.java`, `Utils.downloadFeed`). rouille read every value
as text and parsed it afterwards, a value that it could not read
counted as not sent (`get_bool`, `get_number`). The handlers of the six
lists of categories (`tags`, `countries`, `countrycodes`, `languages`,
`states`, `codecs`) are the first ones that were written for axum and
still had strictly typed parameters (`hidebroken: Option<bool>`,
`limit: Option<u64>`). The lists of stations use `LooseValue` and were
not affected.

**Measured on de1 and fi1 (0.8.1, public API):** `POST /json/tags`,
`/json/countrycodes` and `/json/languages` with the body of the app
answer `400 Failed to deserialize the JSON body into the target type:
hidebroken: invalid type: string "true", expected a boolean`. The app
then tries every server, gets 400 from all and shows nothing. The same
body to `/json/stations/topvote/3` answers 200. In the same six lists
also: `?hidebroken=1`, `?hidebroken=abc`, `?reverse=`, `?limit=abc`,
`?limit=-1` and json `{"limit":"1"}` answer 400 (rouille: the
default), and a POST without body and without `Content-Type` answers
415 (rouille: the query string counts).

**Why the tests did not find it.** `scripts/axum-stations-test.sh`
compared the lists of categories only by GET and by POST with a form
body and real numbers, never with a json body and never with text
values. No test sent what a real client sends.

**Fix (branch `catparam`, commit `1e2aeee`, from the tag `0.8.1`, not
merged).** Decided by the maintainer on 2026-12-12: an own hotfix
before V, he releases it as 0.8.2, V becomes 0.8.3.

- One struct `ListParameters` for the six lists
  (`src/api_axum/paramtype.rs`), every field is a `LooseValue`. A
  value that can not be read counts as not sent, the body counts
  before the query string, the limit is still cut at `api-max-limit`.
- The POST handlers take the body as `Option<JsonOrForm<..>>`: without
  `Content-Type` the query string counts.
- Unchanged, because decided (ROLLOUT B1): another content type is
  answered with 415, a json body that is no json with 400.
- `static/docs.hbs` needs no change, it names no types of parameters.
- Nothing is changed in RadioDroid: an app on a phone does not follow
  a change of the API.

**Tests.**

- `cargo test`: 87 passed (80 in 0.8.1, 7 new in `paramtype.rs`).
- `scripts/client-requests-test.sh` (new): the requests of RadioDroid
  0.86 as it sends them (the three lists, the lists of stations of its
  tabs, the search lists, `byuuid` with `uuids`), and for the six
  lists in json, xml and csv every form of the parameters compared
  with the answer of the GET request. 188 checks: all pass with the
  fix, 118 fail with the binary of 0.8.1.
- Merge into `master` tried without changing anything
  (`git merge-tree`): one conflict, in `CHANGELOG.md` (both write
  under "Unreleased"). The merged state was not built.

**State (2026-12-12, later):** the maintainer set the version 0.8.2
on `catparam` (commit `9914586`, with updates of dependencies in
`Cargo.lock`), the section 0.8.2 of `CHANGELOG.md` is the commit
`dd6f00e` on top of it. `catparam` is merged into `master` (merge
commit `a9a3dc7`, asked by the maintainer): in `CHANGELOG.md` the
entries of V stay under "Unreleased", the hotfix is the section 0.8.2.
Tested after it, with the new `Cargo.lock`:

- `dd6f00e` (what gets the tag): `cargo test` 87 passed,
  `scripts/client-requests-test.sh` 188 checks passed, the binary says
  0.8.2.
- `master` with the merge: `cargo test` 94 passed, the script 188
  checks passed.

**Released and on fi1 (2026-12-12).** The maintainer set the tag 0.8.2
on `dd6f00e` and upgraded fi1. Checked from outside at 08:31 UTC,
public API:

- fi1 says 0.8.2 (`/json/stats`; the first answer still said 0.8.1,
  it came from the cache, with another query string it is 0.8.2). No
  `vote_window_seconds` in `/json/config` and `topvote` unchanged
  (57,008 votes at the top): V is not in it, as wanted.
- The requests of RadioDroid 0.86 (POST, json body with text values)
  to `tags`, `countrycodes` and `languages`, with `hidebroken` `true`
  and `false`: 200, and the same body as the GET request (1,000, 234
  and 618 rows). The lists of stations of the app: 200 as before.
- `?hidebroken=1&limit=abc`, POST without content type, json
  `{"limit":"1"}`, form body, `countries`, `states`, `codecs`, xml and
  csv: 200. Another content type still 415, broken json still 400.
- The worker of fi1 goes on: newest check 08:28:50, newest change
  08:25:21, newest click 08:30:53.
- de1 (0.8.1) still answers the three lists of the app with 400.

**de1 is upgraded too (2026-12-12).** Checked from outside from 08:33
to 08:36 UTC, the same way as fi1:

- de1 says 0.8.2 in 12 of 12 requests past the cache. No
  `vote_window_seconds`, `topvote` unchanged (833,900 at the top).
- The requests of RadioDroid to `tags`, `countrycodes` and
  `languages`: 200 and the same lists as the GET request (1,000, 234
  and 621 rows). The other forms as on fi1, 415 and 400 unchanged.
- The worker goes on: newest check 08:32:13, newest change 08:32:12,
  newest click 08:35:35.
- Two things of the check itself, not of the server: a GET answer
  from the cache (up to 10 minutes old) differs from a fresh POST
  answer in single counts, compare with a query string that is not
  cached. And after about 50 requests in one minute some answers came
  back empty for a few seconds, most likely the rate limit of Traefik
  (the status was not recorded). Slow requests were all answered.

With this the error is gone for the users, de1 is the only server in
the DNS pool. **Confirmed by the maintainer (2026-12-12): tried in
RadioDroid on a phone, everything works again.** Left to see:
`api_calls_by_client` (point 3 below). The three commits
in `helm-charts` (the vote options, the comments, `Chart.yaml` 0.8.2)
were not pushed when fi1 was checked (seen in the local repository).

**For the release (maintainer):**

1. Done. The tag for the hotfix alone: `git tag 0.8.2 dd6f00e`, then push
   `master` and the tag. **A tag on `master` would release V too**
   (the migration `20261211_220004_Reset_Station_Votes` sets `Votes`
   of all stations to 0, no way back). Try it on fi1 first.
2. Done: `catparam` is merged into `master`.
3. To see it in production: `api_calls_by_client` with
   `client="radiodroid2"` (METUA). Its share of `status="4xx"` must go
   down after the upgrade of a server.
4. Helm chart: the image tag is the `appVersion` of the chart (the
   values of de1 and fi1 set no `image.tag`). So `version` and
   `appVersion` in `Chart.yaml` become 0.8.2 once the image exists,
   or the upgrade gets `--set image.tag=0.8.2`. Nothing else changes:
   0.8.2 has no migration, and it ignores the options for votes and
   proxies that the chart writes already. Way back: the tag 0.8.1.
   (Corrected on 2026-12-12, the first text said that the chart needs
   no change.)

**Proposal (2026-12-12):** keep `scripts/client-requests-test.sh` as
the place for the requests of real clients. When the comparison with
rouille is taken out of `scripts/axum-stations-test.sh` (decided, see
V, "State"), move the checks that stay there into it. More clients
can be added from the list of User-Agents of METUA.

### Done: rouille is removed

Decided by the maintainer: the routing is his business and is ignored
here, axum goes to the main port and the extra port is removed, content
types as the standards say, `threads` stays if axum has something like it.

- `src/api/rouille_server.rs` and the dependencies `rouille` and
  `threadpool` are gone. The warning of cargo about `buf_redux` and
  `multipart` is gone with them.
- **axum listens on `listen-port`.** The second port (`listen-port` + 1)
  does not exist anymore. Whoever routed single paths to the second port
  must remove that.
- **`threads` is the number of worker threads of the web server**
  (`worker_threads` of the tokio runtime). It has a meaning for axum: the
  endpoints talk to the database with a synchronous driver, so a request
  keeps its thread while the database works, and the number of threads is
  the number of requests that are answered at the same time. The streamed
  station lists do their database work on other threads, limited by
  `api-max-parallel-streams`. **The default is 1**, as it was for rouille.
  Production must set it (the example config says 40).
- **Content types** (`headers_for_format` in `src/api_axum/stations.rs`,
  used by all endpoints):

  | Format | Content type | Before (rouille / old axum endpoints) |
  |---|---|---|
  | json, soundtouch | `application/json` | the same / with `; charset=utf-8` |
  | xml | `text/xml; charset=utf-8` | `text/xml` / the same |
  | csv | `text/csv; charset=utf-8` | `text/plain; charset=utf-8` / the same |
  | ttl | `text/turtle; charset=utf-8` | `text/turtle` |
  | xspf | `application/xspf+xml` | the same |
  | m3u | `audio/mpegurl` | the same |
  | pls | `audio/x-scpls` | the same |
  | docs page | `text/html; charset=utf-8` | `text/html` |
  | health, ping, errors | `text/plain; charset=utf-8` | the same |

  Why: json has no charset parameter (RFC 8259, it is always UTF-8). Text
  types name their charset, because without it a client may assume
  another one. csv has its own registered type (RFC 4180). xspf and turtle
  are registered types. m3u and pls have no registered type, these are the
  ones in common use and were not changed.
- **`vote` forbids caching** with the same headers as the other endpoints
  that change data (`Cache-Control: no-cache, no-store, must-revalidate`,
  `Expires`, `Pragma`). The old axum endpoint did not send them.
- Not supported anymore, as decided in AXUM: `multipart/form-data` (status
  415) and `/v2/<format>/url/<uuid>` (status 404). Both are in the
  CHANGELOG under "Removed".
- The label `server` of the metrics and its dashboard panel are removed
  again, there is one server.
- The cache only knows `cache2:` keys now, old entries of rouille expire.
- Dead code that only rouille used is removed (`AllParameters::to_string`).

### Tests

- `scripts/axum-stations-test.sh` was rebuilt: it starts a reference
  binary of the last version with rouille (commit `35d2592`) next to the
  current one with the same database and compares status, body and
  headers of 547 requests. Content types are checked against the table
  above instead of against the reference. All pass. How to build the
  reference: see "How to build and test". **It only works as long as the
  database has no newer migrations than the reference knows**, so the
  comparison is a tool for the time after the switch, not for ever. The
  phases for the cache and the list files do not need the reference.
- `scripts/sync-test-two-servers.sh` (pull between two servers runs
  through axum now), `scripts/language-length-test.sh`,
  `scripts/smoke-test-change-source.sh`, unit tests.

### Still open

- **The default of `threads` is 1.** With one thread a slow database
  query blocks every other request. A higher default (e.g. the number of
  cores, as tokio does it by itself) would be safer for somebody who
  starts the software without a config. Not changed, it is behaviour that
  operators may rely on.
- `/json/config` still calls the value `api_threads`.
- README, `debian/`, `ansible/` and the docker files were searched for the
  second port: nothing found. The helm chart is not in this repository.
- The comparison with rouille ends when the first new migration comes.
  Then the script needs another source of truth for the answers, e.g.
  stored answers with the changing values (times, uuids) masked.
- `src/api/calls.rs` builds its answers in memory. That is fine for what
  is left there (`url`, `add`, `servers`, `checksteps`, the docs page and
  files). The big lists are streamed.

### Decided

When all endpoints are in axum, rouille is deleted and axum listens on the
main port.

### Steps

- axum listens on `listen-port` instead of `listen-port + 1`. During a
  transition both ports can answer, so the helm chart can be changed
  without a downtime. Decide whether the second port stays for one release.
- Remove `src/api/rouille_server.rs`, its two lines in `src/api/mod.rs`
  (`mod rouille_server;`, `pub use rouille_server::start;`) and the two
  calls of `api::start` in `src/main.rs`. Since the preparation (see
  below) everything that needs the crate is in that one file.
  `src/api/calls.rs`, `parameters.rs`, `all_params.rs`, `api_response.rs`,
  the data structs in `src/api/data/` and the cache backends in
  `src/api/cache/` are used by axum and stay.
- Add to the CHANGELOG that `multipart/form-data` and `/v2/<format>/url/<uuid>`
  are not supported anymore, and remove `/v2/` from `static/docs.hbs` if it
  is mentioned there.
- Remove the dependency `rouille`. The warning of cargo about `buf_redux`
  and `multipart` ("will be rejected by a future version of Rust") comes
  from it and disappears.
- Option `threads` only sets the threads of rouille. Decide what it means
  for axum (threads of the tokio runtime) or remove it. The memory per
  thread measured for rouille (API) does not apply to axum.
- The cache of rouille and the one of axum use different keys and formats.
  After the switch only `cache2:` keys are written, the old ones expire.
- Helm chart: remove the routing of single urls to axum. Done on
  2026-12-11, commit `d683d40` in `helm-charts`.
- Docs, README, `etc/config-example.toml`, CHANGELOG.

### Before

- All endpoints ported and compared (AXUM).
- Run both in production for a while with the same requests routed to
  axum, watch the metrics (`api_calls` by status code) for differences.
- Decide the content types (see AXUM, "Found by the comparison").
- (done 2026-11-22) Move `do_api_calls`, its helpers, `AllParameters` and
  `RequestParameters` out of the rouille module, they are used by axum.

### Done: preparation, rouille is in one file

Pure moving, no change of behaviour.

- `src/api/calls.rs`: `do_api_calls` and its helpers (`dns_resolve`,
  `encode_..`, `get_status`, `send_file`). No web server in it.
- `src/api/rouille_server.rs`: the server (`start`, `handle_connection`,
  `handle_cached_connection`, CORS, access log) and reading the parameters
  from a request of rouille, also `multipart/form-data`.
- `src/api/parameters.rs`: `RequestParameters` only holds the collected
  values (`from_values`), it does not know rouille anymore.
- `src/api/mod.rs`: only the modules and three re-exports.
- Removed as dead code: `str_to_arr` in `mod.rs` (a copy is used in
  `all_params.rs`) and `api_error.rs`.

Tested: `scripts/axum-stations-test.sh` (547 checks, every request to
rouille and axum), `scripts/sync-test-two-servers.sh`,
`scripts/language-length-test.sh`, and requests to rouille with
`multipart/form-data`, a json body, a form body, `OPTIONS` and an unknown
content type recorded before and after: the same.

---

## STREAMLIMIT: Time limits for list streams

Under "Decided" is only what the maintainer said himself. Everything
else is a proposal. All numbers are guesses.

### Problem

- A list of stations is sent as a stream. Every stream keeps a
  database connection, a thread and one of the places
  (`api-max-parallel-streams`, default 16) until the client has
  received everything.
- Further requests wait. They are not refused and have no time limit.
- So the speed of the clients decides how long a place is taken. 16
  slow downloads, by chance or on purpose, and no list is answered
  anymore.
- The lists that other servers pull (changes, checks, clicks) use the
  same places. If they are all taken, the sync between the servers
  stops too.
- Whether it happens depends on the proxy in front today: Nginx takes
  the whole answer first and frees the place, Traefik passes it
  through (ROLLOUT B5). The server should not depend on that.

### Decided

- **A package for a time limit in the server itself,** as a small
  package. Decided on 2026-12-07.

### What exists

- `src/api_axum/stations.rs`:
  - `stream_response`: takes a place with
    `stream_limit.acquire_owned().await` (waits without limit), starts
    a thread with `spawn_blocking` that reads from the database and
    writes pieces into a channel.
  - `ChunkWriter::send`: `tx.blocking_send(...)`. It blocks as long as
    the client does not take the pieces. An error means "client is
    gone".
  - `CHUNK_SIZE` 32 KB, `CHANNEL_SIZE` 4 pieces.
  - If the stream ends with an error, the answer ends early, so the
    client can see that it is not complete.
- `src/api_axum/rows.rs`: the lists for other servers use the same
  `stream_response` and so the same places.
- `src/api_axum/list_files.rs`: the complete station list from files.
  It has a length and takes no place.
- `src/api_axum/appstate.rs`: `stream_limit`, one semaphore.
- `Cargo.toml`: tokio with `macros`, `rt-multi-thread`, `sync`. The
  feature `time` is not switched on.
- No metric shows how many streams run or wait.

### Proposed details (suggested, confirm when implementing)

**Three limits**

1. **Time per piece.** If the client does not take a piece within
   `api-stream-piece-timeout` (default 30 seconds), the stream ends and
   the place is free. This catches clients that stand still.
2. **Time for the whole answer.** A stream ends after
   `api-stream-max-seconds` (default 600, 0 switches it off). This
   catches clients that are slow but steady: with 20 KB per second a
   piece is taken every two seconds, so limit 1 never fires, but a big
   list keeps the place for a long time.
3. **Time to wait for a place.** If no place is free within
   `api-stream-wait-seconds` (default 20), the client gets status 503
   with `Retry-After`. Today it waits until its own timeout, and the
   waiting requests pile up.

**Own places for the other servers**

- The lists of `rows.rs` get their own limit,
  `api-max-parallel-pull-streams` (default 4). Then the load of the
  clients can not stop the sync, and the other way round.
- The same three time limits apply.

**How to build limit 1 and 2**

- `ChunkWriter::send` sends with a time limit instead of
  `blocking_send`. One way: `Sender::send_timeout` of tokio (needs the
  feature `time`), called from the thread over the handle of the
  runtime. Another way: `try_send` in a loop with a short sleep. To
  decide when building.
- The writer knows the start time of the stream and checks limit 2
  before every piece.
- The error is a kind of its own (not "client is gone"), so that the
  log and the metric can tell the cases apart.
- Between the server and the client are buffers (4 pieces in the
  channel, the web server, the system, the proxy). So a limit fires
  later than the client stopped. That is fine.

**What the client sees**

- The connection ends before the end of the answer. A client that
  speaks HTTP/1.1 sees an error, because the last piece is missing.
- To check (ROLLOUT B3): an HTTP/1.0 client can not tell a cut answer
  from a complete one. JSON and XML are broken then, which is noticed.
  A cut CSV looks complete.

**Metrics**

- `api_streams_active{kind}` and `api_streams_waiting{kind}` (gauges,
  `kind` is `list` or `pull`).
- `api_streams_ended{kind,reason}` with the reasons `done`,
  `client_gone`, `piece_timeout`, `time_limit`, `error`.
- `api_streams_refused{kind}`: requests that got 503 because no place
  was free.
- With these it can be seen in production whether 16 places are
  enough (ROLLOUT B5), which is not known today.

**Defaults**

- All limits are on by default. Reason: without them one slow client
  can keep a place for hours.
- The defaults should be so wide that an honest client on a slow
  mobile connection still gets a list of a big country. Check with the
  size of the biggest list that is streamed.

### STREAMLIMIT-0: Test first

- The test of ROLLOUT B5 (16 slow downloads, then a small list)
  against the server without a proxy. It should hang today. Keep the
  numbers.
- An automated test: a client that reads the first piece and then
  nothing. After the limit the place must be free.

### STREAMLIMIT-1: Time per piece and time for the whole answer

Limits 1 and 2 in `ChunkWriter`, the config options, tests.

### STREAMLIMIT-2: Time to wait for a place

Limit 3 in `stream_response`: status 503 and `Retry-After`. Test with
more requests than places.

### STREAMLIMIT-3: Own places for the other servers

Second semaphore for `rows.rs`, config option, test that a full list
side does not block a pull.

### STREAMLIMIT-4: Metrics

The gauges and counters, panels in
`deployment/grafana-dashboard.json`.

### STREAMLIMIT-5: Docs

`CHANGELOG.md`, `etc/config-example.toml`, a sentence in the docs for
clients: big lists should be asked for with `limit` and `offset`, and
a 503 means "try again later".

### Open decisions

- Into 0.8.0, or 0.8.1 before phase 3? Until then the proxy has to
  protect the server (ROLLOUT B5).
- The defaults: 30 seconds per piece, 600 seconds in total, 20 seconds
  to wait, 4 places for pulls.
- Limit 2 as a total time, or as a lowest speed (bytes per second
  after the first seconds)? A lowest speed is fairer for big lists but
  harder to explain.
- Shall `api-max-parallel-streams` stay 16?

### Not part of it

- Writing the answer into a file first and sending it from there, so
  that the database is free at once. That would solve it at the root
  but is a bigger change. The proxy does this today if it is Nginx.
- Limits per address of the client.
- Changing the size of the pieces.

---

## DISKCACHE: Big answers of any endpoint in files

**Idea of the maintainer, assessed, not decided.**

### Idea

In addition to the lists that are written in advance (FILES): every answer
above a size (the maintainer named 10 MB) is written to a file when it is
asked, and the next equal request is answered from that file.

### Is it possible?

Yes, and most parts exist:

- The cache layer of axum (`src/api_axum/cache.rs`) already passes every
  answer on piece by piece and collects a copy up to `cache-max-size`.
  Instead of throwing the copy away when the answer gets too big, it can
  continue into a file. At the end the file is registered under the cache
  key.
- Answering from a file with `ETag`, gzip and `304` exists in
  `src/api_axum/list_files.rs` (`serve`).

### Is it wanted? Assessment

For:

- Big answers that are not the complete list in default order would be
  cached too: the complete list with another `order`, all stations of a big
  country, searches with a high limit. Today each of them is a database
  query of seconds every time.
- No list of urls to maintain, it adapts to what clients ask.

Against:

- **The number of different big requests has no limit.** Every value of
  `offset`, `limit`, `order` and every search term is an own file of up to
  65 MB. Without a limit for the total size the disk runs full, and a
  single client can cause that on purpose. Needs a maximum total size and a
  rule what is removed first, plus the expiry by time.
- **The first request still pays everything**, and writing the file costs
  on top. If most big requests are asked only once per interval, the files
  are written for nothing.
- It is not known whether big answers repeat. The complete list in default
  order is covered by FILES. For the rest the metrics must show it.
- The sync requests of other servers (`changed`, `checks`, `clicks` with
  the last known uuid) are different every time and never hit.
- Each pod has its own files, like FILES.
- Between `cache-max-size` (1 MB, redis) and 10 MB nothing would be
  cached. Simpler: everything above `cache-max-size` goes to disk.

### Proposal, if it is done

- Measure first which big requests repeat (needs the size of the answer
  and the parameters in the metrics or the access log, see MET).
- Write a file only for a request that was seen a second time within the
  interval, so single requests cost nothing extra. The counter of seen keys
  is small and in memory.
- Options: on or off, maximum total size of the directory, time to live.
  When the maximum is reached, remove the files that were not read for the
  longest time.
- Never for answers that depend on the client or change data, and not for
  the sync endpoints.
- Keep FILES as it is: lists written in advance cost no first request and
  are still there when the database is down. DISKCACHE is an addition for
  what can not be known in advance.

---

## SCHEME: http and https as features of a station

**In discussion, not finished.** Ask the maintainer before implementing.
The open point "How to find the other variant" blocks everything else.

### Idea of the maintainer

A stream server offers http, https or both. Today a station has one url and
nobody knows whether the other variant exists.

- http and https are two features of a station. A station can have both or
  only one of them.
- https is for web interfaces, which want everything on https (browsers
  block http streams on https pages as mixed content).
- http is for old devices that can not do current TLS. The maintainer
  thinks there are not many of them left.
- The check should test both variants in the future.
- The API should show which features a station has.

### Decided

- If a station has an http url in the database and https works too, the
  url in the database is changed to https.

### What exists

- Search parameter `is_https` filters by the resolved stream url
  (`UrlCache LIKE 'https://%'` in `src/db/db_mysql/mod.rs`), so it already
  describes one of the two features, for the variant that is in the database.
- Field `ssl_error` of station and check.
- The check tests exactly one url per station (`dbcheck_internal` in
  `src/check/check.rs`, library `av-stream-info-rust`).
- Automatic changes go through `src/rules/mod.rs` with a source value per
  trigger (see CS). A change of the url by this package needs an own value,
  e.g. `https-upgrade`.

### Open: How to find the other variant

Not solved, the maintainer agreed that it is a problem.

Swapping only the scheme (`http://host/x` -> `https://host/x`) works for
default ports. Many stream servers run http on an own port (Icecast on
8000) and TLS on a different one, or not at all. `https://host:8000/x`
normally does not answer, and `https://host/x` can be a web page or a
different stream. Nothing tells the server which port the other variant
uses.

Ideas, none decided:

- test only the pure scheme swap and accept that stations with own ports
  mostly keep one feature
- additionally try the default port of the other scheme
- let the owner tell it by a stream header, like the other owner headers

### Open: Form in the API

Depends on the point above.

- Two flags (e.g. `http`, `https`): enough only if the other url can be
  derived by a fixed rule that every client knows.
- Two url fields (e.g. `url_http`, `url_https`, empty if not available):
  needed as soon as ports can differ. Clients do not have to guess.
- Both.

### Open: When are two variants the same stream

"https answers" is not enough. Proposal: same codec and bitrate, and the
same `icy-name` if there is one. The whole chain must be https: a https
playlist that points to a http stream, or a redirect from https to http,
does not count as https.

### Open: Smaller points

- **How often**: the second variant with every daily check, or with an own
  configurable interval (proposal: 7 days, only for working stations). Not
  answered.
- **Flapping**: change the url only after https worked for a configurable
  time. What happens if https breaks later (expired certificate) and http
  still works: change back automatically, or only set `ssl_error`? For the
  way back the http variant must stay stored.
- **Duplicates**: some stations exist twice today, once with http and once
  with https. `/json/add` rejects a url that already exists. Proposal: do
  not change the url in that case, only report it. Merging touches the
  deletion of stations, which the maintainer does himself.
- **Precedence**: proposal to never change the url of stations whose owner
  sets stream headers, or that have an entry in the static list.
- **Both directions**: to know that a https station also has http, the http
  variant must be tested for every https station too.

### Suggested split, once the open points are answered

1. Measure and show: test the other variant, store the result, export the
   features, add metrics. `url` stays untouched. Gives real numbers.
2. Change `url` to https after a stable period, as a regular change with an
   own source value.

---

## BAK: Import of backups by CLI

### Goal (decided)

The current backups must be importable, simply by CLI. Purpose:

- set up a server with data independent from the main server, without a
  live connection
- get the live server running again after a total loss

### What exists

- Export: `src/backup/mod.rs`, `export_stations_to_json`. Automatic backups
  by the cleanup loop (`backup-dir`, `backup-max-age`, `backup-keep-count`)
  and manual by `cli backup --dir <dir>`. Public copies are at
  backups.radio-browser.info (daily).
- Format: gzipped JSON array of `StationExport`
  (`src/api/data/station_export.rs`): `stationuuid`, `name`, `url_stream`,
  `url_homepage`, `url_favicon`, `tags`, `iso_3166_1` (country code),
  `iso_3166_2`, `iso_639` (language codes), `geo_lat`, `geo_long`.
- CLI subcommands: `CliSubcommands` in `src/config/config.rs`, mapped to
  `ConfigSubCommand` in `src/config/mod.rs`, executed in `mainloopitem` in
  `src/main.rs` (see `ManualBackup` as pattern).
- There is no import. The FAQ on the website says it is being worked on.

### BAK-0: Add state and language to the export (decided)

`state` (free text, set for about half of the stations, only 3% have
`iso_3166_2`) and `language` (names, needed for languages without a code)
are not in the backup today and would be lost on restore.

- Add both to `StationExport` and to the query in
  `get_stations_basic_by_all` (`src/db/db_mysql/mod.rs`). That function
  returns `DbStationItemEditor`, which is also the format of the static
  update list. Do not add the fields to the static list by accident, use an
  own struct for the export if needed.
- Purely additive in the file. The import must still read old backups
  without these fields (`#[serde(default)]`).

### BAK-1: Import command

`cli import --file <path or url>`; plain `.json` and `.json.gz`.

- **Local file and http(s) url must both work (decided).** Do it the same
  way as the lists from db.radio-browser.info are loaded: see
  `read_list_station_json_file` in `src/config/data_mapping_item.rs`
  (`Url::parse` succeeds -> `reqwest::blocking::get`, otherwise
  `File::open`, both handed to one function that takes a reader).
- Detect gzip by the first two bytes (`1f 8b`), not by the file name, an url
  does not need to end with `.gz`. `flate2` is already a dependency.
- Fail with a clear message on a http status that is not 2xx, do not try to
  parse an error page as JSON.

- **Keep the station uuids of the backup.** Favourites in all apps depend on
  them.
- Reuse the pull code path: convert every entry to `StationChangeItemNew`
  and call `insert_station_by_change(list, "import")` in chunks. It inserts
  the station and writes the history entry.
- New source value `import` (add it to the list in `static/docs.hbs`,
  section "Old versions of stations").
- Change uuid: derive it from the content with
  `rules::derive_change_uuid("", &station)`. Then importing the same backup
  twice does nothing the second time, and two servers that import the same
  backup have the same change uuids, so a later sync between them does not
  create duplicates.
- Validate like `/json/add`: uuid format, country code with 2 characters,
  name length, `max-url-len`. Skip invalid entries and count them.
- Skip an entry if its stream url already exists under another station uuid
  (`/json/add` rejects duplicated urls too).
- Print a summary: imported, skipped (already existing), skipped (invalid),
  skipped (duplicate url). Offer `--dry-run`.
- Take `state` and `language` from the backup if present (BAK-0). For old
  backups without them: language names come from the language codes with
  the next check (`language-code`), `state` stays empty.
- The country name column is filled by the cleanup job
  (`calc_country_field`). Nothing to do in the import.

### BAK-2: Round trip test

Export from a filled database, import into an empty one, export again: both
files must have the same content. This is the acceptance test. Needs the
database test setup from CS-3.

### BAK-3: Docs

README: how to set up a new server from a backup and how to recover. Say
clearly what a backup does not contain: change history, votes, clicks,
check results, and later favourite lists. After an import all stations are
unchecked until the check worker went through them.

### Open decision

- **Stations that already exist** (same station uuid, different content).
  Proposed: skip by default, overwrite only with `--update-existing`. Both
  use cases of the maintainer start with an empty database, so this only
  matters for repeated imports.

---

## MET: More metrics for Grafana

The maintainer accepted this list as a work package. The single metrics are
suggestions, pick by usefulness (order below).

### What exists

`src/prometheus_exporter.rs`, rendered on `/metrics` (rouille and axum),
prefix `radio_browser`. Dashboard: `deployment/grafana-dashboard.json`.

- API: `api_calls{method,url,status_code}`, `timer{method}` (histogram),
  `content_type_requests{method,content_type}`
- cache: `cache_hits`, `cache_misses`
- `station_clicks`
- gauges calculated from the database on every scrape (8 queries):
  stations working / broken / todo / deletable, count of countries, tags,
  languages

The background jobs (check, cleanup, pull, backup, reload of lists) have no
metrics at all.

### MET-0: Fix before adding more

- (done) **Unbounded label `url`**: paths like `/json/states/Brazil` and
  any 404 path like `/api/views` became own time series (seen in
  production). `url_label` in `src/prometheus_exporter.rs` is used by both
  servers now: the fixed part of a known endpoint
  (`/json/stations/bycountry`, `/json/tags`, `/json/url`), everything else
  is `other`. At most about 340 values. Known endpoints keep the value
  they had, with these exceptions: the second part of `/json/states/<country>/<filter>`
  is not part of the value anymore, and paths that are not found are
  `other`.
- **The cleanup worker has no metrics endpoint**: when it runs as an own
  process (`cli clean-up-worker`), Prometheus can not see its counters.
  State values (e.g. age of the oldest check) can be calculated from the
  database on scrape like the existing gauges. Counters and durations need
  a small own `/metrics` port in the worker.
- Do not add more database queries per scrape without caching them or
  calculating them in the cleanup job.

### MET-1: Health of background jobs (most useful)

- age of the oldest check in seconds
- timestamp and duration of the last successful run per job: check,
  cleanup, cache refresh, backup, reload of lists
- error counter per job
- age and size of the last backup

### MET-2: Check results

- checks by result (ok / failed), later by failure reason (see CHK)
- duration of a check as histogram
- number of stations with owner headers (`ExtendedInfo`): **built on
  the branch `met-2-extended-info`** (commit `83a472d`, from `master`,
  not merged). Asked by the maintainer on 2026-12-12: he wants to see
  in Grafana over time how many streams are verified, that is, use the
  headers of their owner.
  - Gauge `stations_extended_info` (with the prefix
    `radio_browser_stations_extended_info`): the number of stations
    with `ExtendedInfo=1`, the same stations that
    `has_extended_info=true` of the search finds. On 2026-12-12 de1
    has 653 of them and fi1 652, all working.
  - No query more per scrape (MET-0): the exporter reads working,
    broken and this number with one query (`get_station_counts` in
    `src/db/db_mysql/mod.rs`) instead of one each, so a scrape needs 7
    queries instead of 8. `/json/stats` and the cleanup still use the
    two old functions.
  - `deployment/grafana-dashboard.json`: panel "Stations with headers
    of the owner" in the row "Database", next to tags, languages and
    countries (four panels of width 6 instead of three of width 8).
    The dashboard in Grafana has to be imported again by the
    maintainer. `static/docs.hbs` and `CHANGELOG.md` have the metric.
  - Tests: `cargo test` 94 passed (no new test, the exporter has none
    with a database). By hand with a throwaway database and a real
    check against `scripts/test-helper-server.py`: a stream with the
    headers of its owner, one without and one that does not answer
    give `stations_working 2`, `stations_broken 1`,
    `stations_extended_info 1`, the same as the database, `/json/stats`
    and the search.
  - It goes out with the next release from `master`, that is with V
    (0.8.3), if the maintainer does not want it before.
  - The history starts with the first scrape of the new version, there
    are no numbers of the past.

### MET-3: Changes and sync

- changes by source (values of `StationHistory.Source`, see CS)
- per pull server: seconds since last successful pull, pulled changes,
  skipped changes (already existing change uuid), errors. The skipped ones
  show whether the derived change uuid works.
- size of the static list, entries skipped because of stream headers
- `replace_tables_hash` as info metric, to see differing servers

### MET-4: API in more detail

- response time per endpoint, not only per method
- (not needed anymore) A label `server` (`rouille` / `axum`) existed for
  a short time to watch the migration. It was removed together with
  rouille, there is one web server.
- rejected requests: IP blacklist, rejected votes, rejected new stations by
  reason (duplicate url, invalid)
- distribution of the `limit` parameter

### MET-5: Data quality

Calculated once a day: share of stations without tags, without language,
without favicon, with coordinates, http only, by codec.

### MET-6: Who uses the API

Calls by app, derived from the User-Agent. Only with a fixed list of known
apps and `other` for the rest, otherwise the label is unbounded again.

### MET-7: Votes and lists (after V and FAV)

Votes inside the window, living lists by kind, rejected signatures, expired
lists, age of `local_votes` per other server.

### MET-8: Basics

Version as info metric and start time of the process, to see rollouts in
Grafana.

Update `deployment/grafana-dashboard.json` and the metrics section of
`static/docs.hbs` together with new metrics.

---

## METUA: Metrics per client (User-Agent)

**Result of a discussion with the maintainer (2026-12-06). Built on
2026-12-09 (METUA-1 to METUA-3), see "What is done".** Under "Decided" is
only what the maintainer said himself. The proposed details were built as
they are written, with the differences listed in "What is done".

### Problem

- Many apps use the API that the maintainer does not know, and he has no
  way to contact their developers.
- Before a release he can not ask them to test. He can only see from
  their requests whether something breaks (see ROLLOUT).
- The User-Agent of every request is in the access log, but nothing
  counts it. To see who uses the API, the log has to be processed by
  hand.

### Decided

- **Metrics for the User-Agents**, so that there is a list of the clients
  that use the API.
- **Name and version are split**, so that a client can be looked at
  without its version too.
- **`/metrics` is public in production, and that is fine.** That the
  numbers per client can be read by anybody is no problem.
- **It is part of 0.8.0.** It is built before the rollout starts, so
  that the new server has it from the first day (ROLLOUT). Decided on
  2026-12-07.

### What exists

- `src/api_axum/logs.rs` (`access_log`): reads the User-Agent of every
  request, writes it to the access log and counts
  `api_calls{method,url,status_code}`.
- `url_label` in `src/prometheus_exporter.rs`: keeps the number of values
  of the label `url` bounded. It was added because paths that anybody can
  invent became time series in production (MET-0). The User-Agent has the
  same problem: anybody can send any text.
- The docs ask clients for a descriptive User-Agent.

### Proposed details (suggested, confirm when implementing)

**Name and version**

- A pure function next to `url_label`, e.g. `client_label`, with unit
  tests. In: the text of the header. Out: name and version.
- Take the first product of the header (the text up to the first space)
  and split it at the first `/`.

  | User-Agent | Name | Version |
  |---|---|---|
  | `RadioDroid2/0.86` | `radiodroid2` | `0.86` |
  | `VLC/3.0.21 LibVLC/3.0.21` | `vlc` | `3.0` |
  | `python-requests/2.32.3` | `python-requests` | `2.32` |
  | `Mozilla/5.0 (...) Firefox/133.0` | `browser` | none |
  | missing or empty | `none` | none |

- Name: lowercase, only letters, digits, `.`, `_`, `+`, `-`, at most 40
  characters. Anything else is `other`.
- Version: the first two parts (`3.0.21` is `3.0`), so that every patch
  release is not a value of its own.
- Everything that starts with `Mozilla/` is `browser`. Telling browsers
  apart is not the point.
- Limit of this approach: apps that keep the default of their HTTP
  library (`okhttp`, `Dalvik`, `python-requests`) can not be told apart.
  They show up under the name of the library.

**Bounded number of values**

- A name becomes a value of its own only after it was seen
  `metrics-client-min-requests` times (default 100). Before that its
  requests count as `other`. So one request with an invented name creates
  nothing.
- At most `metrics-clients-max` names (default 200). When the limit is
  reached, new names stay `other`.
- The candidates that have not reached the minimum are held in a map
  with its own limit, emptied once a day.
- Because `/metrics` is public, a name that anybody chose can be read
  by anybody after 100 requests. The allowed characters and the 40
  characters keep this small (no spaces, no sentences). The names are
  shown nowhere on the website. If it is ever abused: raise the minimum.

**Metrics**

- `api_calls_by_client{client,status}`, with `status` as class (`2xx`,
  `3xx`, `4xx`, `5xx`). At most about 800 time series. This is the one
  that shows whether a client gets errors.
- `api_client_versions{client,version}`, at most 10 versions per client,
  the rest as `other`. Can be switched off (`metrics-client-versions`).

**Dashboard**

- `deployment/grafana-dashboard.json`: a table of the clients by
  requests, the share of errors per client, the versions of one client.

**Use for the rollout**

- On the new server the share of errors per client is visible at once.
- The old server (0.7.51) does not have the metric. For a comparison of
  the two servers the old side still needs its access log.

### What is done

Code is in `src/prometheus_exporter.rs` (`client_label`, `status_class`,
`ClientTracker`, `RegistryLinks::count_client`, unit tests), called by
`access_log` in `src/api_axum/logs.rs`.

- `api_calls_by_client{client,status}` and
  `api_client_versions{client,version}` as proposed.
- Config: `metrics-client-min-requests` (100), `metrics-clients-max`
  (200), `metrics-client-versions` (10), `metrics-client-candidates-max`
  (10000), `metrics-client-candidates-interval` (1 day).
- Dashboard: row "Clients" with a table of the clients by requests and
  share of errors, requests by client, share of errors by client, and
  the versions of the client chosen in the new variable `Client`.
- `CHANGELOG.md`, `etc/config-example.toml`, `static/docs.hbs`
  (section "Prometheus monitoring").

Different from the proposal, or not said there:

- `metrics-client-versions` is a number, not a switch: the max number
  of versions per client, 0 switches `api_client_versions` off. So the
  limit of 10 is configurable too (ground rule).
- A version needs the minimum of requests too, like a name. Without it
  anybody could take the 10 places of a known client with invented
  versions after a restart. So a new version shows up after 100
  requests with the name plus 100 with the version.
- The limit of the candidates and their interval are options
  (`metrics-client-candidates-max`, `-interval`). A candidate is a name
  or a `name/version`. If the map is full, new ones are not remembered
  until it is emptied.
- A version has at most 20 characters and the same characters as a
  name. A version that does not fit is no version, the name stays.
- Label `version`: `none` for a client that sends no version, `other`
  for versions without a place. `browser`, `none` and `other` have no
  entry in `api_client_versions`.
- `browser`, `none` and `other` need no minimum and take none of the
  200 places.
- The request that reaches the minimum is the first one counted with
  the name.
- All of it is in memory per process: the numbers and the known names
  start again with every start, and with several copies of the API
  every copy counts for itself (Prometheus adds them up).

Tested: unit tests (`cargo test`), and by hand against a database with
the options as CLI arguments, in a toml file and as environment
variables. Not tested: the dashboard in a real Grafana, it was only
written as JSON.

### METUA-1: Name and version (done)

`client_label` with unit tests: the examples above, odd input (very long,
other scripts, only a slash), and that the same input always gives the
same output.

### METUA-2: Metrics (done)

The two counters in `access_log`, the minimum and the limits with tests,
the config options.

### METUA-3: Dashboard and docs (done)

Panels in the dashboard, `CHANGELOG.md`, `etc/config-example.toml`.
Check the entry in the release notes of 0.8.0 against what was built
(names of the metrics and of the config options). There are no release
notes yet, the names are in `CHANGELOG.md`.

Left: import the dashboard into Grafana once and look at the panels
with real numbers.

### Open decisions

- **Defaults** of the minimum and of the limits. Built with the
  proposed ones.
- **Browsers**: one value `browser`, or the few big ones apart?

### Not part of it

- Metrics per address of the client.
- An own endpoint that lists the clients. The numbers are public in
  `/metrics` already, that is enough.

---

## TRUST: Trust levels for pull servers

Only needed when the maintainer starts pulling from servers he does not run.
Idea: a trust level per pull server.

- trusted: like today, everything is taken
- untrusted: may only do what an anonymous API user can do. New stations are
  accepted and run through the same validation as `/json/add`. Changes of
  existing stations, checks and votes are ignored.

Later option: changes signed with a key per server.

Until then: one sentence in the docs that pull means full trust.

---

## DOC: Outdated documentation and FAQ

Found by reading the live website and API on 2026-11-21. Partly other
repositories (website, api.radio-browser.info, docs).

- (done) Default `limit` was documented as 100000, the server default is
  1000 (`api-default-limit`). Corrected in `static/docs.hbs`.
- Vote limit is documented as 10 minutes, the code does 24 hours (changes
  again with V).
- FAQ lists servers `de2` and `fi1` with a cost table, only `de1` exists.
  The recommended server discovery by DNS is ceremony with a single server.
- FAQ: Angular 12, cache 60 seconds (is 600), deletion after 2 and 6 days.
- Several links and texts say GitHub, the project is on GitLab.
- Copy and paste errors in field descriptions: `languagecodes` and `error`
  of checks, `icy-language-codes` on the owners page.
- `bitrate` is described as bps in one place and kBit/s in another.
- `iso_3166_2` and `serveruuid` are missing in the field table of a station.

---

## DOCPAGE: New layout of the docs page, with recipes at the start

**Result of a discussion with the maintainer (2026-12-04). A draft exists
(`docs-draft.html`), no change in the repository yet.** Under "Decided" is
only what the maintainer said himself. The draft was shown to him and he
said it looks very good, what it contains is listed under "The draft".

### Problem

- `static/docs.hbs` is one page with 33 sections and about 3100 lines.
  Every section is a large box with a heading in display size.
- The menu at the top consists of dropdowns, one of them with about 20
  entries. It is never visible as a whole and hard to use on a phone. The
  maintainer does not like it and does not find it clear.
- Much is repeated: every section lists its paths once per format, and the
  parameters of lists (`order`, `reverse`, `hidebroken`, `offset`, `limit`)
  are written out again in almost every section.
- The page loads from four other hosts: Bootstrap 4.1.1 (from 2018),
  jQuery, Popper and three Google fonts. `static/main.css` does not use
  these fonts.
- The maintainer gets the same questions by mail again and again, e.g.
  how to play a list of jazz stations directly in VLC, or how to get the
  whole database. The page answers them only for somebody who already
  knows which endpoint to read.

### Decided

- **The docs page stays and is maintained further.** It documents all ways
  to access the API (see OPENAPI).
- **An index on the page to jump back and forth quickly**, and better ways
  to find something on it.
- **A cookbook at the start of the documentation**: recipes for concrete
  use cases, each with the link that has to be used.
- **For now exactly the seven recipes of the draft**, no more:
  1. Play jazz stations in VLC
  2. Get all stations
  3. The most played stations of a country
  4. Stations near a place
  5. Play one station from a link
  6. Open stations in a spreadsheet
  7. The most used tags
- **The draft is the direction.**

### The draft

`docs-draft.html`, built from the content of the current page. Five
sections are complete (list of tags, advanced station search, vote, struct
Station, and the general ones), the others only show their head and are
marked as shortened.

- **Index at the left edge** instead of the menu at the top. All sections
  in groups, it stays in place while scrolling and marks the section that
  is being read. On a phone it is a panel behind a button "Contents", next
  to the button stands the name of the current section.
- **Filter above the index.** It searches titles, paths and keywords, so
  `vlc`, `excel` or `download` find a recipe and `bytag` finds the
  endpoint. Enter jumps to the first hit.
- **Groups**: Start, Recipes, Basics, Lists, Stations, Checks and clicks,
  Actions, Structs, Server.
- **Three new sections** under Basics: how to send parameters (the three
  ways as tabs), the parameters of lists in one place, the output formats.
- **Short sections**: normal headings, one sentence, the paths, and
  `GET` or `POST` as a small mark next to the heading. Parameters as a list
  that stacks on a phone. Answers of an example fold out.
- **One path with a choice of formats** instead of one line per format.
  Choosing a format changes the paths and examples of that section.
- **Examples with curl as tabs**, one per way to send parameters, with a
  button to copy.
- **A recipe** always has the same parts: one sentence about the purpose,
  the link to copy, the steps if needed, and "Change it" with the places
  to adapt and links into the reference.
- **Nothing is loaded from other hosts.** Own styles, system fonts, a few
  dozen lines of script without a library. Light and dark colors, based on
  the colors of the current page.
- **The anchors of the current page are unchanged** (`#List_of_tags` and
  so on). Other sites and apps link to them.

### Proposed details

- One page stays one page, so the search of the browser finds everything.
- The index, the tables of parameters and fields, the lists of formats
  and the curl examples come from the OpenAPI file (OPENAPI-4). Until that
  exists they are written by hand like today. The recipes and all texts
  are always written by hand.
- Styles and script as own files in `static/`, next to `main.css`.
- Keywords for the filter are kept with each section in the template.

### DOCPAGE-1: Layout, index and filter

Move the frame of the draft into `docs.hbs`: index, filter, panel for
phones, mark of the current section, colors. All sections keep their
content at first. Remove the menu at the top.

### DOCPAGE-2: Shorter sections

Headings, the parameters of lists in one place with links to it, one path
with the choice of formats, answers that fold out, the three new sections
under Basics.

### DOCPAGE-3: Recipes

The seven recipes as the second group of the page. Keywords for the
filter in everyday words.

### DOCPAGE-4: No other hosts

Remove Bootstrap, jQuery, Popper and the Google fonts. The page must work
on a server without access to the internet.

### DOCPAGE-5: Tests

- Every anchor of the current page still exists (a fixed list of the 33
  ids in the test).
- Every link inside the page points to an anchor that exists.
- The link of every recipe answers without an error and not empty, on a
  local server with test data. So a recipe can not rot unnoticed.
- The rendered page contains no address of another host in a `src` or a
  stylesheet link.

### Open decisions

- **Recipe "Get all stations"**: what should people be told? The draft
  describes reading in pages of 5000 and warns against one request with a
  very large limit (see API: about 64 MB, 502 on the real server). It
  names the daily file at backups.radio-browser.info for who only needs
  the basic fields. If the pre generated lists of FILES go into
  production, one plain link would be the simplest answer.
- **Text of the vote**: the draft says 24 hours as the code does, the
  current page says 10 minutes (DOC).
- **A page for owners**: settled on 2026-12-06. The maintainer says the
  documentation page for owners is on the website (other repository), and
  it is documentation only. `static/docs.hbs` has no such section. DOC,
  BOT-2 and HLS say it is in `static/docs.hbs`: correct these three
  places. Feedback for a single station is shown on the station details
  page of the website (see STREAMGROUP-9).
- **More recipes later**: from the questions that arrive by mail.

### Not part of it

- `static/stats.hbs`: a page of nine lines that only shows the status. It
  needs no layout.
- Splitting the documentation into several pages.
- An interactive viewer for the OpenAPI file (see OPENAPI).
- Correcting the content of the sections (DOC).

---

## API: Memory of big answers, limit and paging

### Problem

- `limit=100000` on `/json/stations` ends with 502 Bad Gateway after about
  2 seconds on the real server.
- The maintainer sees many crashes of the API containers in k3s and runs
  many of them because of that. He suspects memory. Every container has
  500Mi guaranteed.
- There is no total count for paging.

### Measured (2026-11-21, local, debug build)

56000 stations in a local MariaDB (the 4000 most clicked real stations,
copied 14 times), resident memory of the API process:

| Situation | Peak | After the request |
|---|---|---|
| idle | 34 MB | |
| `/json/stations` (default limit 1000, 1.3 MB) | 37 MB | 36 MB |
| `/json/stations?limit=100000` (65 MB json), 1 thread | 209 MB | 79 MB |
| the same as xml (58 MB) and csv (32 MB) afterwards | 212 MB | 91 MB |
| 4 such requests at the same time, 4 threads, no cache | 746 MB | 182 MB |
| the same with `cache-type=builtin` | 893 MB | 591 MB |

One request for the complete list takes about 3 seconds and about 175 MB
on top of the idle memory. The memory adds up per parallel request.
`MALLOC_ARENA_MAX=1` did not change the peak (738 MB).

### Why

The answer exists several times in memory at once (`src/api/mod.rs`,
`get_stations_by_all`, `Station::get_response`): all rows as
`DbStationItem`, converted to `Station`, serialized to one `String` (which
grows by doubling), and then a copy for the cache. Nothing is streamed.

The cache key contains all parameters (`offset=1`, `offset=2`, .. are
different keys), and every key keeps its complete answer for `cache-ttl`.
With the builtin cache this is memory of the API process without an upper
limit, with redis it is memory of redis plus one copy per request.

### Production

The maintainer uses only redis as cache in production, not the builtin
cache. Redis is configured to throw away entries by itself. So the cache
does not grow inside the API process there, the peak per request is what
counts.

### Conclusion

The measurement fits to the crashes: with a memory limit near 500Mi three
parallel requests for the complete list are enough to get the container
killed, and the ingress then answers 502 for all requests of that
container. **Not proven for production**: the memory limit, the number of
threads and the cache type there are not known here. To verify:
`kubectl describe pod` of a crashed API pod shows `OOMKilled` (exit code
137) as last state if this is the reason.

### What to do

Without code, at once:

- Memory limit and threads must fit together: about 35 MB plus 175 MB per
  thread for the worst case. With 500Mi that is 2 threads (`threads`).
- Do not use the builtin cache with a memory limit (not used in production).

Small changes in the code:

- Do not cache answers above a configurable size (new option, proposal:
  default 1 MB). Stops the growth of the cache by big answers.
- Only one request for a big answer at a time per process (others wait),
  so the peak does not multiply.
- Connection pool for redis (see FILES, a new connection per get and set
  today).

The real solution:

- FILES for `/json/stations`: a file is streamed with constant memory, no
  database query per request.
- When the station lists are ported to axum: stream the rows from the
  database to the client instead of building the whole answer in memory.
  Then `limit=100000` costs constant memory too.

### Streaming: why it did not work so far, and how it could

The maintainer tried streaming and it did not work with rouille and axum
the way he uses them. Two reasons can be seen in the code of
`src/api_axum/`:

- The handlers build the complete answer as a `String` and return it.
- `cache_layer` (`src/api_axum/cache.rs`) reads the complete body of every
  answer into memory to store it (`to_bytes(body, usize::MAX)`). A
  streaming handler behind this layer is collected again, so streaming has
  no effect. A streamed endpoint must be in the router without the cache
  (`uncached` in `src/api_axum/mod.rs`).

### Done: station list streamed by axum

`src/api_axum/stations.rs` and `stream_stations_by_all` in the database
layer. `/{format}/stations` by GET and POST, all formats (json, xml, csv,
m3u, pls, xspf, ttl, soundtouch).

- The database side hands over row by row (`exec_iter` is an iterator, the
  old function collects it into a `Vec`).
- The crate `mysql` is synchronous, so a thread (`spawn_blocking`) reads
  the rows, serializes one station at a time and writes into a
  `ChunkWriter`, which puts pieces of 32 KB into a channel with room for 4
  pieces. The body of the answer (`Body::from_stream`) reads from the
  channel. If the client is slow, the thread waits.
- The serializers of `src/api/data/station.rs` were split into header and
  per station parts, used by rouille and axum, so the output is the same by
  construction.
- `pls` has the number of entries in its first lines: name and url of all
  stations are collected first (about 100 bytes per station). `soundtouch`
  answers one station as object and more as list: the first station is held
  back until the second arrives.
- The handler waits for the first piece before it answers, so an error of
  the query still results in status 500.
- Parameters like rouille: body wins over query string, a value that can
  not be understood counts as not sent (`LooseValue` in `paramtype.rs`),
  POST without content type has no body parameters.
- `api-max-parallel-streams` (default 16): further requests wait.

### Done: cache layer of axum rebuilt

`src/api_axum/cache.rs`. The question of the maintainer was how to know in
advance whether an answer is big. It does not have to be known:

- Every piece of an answer is passed on at once. A copy is collected while
  the sum stays below `cache-max-size` (default 1 MB). At the end a small
  answer is stored. For a big one the copy is thrown away at the moment the
  limit is passed and nothing is stored.
- An answer that is complete in memory already (all other axum endpoints)
  is handled like before and keeps its `Content-Length`.
- The key sorts the parameters of query string, form body and json body, so
  their order does not matter. Repeated keys keep their order.
- The stored value is content type, content disposition and body as they
  are (not json inside json). Keys start with `cache2:`, old entries are
  ignored and expire.
- A request body is limited to 2 MB (was unlimited).

### Measured after the change (2026-11-21)

Same data as above (56000 stations, debug build), redis as cache. Peak of
resident memory, the requests of one column were made one after the other
in the same process:

| Situation | rouille | axum |
|---|---|---|
| idle | 34 MB | 35 MB |
| complete list as json (65 MB) | 206 MB | 40 MB |
| then xml, csv, m3u, xspf, ttl (117 MB), pls, soundtouch | not measured | 77 MB at the end |
| 4 complete lists at the same time | 717 MB | 60 MB |
| 16 at the same time | not measured | 113 MB |

- Duration is the same, about 3 seconds for the complete json list.
- A list of 100 stations: 37 ms from the database, 2 ms from redis.
- `api-max-parallel-streams=2` and 6 requests: 2 queries run at the same
  time, all are answered.
- Three requests of rouille for complete lists left 153 MB in redis (one
  value with 58 MB). The new axum layer stores nothing above the limit.

### Tests

`scripts/axum-stations-test.sh` (needs one throwaway database): the same
58 requests to rouille and axum, body, status, content type and content
disposition must be equal: all formats, all values of `order`, invalid
values, POST as form and json, empty list, one station, unknown format.
Then the cache: hit for a small answer including headers, hit with another
order of parameters (query and json body), no hit for another value, a big
answer is never a hit and still complete. 73 checks in total. Unit tests
for the key and the stored value in `src/api_axum/cache.rs`.

Found by the test: an empty list as csv has no bytes at all, which was
answered with status 500 at first.

### Still open

- **Not routed.** The endpoint is on the axum port. To use it, route
  `/{format}/stations` to axum in the helm chart. Paths below it
  (`/json/stations/search`, `/json/stations/byuuid/..`, `topclick`, ..) are
  different routes and must stay on rouille.
  Outdated since 0.8.0: the server has one port and all endpoints are
  on it, nothing has to be routed. The switch in the helm chart is
  removed (2026-12-11).
- **A slow client keeps a database connection and a thread for the whole
  download**, up to `api-max-parallel-streams` of them. There is no
  timeout. With many slow clients the others wait. The complete list
  should come from a file (FILES).
- An error in the middle can not change the status code anymore, the
  answer just ends. Not tested.
- Big answers are never cached, every request is a database query. The
  complete list in the default order comes from a file now (FILES).
- Compression: not checked whether the ingress compresses a streamed
  answer.
- The other station endpoints of rouille (search, by.., top lists) still
  build their answer in memory. They can reuse `ListWriter`.
- Only tested with the builtin cache and redis, not with memcached.
- `static/docs.hbs` is unchanged, the API is the same.

### Caching headers (asked by the maintainer)

Read in the code: the API sends no `Cache-Control` for answers that may be
cached, no `ETag` and no `Last-Modified`. Only answers of rouille that are
not cached get a "do not cache" header. So a cache in front of the API has
nothing to go by, and an app can not ask "did it change?", it loads
everything again every time.

The ingress of the maintainer is Traefik. As far as known the free version
has no http cache (only the enterprise version or a community plugin, not
looked up). A cache in front of the API would be an extra component (nginx,
Varnish). The headers below help without one, because apps and browsers use
them too.

- Answers that come from the cache or go into it: `Cache-Control: public,
  max-age=<rest of cache-ttl>`, and `Vary: Accept-Encoding`.
- Clicks, votes, adding a station and everything else that changes data:
  `Cache-Control: no-store`.
- `ETag` for answers from the cache: store a hash of the body with the
  entry, answer `304 Not Modified` to `If-None-Match`. Saves the transfer.
  It saves work on the server only for a cache hit, on a miss the answer
  must be built to know its hash.
- Only GET is cached by caches in front, not POST. The API accepts
  parameters by POST too, such requests always reach the API.
- The order of parameters makes different cache entries
  (`?limit=10&offset=0` and `?offset=0&limit=10`), in front caches and in
  the own cache of axum (hash of the raw query string, `compute_cache_key`
  in `src/api_axum/cache.rs`). rouille builds its key from the parsed
  parameters and does not have this problem. Fixed in axum, see "Done:
  cache layer of axum rebuilt".
- For the files of the big lists see FILES.

### Fewer copies, without streaming

Useful also if streaming works, for the answers that stay in memory:

- Convert and serialize in one pass: serialize an iterator that converts
  `DbStationItem` to `Station` on the fly, instead of building a second
  `Vec` first.
- Serialize into a buffer with an estimated capacity instead of a `String`
  that grows by doubling.
- (done) axum cache: stores content type and body as they are, and nothing
  above `cache-max-size`.

### Open

- Lower `api-max-limit` (100000 today)? It would protect the server at
  once, but clients that load everything in one request would get a cut
  list without noticing. Proposal: not before FILES offers the complete
  list in a cheap way.
- Total count for paging: a header (e.g. `X-Total-Count`) would be additive.

---

## LANG: Language column as TEXT

**Done (2026-11-22), released with 0.8.0.** The maintainer decided for
`TEXT`. The collation in production was checked on the dump of de1
before its upgrade (2026-12-11, see ROLLOUT, "de1: before its
upgrade"): `Language` is `utf8mb4_bin` before and after.

### Problem

`Station.Language` and `StationHistory.Language` hold a list of languages
separated by comma, but are `VARCHAR(100)` (50 until 2021-10). The
maintainer saw stations where that is too small.

The server produces such values itself: the rule `language-code`
(`add_languages_from_codes` in `src/rules/mod.rs`) adds the name of every
language code, and `LanguageCodes` is `TEXT` without a limit. A name has 7
characters on average, so about 12 codes are enough for more than 100
characters. All 194 names of `etc/language-to-code.csv` together are 1617
characters. `/json/add` has no length check for `language`.

### What happens today (tested)

MariaDB runs in strict mode by default (`STRICT_TRANS_TABLES`), the
statement fails with `ERROR 1406: Data too long for column 'Language'`:

- **`/json/add`** with a long list of languages, or with many language
  codes and no language at all, is rejected. The user gets the raw text of
  the database error as message.
- **Check**: a station whose owner sends many codes in `icy-language-codes`
  (or that has many codes in the database) can not be written. Nothing of
  the check is stored: no check entry, no change, `LastLocalCheckTime` stays
  empty. The station counts as never checked and is checked again in every
  round, with one line in the log each time:
  `dbcheck: failed to write check result for station <uuid>: .. Data too long for column 'Language'`.
  A station that was checked before should keep its old check result
  (not tested).
- **Pull**: a server with the old column that pulls a long value from a
  server with the new column fails for the whole batch, every time
  (`Error pulling from '..': .. Data too long for column 'Language' at row 9`).
  0 of 10 stations arrived in the test, the pull does not get past that
  change. Between two servers with the old column this can not happen, the
  value can not exist on the other side.

Without strict mode the value would be cut at 100 characters silently. To
see what production has:

```sql
SELECT @@sql_mode;
```

```sql
SELECT COUNT(*) FROM Station WHERE CHAR_LENGTH(Language) >= 100;
```

The stations that can not be written are named in the log of the check
(search for `Data too long for column 'Language'`). Candidates in the
database are stations whose last own check is missing or old, which can
have other reasons too:

```sql
SELECT StationUuid, Name, Creation, LastLocalCheckTime FROM Station WHERE LastLocalCheckTime IS NULL OR LastLocalCheckTime < UTC_TIMESTAMP() - INTERVAL 3 DAY;
```

### Is TEXT possible? Yes

Read in the code:

- No index, no unique key, no foreign key and no view uses the column. The
  view `StationCheck` does not contain it, `StationCheckHistory` has no
  language column.
- The queries work the same on `TEXT`: search with `=` and `LIKE`
  (`bylanguage`, `bylanguageexact`, advanced search), `order=language`, the
  split by comma for `LanguageCache`. `Name` and `Tags` are `TEXT` already
  and are used in the same ways.
- The crate `mysql` reads both types the same.
- `LanguageCache.LanguageName` (`VARCHAR(150)`) holds single names, it
  stays.

Tested with `scripts/language-length-test.sh` (two databases, MariaDB
11.8, the column changed by hand) and with the migration added temporarily:

- 18 requests to rouille and 18 to axum (`order=language` in json, xml and
  csv, `bylanguage`, `bylanguageexact`, search by language, `/json/languages`,
  with values that differ only by case or accents) answer byte for byte the
  same before and after the change.
- With `TEXT` all three ways work with a list of 206 characters: both
  variants of `/json/add`, the check of the owner station (one change
  `stream-header,language-code`, no further change by further checks), and
  the pull to a second server. No errors in the logs.
- `scripts/axum-stations-test.sh` (518 checks at that time) and
  `scripts/sync-test-two-servers.sh` pass with the migration.

### What to take care of

- **Name the collation in the migration.** The column is `utf8mb4_bin`
  today, not `utf8mb4_unicode_ci` as it was created (see PG). `MODIFY
  COLUMN` without `COLLATE` takes the default of the table. That is the
  same `utf8mb4_bin` here, but written out nothing depends on it. Verify
  production with `SHOW CREATE TABLE Station` before the rollout: if the
  column is `utf8mb4_unicode_ci` there, the migration below would change
  the search by language from "ignores case and accents" to exact.
- **The tables are rebuilt and writes wait meanwhile.** `VARCHAR` to `TEXT`
  is not possible online (`ALGORITHM=INPLACE is not supported. Reason:
  Cannot change column type`). Measured locally: `Station` with 56000 rows
  0.5 seconds, `StationHistory` with 1000000 rows 6 seconds. The size of
  `StationHistory` in production is not known here.
- **No way back with long values.** The down migration fails with `Data
  too long` as soon as one longer value exists (tested).
- **All servers must have the new column before long values spread**, see
  "Pull" above. With one server no problem.
- **After the rollout** the stations that could not be written get their
  check and their change with the next round. Expect some changes
  `stream-header` / `language-code` at once.
- `ORDER BY` on the `TEXT` column was slower in one measurement (56000
  rows: 97 ms instead of 31 ms). Only `order=language` is affected.
- There is no upper limit anymore (`TEXT` is 64 KB). Same situation as
  `tags` today.

### Done: migrations

`20261122_210000_Change_Station_Language_Text` and
`20261122_210001_Change_StationHistory_Language_Text` in
`src/db/db_mysql/migrations.rs`, one `ALTER TABLE .. MODIFY COLUMN Language
TEXT CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NULL` each. CHANGELOG entry,
no change of `static/docs.hbs` (the API is the same).

Tested: a database filled by the version before (one station with
languages) is migrated at the start of the new version, the data stays and
the search by language finds the station. `scripts/language-length-test.sh`
only tests the three ways now (the part for the old column is skipped),
`scripts/sync-test-two-servers.sh` and `scripts/axum-stations-test.sh` pass.

### Open decision

- (decided: `TEXT`) The alternative was a bigger `VARCHAR`:
  `VARCHAR(100)` to e.g. `VARCHAR(2000)` is done at once without a rebuild
  (`ALGORITHM=INSTANT`, 10 ms for 1000000 rows in the test), but it is
  again a number that can be too small.
- **Maximum length for `language` in `/json/add`**, configurable? Would be
  new behaviour of a rouille endpoint. Not needed for this package.
- The message of `/json/add` contains the raw database error. Not changed.

### Also found

- Pull wrote only one history entry per station and batch, see CS "Still
  open". Fixed with ISOLIST.

---

## STATE: State replace table

### Problem

The field `state` of a station (`Station.Subcountry`) is free text, and
too many values in the database are wrong. The maintainer needs a way to
correct them, "like tag-replace or language-replace". Until now the rules
did not touch `state` at all. Only stations with a known ISO 3166-2 code
get the name of their state from the ISO list (when they are added, and by
the hourly SQL `calc_country_subdivision_field`, which became a rule later,
see ISOLIST).

### Decided

- A replace table like the ones for tags and languages: same file format
  (`from;to`, `;` as separator, `#` for comments), local path or http(s)
  url, loaded again with every `refresh-config-interval`.

- **If country and state of a station match an entry of the ISO 3166-2
  list, `iso_3166_2` is set** (decided by the maintainer after the first
  version).

Chosen while implementing, the maintainer only said "like tag-replace"
(change it if it does not fit):

- **Text is replaced by text**, an empty `to` removes the state. `state` is
  one value, not a list separated by comma.
- **`from` is compared without case and without surrounding spaces.** A
  state is free text with mixed case. `to` is stored as it is written in
  the file. A state that is not in the table stays exactly as it is, it is
  not trimmed or lowercased.
- **An entry applies to every country.**
- **Stations with a known ISO 3166-2 code are not changed.** Their state
  comes from the ISO list, table and SQL would overwrite each other. Known
  means that the code is in the ISO list of the server
  (`iso-3166-2-list`).

### Done (2026-11-22)

- Option `replace-state-file` (`REPLACE_STATE_FILE`, default
  `state-replace.csv`). Example file `etc/state-replace.csv` (empty), part
  of the Debian package, `install_from_dist.sh` and the docker image.
- `src/rules/mod.rs`: `replace_state`, source `state-replace`
  (`ChangeSource::StateReplace`, the last one in the order of the sources,
  so existing source texts do not change). Step in `normalize_station`,
  which runs with every check. `add_station_opt` uses it for new stations.
- `update_station_auto` (`src/db/db_mysql/mod.rs`) did not write
  `Subcountry`. It does now, otherwise the change would only be in memory.
- The table and the ISO 3166-2 list are part of `replace_tables_hash`
  (`/json/config`), both decide about automatic changes now. So the hash
  of every server changes once with this version.
- A missing file is a warning in the log and nothing is replaced, like
  with the other tables.
- Existing stations are corrected with their next check, one change with
  source `state-replace` each. The change uuid is derived like for the
  other automatic changes, two servers with the same table write the same.
- CHANGELOG, `static/docs.hbs` (list of sources), `etc/config-example.toml`.

### Done (2026-11-22): code from country and state

- `find_subdivision` in `src/rules/mod.rs`: the country code of the station
  and its state are looked up in the ISO 3166-2 list (`iso-3166-2-list`,
  `AT-9;Wien`: the part of the code before `-` is the country, the name is
  compared without case and surrounding spaces). On a match the station
  gets the code in `iso_3166_2`, and the state as the list writes it.
- Runs after the state replace table, so `tyrol -> Tirol` in the table and
  `AT-7;Tirol` in the list end with the code in one change
  (`state-replace,state-code`). The replace table is the way to make wrong
  or foreign names match the list.
- Own source `state-code`. When a station is added (`add_station_opt`) and
  with every check (`normalize_station`).
- The country is the country code, not the country name column (CTRY).
- Not set if the station already has a code that is in the list (the code
  wins, also if the state says something else). A code that is not in the
  list is replaced.
- Not set if the name exists more than once in the country in the list.
- `ReplaceTables` holds the ISO list now (`with_iso_3166_2`), so the rules
  do not depend on global state and can be tested.
- **Rollout: expect many changes in the first check round**, one for every
  station whose country and state fit (about half of the stations have a
  state, only about 3% a code). Numbers see ISOLIST.

### Tests

- Unit tests for the code: found by country and state, the country decides
  between equal names (`Limburg` in NL and BE), other country, ambiguous
  name, known code stays, unknown code is replaced, a second run changes
  nothing.
- `scripts/sync-test-two-servers.sh`: code is set when a station is added
  (`at` + ` WIEN ` gives `AT-9`, `Wien`), not for the same state in another
  country. An existing station gets replaced state and code by the check
  on both servers with the same change uuid.
- Unit tests in `src/rules/mod.rs`: case and spaces, empty replacement, not
  a list, unknown state untouched, a second run changes nothing, hash,
  change uuid.
- `scripts/sync-test-two-servers.sh`: a state is replaced when the station
  is added and such a station gets no change by the check. After a new
  entry in the file an existing station is changed by the check on both
  servers with the same change uuid (`state-replace`), further checks write
  nothing. A station with a known code keeps the name of the ISO list, also
  with an entry for that name in the table.

### Still open

- **Rollout**: the table must be offered at db.radio-browser.info like the
  other tables and set in the helm chart (`replace-state-file`), not in
  this repository. Every entry causes one change per affected station with
  the next check, a big table means many changes within one check round.
- **The file path is not in `/json/config`.** `language_replace_filepath`
  is there, the one for tags is not. The hash tells whether servers use the
  same tables.
- **Chains**: with `a -> b` and `b -> c` a station needs two checks to get
  from `a` to `c`. Same as with the other tables.
- **Stations with a code that is not in the ISO list** are handled like
  stations without a code, the table applies.
- (done) The hourly SQL for stations with a known code is a rule now, see
  ISOLIST.

### Possible extensions (not asked for)

- **Entries per country.** The same name exists in several countries
  ("Limburg" in BE and NL), and a wrong value can mean different states.
  Idea: `from` in the form `NL:limburg` applies to one country only and
  wins over an entry without country.
- A code as target in the replace table (`bayern` -> `DE-BY`) is not
  needed anymore: replace the text by the name of the ISO list, the code
  follows.
- Names in the ISO list are in one language per entry (`Wien`, not
  `Vienna`). Other spellings need an entry in the replace table. Accents
  are compared exactly.
- Trim and clean every state (surrounding spaces, values like `-`) without
  a table entry.

---

## STATE_AT: First state replace file, Austria

**Done (2026-11-22)**, entries are in `etc/state-replace.csv`.

### Data

All stations with `countrycode=AT` of de1.api.radio-browser.info on
2026-11-22 (`/json/stations/bycountrycodeexact/AT?hidebroken=false`): 312
stations, 143 without a state, 43 with a code.

| State | Stations | With code |
|---|---|---|
| Vienna | 55 | 19 |
| Vorarlberg | 20 | 2 |
| Steiermark | 16 | 2 |
| Tirol | 16 | 5 |
| Oberösterreich | 13 | 3 |
| Kärnten | 8 | 3 |
| Salzburg | 7 | 4 |
| Wien | 7 | 0 |
| Burgenland | 6 | 3 |
| Upper Austria | 6 | 0 |
| Styria | 5 | 0 |
| Niederösterreich | 2 | 2 |
| Lower Austria | 2 | 0 |
| Carinthia, Austria, LO, Sankt Veit an der Glan, Wieden, `Tirol- Südtirol/Alto Adige/` | 1 each | 0 |

### Entries

The standard are the names of the ISO 3166-2 list (`etc/iso_3166_2.csv`),
because only with them the code is set (STATE): Burgenland, Kärnten,
Niederösterreich, Oberösterreich, Salzburg, Steiermark, Tirol, Vorarlberg
and Wien.

**Decided by the maintainer: the name of a state must end as a name of
the ISO 3166-2 list of the Debian / Ubuntu package `iso-codes`**
(`/usr/share/iso-codes/json/iso_3166-2.json`). Compared with version
4.18.0: the 25 entries of `etc/iso_3166_2.csv` were the same except
`AT-9`, which was `Vienna` and is `Wien` there. Corrected in the file.

| From | To | Why |
|---|---|---|
| vienna | Wien | name of the list |
| wieden | Wien | 4th district of Wien, the station is Energy Wien |
| upper austria | Oberösterreich | English name |
| lower austria | Niederösterreich | English name |
| styria | Steiermark | English name |
| carinthia | Kärnten | English name |
| sankt veit an der glan | Kärnten | district in Kärnten |
| austria | (empty) | a country, not a state |
| lo | (empty) | can not be assigned |

Values that are written like the list need no entry, they get their code
by country and state.

An entry applies to every country. Checked against all 3997 state values
of the database (`/json/states`): these nine values only exist with AT.

### Effect

Calculated with the 312 stations: 54 stations are corrected by the table
(36 of them `Vienna` without a code), 123 get a code. Afterwards 166 of
the 169 stations with a state have a code (43 today). 2 stations lose an
invalid state. The 19 stations with `AT-9` and `Vienna` are not changed by
the table (their code is known), they get the name `Wien` from their code
with the next check (ISOLIST) as soon as the server has the new ISO list.

Tested with a local server: every one of the 19 values added by
`/json/add` with `countrycode=AT` ends with the expected state and code.

### Still open

- **The ISO list of production must be corrected too** (`AT-9` is
  `Vienna` there, seen in the data), if it is not the file of this
  repository.
- (done) The ISO list had only 25 entries (AT and DE). It is generated
  from `iso-codes` with all 5046 entries now, see ISOLIST.
- **`Tirol- Südtirol/Alto Adige/`** (1 station in AT, 1 in IT) is not in
  the file: an entry would change the station in Italy too. Needs entries
  per country (STATE, possible extensions) or a correction by hand.
- 143 Austrian stations have no state, nothing changes for them.
- Other spellings that do not exist today (`Tyrol`, `Niederoesterreich`,
  ..) are not in the file. Add them when they appear.
- Rollout: the file must be offered where production loads its tables
  from (db.radio-browser.info), see STATE.
- Other countries: the same way, `/json/states` has 3997 values.

---

## STATE_DE: State replace entries for Germany

**Done (2026-11-22)**, 127 entries in `etc/state-replace.csv`. Made like
STATE_AT.

### Data

All stations with `countrycode=DE` of de1.api.radio-browser.info on
2026-11-22: 5619 stations, 2660 without a state, 248 with a code, 175
different values. 22 values (1789 stations) are names of the ISO list
already, among them `Berlin` 318, `Bayern` 252, `Baden-Württemberg` 226.

### Entries, by kind

| Kind | Examples | To |
|---|---|---|
| English names | `Bavaria` (275), `North Rhine-Westphalia` (248), `Saxony` (89), `Lower Saxony` (61), `Saxony-Anhalt` (47), `Thuringia` (46), `Rhineland-Palatinate` (20) | name of the Land |
| Abbreviations with 3 letters | `NRW` (111), `RLP`, `NDS` | name of the Land |
| Other spellings and typos | `north rhine westphalia`, `Baden Wuertemberg`, `Mecklenburg Vorpommern`, `Niedersachcen`, `Schleswig-Holtstein`, `Babaria`, `Берлин` | name of the Land |
| Land with additions | `Bayern, München, AAC`, `Hessen (Kassel)`, `Saarland (Germany)`, `Deutschland und NRW` (31), `Niedersachsen (Ostfriesland)` | name of the Land |
| Cities and districts | `Cologne`, `München`, `Leipzig`, `Würzburg`, `Mannheim`, `Lübeck`, `Magdeburg`, `Halle (Saale)` | Land of the city |
| The country | `Deutschland (Germany)` (21), `Germany`, `Deutschland` | (empty) |
| More than one Land | `Berlin-Brandenburg` (23), `Berlin/Brandenburg`, `SN, ST, TH` | (empty) |
| No state at all | `Bitte wählen Sie Region, Land oder Bundesland`, `Privatkunde`, `WDR`, `Prussia`, an url | (empty) |

### Effect

Calculated with the 5619 stations: 1296 stations are corrected by the
table (75 of them lose an invalid state), 2597 get a code. Afterwards 2840
of the remaining 2884 stations with a state have a code (248 today).

### Not in the file (44 stations)

- **Abbreviations with 2 letters** (`BW`, `SN`, `ST`, `TH`, `SH`, `He`,
  `ba`, `no`): an entry applies to every country, and two letters mean
  something else elsewhere (`ba` is used for Bahia in Brazil).
- **Values that are right in another country** and point to a wrong
  country of the station, not a wrong state: `Kielce`, `Belize City`,
  `helmond`, `Netherlands`, `Moscow (Russia)`, `Oberösterreich`,
  `Siebenbürgen`, `Radviliškio Raj`, `St. Gallen`, `Aarau`, `Nord`.
- **Ambiguous**: `Franken` (13, mostly Bayern, a part is in
  Baden-Württemberg, and the value exists with FR), `Frankfurt` (Main or
  Oder), `Baden`, `Hanover`, `Neunkirchen`, `BACH`.

Entries whose value also exists with another country today, accepted
because the text itself names the Land: `Bavaria` (ES 1), `Deutschland und
NRW` (DK 1), `Deutschland / NRW /` (DZ 1), `Baden-Wuerttemberg` (DK 1),
`Deutschland (Germany)` (TT 1, removed).

---

## STATE_CH: State replace entries for Switzerland

**Done (2026-11-22)**, 21 entries in `etc/state-replace.csv`.

### Data

All stations with `countrycode=CH` of de1.api.radio-browser.info on
2026-11-22: 542 stations, 355 without a state, 8 with a code, 43 different
values.

The names of `iso-codes` for the cantons are in the language of the
canton, with one exception: **`CH-BE` is `Berne`**, not `Bern`. Others:
`Genève`, `Zürich`, `Sankt Gallen`, `Luzern`, `Neuchâtel`, `Graubünden`,
`Ticino`, `Vaud`, `Valais`, `Fribourg`.

### Entries

| From | To |
|---|---|
| geneva (26), geneve | Genève |
| bern (16), kanton bern, thun (svizera) | Berne |
| basel (12) | Basel-Stadt |
| st. gallen | Sankt Gallen |
| neuchatel | Neuchâtel |
| canton of vaud, waadt, lausanne | Vaud |
| wallis, monthey | Valais |
| grison | Graubünden |
| zurich, winterthur | Zürich |
| aarau | Aargau |
| suisse romande (29), romandie, german swiss, switzerland | (empty) |

### Effect

Calculated with the 542 stations: 110 stations are corrected by the table
(35 of them lose a value that is no canton), 142 get a code. Afterwards
150 of the remaining 152 stations with a state have a code (8 today).

### Still open

- **`Suisse Romande` (29 stations) is removed.** It is a region of
  several cantons, not a canton, so it can not end as a name of the list.
  The information that the station is from the French speaking part is
  lost. If that is not wanted, remove the entry.
- `Basel` is replaced by `Basel-Stadt`. A station from Basel-Landschaft
  that only says `Basel` gets the wrong canton.
- `Bern` becomes `Berne`, because the list says so.
- Not in the file: `NE` (2 letters), `Saarland` and `Burgenland` (wrong
  country of the station).

---

## STATE_IT: State replace entries for Italy

**Done (2026-11-22)**, 34 entries in `etc/state-replace.csv`. Made like
STATE_AT.

### Data

All stations with `countrycode=IT` of de1.api.radio-browser.info on
2026-11-22: 1604 stations, 827 without a state, 19 with a code, 87
different values. Most values are names of the list already (`Lombardia`
152, `Lazio` 91, `Veneto` 67).

The list has two levels for Italy, both are valid names: 20 regions
(`Lombardia`, `IT-25`) and 106 provinces and metropolitan cities
(`Milano`, `IT-MI`). Names are Italian, with one exception: **`IT-23` is
`Val d'Aoste`**, and `IT-32` is `Trentino-Alto Adige` without `/Südtirol`.

### Entries, by kind

| Kind | Examples | To |
|---|---|---|
| Other spellings | `Trentino-Alto Adige/Südtirol` (15), `Friuli-Venezia Giulia` (10), `Emilia Romagna`, `Valle d'Aosta`, `FVG` | name of the region |
| English names | `Lombardy`, `Piedmont`, `Sardinia`, `Sicily`, `Apulia`, `Genoa`, `Milan` | name of the list |
| Region with a city | `Lazio, Rome`, `Toscana,Firenze,Florence`, `Umbria, Italia`, `Pescara, Abruzzo` | the region |
| A city or an area alone | `Carpi`, `Soliera` (Modena), `Nettuno` (Roma), `Erba Como`, `Trentino` (Trento), `Pesaro`, `salento, lecce` (Lecce), `salento` (Puglia) | its province, or the region if it spans several |
| The country | `Italy`, `italia`, `I Italien` | (empty) |

### Effect

Calculated with the 1604 stations: 87 stations are corrected by the table
(14 of them lose an invalid state), 735 get a code. Afterwards 754 of the
764 stations with a state have a code (19 today).

### Not in the file (10 stations)

- Abbreviations with 2 letters (`Li`, `RM`, `FI`, `PU`, `CR`, `Fe`), see
  STATE_DE.
- `Tirol- Südtirol/Alto Adige/` (also with AT), `Principato di monaco`
  (wrong country), `1`.

---

## STATE_FR: State replace entries for France

**Done (2026-11-22)**, 60 entries in `etc/state-replace.csv`, and 6
general entries for values that are no state in any country.

### Data

All stations with `countrycode=FR` of de1.api.radio-browser.info on
2026-11-22: 2813 stations, 2123 without a state, 35 with a code, 120
different values.

The list has two levels for France, both are valid names: 12 regions
(`Occitanie`, `FR-OCC`) and the departments (`Hérault`, `FR-34`), plus
`Paris`, `Métropole de Lyon`, `Corse`, `Alsace` and the overseas
territories. **Some names are written differently than usual**:
`Grand-Est` and `Pays-de-la-Loire` with hyphens, `Provence-Alpes-Côte-d’Azur`
with hyphens and a typographic apostrophe, `Guyane (française)`.

### Entries, by kind

| Kind | Examples | To |
|---|---|---|
| Other spellings | `Grand Est` (37), `Provence-Alpes-Côte d'Azur` (30), `Ile de France` (15), `Ile-de-France` (8), `Pays de la Loire` (7), `PACA`, `Nouvelle Aquitaine`, `Loire Atlantique`, `Côtes d'Armor` | name of the list |
| Other languages and old regions | `Brittany`, `Breizh Bretagne`, `Occitania`, `Midi-Pyrénées` | the region |
| Name with additions | `Ain (France)`, `Jura ( Français )`, `Besançon, Doubs`, `Normandy Deauville`, `—Occitanie` | name of the list |
| A city or an area alone | `Montpellier` (7, Hérault), `Lyon` (5, Métropole de Lyon), `Toulouse` (5, Haute-Garonne), `Lille/Rijsel` (Nord), `Marseille`, `Strasbourg`, `Nantes`, `Bordeaux`, `Béarn` (Pyrénées-Atlantiques) | its department |
| The country | `France` (47), `França`, `France continentale` | (empty) |
| More than one | `Bretagne / Pays de la Loire`, `lyon, paris` | (empty) |
| General, no state anywhere | `Europe` (FR 10, IT 1, HU 1), `web` (RU 9, ..), `Please Select`, `Aucun`, `Outside US`, `Pangea` | (empty) |

### Effect

Calculated with the 2813 stations: 245 stations are corrected by the
table (71 of them lose an invalid state), 594 get a code. Afterwards 629
of the 641 stations with a state have a code (35 today). 31 stations
with a code get the name of the list for it.

### Not in the file (12 stations)

- Right in another country or ambiguous: `Centre` (a region of Cameroon
  too), `Brest` (Belarus too), `Basque Country` (Spain), `Flandre`,
  `Monaco`, `Franken`, `VERNON` (several places).
- Too vague: `Vallée du Rhone`, `Cévennes`, `Ile`, `69`.

### Still open

- A city becomes its department and not its region, because the
  department is the more exact valid name. Stations of one region then
  have different states (`Occitanie`, `Hérault`, `Haute-Garonne`). The
  levels of the list are not used by the server (ISOLIST).
- `Lyon` becomes `Métropole de Lyon` (`FR-69M`), not `Rhône`.

Tested like STATE_DE: every state value of the stations of IT and FR (207
values) added by `/json/add` to a local server ends with the calculated
state and code.

---

## STATE_ES: State replace entries for Spain

**Done (2026-11-22)**, 77 entries in `etc/state-replace.csv` and 3 more
general ones (`World`, `USA`, `Music`). Made like STATE_AT. **Read "Still
open" first, Spain shows two weaknesses of the list.**

### Data

All stations with `countrycode=ES` of de1.api.radio-browser.info on
2026-11-22: 1222 stations, 568 without a state, 10 with a code, 127
different values.

The list has two levels: 17 autonomous communities and 50 provinces, plus
Ceuta and Melilla. The names of `iso-codes` for Spain have additions:

- a second name in brackets: `Catalunya [Cataluña]`, `Barcelona
  [Barcelona]`, `Galicia [Galicia]`, `Girona [Gerona]`, `A Coruña [La
  Coruña]`, `Illes Balears [Islas Baleares]`
- a footnote sign: `Alacant*`, `Castelló*`, `Araba*`, `Nafarroa*`,
  `Nafarroako Foru Komunitatea*`
- turned around: `Madrid, Comunidad de`, `Murcia, Región de`,
  `Valenciana, Comunidad`, `Asturias, Principado de`
- `ES-PV` (País Vasco) is `Euskal Herria`

They are taken as they are (decision of the maintainer, see ISOLIST).

### Entries, by kind

| Kind | Examples | To |
|---|---|---|
| Usual name, list has an addition | `Barcelona` (44), `Catalunya` (20), `Galicia` (18), `Alicante` (12), `Girona` (10), `A Coruña`, `Lleida`, `Ourense`, `Castellón`, `Araba` | name of the list |
| Other languages and spellings | `Catalonia` (12), `Cataluña`, `Canary Islands`, `Islas Canarias` (12), `País Valencià` (9), `Comunidad de Madrid` (23), `Región de Murcia` (11), `Basque Country`, `País Vasco`, `Euskadi`, `Vizcaya`, `Andalucia` | name of the list |
| Islands | `Ibiza` (18), `Mallorca`, `Menorca`, `Formentera`, `Islas Baleares` (Illes Balears), `Tenerife`, `la gomera` (Santa Cruz de Tenerife), `Gran Canaria`, `Lanzarote` (Las Palmas) | province or community of the island |
| A city or an area alone | `Marbella`, `Costa del Sol` (Málaga), `Bilbao` (Bizkaia), `Terrassa` (Barcelona), `Terres de l'Ebre` (Tarragona), `Sagunto` (Valencia), `JEREZ` (Cádiz), `Avilés` (Asturias) | its province |
| The country and general | `Spain` (10), `World`, `USA`, `Music` | (empty) |

### Effect

Calculated with the 1222 stations: 351 stations are corrected by the
table (13 of them lose an invalid state), 547 get a code. Afterwards 556
of the 643 stations with a state have a code (9 today).

### Still open

- **87 stations get a right name but no code.** 77 of them because the
  name exists twice in the list, for the community and for its only
  province: `Illes Balears [Islas Baleares]` (`ES-IB` and `ES-PM`, 45
  stations) and `Cantabria` (`ES-CB` and `ES-S`, 32 stations), also
  `La Rioja`. The rules set no code for a name that is not unique. In the
  whole list 23 of the 36 double names are such pairs of an entry and its
  parent. Proposal: the generator script writes which one to take (the
  parent), so the rule can decide. Not done.
- **The names with additions are what users see** in the field `state`
  (`Barcelona [Barcelona]`, `Alacant*`). If that is not wanted, the
  generator script could clean the names (drop the footnote sign and the
  part in brackets). 54 names of the list have brackets (SE 21, GB 19, ES
  12), 5 a footnote sign (all ES). Then most entries of the first kind in
  the table above would not be needed. Decision of the maintainer.
- `Madrid` (77) is the province `ES-M`, `Comunidad de Madrid` the
  community `ES-MD`. `Asturias` is the province `ES-O`.
- Not in the file: `Santander` and `Santiago` (right in Colombia and
  Chile), `Medellin`, `tokyo`, `Bavaria` (wrong country), `Ca`, `SP`, `mad`.

---

## STATE_PT: State replace entries for Portugal

**Done (2026-11-22)**, 16 entries in `etc/state-replace.csv`.

### Data

All stations with `countrycode=PT` of de1.api.radio-browser.info on
2026-11-22: 330 stations, 146 without a state, 2 with a code, 42 different
values.

The list has the 18 districts in Portuguese (`Lisboa`, `Porto`, `Évora`)
and the two autonomous regions as `Região Autónoma dos Açores` and
`Região Autónoma da Madeira`.

### Entries

| From | To |
|---|---|
| lisbon (35), estoril, cascais, amadora, colares | Lisboa |
| madeira (15) | Região Autónoma da Madeira |
| azores (4) | Região Autónoma dos Açores |
| seixal | Setúbal |
| albufeira, almancil | Faro |
| barcelos | Braga |
| lamego | Viseu |
| marco de canaveses | Porto |
| penamacor | Castelo Branco |
| pombal | Leiria |
| portugal (3) | (empty) |

### Effect

Calculated with the 330 stations: 71 stations are corrected by the table
(3 of them lose an invalid state), 172 get a code. Afterwards 173 of the
181 stations with a state have a code (1 today).

### Not in the file (8 stations)

`Alentejo` and `Estremadura` (areas of several districts), `Brag` (Braga
or Bragança), `Pampilhosa` (two places), `Goiás`, `Parana`, `SP` (Brazil)
and `Slough, Windsor, Maidenhead, Heathrow` (wrong country).

Tested like STATE_DE: every state value of the stations of ES and PT (169
values) added by `/json/add` to a local server ends with the calculated
state and code.

---

## STATE_BE: State replace entries for Belgium

**Done (2026-11-22)**, 22 entries in `etc/state-replace.csv` and 1 more
general one (`undefined`). Made like STATE_AT.

### Data

All stations with `countrycode=BE` of de1.api.radio-browser.info on
2026-11-22: 457 stations, 307 without a state, 23 with a code, 39
different values.

The list has two levels: the three regions and the ten provinces. The
provinces have the name of their language (`Antwerpen`, `Liège`,
`Oost-Vlaanderen`, `Brabant wallon`). **The regions are written in an
unusual way**: `Bruxelles-Capitale, Région de` (`BE-BRU`), `Vlaams Gewest`
(`BE-VLG`), `wallonne, Région` (`BE-WAL`).

### Entries

| From | To |
|---|---|
| brussels (31), brussels-capital region, belgique (région de bruxelles-capitale) | Bruxelles-Capitale, Région de |
| vlaanderen (16), flanders (5) | Vlaams Gewest |
| wallonia (4), wallonie | wallonne, Région |
| west-vlaanderen, oostende | West-Vlaanderen |
| oost vlaanderen, dendermonde, sint niklaas | Oost-Vlaanderen |
| antwerp, lindestraat 7a, wiekevorst | Antwerpen |
| vilvoorde, zaventem | Vlaams-Brabant |
| limburg, be; hasselt | Limburg |
| braine-l'alleud | Brabant wallon |
| eupen/eifel, lontzen, ostbelgien | Liège |
| belgië (3), undefined | (empty) |

### Effect

Calculated with the 457 stations: 66 stations are corrected by the table
(4 of them lose an invalid state), 114 get a code. Afterwards 137 of the
147 stations with a state have a code (23 today). 22 stations with a code
get the name of the list for it, e.g. `Brussels` with `BE-BRU` becomes
`Bruxelles-Capitale, Région de`.

### Still open

- **The names of the regions are what users see** (`wallonne, Région`).
  Same question as for Spain (STATE_ES): clean the names in the generator
  script or take them as they are.
- Not in the file (10 stations): `Brabant` and `Brabant ,be` (Vlaams-Brabant
  or Brabant wallon, and Noord-Brabant in the Netherlands), `Haspengouw`
  (several provinces), `Forest` (a municipality of Brussels, but a word
  that can mean anything elsewhere), `BE`.
- `Limburg` exists in Belgium and the Netherlands. The country of the
  station decides the code (`BE-VLI` or `NL-LI`), no entry needed.

---

## STATE_NL: State replace entries for the Netherlands

**Done (2026-11-22)**, 114 entries in `etc/state-replace.csv`.

### Data

All stations with `countrycode=NL` of de1.api.radio-browser.info on
2026-11-22: 1193 stations, 779 without a state, 17 with a code, 143
different values.

The list has the 12 provinces in Dutch, with one exception: **`NL-FR` is
`Fryslân`**, not `Friesland`. It also has Aruba, Curaçao, Sint Maarten,
Bonaire, Saba and Sint Eustatius.

### Entries, by kind

| Kind | Examples | To |
|---|---|---|
| Province with a place or an address (81 entries) | `Noord-Holland, Amsterdam` (12), `Utrecht, Utrecht` (6), `Zuid-Holland, Den Haag`, `Gelderland, Hedel, Veldweg 31`, `Friesland, Sexbierum` | the province |
| Other spellings | `Noord Brabant` (10), `Zuid Holland` (9), `Noord holland` (7), `Overijsel`, `n.brabant`, `Zuid - Limburg`, `Midden Limburg` | the province |
| Other names | `Friesland` (8), `North Holland`, `South-Holland`, `Twente` (5, Overijssel) | name of the list |
| A city alone | `Amsterdam` (24), `Rotterdam` (12), `The Hague`, `Eindhoven`, `Maastricht`, `Enschede`, `Nijmegen`, `Lelystad` | its province |
| The country | `Nederland` (4), `Netherlands`, `Kingdom of the Netherlands` | (empty) |
| No state at all | `Altijd bij jou!`, `classic`, `joyradio` | (empty) |

The entries of the first kind were made by a rule: a value that starts
with the name of a province followed by a comma.

### Effect

Calculated with the 1193 stations: 237 stations are corrected by the
table (9 of them lose an invalid state), 373 get a code. Afterwards 389
of the 409 stations with a state have a code (16 today).

### Still open

- **Many values are a province with an address.** They come from one
  source that fills the field that way, new ones will appear. A general
  rule "text before the first comma is a name of the list" would catch
  them without an entry for each (also `Bayern, München, AAC` in Germany
  and `Lazio, Rome` in Italy). Not done, it would be a new rule in
  `src/rules/mod.rs`.
- Not in the file (20 stations): abbreviations with 2 letters (`NH`, `ZH`,
  `NB`, `Dr`), `Brabant` (also Belgium), `Emmen` (also Switzerland),
  `Burgenland` (wrong country), `Enkh`, `0`.

Tested like STATE_DE: every state value of the stations of BE and NL (182
values) added by `/json/add` to a local server ends with the calculated
state and code.

---

## STATE_GB: State replace entries for the United Kingdom

**Done only in part (2026-11-22)**, 48 entries in `etc/state-replace.csv`
and 2 more general ones (`Select a state`, `unknown`). **The biggest
values are not in the file, they need a decision, see "Open decision".**

### Data

All stations with `countrycode=GB` of de1.api.radio-browser.info on
2026-11-22: 1954 stations, 1312 without a state, 24 with a code, 130
different values.

The list has the four countries (`England`, `Scotland`, `Northern
Ireland`, `Wales [Cymru GB-CYM]`) and below them 217 units of local
government: counties, unitary authorities, metropolitan districts, the 32
London boroughs, Scottish council areas. Names with additions: `Bristol,
City of`, `Edinburgh, City of`, `Glasgow City`, `Durham, County`, and the
Welsh units with the Welsh name and a former code in brackets (`Swansea
[Abertawe GB-ATA]`, `Cardiff [Caerdydd GB-CRD]`).

**The list has no entry for Greater London and none for the metropolitan
and ceremonial counties.** `London, City of` (`GB-LND`) is only the
square mile in the centre.

### Entries, by kind

| Kind | Examples | To |
|---|---|---|
| Name of the list has an addition | `Wales` (22), `Cymru`, `Glasgow` (7), `Bristol` (6), `Edinburgh` (3), `County Durham`, `Caerphilly`, `Pembrokeshire`, `Western Isles` (Eilean Siar) | name of the list |
| Unit with a place | `Portsmouth, Hampshire`, `Ipswich, Suffolk`, `Kent, Maidstone`, `Swansea, Wales`, `England, Stoke-on-Trent` | the unit |
| A town alone | `Cambridge` (3), `Northampton` (3), `Chelmsford`, `Norwich`, `Bournemouth`, `oxford`, `Leyton` (Waltham Forest) | its county or authority |
| Several counties of England | `Bedfordshire, Hertfordshire and Buckinghamshire` (3), `Coventry and Warwickshire`, `Hereford and Worcester` | England |
| No state | `Great Britan & northern Ireland`, `Select a state`, `unknown` | (empty) |

### Effect

Calculated with the 1954 stations: 96 stations are corrected by the table
(4 of them lose an invalid state), 373 get a code. Afterwards 394 of the
643 stations with a state have a code (21 today). **249 stations keep a
state that is no name of the list.**

### Open decision

Values that are right and common, but have no entry in the list:

| Value | Stations |
|---|---|
| `London`, `London, England`, `Greater London`, `South London`, `Londyn`, `lond` | 162 |
| `West Midlands` | 24 |
| `Greater Manchester` | 13 |
| `Merseyside` | 9 |
| `Cheshire` (today Cheshire East and Cheshire West and Chester) | 8 |
| `West Yorkshire`, `South Yorkshire` | 13 |
| `Tyne & Wear`, `Tyne and Wear` | 5 |
| `Berkshire`, `Sussex`, `Humberside`, `North West`, `South East` | 7 |

Ways to handle them:

- **`England`**: right, has a code (`GB-ENG`), but the information "London"
  is lost for 162 stations.
- **`London, City of`** for the London values: keeps "London" and gives a
  code, but is wrong for nearly all of them, the City is a small part.
- **Leave them** (done for now): the state stays as it is, without a code,
  and is no name of the list.
- Add own entries to the list for these areas. That leaves the standard.

### Not in the file for other reasons (8 stations)

Wrong country of the station: `Dublin`, `New Jersey`, `Newcastle NSW`,
`Portsmouth NH`, `Bailiwick of Jersey`, `Guernsey`, `Isle of Man`.
Unclear: `Wes`, `English`.

---

## STATE_DK: State replace entries for Denmark

**Done (2026-11-22)**, 37 entries in `etc/state-replace.csv`.

### Data

All stations with `countrycode=DK` of de1.api.radio-browser.info on
2026-11-22: 220 stations, 153 without a state, 4 with a code, 43 different
values. Only `Nordjylland` (3) is a name of the list, nearly all other
values are towns.

The list has the five regions: `Hovedstaden`, `Sjælland`, `Syddanmark`,
`Midtjylland`, `Nordjylland`.

### Entries

| From | To |
|---|---|
| københavn (11), copenhagen (7), copenhague, fredensborg (3), frederiksberg, frederiksværk, gentofte, helsinge, helsingør, nivå, skovlunde | Hovedstaden |
| randers (3), aarhus, jutland; herning, hinnerup, holstebro, hvide sande, ringkøbing, viborg | Midtjylland |
| esbjerg (2), haderslev (2), faaborg, fyn, kolding, varde, vejle | Syddanmark |
| aalborg, hirtshals, nibe, north jutland | Nordjylland |
| bjæverskov, faxe, køge, rørvig, vordingborg | Sjælland |
| danmark, jylland | (empty) |

### Effect

Calculated with the 220 stations: 59 stations are corrected by the table
(2 of them lose an invalid state), 60 get a code. Afterwards 64 of the 69
stations with a state have a code (4 today).

### Still open

- **The town is replaced by the region**, `København` becomes
  `Hovedstaden`. The list has nothing below the regions. The information
  which town is lost.
- Not in the file: `Østjylland` (two regions), `Zeeland` (means Sjælland
  here, but is a province of the Netherlands), `Thorshavn` (Faroe
  Islands, wrong country).
- `Jylland` is removed, it is three regions.

Tested like STATE_DE: every state value of the stations of GB and DK (173
values) added by `/json/add` to a local server ends with the calculated
state and code.

---

## STATE_EU: State replace entries for the other countries of the EU

**Done (2026-11-22)**, 364 entries for 18 countries in
`etc/state-replace.csv` and 3 more general ones (`internet`, `Select One`,
`Select state`). With STATE_AT, STATE_DE, STATE_IT, STATE_FR, STATE_ES,
STATE_PT, STATE_BE, STATE_NL and STATE_DK all 27 countries of the EU are
done (STATE_CH and STATE_GB are no members). Made like STATE_AT, data of
de1.api.radio-browser.info of 2026-11-22.

### Numbers

Stations with a state, how many of them have a valid code today, and
after the entries and the rule for country and state (calculated):

| Country | Stations | With state | Code today | Entries | Corrected | Removed | Code after | Left without |
|---|---|---|---|---|---|---|---|---|
| BG Bulgaria | 328 | 117 | 47 | 6 | 19 | 4 | 112 | 1 |
| HR Croatia | 265 | 98 | 1 | 32 | 56 | 1 | 92 | 5 |
| CY Cyprus | 61 | 12 | 0 | 3 | 10 | 0 | 12 | 0 |
| CZ Czechia | 267 | 40 | 1 | 11 | 30 | 10 | 28 | 2 |
| EE Estonia | 127 | 48 | 0 | 4 | 4 | 1 | 45 | 2 |
| FI Finland | 134 | 41 | 2 | 7 | 13 | 7 | 34 | 1 |
| GR Greece | 1902 | 1151 | 9 | 159 | 1137 | 2 | 1144 | 13 |
| HU Hungary | 335 | 94 | 0 | 6 | 12 | 3 | 89 | 2 |
| IE Ireland | 196 | 79 | 2 | 4 | 7 | 2 | 77 | 2 |
| LV Latvia | 157 | 96 | 0 | 8 | 37 | 1 | 95 | 0 |
| LT Lithuania | 113 | 52 | 0 | 3 | 8 | 0 | 52 | 0 |
| LU Luxembourg | 31 | 9 | 0 | 5 | 6 | 0 | 9 | 0 |
| MT Malta | 16 | 1 | 0 | 1 | 1 | 0 | 1 | 0 |
| PL Poland | 941 | 391 | 31 | 73 | 285 | 14 | 374 | 6 |
| RO Romania | 849 | 169 | 6 | 19 | 120 | 7 | 163 | 5 |
| SK Slovakia | 137 | 28 | 0 | 9 | 25 | 13 | 12 | 3 |
| SI Slovenia | 126 | 35 | 0 | 1 | 1 | 1 | 2 | 32 |
| SE Sweden | 198 | 46 | 2 | 16 | 44 | 6 | 40 | 1 |

"Corrected" includes "removed" (country names like `Poland`, `Slovakia`,
`Czech Republic`, `Suomi`, and values that are no state).

### What the list has and what was done, per country

- **Greece**: the list has only the 13 regions, with transliterated names
  (`Attikí`, `Kentrikí Makedonía`, `Kríti`, `Nótio Aigaío`), and Ágion
  Óros. No station used such a name, all 168 values are towns, islands or
  English names (`Athens` 191, `Thessaloniki` 121, `Heraclion` 37,
  `Larisa` 35, `Patra` 34). Every town and island was assigned to its
  region. **The town is lost**: `Athens` becomes `Attikí`, `Thessaloniki`
  becomes `Kentrikí Makedonía`. This is the biggest change of all
  countries, 1137 stations.
- **Poland**: 16 voivodeships (`Małopolskie`, `Mazowieckie`). Towns
  (`Krakow` 98, `Warszawa` 23, `Warsaw` 14, `Wroclaw`), names of the area
  (`Małopolska`, `Mazowsze`, `Podkarpacie`), English (`Lesser Poland`,
  `Upper Silesia`) and spellings without Polish letters (`Slaskie`).
- **Romania**: 41 counties and `București`. `Bucharest` (62), `Bucuresti`
  (16), spellings without Romanian letters (`Constanta`, `Brasov`) and
  towns (`Timisoara` is Timiș, `Craiova` is Dolj).
- **Croatia**: the names of the list end in `županija` (`Splitsko-dalmatinska
  županija`), and `Grad Zagreb`. `Zagreb` (11), short forms (`Varaždinska`,
  `ISTRA`), towns, and 14 values that are a street address.
- **Sweden**: the names have the word `län` and the old code in brackets
  (`Stockholms län [SE-01]`, `Skåne län [SE-12]`). No station used such a
  name. `Stockholm` (16), `Skåne`, `Malmoe`, `Dalarna`, `Uppsala`.
- **Czechia**: regions (`Jihočeský kraj`) and districts. `Prague` (13) and
  `Praha` become `Praha, Hlavní město`, `Brno` becomes `Brno-město`.
- **Latvia**: `Riga` (25), `Rīgā` and `Рига` become `Rīga`. Towns become
  their municipality (`Talsi` is `Talsu novads`).
- **Bulgaria**: `Sofia City` (31), `Sofia - town` and `София` become `Sofia
  (stolitsa)` (`BG-22`, the capital).
- **Slovakia**: 8 regions (`Bratislavský kraj`). Towns become their region.
  13 of 28 values were the name of the country.
- **Cyprus**: Greek names transliterated, `Nicosia` becomes `Lefkosia`,
  `Limassol` becomes `Lemesos`.
- **Finland**: 19 regions in Finnish. English names with the Finnish one
  in brackets, `Tampere` (Pirkanmaa), `kuopio` (Pohjois-Savo).
- **Hungary, Ireland, Lithuania, Luxembourg, Estonia, Malta**: nearly all
  values were names of the list already, a few spellings and towns.

### Still open

- **Slovenia: 32 of 35 stations can not be corrected.** The list has the
  212 municipalities, the stations use the statistical regions
  (`Primorska` 14, `Osrednjeslovenska` 7, `Podravska`, `Gorenjska`), which
  are not in the list.
- **Bulgaria, `Sofia` (33 stations)** is a name of the list: the province
  `BG-23`, not the capital `BG-22` (`Sofia (stolitsa)`). Most of these
  stations will mean the city. Not changed, because a name of the list is
  not replaced by another name. An entry `sofia -> Sofia (stolitsa)` would
  do it.
- **Greece, Denmark, Slovakia, Poland: the town is replaced by a bigger
  unit**, because the list has nothing smaller. If the town is worth more
  than a valid state, these entries should not be rolled out. A field for
  the town does not exist.
- **Estonia**: `Tartu`, `Võru`, `Viljandi`, `Rakvere` exist twice in the
  list (town and rural municipality), no code is set.
- Sweden and Czechia have names with additions (`[SE-01]`, `Praha, Hlavní
  město`), see STATE_ES.
- Not in the file, as before: abbreviations with 2 letters, values that
  are right in another country (`Tripoli`, `Macedonia`, `Kiev`, `Belgrade`,
  `belfast`), areas of several units (`Dalmatia`, `Moravia`, `Oltenia`,
  `Transilvania`, `Häme`, `Záhorie`), and places that exist several times
  (`Agios Nikolaos`, `Lubień`).
- The assignment of towns to units was done from knowledge, not looked up
  one by one. A second look by somebody who knows the country is useful,
  most of all for Greece (159 entries).

Tested like STATE_DE: every state value of the stations of the 18
countries (549 values) added by `/json/add` to a local server ends with
the calculated state and code.

---

## STATE_US: State replace entries for the United States

**Done (2026-11-22)**, 596 entries in `etc/state-replace.csv`. Made like
STATE_AT, but most entries were derived by patterns, see below.

### Data

All stations with `countrycode=US` of de1.api.radio-browser.info on
2026-11-22: 7107 stations, 4651 with a state, 251 with a valid code, 738
different values. 59 values with 3229 stations are names of the list
already (`California` 476, `New York` 238, `Florida` 209).

The list has the 50 states, `District of Columbia` and the territories
(`Puerto Rico`, `Guam`, `Virgin Islands, U.S.`, ..), in English and
without additions.

### Entries, by kind

| Kind | Entries | Examples | To |
|---|---|---|---|
| City with the code of the state at the end | 423 | `New York NY` (56), `San Francisco CA` (22), `Boston MA` (21), `Chicago, IL` | the state |
| City with the name of the state at the end | 107 | `Miami, Florida` (17), `Chicago, Illinois`, `Asbury Park, New Jersey`, `Northern California` | the state |
| State first, then a place | 16 | `Pennsylvania (Philadelphia)` (11), `Florida, Tampa`, `LA - Louisiana` | the state |
| The capital | 3 | `Washington, DC` (18), `Washington DC`, `Washington, D.C.` | District of Columbia |
| A city alone, only if it is known for one place | 13 | `Chicago`, `Las Vegas`, `Detroit`, `Miami`, `Orlando`, `Brooklyn`, `The Bronx` | the state |
| Typos | 18 | `Tennesee`, `Virgina`, `Califonia`, `Kalifornien`, `NewYork` | the state |
| No state | 14 | `United States` (9), `America`, `N/A`, `State/Province`, `Liberty City`, `Vice City`, slogans of stations, an url | (empty) |

The first three kinds were found by patterns over all values (the value
ends with a code or a name of a state of the list, or starts with a
name), and then read through. Taken out by hand: `Fairbanks AL` and
`Detroit Lakes MI` (the city is in another state than the code says) and
`Georgia; Louisiana` (two states, removed).

### Effect

Calculated with the 7107 stations: 1236 stations are corrected by the
table (26 of them lose an invalid state), 4216 get a code. Afterwards 4467
of the 4652 stations with a state have a code (251 today).

### Still open

- **The codes alone are not in the file: `CA` (21), `NY` (19), `FL` (10)
  and 33 more, 144 stations.** They are the clearest values of all for the
  US, but an entry applies to every country, and two letters mean
  something else elsewhere (`CA` exists with ES, `PA` with BR, `CT` with
  AE, `MT` with GR). This is the strongest case for entries per country
  (`US:ca`, see STATE "Possible extensions").
- **The city is replaced by the state** for about 1200 stations, as in
  Greece and Denmark (STATE_EU). The list has nothing below the states.
- **596 entries for one pattern.** New values of the same form will
  appear with every new station. A rule in `src/rules/mod.rs` would fit
  better than entries: if the state ends with the code or the name of a
  subdivision of the country of the station, take that subdivision (same
  idea as "text before the first comma", STATE_NL). With it nearly all
  entries of the first three kinds could be deleted. Not done.
- Not in the file: cities that exist several times or in other countries
  (`Boston`, `Richmond`, `Kingston`, `Toledo`, `Peoria`, `San Francisco`,
  `Austin`, `cleveland`), wrong country of the station (`Tijuana BN`,
  `London, England`, `Colombo`, `Valparaíso`), unclear (`La.`, `Loui`,
  `DAL`, `col`).

Tested like STATE_DE: every state value of the stations of the US (738
values) added by `/json/add` to a local server ends with the calculated
state and code.

---

## STATE_EUROPE: State replace entries for the other countries of Europe

**Done (2026-11-22)**, 213 entries for 14 countries in
`etc/state-replace.csv` and 4 more general ones (`Web Radio`, `Web Radyo`,
`Choose One...`, `- None -`). Made like STATE_AT, data of
de1.api.radio-browser.info of 2026-11-22. With STATE_EU, STATE_CH and
STATE_GB every country of Europe that has stations with a state and
entries in the list is done.

### Numbers

| Country | Stations | With state | Code today | Entries | Corrected | Removed | Code after | Left without |
|---|---|---|---|---|---|---|---|---|
| RU Russia | 2477 | 726 | 10 | 122 | 697 | 22 | 685 | 22 |
| TR Turkey | 691 | 175 | 2 | 32 | 85 | 10 | 160 | 5 |
| UA Ukraine | 286 | 78 | 1 | 18 | 38 | 2 | 73 | 3 |
| AL Albania | 100 | 77 | 0 | 8 | 70 | 1 | 75 | 1 |
| RS Serbia | 358 | 54 | 1 | 6 | 38 | 13 | 39 | 3 |
| NO Norway | 124 | 41 | 16 | 4 | 9 | 1 | 40 | 0 |
| BA Bosnia and Herzegovina | 142 | 35 | 0 | 10 | 21 | 0 | 33 | 2 |
| BY Belarus | 59 | 25 | 0 | 5 | 24 | 3 | 21 | 1 |
| GE Georgia | 28 | 22 | 0 | 1 | 1 | 0 | 22 | 0 |
| AZ Azerbaijan | 36 | 12 | 0 | 1 | 12 | 0 | 12 | 0 |
| MD Moldova | 83 | 10 | 1 | 2 | 2 | 0 | 10 | 0 |
| IS Iceland | 26 | 5 | 0 | 2 | 4 | 3 | 2 | 0 |
| ME Montenegro | 43 | 3 | 0 | 1 | 1 | 1 | 2 | 0 |
| MC Monaco | 6 | 1 | 0 | 1 | 1 | 0 | 1 | 0 |

No entries: San Marino (both values are names of the list), North
Macedonia (see below). No stations with a state: Liechtenstein, Andorra,
Armenia, Faroe Islands, Isle of Man. No entries in the list at all:
Kosovo, Vatican, Gibraltar, Jersey, Guernsey.

### What the list has and what was done, per country

- **Russia**: 83 regions with transliterated names that no station uses:
  `Moskva`, `Sankt-Peterburg`, `Sverdlovskaja oblast'`, `Tatarstan,
  Respublika`, `Krasnodarskij kraj`. `Moscow` (188), `Moscow (Russia)`
  (136), `Москва` (86), `Saint-Petersburg` (72). Towns in Latin and
  Cyrillic letters were assigned to their region (`Екатеринбург` is
  `Sverdlovskaja oblast'`, `Sochi` is `Krasnodarskij kraj`).
- **Turkey**: the 81 provinces in Turkish. Many values are right already.
  `Istanbul` without the dot on the I (39) and `izmir` need an entry: the
  comparison without case does not make `I` and `İ` equal. Districts
  become their province (`Bandırma` is Balıkesir, `Tatvan` is Bitlis).
- **Ukraine**: names like `Lvivska oblast`, and `Kyiv`. `Kiev` (11) becomes
  `Kyiv`, towns become their oblast.
- **Albania**: `Tirana` (62) becomes `Tiranë`.
- **Serbia**: `Belgrade` (20) becomes `Beograd`, towns their district
  (`Niš` is `Nišavski okrug`).
- **Norway**: the list has the counties of 2020 to 2023 (`Viken`,
  `Innlandet`, `Vestfold og Telemark`) and two names in Sami:
  **`Trööndelage` for Trøndelag and `Romssa ja Finnmárkku` for Troms og
  Finnmark**. `Finnmark`, `Tromsø`, `Trøndelag` and `Hordaland` (Vestland)
  follow that.
- **Bosnia and Herzegovina**: only the two entities and Brčko. `Sarajevo`
  (8), `Tuzla` and the cantons become `Federacija Bosne i Hercegovine`.
- **Belarus**: `Minsk` (18) becomes `Gorod Minsk`. The names of the list
  mix Russian and Belarusian transliteration.
- **Georgia**: `Batumi` is `Ajaria`. **Azerbaijan**: `Baku` is `Bakı`.
  **Moldova**: `Pridnestrovie` is `Stînga Nistrului, unitatea teritorială
  din`. **Iceland**: `Reykjavík` is `Reykjavíkurborg`. **Monaco**: `Monte
  Carlo` is `Monte-Carlo`.

### Still open

- **Not touched on purpose: values of stations with `countrycode=RU` or
  UA that name occupied areas of Ukraine**: `Алушта` (2), `cremea`,
  `Геническ`, `Донбасс ДНР`, `Запорожская область`, `Донецк, ДНР`. The list
  has Crimea, Donetsk and Zaporizhzhia as parts of Ukraine (`UA-43`,
  `UA-14`, `UA-23`), so with `countrycode=RU` they can not get a code, and
  what to write there is not a question of spelling. Decision of the
  maintainer.
- **`Macedonia` (3 stations of North Macedonia)** is not removed: the same
  value exists for 2 stations of Greece, where it is a region.
- As in Greece and the US (STATE_EU, STATE_US), **the town is replaced by
  the region** for Russia, Turkey, Ukraine, Serbia and Bosnia.
- Names with additions (`Tatarstan, Respublika`, `Stînga Nistrului,
  unitatea teritorială din`), see STATE_ES.
- Not in the file, as before: values that are right in another country
  (`Brest`, `Semey`, `Washington`, `Norfolk`), areas of several units
  (`Altay`, `Volga`, `Karadeniz`, `Çukurova`, `Centralna Srbija`), places
  that exist several times (`Мирный`, `Yeniköy`, `Yenişehir`).
- The assignment of towns was done from knowledge, not looked up one by
  one, most of all for Russia (122 entries).

Tested like STATE_DE: every state value of the stations of the 16
countries (302 values) added by `/json/add` to a local server ends with
the calculated state and code. This also showed that uppercase Turkish
values (`ANKARA`, `İSTANBUL`) match the list.

---

## STATERULE: The state is always a name of the list, assign or remove

**Done (2026-11-22).** This package settles the open points of STATE,
STATE_ES, STATE_BE, STATE_NL, STATE_GB, STATE_EU, STATE_US and
STATE_EUROPE. Where their text says "not in the file", "open decision" or
"possible extension", this section is the newer one.

### Decided by the maintainer

- The list of `iso-codes` is the only source. If a name is written there
  in some way, that is the right way. Names are not cleaned.
- The country of the station is always known, so the server must use it to
  find the subdivision. No entries per country in the replace table.
- The field is narrow: if the content can be assigned in some way, assign
  it. If it can not be assigned, away with it.
- No politics, only the ISO standard.

### The rule (`align_state` in `src/rules/mod.rs`)

Runs when a station is added and with every check.

1. A code of the list in `iso_3166_2` decides the name of the state.
2. Otherwise the text of the state runs through the replace table. Not if
   the text is a name of the list for the country of the station already:
   an entry applies to every country, and `Arta` is a town in Greece and a
   region of Djibouti.
3. The text is searched in the entries of the list **for the country of
   the station** (`find_subdivision`):
   - as name, without case (`wien` for AT)
   - as code, short or complete (`CA` or `US-CA` for US, `BW` for DE, `86`
     for FR)
   - as part of a text: parts separated by `, ; / ( ) [ ] |` or ` - `
     that are a name, or a code in uppercase, and a code in uppercase after
     the last space. `Boston MA`, `Miami, Florida`, `Pennsylvania
     (Philadelphia)`, `Noord-Holland, Amsterdam`, `Chauvigny (86)`. If the
     parts name more than one entry (`Washington, DC`, `Portsmouth,
     Hampshire`), nothing is assigned by this step.
   Found: the station gets the code and the name of the list (`state-code`).
4. Not found: the state is removed (`state-unknown`).

Exceptions of step 4, where the state stays as it is:

- **Countries without an entry in the loaded list.** So a missing or short
  list removes nothing (somebody who runs the software with the old list
  of 25 entries only gets Austria and Germany cleaned). Kosovo, Vatican,
  Gibraltar, Jersey and Guernsey have no entries in `iso-codes`, 9
  stations.
- Stations without a country code.
- A name of the list that exists twice without a relation between the
  entries (`Tartu` and `Võru` in Estonia, town and rural municipality):
  the name is right, no code is set.

**Double names**: if a name exists twice in a country and one entry
belongs to the other (`Cantabria` is the region `ES-CB` and its only
province `ES-S`), the upper one is taken. For that the list has a third
column `parent`, written by `scripts/iso-3166-2-from-iso-codes.py` from
`iso-codes`. 23 of the 36 double names are such pairs.

### What follows from it

- **Entries per country are not needed.** The codes with 2 letters work by
  the country of the station: `CA`, `NY`, `FL` (144 stations of the US),
  `NH`, `ZH` (NL), `BW`, `SN`, `TH` (DE), `RM`, `FI` (IT). 175 stations in
  the data of 46 countries.
- **650 entries of the replace table were removed again**, the rule finds
  them: nearly all of the form "city, state" of the US and "province,
  place" of the Netherlands. 1129 entries are left. An entry is still
  needed for another language (`Bavaria`), a typo, a town alone
  (`Krakow`), and where the parts name two entries (`Washington, DC`).
- **A town is replaced by its region** where the list has nothing smaller
  (Greece, Russia, Poland, Denmark, the US). Wanted, see "Decided".
- **London and the counties of England that are not in the list** become
  `England` (17 entries added: `London`, `Greater London`, `West
  Midlands`, `Greater Manchester`, `Merseyside`, `Cheshire`, ..).
- **`Sofia`** stays the province `BG-23`: it is a name of the list, and a
  name of the list is not replaced. `Sofia City` becomes the capital
  `Sofia (stolitsa)`.
- **Names with additions** stay as the list has them.
- **Values of occupied areas of Ukraine**: with `countrycode=UA` they are
  assigned to the entry of the list (`Донецк, ДНР` becomes `Donetska
  oblast`). With `countrycode=RU` they are no subdivision of Russia in the
  list and are removed like every other value that can not be assigned
  (`Алушта`, `cremea`, `Геническ`, `Донбасс ДНР`, `Запорожская область`).
- **Slovenia**: the statistical regions (`Primorska`, `Osrednjeslovenska`)
  are not in the list and are removed, 33 of 35 stations.
- `Suisse Romande`, `Jylland`, `Dalmatia`, `Brabant`, `Franken` is now
  `Bayern` by an entry, values of another country (`Kielce` for a station
  of DE) and everything else that was listed as "not in the file" is
  removed by the rule.

### Effect

Calculated with all stations of the 46 countries that were fetched (all
of Europe and the US, 2026-11-22), 15320 stations with a state:

| | Stations |
|---|---|
| valid code today | 714 |
| valid code afterwards | 14693 |
| state removed | 625 (402 by an entry of the table, 223 by the rule) |
| name of the list without code | 2 |

The biggest groups that the rule removes: Slovenia 33, then single values
with 2 to 4 stations (`Brabant`, `Tripoli`, `Agios Nikolaos`, `Macedonia`,
`Tijuana BN`).

The countries outside of Europe and the US were done afterwards, see
STATE_WORLD for the numbers of the whole world.

### Known wrong assignments

The rule takes a text by its word. `Fairbanks AL` becomes `Alabama` and
`Detroit Lakes MI` becomes `Michigan`, although the towns are in Alaska
and Minnesota. Two stations.

### Tests

- Unit tests in `src/rules/mod.rs`: by code, by parts, more than one
  entry, double names with and without parent, removal and its
  exceptions, a name of the list is not replaced by the table.
- `scripts/sync-test-two-servers.sh`, `scripts/axum-stations-test.sh`,
  `scripts/language-length-test.sh`.
- The rule was written a second time, independently, as a script. Every
  state value of the stations of the 46 countries (2565 values) was added
  by `/json/add` to a local server with the files of the repository: state
  and code in the database are the same as the script calculates, for all
  of them. Removing the 650 entries did not change the result for any
  station.

### Still open

- (done) The countries outside of Europe and the US, see STATE_WORLD.
- The removed state is still in the history of the station, it can be
  looked up there.
- The replace table is not sorted by what is still needed: entries that
  only remove a value (`Germany`, `France`) are kept, although the rule
  removes them too. They still matter for a country without entries in
  the list.

---

## STATE_WORLD: State replace entries for the rest of the world

**Done (2026-11-22)**, 616 entries for 88 countries in
`etc/state-replace.csv` and 1 more general one (`online`). With STATE_EU,
STATE_EUROPE and STATE_US every country that has stations with a state
was looked at. Made like STATE_AT, data of de1.api.radio-browser.info of
2026-11-22, rules of STATERULE.

### Why

The rule removes a state that can not be assigned, in every country.
Without entries 4023 of the 9727 stations with a state in these 137
countries would have lost a state that is right but written differently
(`Kiangsu`, `Dubai`, `Sao Paulo`, `Bogotá`, `Tamil Nadu`).

### Numbers

137 countries, 9727 stations with a state: 173 have a valid code today,
9436 afterwards. 208 lose a state that can not be assigned, 83 are in
countries without entries in the list and stay as they are.

| Country | With state | Code today | Entries | Code after | Removed |
|---|---|---|---|---|---|
| CN China | 1544 | 0 | 50 | 1539 | 5 |
| MX Mexico | 1458 | 3 | 19 | 1449 | 9 |
| BR Brazil | 1133 | 50 | 29 | 1116 | 17 |
| AU Australia | 1102 | 71 | 17 | 1098 | 4 |
| CA Canada | 1018 | 3 | 10 | 1004 | 14 |
| CO Colombia | 359 | 1 | 47 | 354 | 5 |
| AR Argentina | 346 | 2 | 37 | 344 | 2 |
| AE United Arab Emirates | 246 | 0 | 4 | 244 | 2 |
| PE Peru | 193 | 1 | 14 | 189 | 4 |
| IN India | 166 | 1 | 24 | 163 | 3 |
| CL Chile | 158 | 0 | 50 | 154 | 4 |
| ID Indonesia | 155 | 2 | 38 | 151 | 4 |
| NZ New Zealand | 134 | 26 | 20 | 130 | 4 |
| ZM Zambia | 77 | 0 | 19 | 76 | 1 |
| ZA South Africa | 76 | 2 | 6 | 70 | 6 |
| EC Ecuador | 72 | 1 | 6 | 72 | 0 |
| AO Angola | 59 | 0 | 15 | 58 | 1 |
| DO Dominican Republic | 59 | 0 | 5 | 57 | 2 |
| PH Philippines | 59 | 1 | 11 | 57 | 2 |
| TH Thailand | 55 | 0 | 7 | 54 | 1 |
| VE Venezuela | 53 | 0 | 8 | 52 | 1 |
| CI Côte d'Ivoire | 52 | 0 | 8 | 51 | 1 |
| JP Japan | 52 | 1 | 2 | 51 | 1 |
| BO Bolivia | 50 | 1 | 4 | 50 | 0 |
| CM Cameroon | 50 | 0 | 13 | 48 | 2 |
| UY Uruguay | 44 | 0 | 3 | 44 | 0 |
| MW Malawi | 42 | 0 | 2 | 42 | 0 |
| NG Nigeria | 41 | 1 | 5 | 40 | 1 |
| DZ Algeria | 38 | 0 | 7 | 35 | 3 |
| LB Lebanon | 33 | 0 | 7 | 27 | 6 |
| KR South Korea | 30 | 0 | 7 | 30 | 0 |
| GH Ghana | 29 | 0 | 9 | 27 | 2 |
| PK Pakistan | 28 | 0 | 1 | 28 | 0 |
| SA Saudi Arabia | 28 | 0 | 4 | 28 | 0 |
| SV El Salvador | 26 | 0 | 1 | 24 | 2 |
| EG Egypt | 25 | 0 | 1 | 25 | 0 |
| GT Guatemala | 25 | 0 | 4 | 24 | 1 |
| UG  | 25 | 0 | 0 | 25 | 0 |
| 99 more countries | 587 | 6 | 102 | 406 | 98 |

**The whole world** (183 countries with stations that have a state, 25047
stations): 887 have a valid code today, 24125 afterwards, 837 lose their
state, 85 stay without a code.

### Change of the rule

A part of a text may be a spelling that the replace table knows
(`find_subdivision` in `src/rules/mod.rs`). `Torreón, Coahuila` is found
with one entry `coahuila -> Coahuila de Zaragoza`, and `Bahía Blanca,
Pcia. de Buenos Aires` with one for `pcia. de buenos aires`. Without it
every town of Mexico and Argentina would need its own entry.

### What the list has, for the big countries

- **China**: names with the kind of the unit (`Jiangsu Sheng`, `Beijing
  Shi`, `Nei Mongol Zizhiqu`, `Hong Kong SAR`). No station used them. Most
  values are the old postal spelling (`Kiangsu` 119, `Shantung` 108,
  `Hopei` 102, `Chekiang`, `Szechuan`, `Kwangtung`), some Pinyin
  (`Zhejiang`, `Jilin`) and some Chinese characters.
- **Mexico**: `Coahuila de Zaragoza`, `Michoacán de Ocampo`, `Veracruz de
  Ignacio de la Llave`, `México` for the state and `Ciudad de México`.
  `Mexico City`, `Distrito Federal` and `CDMX` become `Ciudad de México`.
- **Brazil**: `Sao Paulo (Brazil)` (70) and `Sao Paulo` (33) without the
  tilde, the same for `Goias`, `Parana`, `Paraiba`, `Ceara`.
- **Colombia**: `Bogotá` (75) becomes `Distrito Capital de Bogotá`, towns
  their department.
- **Argentina**: `Ciudad Autónoma de Buenos Aires` and `Buenos Aires` are
  two entries. `CABA`, `Capital Federal` and `Ciudad de Buenos Aires` are
  the city, `Provincia de Buenos Aires` the province.
- **United Arab Emirates**: `Dubai` (242) becomes `Dubayy`, `Abu Dhabi`
  becomes `Abū Z̧aby`.
- **India**: names with length marks (`Tamil Nādu`, `Mahārāshtra`,
  `Karnātaka`, `Gujarāt`). The usual spellings without them need entries.
- **Peru**: the names of the list are partly Quechua (`Amarumayu` for
  Amazonas, `Apurimaq`, `Hunin` for Junín, `Lima hatun llaqta`).
- **Israel, Saudi Arabia, Egypt, Jordan, Lebanon, Kuwait, Qatar, Oman**:
  Arabic names in transliteration (`Tall Abīb`, `Al Quds`, `Ar Riyāḑ`,
  `Makkah al Mukarramah`, `Al Qāhirah`, `Bayrūt`). For Israel too.
- **South Korea**: `Seoul-teukbyeolsi`, `Busan-gwangyeoksi`, `Gyeonggi-do`.
- **Thailand**: `Bangkok` is `Krung Thep Maha Nakhon`.
- **Philippines**: Manila and the cities around it are `National Capital
  Region`.
- **Canada, Australia, New Zealand**: nearly everything was right
  already, a few towns and `Québec` with accent.

### Still open

- **`Tripoli`** has no entry: it is a town in Lebanon (5 stations), Libya
  (2) and Greece (3), and one entry can only have one target. The state of
  these stations is removed. Same for `Villanueva` in Colombia. This is
  the one case where the country of the station alone does not help,
  because the text is not in the list for any of them.
- **`Singapore` (13 stations)** is removed: the list has five districts
  and no entry for the whole city.
- As in Europe and the US, **the town is replaced by a bigger unit**, and
  the name is the one of the list, which can look unfamiliar (China, the
  Arabic speaking countries, Peru, South Korea).
- **The assignment of towns was done from knowledge**, not looked up one
  by one. Where it was not clear there is no entry and the state is
  removed. A second look is useful for China, Colombia, Chile, Indonesia,
  Zambia, Cameroon and Angola.
- Stations with the country `UM` (United States Minor Outlying Islands)
  have codes of US states as state (`TX`, `MN`). Wrong country of the
  station, the state is removed.
- 85 stations are in countries without entries in the list or have no
  country code. Their state stays as it is.
- New values will appear with new stations. The numbers above are a
  snapshot. A metric for removed states (source `state-unknown`, see
  MET-3) would show when the table needs new entries.

### Tests

- The independent script of the rules (see STATERULE) and the server
  agree for every state value of all 183 countries: 4150 values added by
  `/json/add` to a local server with the files of the repository.
- Unit tests, `scripts/axum-stations-test.sh` (618 checks),
  `scripts/sync-test-two-servers.sh`.

---

## ISOLIST: ISO 3166-2 list of iso-codes, state by rule instead of hourly SQL

**Done (2026-11-22).**

### Decided by the maintainer

- The standard for the name of a state is the ISO 3166-2 list of the
  Debian / Ubuntu package `iso-codes`. It is the only list that is nearly
  complete and can be used with little effort. The old own list had the
  names in English, `iso-codes` has them in the language of the country.
- The hourly SQL `calc_country_subdivision_field` is replaced by a rule
  that runs for every station with its check, where the other corrections
  happen. So not all entries of the list run through the database every
  hour.

### What iso-codes contains (version 4.18.0)

- 5046 entries for 200 countries, several levels (1456 have a `parent`,
  e.g. `IT-BZ` Bolzano below `IT-32`).
- Names in the language of the country or transliterated: `Bayern`,
  `Lombardia`, `Genève`, `Moskva`, `Al Qāhirah`, `Beijing Shi`. Some with
  additions: `Catalunya [Cataluña]`, `Praha, Hlavní město`, `London, City
  of`.
- 36 names exist twice in their country (AZ, BD, ..). The rules set no
  code for them.
- The longest name has 51 characters.

### Done

- `scripts/iso-3166-2-from-iso-codes.py` writes `etc/iso_3166_2.csv` from
  `/usr/share/iso-codes/json/iso_3166-2.json` (`apt install iso-codes`),
  names as they are, sorted by code. Run it again after an update of the
  package and commit the file. The file has all 5046 entries now (25
  before, which are unchanged).
- Migrations `20261122_230000_Change_Station_Subcountry` and
  `20261122_230001_Change_StationHistory_Subcountry`: `Subcountry` is
  `VARCHAR(250)` instead of `VARCHAR(50)`, like `Country`. The collations
  are written out as the columns have them (`Station`:
  `utf8mb4_unicode_ci`, `StationHistory`: `utf8mb4_bin`, looked up in a
  local database).
- Rule in `normalize_station` (`src/rules/mod.rs`): a station with a code
  of the list gets the name of the list as state. Source `state-code`,
  which now means "state and code aligned by the ISO list" in both
  directions (code from country and state, see STATE, or state from the
  code).
- `calc_country_subdivision_field` is removed (cleanup, database layer,
  trait). That was two things: the names by code, and the hourly `UPPER()`
  of the codes in `Station` and `StationHistory`. Codes are uppercased on
  every way into the database since NORM, the rule `country-normalize`
  catches old rows with the check.
- This finishes CS-5 and CTRY-2 for the state. `calc_country_field`
  (country name) is still hourly SQL, see CTRY.

### What changes in behaviour

- A new name in the list reaches a station with its next check (about a
  day), not within an hour.
- The change is in the history with source and derived change uuid. Old
  history entries are not rewritten anymore, they keep the name of their
  time.
- Stations that are never checked keep their state.

### Rollout

- **The list of production must be replaced** (`iso-3166-2-list`, today
  probably at db.radio-browser.info), otherwise nothing of this has an
  effect.
- **First check round: many changes.** Calculated with `/json/states` of
  the real server (3997 values, 25130 stations with a state): 801 values
  with 11848 stations already are a name of the list and get a code, one
  change `state-code` each. Stations that have a code and an English name
  get the name of the list, also with additions (`Catalunya [Cataluña]`).
- English names without a code stay until there are entries in the state
  replace table (like STATE_AT, country by country). The biggest values
  that do not match: `Sydney NSW` (AU, 397), `Bavaria` (DE, 279), `North
  Rhine-Westphalia` (DE, 248), `Dubai` (AE, 230), `Athens` (GR, 191),
  `Moscow` (RU, 188).
- `replace_tables_hash` changes with the new list.

### Tests

- Unit tests: a known code sets the name (also over an entry of the
  replace table), lowercase code, a second run changes nothing, a static
  entry without code does not flap, the list of the repository can be
  loaded and fits into the columns.
- A database of the version before is migrated, a station with the name
  of 51 characters can be added by code and by name.
- `scripts/sync-test-two-servers.sh`: a station with a code and another
  name (written past the rules) gets the name of the code by the check on
  both servers with the same change uuid.
- `scripts/axum-stations-test.sh`, `scripts/language-length-test.sh`.
- Unit test for `etc/state-replace.csv`: every replacement is a name of
  the list or empty, keys are lowercase and unique.
- Every state value of the stations of AT, DE and CH (245 values) added by
  `/json/add` to a local server with both files: state and code in the
  database are as calculated.

### Still open

- Names with additions in brackets or after a comma are taken as they
  are. A user who types `Catalunya` does not match `Catalunya [Cataluña]`.
  Could be handled by entries in the replace table or by a cleaned second
  name per entry.
- The levels are not used: a station with a province does not get its
  region.
- `/json/states` lists every state text of the stations, not the list.

---

## BATCH: Write in batches, split a failing batch

**Result of a discussion with the maintainer (2026-12-03). No code yet.**
Under "Decided" is only what the maintainer said himself. Everything under
"Proposed details" was suggested and he did not object, confirm it when
implementing.

### Problem

- A batch that is written in one transaction fails as a whole if one entry
  is broken. The maintainer had this with station changes: 100 at once,
  one broken, 100 stations did not get through. Since 0.7.49 the check
  writes station by station because of that.
- The pull still writes in batches. If one entry of a batch can not be
  written, the pull of that server ends with an error and starts at the
  same position the next time. It never gets past that entry. LANG
  describes a real case (`Data too long for column 'Language'`).
- The tag cache is written the other way round: every changed counter is
  an own statement with an own connection and an own commit.

### Decided

- **A failing batch is split in half and tried again**, until the broken
  entry is alone. Everything else is written.
- **Priority inside this package: the tag cache first, the changes of the
  pull last.**
- **The order of changes matters.** A change must never be applied after a
  newer change of the same station.

### What exists

- **Tag cache** (`refresh_cache_items` in `src/refresh/mod.rs`, also used
  for `LanguageCache`): runs every `update-caches-interval` (default
  `2mins` in the code, `5mins` in `etc/config-example.toml`). Reads the
  tags of all stations, compares with the table, then `remove_from_cache`
  (one statement), `update_cache_item` (one statement and one connection
  per changed item) and `insert_to_cache` (`exec_batch`). No transaction
  around it.
- **Pull** (`pull_server` in `src/pull/mod.rs`):
  - changes: chunks of `insert_chunksize = 2000` (fixed in the code),
    `insert_station_by_change` writes a chunk in one transaction, the
    position (`set_pull_server_lastid`) is stored after the chunk
  - checks: same chunks, `insert_checks` and
    `update_station_with_check_data`, each in an own transaction, position
    by `set_pull_server_lastcheckid`. Stations that are missing locally are
    fetched and inserted in one call
  - clicks: chunks of 5000, `insert_clicks`
  - every error ends the pull of that server (`?`), `pull_worker` writes
    `Error pulling from '..'` and goes on with the next server
- **Check** (`src/check/check.rs`): writes the result of every station
  alone ("station by station, so a single failing station does not block
  the others").
- **A change is a complete record of the station.**
  `insert_station_by_change_internal` inserts the station if it does not
  exist and overwrites all fields otherwise. Changes that are in the
  history already are skipped. A later change of a station does not build
  on an earlier one.
- Retrying is safe: `insert_station_by_change` skips changes that exist,
  `insert_checks` ignores checks that exist.

### Proposed details (suggested, maintainer did not object, confirm when implementing)

**One function for all places**

- A generic function: a list of items, a function that writes a list in
  one transaction, and a callback for a broken item.
  - Try the whole list.
  - If it fails and the list has more than one item: split in half, first
    the left half, then the right half. The order of the items is kept.
  - If it fails and the list has one item: call the callback with the item
    and the error, go on.
- The code that writes exists once. Only the size of the list changes.
- Every attempt is an own transaction. A failed attempt is rolled back
  completely, nothing is written twice.
- One broken item in a batch of n costs about 2 * log2(n) more attempts.

**Only data errors are isolated**

- An error of the database about the content (`Data too long`, wrong
  value, duplicate key, foreign key) is a data error: isolate the item.
- An error of the connection (database not reachable, timeout) is not:
  every single attempt would fail and everything would be skipped. End
  the job like today.
- A limit as second protection: if more than `batch-max-broken` items
  (configurable) of one run are broken, end the job. Then something bigger
  is wrong.

**A broken item must be visible**

- Log entry with the kind, the uuid and the text of the error, once per
  item.
- A table as record, e.g. `BrokenItem(Kind, Server, Uuid, StationUuid,
  Error, Time)`. It is a log for the maintainer, not a waiting room:
  nothing is written again from it automatically (see BATCH-4).
- A metric per kind (see MET), so it shows in Grafana.
- Cleanup deletes old entries of the table after a configurable time.

**Chunk sizes are options**

`insert_chunksize` of the pull is fixed in the code. Make it configurable
with the ground rule for limits.

### BATCH-0: The function and its tests

- The function in an own small module, without database.
- Unit tests: nothing broken, one broken at the start, in the middle, at
  the end, several broken, everything broken, connection error ends the
  job, the order of the written items is the order of the input, the limit
  ends the job.

### BATCH-1: Tag cache and language cache (most important)

- `refresh_cache_items` writes deletes, updates and inserts of one run in
  one transaction, updates with `exec_batch`. One commit per run instead
  of one per changed item, and readers never see a half state.
- The cache is derived and calculated new with every run. All or nothing
  is the wanted behaviour here: if the transaction fails, the old state
  stays and the next run tries again.
- Protection against one item that fails every time and would freeze the
  cache: if the transaction fails with a data error, write the items one
  by one like today and report the broken one. No splitting needed, the
  simple fallback is enough for this small table.
- Metric: duration of the run and number of failed runs (see MET-1).

### BATCH-2: Checks of the pull

- `insert_checks` and `update_station_with_check_data` of a chunk through
  the function. Checks are independent facts, a broken one is recorded and
  skipped.
- The position (`set_pull_server_lastcheckid`) moves on when the chunk is
  done, including recorded broken items.
- The block that fetches missing stations: one station that can not be
  inserted must not stop the checks of the others.

### BATCH-3: Results of the own check (only if measured)

- The check could write in batches again and split a failing batch: the
  speed of batches and the isolation of today.
- Only worth it if writing the results takes a relevant part of a check
  run. Measure first (MET-1, MET-2). If not, leave it as it is.

### BATCH-4: Changes of the pull (least important)

- `insert_station_by_change` of a chunk through the function. Left half
  before right half, so all changes that can be written are written in
  their order. Exactly the broken change is left out.
- The position (`set_pull_server_lastid`) moves on when the broken change
  is recorded.
- **A recorded change is never applied later automatically.** A newer
  change of the same station may have been applied in the meantime, the
  old state would overwrite the new one. If a manual retry is ever
  wanted: store the change uuid the station has at the moment of the
  failure, and apply the recorded change only if the station still has
  exactly that change uuid.
- What a left out change means:
  - The station is right again with its next change, because every change
    is a complete record.
  - Its entry is missing in the history of this server.
  - Until the next pulled change of the station, `derive_change_uuid` of
    this server starts from another previous change than the other
    servers. Automatic changes of that station get other uuids here. Not
    nice, no damage.
- Not proposed: hold back all later changes of a station after a broken
  one. The order per station would be complete, but the station would
  stay old until the maintainer acts.

### Open decisions

- **`update-caches-interval`**: counters of tags move slowly. A longer
  default (15 to 30 minutes) was suggested, not decided.
- **Name and place of the table for broken items**, and how long entries
  are kept.
- **`batch-max-broken`**: which default.
- **Clicks of the pull**: not part of this package, because CLICKS removes
  the sync of single clicks. If CLICKS is not done, add them here.

### Not part of it

- `sync_votes`: removed by V.
- The exchange of slots between servers (V-3, CLICKS, TAGV-3): a slot must
  arrive completely or not at all. A slot that is stored in part would
  give different sums on different servers.
- The delete jobs of the cleanup: a single entry practically never fails
  because of its content there.
- Other storage engines for the cache tables. Asked by the maintainer and
  assessed: a `TEMPORARY TABLE` belongs to one connection, the API would
  not see it. The `MEMORY` engine locks the whole table while the refresh
  writes, is empty after a restart of the database and makes trouble with
  replication. The table is in the buffer pool of InnoDB anyway, nothing
  to gain. And every trick of an engine would have to be rebuilt for
  PostgreSQL (PG).

### Also found

- `refresh_cache_items` compares the length of an item with `<`
  `max-cache-item-len`. An item with exactly that length is not cached.
  The docs of the option say "max".
- Tags that are too long for the cache stay on their stations but are not
  in `/json/tags`.

---

## SEQ: Order of changes per station

**Idea from the discussion about BATCH (2026-12-03). Lowest priority, only
when needed.** Needed when a recorded change should be applied later, or
when several servers accept changes and deliver them in different order.

### Problem

- A pulled change carries nothing that tells how old it is. The API sends
  `lastchangetime`, but `From<StationHistoryCurrent> for
  StationChangeItemNew` (`src/pull/mod.rs`) drops it, and the pulling
  server writes its own time (`Creation=UTC_TIMESTAMP()`).
- The only order is the order in the list of the source server
  (`StationChangeID`).
- So a server can not tell whether a change is older than the one it has
  applied already.

### Proposal

- A counter per station. Every new change gets the number of the previous
  one plus one. Stored in `Station` and `StationHistory`, exported as an
  additive field in `/json/stations/changed`.
- The pull applies a change only if its number is higher than the current
  one of the station. If two servers gave the same number at the same
  time, the change with the greater change uuid wins, so every server
  decides the same.
- Changes without a number (old servers, old history) are handled like
  today.
- Possible later step: also send the uuid of the previous change. Then a
  server sees gaps, a change in between that it does not have.
  `derive_change_uuid` uses the previous change already, it is only not
  transferred.

### Not proposed

- Keep the time of the source server instead of a counter. Quick to build,
  the field arrives already. But it depends on the clocks of the servers,
  and two changes in the same second can not be ordered.

---

## CSV: csv that spreadsheet programs open correctly

**Result of a discussion with the maintainer (2026-12-04). No code yet.**
Under "Decided" is only what the maintainer said himself. Everything under
"Proposed details" is a suggestion, confirm it when implementing.

### Problem

- People want the stations in a spreadsheet. The csv of the API does not
  open correctly in Excel by a double click:
  - Excel does not recognize UTF-8 without a mark at the start of the
    file. Names with umlauts or in Cyrillic, Arabic or Chinese script
    become garbage.
  - A German Excel expects semicolons. A file with commas ends up in one
    column.
- The maintainer asked whether a further format like OpenDocument or xlsx
  should be offered next to csv.

### Decided

- **If csv can be improved with marks so that it is recognized more
  easily, that is done.**
- No further format at every endpoint for now (see "Not part of it").

### What exists

- csv is written in many places, each with `csv::Writer::from_writer` and
  the defaults (comma, no mark at the start):
  - lists of stations: `ListWriter::Csv` in `src/api_axum/stations.rs`
  - changes, checks, clicks: `RowWriter::Csv` in `src/api_axum/rows.rs`
  - countries, languages, states, codecs, tags, check steps and others:
    `serialize_..csv` functions in `src/api/data/`
- Content type `text/csv; charset=utf-8`. Excel ignores the charset of the
  header when it opens a saved file.
- The answer cache builds its key from path, query and body, so answers
  with different parameters are cached apart.

### Proposed details

**Two optional parameters, only for the format csv**

- `spreadsheet=true`: the answer is made for a spreadsheet program.
  - It starts with the UTF-8 mark (byte order mark, the three bytes
    `EF BB BF`). Excel then reads the file as UTF-8.
  - Cells that a spreadsheet program would run as a formula are made
    harmless, see below.
- `delimiter`: `comma` (default), `semicolon` or `tab`. As a word, not as
  the character, a `;` in a query string is treated as a separator by some
  programs.
- Without the parameters the answer stays byte for byte what it is today.
  Known reader that depends on it: the Radio Browser module of VLC
  (`modules/services_discovery/radio.c`, in the main branch of VLC since
  August 2025) parses the CSV output with a parser of its own.
  Programs that read the csv must not see a mark or another separator.
- There can not be one switch "for Excel": which separator Excel expects
  depends on the language of the installation. An English Excel wants
  commas, a German one semicolons.
- Other formats ignore both parameters.

**Formulas in cells**

- A spreadsheet program treats a cell that starts with `=`, `+`, `-` or
  `@` as a formula. Names, tags and addresses of stations are entered by
  anybody (`add`). A station named like a formula would be executed when
  somebody opens the csv, including formulas that load something from
  another server.
- This exists today for everybody who opens the csv in a spreadsheet. A
  mode that invites to do exactly that should not make it worse.
- With `spreadsheet=true` a cell that starts with one of these characters
  (also after a tab or a line break at the start) gets a single quote in
  front. That is the usual way, the program then shows the text.
- Only with the parameter: it changes the data, a program that reads the
  csv must get the real values.

**One place for the settings**

All csv writers get their settings from one function (separator, mark,
making cells harmless), so that no endpoint is forgotten and a new one
gets them for free.

### CSV-1: Parameters and writers

- Read `spreadsheet` and `delimiter` where the format is csv.
- One function that builds the csv writer and one that makes a cell
  harmless, used by `ListWriter`, `RowWriter` and the `serialize_..csv`
  functions.

### CSV-2: Tests

- Without parameters the answer of every csv endpoint is byte for byte
  the same as before.
- With `spreadsheet=true` the answer starts with `EF BB BF`.
- `delimiter=semicolon` and `tab` separate with that character, and a
  value that contains it is quoted.
- A station named `=1+1` (and one starting with `+`, `-`, `@`) is
  written with a single quote in front with `spreadsheet=true`, and
  unchanged without.
- Unknown values of `delimiter` are refused with a clear message.

### CSV-3: Docs

- `static/docs.hbs`: both parameters at the output formats.
- The recipe "Open stations in a spreadsheet" (DOCPAGE) uses them: one
  link for an Excel that expects commas, one for semicolons.
- The OpenAPI file lists them at the entries for the other formats
  (OPENAPI).
- `CHANGELOG.md`.

### Open decisions

- **Names of the parameters** (`spreadsheet`, `delimiter`).
- **The pre generated lists of FILES**: they are only written for the
  default parameters. A csv for spreadsheets as a file too?

### Not part of it

- **OpenDocument (ods) or xlsx as a format of every endpoint.** Assessed
  and not proposed: both are zip archives with xml and need a new
  dependency, the usual libraries build the file in memory while the
  lists are streamed with constant memory today, and the answer cache
  only stores text (`store` in `src/api_axum/cache.rs` keeps an answer
  only if it is valid UTF-8), so a binary answer would be built again for
  every request.
- **If a real spreadsheet file is wanted later**: not per request, but
  one file written once a day next to the backup and offered at
  backups.radio-browser.info. It does not load the API and fits the recipe
  "Get all stations".

---

## NDJSON: Output format JSON Lines, one station per line

**Wanted by the maintainer (2026-12-06). No code yet.** Everything under
"Proposed details" is a suggestion, confirm it when implementing.

### Decided

- A further output format: JSON Lines (also called NDJSON). The maintainer
  did not know it before, finds it simple to implement and wants it.
- No further playlist formats. `m3u`, `pls` and `xspf` exist and are good.
- **One name, no synonym.** Two names for the same format would be two
  tracks to maintain. The maintainer left the choice to the more common
  name: `ndjson`. It is the name the usual content type carries
  (`application/x-ndjson`) and the one used by APIs that stream. `jsonl`
  is more common as the ending of files. The docs mention "JSON Lines"
  and "jsonl" once, so that people who search for those words find it.

### What it is

The same objects as in the `json` format, but one object per line and
nothing around them: no brackets, no commas between the objects.

```
{"stationuuid":"..","name":"..", ...}
{"stationuuid":"..","name":"..", ...}
```

### Why

- A client can work on the answer line by line and never has to hold the
  whole list in memory. The complete list of stations has about 64 MB as
  json (see API).
- Tools for data read it directly (`jq`, pandas, DuckDB and others).
- It is text, so the answer cache and the pre generated lists (FILES) can
  handle it like json.

### What exists

- Lists of stations are written by `ListWriter` in
  `src/api_axum/stations.rs`, one variant per format, station by station.
  The variant for json writes `[`, the objects with commas, `]`.
- `RowWriter` in `src/api_axum/rows.rs` does the same for changes, checks
  and clicks.
- The content type of a format: `src/api_axum/stations.rs` and
  `content_type_for_path` in `src/api_axum/other.rs`.
- `list-files-formats` names the formats that are written as files.

### Proposed details

- Name of the format in the path: `ndjson`, e.g. `/ndjson/stations`.
- Content type `application/x-ndjson; charset=utf-8`.
- Every line is exactly the object the `json` format has for that entry,
  same fields, same values. Lines end with `\n`. An empty list is an empty
  answer.
- For every endpoint that answers with a list in json: stations, changes,
  checks, clicks, and the small lists (countries, languages, tags and so
  on) for the sake of one rule. Not for answers that are one object
  (`stats`, `config`, `vote`).
- `list-files-formats` accepts `ndjson`.
- The parameters of lists work as in json.

### NDJSON-1: Writers

A variant in `ListWriter` and in `RowWriter`, the small lists, the content
type.

### NDJSON-2: Tests

- Every line is valid json on its own.
- The lines of an answer are equal to the elements of the json answer of
  the same request, in the same order.
- An empty list gives an empty answer.

### NDJSON-3: Docs

Output formats in `static/docs.hbs`, the entries for the other formats in
the OpenAPI file (OPENAPI), `CHANGELOG.md`. The recipe "Get all stations"
(DOCPAGE) can name it for who works on the list with a program.

### Open decisions

- **Which endpoints**: all lists (proposal) or only the large ones.

---

## GEOJSON: Output format GeoJSON for maps

**Wanted by the maintainer (2026-12-06). No code yet.** Everything under
"Proposed details" is a suggestion, confirm it when implementing.

### Decided

- A further output format: GeoJSON.
- **Start small: only the most important fields per station.** Fields can
  be added later if that is not enough, taking one away later would break
  users.
- **The data in the database is made valid (GEOVAL), then the format only
  selects stations with a position.** So `limit` counts points and the
  writer has nothing to leave out.

### What it is

A standard format for places on a map. Tools for maps (Leaflet, QGIS,
uMap and others) show such an answer without any conversion: one link
gives a map of the stations of a region.

```
{"type":"FeatureCollection","features":[
 {"type":"Feature",
  "geometry":{"type":"Point","coordinates":[16.37,48.21]},
  "properties":{"stationuuid":"..","name":"..", ...}}
]}
```

### What exists

- A station has `geo_lat` and `geo_long`, both optional
  (`src/api/data/station.rs`).
- The search has `has_geo_info` and the search by distance (`geo_lat`,
  `geo_long`, `geo_distance`).
- `ListWriter` writes lists of stations station by station.

### Proposed details

- Name of the format in the path: `geojson`, only for lists of stations.
- Content type `application/geo+json`.
- One point per station. **The order in `coordinates` is longitude, then
  latitude.** That is what the standard says, and the usual mistake.
- The format selects only stations with a position, like
  `has_geo_info=true` does in the search (`GeoLat IS NOT NULL AND GeoLong
  IS NOT NULL`). After GEOVAL "has a position" means "has a valid
  position", so nothing has to be checked while writing and `limit=100`
  gives 100 points if there are that many.
- `properties`, with the names the json format uses: `stationuuid`,
  `name`, `url`, `url_resolved`, `homepage`, `favicon`, `tags`,
  `countrycode`, `codec`, `bitrate`, `lastcheckok`.
- Written as a stream like the other formats: the head, one feature per
  station, the end.
- It is text, so the answer cache and FILES can handle it.
- CORS is open already, so a map on another site can load the link.

### GEOJSON-1: Writer

A variant in `ListWriter`, the content type.

### GEOJSON-2: Tests

- The answer is valid GeoJSON: a `FeatureCollection`, every feature a
  `Point` with two numbers in the valid range.
- A station with a known position has longitude first.
- Stations without a position are not in the answer, and `limit` counts
  the stations with a position.
- No station with a position gives an empty `FeatureCollection`.
- `properties` has exactly the fields listed above.

### GEOJSON-3: Docs

Output formats in `static/docs.hbs`, the OpenAPI file, `CHANGELOG.md`.
Later a recipe "Stations on a map" (DOCPAGE has seven recipes for now).

### Open decisions

- **Name of the format** (`geojson`).

---

## GEOVAL: Only valid positions in the database

**Wanted by the maintainer (2026-12-06), came up with GEOJSON. No code
yet.** Everything under "Proposed details" is a suggestion, confirm it
when implementing.

### Problem

- Nothing checks the position of a station when it is stored. `GeoLat`
  and `GeoLong` are two `DOUBLE NULL` columns, any number fits.
- The queries carry the check instead: the search by distance adds
  `GeoLong>=-180 AND GeoLong<=180 AND GeoLat..` to its condition
  (`src/db/db_mysql/mod.rs`).
- `has_geo_info=true` only tests for `NOT NULL`. A station with an
  impossible position counts as a station with a position.
- A format for maps (GEOJSON) would have to check every station while
  writing, and its `limit` would not count points.

### Decided

- The positions in the database must make sense. Ideas of the maintainer,
  in his order of preference:
  1. check when a value is stored, probably the best way
  2. a job of the cleanup that goes through regularly and sets values
     that make no sense to NULL
- He also asked whether the position could be stored in a more standard
  way, so that valid ones can be selected directly. See "Assessed".
- **"No position" is always a real NULL, never 0.** The same everywhere:
  in the database, in the answers of the API and in what servers send to
  each other. 0 and 0 counts as no position and becomes NULL. Then it is
  easy to decide whether a station has a valid position.
- **The source of the automatic correction is called `geo-invalid`.** It
  follows the pattern of `state-unknown`: it says what was found.
- **`add` with 0 and 0 stores the station without a position**, it is not
  refused. It is very unlikely that somebody means exactly 0 and 0, a
  point in the sea. Only a position outside of the valid range is
  refused.

### Proposed details

**What is valid**

- Latitude from -90 to 90 and longitude from -180 to 180, both finite
  numbers.
- Both values or none. One alone is no position.
- Exactly 0 and 0 is no position (decided). It is a point in the ocean
  south of Ghana and in practice an empty form field.

**One way to say "no position"**

- Database: both columns NULL.
- json: `"geo_lat": null, "geo_long": null`. The fields are optional
  numbers without a rule to skip them (`src/api/data/station.rs`), so a
  missing position is written as `null` already today. After this package
  0 and 0 never appears in an answer.
- xml: the attributes are left out, as today. csv: empty cells.
- Pull: what another server sends is checked like every other way in. An
  old server that still sends 0 and 0 or a value outside of the range
  results in NULL here.
- Backup export and import (BAK): the same rule.

**Check on every way in**

A position comes in by `add`, by the stream headers of the owner, by the
static list, by pull and (later) by the import of a backup. One function
in `src/rules/mod.rs` decides, all of them use it:

- `add`: 0 and 0 is taken as "no position" and the station is stored
  without one. It must not be refused: an app that fills empty fields
  with 0 would not be able to add stations anymore. A position outside of
  the range is refused with a clear message, like other invalid input.
- Stream headers and static list: an invalid position is ignored and a
  warning is logged, the rest of the entry is used.
- Pull and import: an invalid position is stored as none.

**Clean what is there**

- A rule in the check, like the other automatic corrections of CS: a
  station with an invalid position gets a change that removes it, with an
  own source `geo-invalid`. The change uuid is derived, so every
  server writes the same change.
- That cleans all stations within one round of checks and keeps cleaning
  if something invalid ever arrives again. No separate job is needed.

**After that**

- `NOT NULL` means "valid". The extra condition in the search by distance
  can go.
- GEOJSON selects by `NOT NULL` and writes without checking.

### GEOVAL-0: Numbers first (no code)

From production: how many stations have a position, how many of them are
outside of the range, how many have only one value, how many are 0 and 0.
That tells whether this is about a handful or about thousands.

### GEOVAL-1: The rule and the ways in

The function, `add`, stream headers, static list, pull.

### GEOVAL-2: The correction in the check

The rule with its source, the source in the docs of `/json/stations/changed`.

### GEOVAL-3: Tests

- Unit tests of the function: the borders (-90, 90, -180, 180), just
  outside, one value missing, 0 and 0, not a number.
- `add` with a position outside of the range is refused. `add` with 0
  and 0 stores the station without a position.
- A station without a position has `null` for both fields in json, never
  0.
- A change pulled from a server that sends 0 and 0 is stored with NULL.
- Two servers (`scripts/sync-test-two-servers.sh`): a station with an
  invalid position gets the same correction with the same change uuid on
  both.
- After the correction `has_geo_info=true` does not return the station.

### Assessed: another way to store the position

- MariaDB has a type for points with an index for places, PostgreSQL has
  its own. Both would let the database find stations near a point without
  looking at every row.
- Not proposed. The table has some ten thousand rows, the search by
  distance over two number columns is fast enough at that size
  (`ST_Distance_Sphere` is used already, calculated per row). The types
  and functions differ between MariaDB, PostgreSQL and SQLite, which
  makes PG harder. And a point type does not check the range by itself
  either.
- Two columns with a checked range are the simple form of "standard".

### Open decisions

None.

---

## FEED: Feed (RSS) for new stations

**Wanted by the maintainer, he had the idea himself (2026-12-06). Not to
be started before CS is merged and rolled out.**

### Decided

- A feed is wanted, so that people can follow in a feed reader which
  stations appear.
- **An entry links to the page of the station on the website of Radio
  Browser**, not to the homepage of the station. The maintainer wants to
  upgrade that page. From there people get to the homepage of the
  station, if it has one, and to more information.
- **The address of the website is a new option of the config of the
  backend**, so that a link to the website can be generated. Default: the
  website of today, `https://www.radio-browser.info`.
- **It waits.** At the moment far too many changes arrive in the stream of
  changes, it can not be trusted. A feed on top of it would be noise. First
  the changes have to be trustworthy again (CS), then this package.

### What exists

- `/json/stations/lastchange`: stations ordered by the time of their last
  change. Every automatic change (check of the favicon, replace tables and
  so on) moves a station to the top.
- CS adds `StationHistory.Source` and with it the difference between a new
  station (`new`), a change by its owner (`stream-header`), the static
  list and the automatic corrections. That is what a feed needs to leave
  out the noise.
- The history is kept for 30 days. A feed only needs the recent entries.
- `src/api_axum/list_files.rs` answers with `ETag` and handles requests
  that ask whether something changed. Feed readers ask often and should
  get that cheap answer.

### Proposed details (to confirm when the package starts)

- First feed: **new stations**, that is history entries with the source
  `new`. Not all changes.
- Optional filters like in the search (country code, tag, language), so
  somebody can follow "new stations in Austria" or "new jazz stations".
- One entry per station: name as title, the change uuid as id, the time
  of the change, and country, tags, codec and bitrate as text.
- No enclosure with the stream address. Podcast programs would try to
  download a stream that never ends.
- The last 50 entries, from the answer cache, with `ETag`.
- The option for the address of the website is useful beyond the feed:
  `static/docs.hbs` has `http://www.radio-browser.info` written into it in
  two places (the link "Homepage" in the menu and the text of the first
  section). They can use the option too, then a server of another
  operator links to his own website. The option can be added before this
  package, with DOCPAGE.

### Open decisions

- **RSS 2.0 or Atom.** Every feed reader reads both. Atom has a fixed
  place for the id and the time of an entry.
- **Which feeds**: only new stations, or also stations changed by a
  person or by their owner.
- **Name of the option**: proposal `website-url`.
- **The address of the page of one station** on the website, built from
  the option and the uuid of the station. Take the pattern from the
  website.
- **Name of the format and the paths.**
- **The time of an entry after a fill by pull.** On a server that was
  filled by pull from an empty database, every pulled change has the
  date of the fill (MISC-6). To decide then: whether the feed needs a
  time that is the same on all servers, maybe only for this one use.

### Not part of it

- A feed of all changes.

---

## OPENAPI: Machine readable description of the whole API

**Wanted by the maintainer (2026-12-04). No code yet.** Under "Decided" is
only what the maintainer said himself. Everything under "Proposed details"
is a suggestion, confirm it when implementing. Ask about the points under
"Open decisions" before implementing.

### Goal (decided)

An open OpenAPI specification that is offered machine readable and covers
the whole API that exists.

### Decided

- **Every endpoint is in the file twice (2026-12-04).** One entry with
  `/json/` that tools can use completely, every field of the answer with
  name and type. And one entry for the other formats, which can only be
  described as text. It does not matter that an endpoint appears twice, as
  long as the first entry is fully usable by machines and the file is
  complete.
- The file should also be usable to show the endpoints and their formats
  in the documentation automatically.
- **The docs page stays and is maintained further (2026-12-04).** Its
  advantage: it documents all ways to access the API. It is to be
  extended, e.g. by examples with curl. The OpenAPI file is an addition
  for machines, not a replacement.
- **The file documents one way to send parameters per endpoint, and
  nothing is deprecated (2026-12-04).** Three levels:
  1. in the file: the one recommended way
  2. on the docs page: every way that works today, for good. It costs
     nothing to keep, and switching one off would silently break apps
     that nobody maintains anymore.
  3. deprecated: only where real damage happens, and only after measuring
- The only candidate for level 3 is GET on `vote` and `url`. Before
  anything is decided there, a metric counts the requests of both by
  method.

### What exists

- The documentation is one page written by hand, `static/docs.hbs` (about
  3100 lines), rendered with handlebars and served at `/`. There is no
  machine readable description.
- Pages written by hand drift from the code. DOC lists what was found on
  the live page: wrong default of `limit`, copy and paste errors in field
  descriptions, `bitrate` with two different units, fields of a station
  missing in the table.
- Routes: `src/api_axum/mod.rs`. Explicit routes for the lists, and a
  catch all (`other::endpoint_other`) for `/{format}/{command}/{p1}/{p2}`.
- Endpoints in the docs today: `add`, `checks`, `checksteps`, `clicks`,
  `codecs`, `config`, `countries`, `countrycodes`, `languages`, `servers`,
  `states`, `stations` (with `search`, `byuuid`, `byurl`, `byname` and the
  other `by..` variants, `topclick`, `topvote`, `lastclick`, `lastchange`,
  `broken`, `changed`), `stats`, `streamingservers`, `tags`, `url`, `vote`.
  Outside of them: `/metrics`.
- Every endpoint starts with the format: `json`, `xml`, `csv`, and for
  lists of stations also `m3u`, `pls`, `xspf`, `ttl`, `soundtouch`.
- GET and POST both work. Parameters can come in the query string, as a
  form body or as a json body (`JsonOrForm` in
  `src/api_axum/paramtype.rs`). Numbers and booleans are also accepted as
  text (`LooseValue`).
- The answers are partly serde structs (`src/api/data/`) and partly written
  field by field by stream writers (`ListWriter`, `RowWriter`). The names
  and the order of fields are in code, not in one type per answer.
- CORS is open (`CorsLayer::permissive()`), so a tool in a browser on
  another host can read the specification and call the API.
- No dependency for OpenAPI in `Cargo.toml`.

### Proposed details

**One file written by hand, kept honest by tests**

- The specification is a file in the repository. It is not generated from
  the code.
- Assessed and not proposed: generating it with macros on the handlers
  (e.g. `utoipa`). It fits an API with one typed handler per path. Here
  the catch all route, the format in the path, three ways to send
  parameters and the answers written by hand mean that almost everything
  would have to be annotated by hand anyway, in macros instead of in a
  file, plus a new dependency with proc macros.
- A file written by hand drifts like `docs.hbs` did. So tests compare it
  with the running server (OPENAPI-3). That is the part that makes this
  package worth more than one more document.

**What it describes**

- All endpoints that exist, also the ones for other servers (`changed`,
  `checks`, `clicks`) with a tag of their own, and the ones that are not in
  the docs today (the inventory of OPENAPI-0 finds them).
- The real behaviour. Writing the specification will show
  inconsistencies. They go into a list for the maintainer (DOC, MISC),
  the behaviour of an endpoint is not changed in this package.
- Types as they are meant (`integer`, `boolean`). That text is accepted as
  well is one sentence in the description, not a `oneOf` on every field.
- Parameters that many endpoints share (`order`, `reverse`, `hidebroken`,
  `offset`, `limit`) once as components.
- One way to send parameters per endpoint, see "One way per endpoint".
- Fields and endpoints that should not be used anymore get
  `deprecated: true`.
- `servers` contains the full address of the server that delivers the
  file, taken from `server-url`. API clients that import the file need a
  full address, a relative one leaves the imported requests without a
  host. Without `server-url` it stays relative. The discovery of servers
  by DNS is in the description.
- `info.version` is the version of the server software.

**Import into API clients (wish of the maintainer, 2026-12-04)**

- The file should be importable into clients like Postman, so that
  somebody gets a list of all endpoints at once and can call them without
  typing anything. Such clients import OpenAPI files directly, from a file
  or from the address of the file.
- What makes the import good:
  - the full address in `servers`, see above
  - an example value for every parameter (`countrycode` `at`, `name`
    `jazz`, a uuid of a station that exists for a long time). Without
    examples the imported requests contain placeholders and fail.
  - an example body for every POST
  - `tags` for groups, they become folders: stations, lists (countries,
    languages, tags and so on), actions, server, sync between servers.
    Bruno groups imported requests by tags by default.
  - `operationId` and a short `summary` per endpoint, they become the
    names of the requests
- One way per endpoint (see below) pays off here too: one request per
  endpoint in the imported collection.
- Bruno can keep a collection in sync with the address of the file
  (OpenAPI Sync) and has a command line import (`bru import openapi`).
  Both only need the file at a stable address.

**One way per endpoint**

- Idea of the maintainer: the file is opinionated. It documents exactly
  one way to send parameters per endpoint, the one that is best for it.
  Today most endpoints accept at least two (query string, form body, json
  body).
- Which way is the right one is mostly not a matter of taste: HTTP itself
  separates reading (GET) from changing (POST). A matter of judgement are
  only reads with long or sensitive parameters and the choice between json
  and form in a body.
- New endpoints (FAV, TAGV) have only one way from the start, so nothing
  old has to be carried along there.
- The server keeps accepting all of them, and the docs page keeps
  describing all of them. Nothing changes for existing apps. One sentence
  in the description of the file points to the docs page for the other
  ways.
- A generated client then has one function per endpoint instead of two or
  three.
- The rule:
  - **Reading**: GET with parameters in the query string. Links can be
    shared and opened in a browser, and caches outside of the server
    (browser, proxy) work.
  - **Reading with parameters that can be long or should not appear in
    logs**: POST with a json body. `stations/byurl` (a stream url can
    contain a token or a password) and `stations/byuuid` (many uuids, a
    query string has a length limit).
  - **Actions that change something** (`add`, `vote`, `url`, which counts
    a click): POST. A GET that changes something can be triggered by a
    browser that preloads links, by link previews and by crawlers.
  - A body in the file is always json. A form body stays accepted.
- Nothing is lost for reads by POST inside the server: the answer cache
  covers POST, its key is built from path, query and the normalized body
  (`compute_cache_key` in `src/api_axum/cache.rs`).
- About logs: the access log of the server writes only the path. A proxy
  or ingress in front of it usually writes the whole url with the query
  string.
- The entry for the other formats (`/{format}/...`) is always GET. Links
  to `m3u` or `pls` are opened by players.

**The format in the path**

- How the decision is written, standard OpenAPI without extensions:
  - A concrete path with `/json/`, fully typed: every field of the answer
    with name and type. That is what a generated client needs, its return
    type must not depend on a parameter.
  - A templated path `/{format}/...` for the other formats. `format` is a
    list of the formats this endpoint really has (`xml`, `csv`, and for
    lists of stations `m3u`, `pls`, `xspf`, `ttl`, `soundtouch`). The
    answer lists their content types with a text as schema.
- OpenAPI allows both next to each other: a concrete path is matched
  before a templated one.
- Parameters are shared by reference, so the second entry of an endpoint
  is a few lines.
- Not proposed: listing the other content types under the `/json/` path.
  That would say the format is chosen by the `Accept` header, here it is
  chosen by the path.

**Where it is offered**

- `/openapi.json` on every server, on the cached router, linked from the
  docs page.
- Source and delivered file are json. Tests can read it with `serde_json`,
  yaml would need a new dependency.

**New ground rule (proposal)**

A new or changed endpoint is not done without its entry in the
specification. FAV (`/v1/lists`), TAGV, V-3 and CLICKS add theirs. The
byte formats of FAV stay in the specification of FAV-1, OpenAPI only
describes how they are transported.

### OPENAPI-0: Inventory (no code)

A table of everything the router answers: path, methods, formats,
parameters with type and default, fields of the answer, whether it is in
`docs.hbs`. From the code, not from the docs. Differences between code and
docs go to DOC.

### OPENAPI-1: Schemas of the answers

One schema per kind of answer: station, tag, country, country code,
language, state, codec, check, check step, click, change, config, stats,
server, streaming server, result of `vote` and `add`. Each one compared
with a real answer of a local server.

### OPENAPI-2: Paths and parameters

All endpoints of the inventory with parameters, answers and errors
(status codes and the body of an error as they really are).

### OPENAPI-3: Deliver it and test it

- Route `/openapi.json`, link in the docs.
- Tests against a local server with test data (the database test setup of
  CS-3):
  - the file is valid OpenAPI (a crate that parses it, as a dev
    dependency only)
  - every path of the file answers and is not a 404
  - for every json answer: every field of the real answer is in the
    schema, and every field the schema calls required is in the answer
  - `info.version` equals the version in `Cargo.toml`
- A route that exists and is missing in the file can not be found
  automatically because of the catch all route. That stays a rule for
  reviews.
- Once by hand before the release: import the file into two API clients,
  Postman and Bruno (the maintainer's team moved from Postman to a client
  that runs locally without a cloud), and call some requests of every
  group without changing them.
- Test: every example value of the file leads to an answer that is not an
  error.

- Metric: requests of `vote` and `url` by method (GET or POST), see MET.
  It is the basis for a later decision about GET on these two.

### OPENAPI-4: Docs page: tables and curl examples from the file

The docs page stays the documentation for people and stays written by
hand. Only the parts that repeat what the file knows are generated, so the
page and the file can not contradict each other.

- `docs.hbs` is rendered with handlebars and gets data. Hand the file to
  the template.
- Generated from it per endpoint: the table of parameters, the table of
  fields of the answer, the list of formats (from the templated path).
  The errors of DOC in these tables can not come back.
- **Examples with curl**, generated from the example values of the file,
  for every way the page documents: GET with a query string, POST with a
  form body, POST with a json body. One list of parameters gives all
  three, nobody types them by hand. With the name of the server
  (`API_SERVER` of the template) and a `User-Agent` that names the app,
  as the docs ask for.
- The texts around it (what an endpoint is for, hints, the general
  chapters) stay written by hand.
- Test: for every example the three ways give the same answer. That is
  also a test of the parameter handling (`JsonOrForm`, `LooseValue`),
  which has none of this kind today.

### OPENAPI-5: Docs and announcement

`CHANGELOG.md`, a paragraph in the docs for developers of apps (where the
file is, that the `/json/` paths are the typed ones), the ground rule.

### Open decisions

- **Version of OpenAPI**: 3.0 or 3.1. 3.1 uses plain JSON Schema, 3.0 was
  understood by more generators for a long time. Postman imports both,
  Bruno imports 2.0 and 3.x (checked 2026-12-04). Check the generators the app developers would use
  before choosing.
- **One way per endpoint**: confirm the list of endpoints that are
  documented as POST (`add`, `vote`, `url`, `stations/byurl`,
  `stations/byuuid`).
- **An interactive viewer** (Swagger UI or similar) on the server: useful
  for developers, but it is a bundle of JavaScript that has to be shipped
  with the server or loaded from somewhere else. Proposal: no, link to the
  file, everybody can load it into the viewer he likes.
- **`/metrics`**: part of the file or not. It is not an API for apps.
- **Endpoints for other servers**: in the same file with an own tag
  (proposal) or in a second file.
- **Generate a client in CI** as a smoke test, e.g. the Rust client crate.
  It needs network and one more tool in CI.

### Not part of it

- Changing the behaviour of any endpoint.
- A new, cleaned up version of the API.
- Client libraries.
- Replacing the docs page.

---

## JOBS: State of the background jobs in the database

**Wanted by the maintainer (2026-12-04), came up in the discussion about
WORKER. No code yet.** Under "Decided" is only what the maintainer said
himself. Everything under "Proposed details" is a suggestion, confirm it
when implementing. Ask about the points under "Open decisions" before
implementing.

### Problem

- When a job ran the last time is a variable of the process (`last_time_*`
  and `once_*` in `cleanup_jobs_loop`, `src/main.rs`).
  - It is lost with every restart. After a restart every job runs at
    once, whether it is due or not.
  - A second worker does not know it (WORKER).
- "Refresh the caches after pull, cleanup and check" is such a variable
  too (`once_refresh_caches = true`).
- An error of a job is one line in the log, nothing else.
- Nobody can see from outside whether and when a job ran. The jobs have no
  metrics, and the worker has no metrics endpoint when it runs as an own
  process (MET-0).

### Decided

- **A table with the state of the jobs**, as an own work package.
- **The worker is an own process in production.** In Kubernetes several
  API processes run, and one single worker does the checks and all other
  jobs. This answers the open question of MET-0.
- **A job can be forced with the CLI**, at least on an installation from
  the Debian package. The idea of the maintainer: the CLI changes the row
  of the job in the table, so that the worker starts it soon by itself.

### What exists

- `cleanup_jobs_loop` runs these jobs, each with its own interval:
  reload of config and lists, pull, cleanup, check of stations (followed
  by the check of streaming servers if it is switched on), refresh of the
  caches, backup. It sleeps 10 seconds between rounds.
- The interval of a job counts from the start of its last run
  (`last_time_* = Instant::now()` before the job).
- Errors: `Error in pull worker`, `Check worker error`,
  `Refresh worker error`, `Backup error` in the log.
- `PullServers` holds the position per pull server (`lastid`,
  `lastcheckid`, `lastclickuuid`). It is the only state of a job that is
  in the database today.
- The backup decides by the age of the files in `backup-dir` whether it
  is due.
- Metrics are gauges calculated from the database on every scrape (8
  queries, MET). MET-1 lists the wanted metrics for jobs.

### Proposed details

**The table**

One row per job, e.g.:

```
JobState(
  Job            VARCHAR(50) PRIMARY KEY,
  LastStart      DATETIME,
  LastEnd        DATETIME,
  LastSuccess    DATETIME,
  LastDurationMs INT,
  LastResult     VARCHAR(20),
  LastError      VARCHAR(500),
  LastSource     VARCHAR(100),
  RunCount       BIGINT,
  ErrorCount     BIGINT,
  Requested      DATETIME
)
```

- `Job` is a name from a fixed list in the code: `pull`, `cleanup`,
  `check`, `check-servers`, `caches`, `backup`. Later the jobs of V,
  CLICKS and TAGV that freeze and decide slots.
- `LastSuccess` is the end of the last run without error. `LastResult`
  and `LastError` belong to the last run, whatever its result.
- `LastSource` is `source` of the process that ran the job (WORKER-0).
- `RunCount` and `ErrorCount` only grow. They survive restarts, so they
  can be exported as counters.
- `Requested`: somebody asks for a run as soon as possible, see below.
- It is a state, not a log. No row per run. The history of runs is the
  log and the time series in Prometheus.

**Rules**

- All times are the clock of the database (`UTC_TIMESTAMP()`), never the
  clock of a process.
- Start of a run: write `LastStart` and `LastSource`. End: write the
  rest, counters with `RunCount = RunCount + 1` in the statement.
- A job is due if its row is missing, if `LastStart` is older than its
  interval, or if `Requested` is newer than `LastStart`.
- The intervals stay options of the config like today.
- `LastStart` newer than `LastEnd` means: running, or crashed during the
  run. Nothing special is done, the job simply runs again when it is due.
  The age of such a `LastStart` is a metric.
- Writing the state must never make a job fail. If the table can not be
  written, a warning goes to the log and the job runs.
- The state is written outside of the transactions of the job.
- The table is local. Never pulled, not in the open data, not in the
  backup of stations.

**Request a run**

- Pull, cleanup and check set `Requested` of `caches` instead of
  `once_refresh_caches = true`. The next round of any worker refreshes the
  caches.
- The CLI asks for a run the same way, see below.

**Force a job with the CLI**

- New sub commands next to the existing ones (`cli reset-history`,
  `cli backup`), e.g.:
  - `cli job list`: the table as text, one line per job with last start,
    last success, duration, result and whether a run is requested.
  - `cli job run <name>`: sets `Requested` of that job to now.
    `cli job run all` for every job.
- The CLI only writes the request. The worker runs the job in its next
  round, the loop looks every 10 seconds. If another job is running in
  that worker, the requested one starts after it.
- `Requested` instead of emptying `LastStart` or setting it to an old
  time: the table keeps when the job really ran the last time, the metrics
  do not jump, and a request during a run means "once more after this
  run" instead of being overwritten when the run ends.
- A request also overrides the own rule of a job: the check does not wait
  for `pause`, the backup does not look at the age of its files.
- A request does not switch on a job that is switched off in the config
  (`enable-check = false`, interval 0). The CLI reads the same config
  file and says so instead of writing a request that nobody serves.
- If no worker is running, the request stays until one starts.
- `--wait`: the CLI waits until the run is finished and prints its
  result, with a timeout. Useful in scripts.
- Only for somebody who has the config file and with it the access to the
  database. No endpoint in the API.
- Works the same in Kubernetes (`kubectl exec` into any pod) and without
  it. With several workers (WORKER) whoever gets the lock first serves
  the request.

**What changes for the operator**

- After a restart a job waits for the rest of its interval. Today every
  job runs at once after every restart, also the cleanup. With an empty
  table (first start) every job runs at once like today.

**Jobs that are different**

- **Reload of config and lists** stays a variable of the process. Every
  process must reload its own memory, there is nothing to share.
- **Check of stations** with several workers (WORKER): the row is written
  by all of them, the last one wins, the counters add up. Whether a worker
  starts a batch is decided by its `pause`, not by the table. The row is
  only there to be seen.
- **Backup** keeps its own rule (age of the files). The table only
  records the run.

**Metrics from the table (MET-1)**

- Per job: time of last start, time of last success, last duration, runs,
  errors, seconds a job is running.
- Any process with `/metrics` can export them, so the API processes show
  the jobs of the worker. One query on a table with less than 10 rows per
  scrape. For these metrics the worker needs no own port.
- Not solved by this: counters of the check itself (MET-2). They still
  need values calculated from the database or an own port in the worker.
- Alerts that become possible: no success of a job for more than twice
  its interval, a job running much longer than usual, errors growing.

### JOBS-1: Table and functions

- Migration for the table.
- A small module with: is the job due, start, finish with result,
  request a run. The decision "due" as a pure function (times and interval
  in, yes or no out) with unit tests.

### JOBS-2: Use it in the loop

- `cleanup_jobs_loop` asks the table instead of `last_time_*` and
  `once_*` for pull, cleanup and refresh of the caches.
- The check of stations, the check of streaming servers and the backup
  keep their own rule for when they run, and record every run in the
  table.
- Reload of config stays as it is.
- `once_refresh_caches = true` becomes a request.
- Errors of a job are written to the table and to the log.

### JOBS-3: CLI

- `cli job list` and `cli job run <name>` in `CliSubcommands`
  (`src/config/config.rs`) and `mainloopitem` (`src/main.rs`).
- Unknown job names are rejected with the list of the known ones.
- `--wait` with a timeout.

### JOBS-4: Metrics

The metrics above in `src/prometheus_exporter.rs`, panels and alerts in
`deployment/grafana-dashboard.json`.

### JOBS-5: Tests

- After a restart a job that is not due does not run.
- With an empty table every job runs.
- A job that fails has its error and its counter in the table, the next
  round tries again when it is due.
- A requested refresh of the caches runs in the next round and only once.
- If the table can not be written, the job runs anyway.
- `cli job run cleanup` makes a running worker start the cleanup within
  some seconds, although its interval is not over.
- A request during a run leads to exactly one more run.
- A request for a job that is switched off is refused with a message.

### JOBS-6: Docs

`static/docs.hbs` (what the table is, the changed behaviour after a
restart, the commands of the CLI with an example for an installation from
the Debian package), `CHANGELOG.md`.

### Open decisions

- **Interval from the start or from the end of the last run.** Today from
  the start. From the end would guarantee a pause after a long run.
- **After a restart**: wait for the rest of the interval (proposal), or
  an option that runs everything at once like today.
- **Text of the error**: database errors can contain internal names.
  Proposal: store it in the table and the log, never show it in the API.
- **An endpoint for everybody?** Proposal: no, metrics only. A new field
  in `/json/stats` would change an existing endpoint.
- **State per pull server** (time of the last successful pull per
  server): here as rows like `pull:<server>`, as columns of `PullServers`,
  or left to MET-3.
- **Names** of the table and of the jobs. The names become a label of the
  metrics, the list must stay fixed and short.
- **Names of the CLI commands** (`cli job list`, `cli job run`).
- **Run a job inside the CLI process** instead of asking the worker, like
  `cli backup` does today? The operator would see the output directly. It
  is only safe with the locks of WORKER-2 and would need the setup of the
  loop a second time. Proposal: no, only the request.
- **Reload of config and lists by request**: it runs in every process for
  itself. A request could be a time that every process compares with its
  own last reload. Wanted?

### Not part of it

- A history of runs.
- Locks, so that a job does not run twice at the same time (WORKER-2).
- Broken items of a batch (BATCH has its own table).
- Metrics of check results (MET-2).

---

## WORKER: Start the worker several times, with and without Kubernetes

**Result of a discussion with the maintainer (2026-12-03). No code yet.**
Under "Decided" is only what the maintainer said himself. Everything under
"Proposed details" was suggested and he did not object, confirm it when
implementing. Ask about the points under "Open decisions" before
implementing.

### Problem

- The API runs in several processes. Everything else (pull, cleanup,
  check, refresh of the caches, backup) runs in one loop in one process,
  one job after the other. A long cleanup holds the checks.
- The worker can not be started twice. Two workers would take the same
  stations for the check, and every other job would run twice.
- In Kubernetes the `source` of a check is the name of the pod. It changes
  with every restart of the worker.

### Decided

- **The worker can be started several times, independent of Kubernetes.**
  Two processes on a plain Debian or Ubuntu machine must work the same way
  as several pods.
- **Stations are reserved by a mark in the database** before they are
  checked. The mark has a time to live and frees itself, like a message
  that comes back to its queue.
- **`source` stands for the deployment as a whole**, not for a pod: the
  server name of the config or its DNS name. The name of the pod is
  probably not needed in the data.

### Idea of the maintainer, to discuss

Split the worker into two:

- a worker for the jobs that can not run in parallel. It may run only
  once and must really hold a lock.
- a worker for the jobs that can run in parallel, the checks. It works
  with the marks and can be started as often as wanted.

See "Assessment of the two workers" below and the open decisions.

### What exists

- **Start modes** (`CliSubcommands` in `src/config/config.rs`,
  `mainloopitem` in `src/main.rs`): `API` (only the web server),
  `CleanUpWorker` (only the jobs), and without a sub command both in one
  process.
- **The jobs** are one loop (`cleanup_jobs_loop` in `src/main.rs`) that
  sleeps 10 seconds between rounds. Per round, in this order, each with
  its own switch:
  - reload of config and lists (`refresh-config-interval`)
  - pull (`mirror` not empty, `mirror-pull-interval`)
  - cleanup (`cleanup-interval`, 0 = off)
  - check of stations (`enable-check`, `pause`), then the check of
    streaming servers (`server-info-check`)
  - refresh of the caches (`update-caches-interval`, 0 = off)
  - backup (`backup-dir` set)
- The time of the last run of every job is a variable of the process
  (`last_time_*`).
- **Check** (`dbcheck` in `src/check/check.rs`): takes `stations` (100)
  stations, never checked ones first (`get_unchecked_stations`), otherwise
  due ones (`get_stations_to_check`). Both are `ORDER BY RAND() LIMIT`.
  Checks them with `concurrency` (10) threads and writes the results
  station by station. A station is due by `LastLocalCheckTime`.
- **Check of streaming servers**: `get_servers_to_check` takes a chunk by
  `UpdatedAt`, same pattern.
- **Pull** keeps the uuids of stations it deleted as duplicates for one
  day in the memory of the process (`list_deleted`) and does not pull
  them again.
- **`source`**: the option, otherwise the hostname of the machine
  (`src/config/mod.rs`).
- **Effect of changing sources**: the view `StationCheck` is the last
  check per station and source. `update_station_with_check_data` marks a
  station as working if at least one of them is ok. The last ok check of
  a pod that does not exist anymore keeps a station "working" until its
  entries are deleted after `checks-timeout`, even if the new pod reports
  it as broken.
- **Debian package**: `debian/radiobrowser.service` starts one process
  that does everything.
- Possible today without code: one process with only the check switched
  on and one with the rest. Neither of them may be started twice.

### Proposed details (suggested, maintainer did not object, confirm when implementing)

**No message queue.** A queue is one more system that has to run and to be
watched, also for everybody who hosts the server himself. Somebody has to
fill it, and that one may run only once again. The database can do it for
the number of checks of this project.

**Marks for the check of stations**

- Two columns in `Station`: an id of the reservation and the time until
  it is valid, e.g. `CheckClaimId CHAR(36)` and `CheckClaimUntil
  DATETIME`.
- Reserving is one statement: set both columns for at most `stations`
  stations that are due and whose reservation is empty or expired. Then
  read the stations with that id and check them.
- It is safe because the database locks a row while it changes it. If two
  workers come at the same time, one gets the row and writes its id. The
  other waits some milliseconds, sees the new state, the condition does
  not match anymore, it takes the next row. Test and write are the same
  statement.
- A new random id per batch, not per process. A worker never mixes up its
  batch with the rest of an older one.
- Only the clock of the database (`UTC_TIMESTAMP()`), never the clock of
  the worker.
- **No cleanup job.** An expired reservation counts as free and is
  overwritten by the next one. An old value in the columns does no harm.
- After a check `LastLocalCheckTime` is set, the station is not due
  anymore. Empty the two columns in the same statement.
- On a regular stop (SIGTERM) the worker frees its reservations. If it
  does not, they expire.
- `check-claim-timeout`, configurable. It must be longer than a batch
  needs in the worst case (`stations` / `concurrency` * `tcp-timeout` *
  `retries`, about 8 minutes with the defaults, plus favicons). Proposal:
  `30mins`. Too short means two workers check the same station, too long
  means the stations of a crashed worker wait. Both do no damage.
- The columns are local like `LastLocalCheckTime`: no station change, no
  history, not in the API, not pulled.
- The same for the check of streaming servers.
- `SELECT .. FOR UPDATE SKIP LOCKED` was assessed and is not needed: its
  lock only lasts until the commit, the transaction would have to stay
  open for the whole batch, and results could not be written station by
  station anymore. It needs MariaDB 10.6. Note for PG: PostgreSQL has no
  `UPDATE .. LIMIT`, there the reservation is a sub select with
  `FOR UPDATE SKIP LOCKED` inside the update.

**A named lock for every job that must run alone**

- Pull, cleanup, refresh of the caches and backup (later also the jobs of
  V, CLICKS and TAGV that freeze and decide slots) take a lock in the
  database before they start: `GET_LOCK(name, 0)`. Who gets it does the
  job, the others skip it in this round. `RELEASE_LOCK` after the job.
- If the process dies, the database frees the lock with its connection.
  The next round of any other worker takes over. There is no leader.
- The lock belongs to one connection. It needs an own connection that
  does not go back to the pool while the job runs.
- Names of `GET_LOCK` are valid for the whole database server, not for
  one database. Put the name of the database into the name of the lock,
  otherwise a test and a production installation on the same server block
  each other.
- Works without Kubernetes. A Kubernetes lease is not used.
- PostgreSQL has advisory locks for the same purpose (PG).

**The time of the last run moves into the database**

- Today every process keeps the time of the last run in a variable. With
  two workers a job would run after every interval of each of them.
- The table and its rules are an own package, see JOBS. This package needs
  it: under the lock a worker asks JOBS whether the job is due, skips it
  if not, and otherwise runs it and lets JOBS write the times.

**State that only lives in one process**

- `list_deleted` of the pull is not known to a second worker. With the
  lock the pull runs alone, but not always in the same process. Move the
  list into the database or accept that a deleted duplicate can be pulled
  once more.
- The reload of config and lists runs in every process for itself, no
  lock.

**`source`**

- Default: the option `source`, otherwise the host of `server-url`,
  otherwise the hostname of the machine like today.
- Until then: set `SOURCE` to a fixed value in the deployment of the
  worker.
- The name of the pod or process goes into the log, not into the data.
- Sources of old pods disappear by themselves after `checks-timeout`.
- For GEO a source is a location of a checker, not a process.

### Assessment of the two workers

- With marks and locks every worker process can be the same and can be
  started as often as wanted. The split is not needed to make it right.
- It is still useful for operation: the check needs network and threads,
  the other jobs need the database. Two kinds can be sized and scaled
  apart, and the logs are easier to read.
- Proposal: keep one loop and let the config choose which jobs a process
  does. The locks stay in every case, as protection when the worker for
  the single jobs is started twice by mistake. That is the lock the
  maintainer asked for.
- `CleanUpWorker` keeps its meaning (all jobs), so existing deployments
  do not change.

### WORKER-0: `source` (small, independent, first)

Default from `server-url`, docs, changelog. One sentence in the docs about
what happens to the entries of old sources.

### WORKER-1: Marks for the checks

- Migrations for the two columns of `Station` and of `StreamingServers`.
- `get_unchecked_stations`, `get_stations_to_check` and
  `get_servers_to_check` reserve instead of only reading. Never checked
  stations stay first (0.7.50).
- Option `check-claim-timeout`.
- Free the own reservations on SIGTERM.

### WORKER-2: Locks (needs JOBS)

- Function "run this job alone": own connection, `GET_LOCK`, ask JOBS
  whether the job is due, run, let JOBS write the result, `RELEASE_LOCK`.
- Use it for pull, cleanup, refresh of the caches and backup.

### WORKER-3: Choose the jobs of a process

After the open decision about the form. Docs for both ways to run it: one
worker that does everything, or one for the single jobs and several for
the checks.

### WORKER-4: Tests

A script like `scripts/sync-test-two-servers.sh`, two workers on one
database:

- no station is checked by both workers within the time of a reservation
- a worker that is killed (`kill -9`) leaves its stations to the other
  one after the timeout
- a worker that is stopped regularly frees its stations at once
- pull, cleanup and refresh run once per interval, not once per worker
- a job that is running in one worker is skipped by the other

### WORKER-5: Docs and packages

- `static/docs.hbs`, `etc/config-example.toml`, `CHANGELOG.md`.
- Debian: a second unit for workers that can be started several times
  (systemd template unit), next to `radiobrowser.service`.
- Helm chart (other repository): `SOURCE`, number of workers.
- Metrics (MET-1): reservations taken, expired reservations taken over,
  jobs skipped because another worker holds the lock, duration per job.

### Open decisions

- **Form of the split**: two sub commands (one worker for the single
  jobs, one for the checks) or one option that lists the jobs of a
  process. Or no split at all, every worker does everything.
- **Default of `check-claim-timeout`.**
- **Random order of the check**: `ORDER BY RAND()` spreads the load over
  the streaming servers. Keep it in the reservation, or take the stations
  that are due longest first?
- **Parallel checks in total** = number of workers * `concurrency`. Is a
  limit per streaming server needed, so that several workers do not hit
  the same host at the same time (see BOT)?
- **`pause`**: with several workers each of them waits `pause` after its
  batch. Keep that meaning?
- **Database cluster**: if the database has several nodes that accept
  writes, check whether `GET_LOCK` is valid across the nodes. If not, all
  workers must use the same node.

### Not part of it

- A message queue, see above.
- A Kubernetes lease or any other lock outside of the database.
- Rewriting the check from threads to async. `concurrency` can simply be
  raised, the checks mostly wait for the network.
- Several check locations (GEO).
- The generator of the list files (FILES). It runs in the API process and
  writes to a local directory.

---

## MISC: Smaller findings

- **MISC-1 Client IP in rouille**: rouille keeps using the raw
  `X-Forwarded-For` text as IP (clicks, IP blacklist). Left as is because of
  the rouille rule. Solved when these endpoints move to axum (V-0).
- **MISC-2 Precedence per field**: an own work package now, see PREC.
- **MISC-3 Deletions leave no trace**: when a station is deleted, its history
  is deleted too. The reason (duplicate, static delete list, broken) is not
  visible anywhere. Not requested.
- **MISC-5 Replace tables on several servers**: tables are loaded from
  db.radio-browser.info by the helm chart. Servers with different versions
  differ for at most one `refresh-config-interval` (default 1 day). Real
  flapping only happens if a rule is reversed. Compare `replace_tables_hash`
  in `/json/config` to see whether all servers have the same tables.
- **MISC-6 The time of a change is the time of this server**: a pulled
  change is stored with the time of the insert (`Creation=UTC_TIMESTAMP()`
  in `insert_station_by_change_internal`), not with the time of the server it comes
  from. 0.7.51 does the same. So `lastchangetime` of the same change
  (same `changeuuid`) differs between servers.
  - In normal operation the difference is at most one
    `mirror-pull-interval`.
  - It is big only after a server was filled by pull from an empty
    database: all old changes get the date of the fill. Seen on fi1 on
    2026-12-10. The oldest changes of de1 have 2026-01-14 for the same
    reason. The real older times are lost.
  - The sync does not use the time (`lastchangeuuid`). Clients see it in
    `lastchangetime`, in `order=changetimestamp` and in
    `/json/stations/lastchange`.
  - The local time is needed: `/json/stations/changed` only gives out
    entries that are older than 60 seconds on this server, and the
    deletion of stations that never worked counts from `Creation` of the
    station.
  - Idea, discussed on 2026-12-10: two times, the local time of the
    insert and a global time that is set once by the server where the
    change is made and is taken over by the pull. **Not built for now:**
    the maintainer likes the idea but finds it more complicated than
    today and is not sure that it helps.
  - Way without code: fill a new server from a dump instead of by pull
    (ROLLOUT, A8), then the times stay.
  - Look at it again with FEED.
- **MISC-7 The password of the database is in the log**: at start the
  whole config is written to the log (`info!("Config: {:#?}", config)`
  in `src/main.rs`), with `connection_string` and
  `connection_readonly_string` as they are. Seen in the log of the
  worker of fi1 on 2026-12-11. Proposal: hide the password part of
  both when they are printed. Also look at `cache_url` and at
  `/json/config`. Not started.

---

## COMPOSE: Docker Compose files with current images

Under "Decided" is only what the maintainer said himself. Everything
else is a proposal. Facts about Traefik were read on 2026-12-07, check
them again before building.

### Problem

- `docker-compose-traefik.yml` uses the image `traefik:v2.3`. That
  version is from 2020. Who installs by the README gets a proxy
  without the security fixes of six years, directly on the internet.
- The README tells people to download this file from the branch
  `master` and to run it. So every new operator gets it.
- The same files have other old tags (see below).

### Decided

- **The file shall use the current Traefik image.** Decided on
  2026-12-07.
- **The tags, decided on 2026-12-07:**
  - Traefik: `traefik:v3`
  - MariaDB: `mariadb:12.3`
  - API: `segleralex/radiobrowser-api-rust:0.7.51`
- **Stay with Docker Swarm.** Reasons of the maintainer: without it,
  containers that crash are not really started again, and Docker
  services can be scaled, which only works with Swarm.
- **Health checks for all containers, as far as possible.**

### What exists

- `docker-compose-traefik.yml`:
  - `reverse-proxy`: `image: traefik:v2.3`, started with
    `--providers.docker=true`, `--providers.docker.swarmMode=true`,
    `--providers.docker.exposedByDefault=false`, entry points `web`
    and `websecure`, redirect to HTTPS, certificates over the HTTP
    challenge into `acme.json`, `--providers.file.filename=/traefik-dyn-config.toml`.
  - `api`: `image: segleralex/radiobrowser-api-rust:0.7.42`, labels
    for the router (`Host(...)` with backticks), the middlewares
    `compress` and `secureheaders`.
  - `dbserver`: `image: mariadb:10.4`.
  - `cacheserver`: `image: redis`, without a tag.
- `docker-compose.yml`: the same without Traefik, same tags.
- `traefik-dyn-config.toml`: lowest TLS version and the list of
  ciphers.
- `README.md`: install with `docker swarm init` and
  `docker stack deploy -c docker-compose-traefik.yml rb`, and the same
  commands for an upgrade.

### Proposed details (suggested, confirm when implementing)

**Traefik 2.3 to the current version 3**

- The current line is version 3 (the docs showed 3.8 on 2026-12-07).
- What has to change in the file, by the migration guide of Traefik:
  - `--providers.docker.swarmMode=true` does not exist anymore.
    Traefik 3 does not start with it. Swarm is a provider of its own:
    `--providers.swarm=true` and
    `--providers.swarm.exposedByDefault=false` instead of the two
    `providers.docker` lines. The README installs with
    `docker stack deploy`, so the Swarm provider is the right one.
  - The rule `Host(...)` with backticks stays valid.
  - `acme.json` can be kept. The certificates are not asked for
    again.
  - To check: the labels of the middlewares `compress` and `headers`,
    and whether labels for Swarm changed their names in a later
    version 3.
- To check after the change: Traefik starts without warnings about old
  options, the certificate is renewed, the redirect to HTTPS works,
  the address of the client arrives in the server (ROLLOUT B4: vote
  from two addresses).

**Which tag**

- `traefik:latest`: always the newest, nothing to maintain. But this
  very file shows the risk: `latest` went from version 2 to version 3,
  and version 3 does not start with the option `swarmMode` that the
  file uses. An operator with `latest` would have had a proxy that
  does not start anymore after a new deploy, without having changed
  anything.
- `traefik:v3`: always the newest of version 3. Inside a main version
  Traefik keeps old options working and only warns. So this gives
  what `latest` is wanted for (no tag to maintain, all fixes) without
  the jump to a version 4 that nobody tested.
- `traefik:v3.8`: a known state, but it gets old again if nobody
  changes it.
- **Decided: `traefik:v3`.** When a version 4 comes, the file is
  changed and tested once.
- The image is only fetched again at a new deploy. So also with
  `latest` or `v3` an install stays on its version until the operator
  deploys again.

**Streams**

- Traefik passes answers through. So this way to install has the
  problem of ROLLOUT B5 (slow clients take the places). Until
  STREAMLIMIT is done: add the `buffering` middleware or a
  `writeTimeout`, after the test of ROLLOUT B5.

**The other old tags in the same files (to decide)**

- `segleralex/radiobrowser-api-rust:0.7.42` becomes `0.7.51`
  (decided, see above). On Docker Hub `latest` is the same image as
  `0.7.51` at the moment. With the release of 0.8.0 the tag becomes
  `0.8.0`. Set it with every release.
- `mariadb:10.4` becomes the current latest version (decided). On
  2026-12-07 there are two "latest":
  - 13.1 is the newest line (13.1.2 from 2026-11-21). It is a short
    line that ends on 2027-03-31.
  - 12.3 is the newest line with long support (12.3.4 from
    2026-11-13, maintained until June 2029).
  - **Decided: `mariadb:12.3`.** A file that people install once and
    leave should not point to a line that ends after four months.
  - From 10.4 to 12.3 is a big step. Existing installs need an upgrade
    of their data. To check: the setting of the image that does this
    at the start (`MARIADB_AUTO_UPGRADE`), and the note of MariaDB
    that 12.3 changed a default of InnoDB (snapshot isolation). Test
    with a copy of real data before the file is changed.
- `redis` has no tag, so it is `latest` already. It holds only the
  cache, nothing is lost with a new version. Can stay.

**Swarm or plain Docker Compose**

- Starting again after a crash is a setting, not a property of Swarm.
  - Swarm: a service is started again by default.
  - Plain Docker Compose: the default is "do not start again". With
    `restart: unless-stopped` at every service it starts again after a
    crash and after a restart of the machine. Without this line the
    maintainer's experience is exactly what happens.
  - The two ways do not read each other's setting: `docker stack
    deploy` ignores `restart:`, and uses `deploy.restart_policy`.
- What Swarm really does better on one machine: it replaces a
  container that still runs but does not answer anymore. Plain Docker
  only marks such a container as "unhealthy" and leaves it.
- **But this needs a health check, and there is none.** Neither the
  `Dockerfile` nor the compose files have one. So today Swarm also
  only notices a crash, not a server that hangs. The image has no
  `curl` or `wget` to ask the server (only `libssl3` and
  `ca-certificates`).
- Decided: stay with Swarm. With the health checks (COMPOSE-5) it
  gives more than plain Compose can.
- Small points of the file with Swarm: the network has
  `encrypted`, which is only useful between several machines. The
  ports of Traefik are published in `mode: host`. That is right and
  must stay: otherwise the address of the client is lost (ROLLOUT B4).

**For existing installs**

- The README says "download the file again and deploy". So a changed
  file reaches existing installs at their next upgrade. Write in the
  release notes what changes, above all if MariaDB is touched.

### COMPOSE-1: Traefik 3

Change the image and the options, test a fresh install by the README
and an upgrade of an install made with the old file (the certificate
must stay).

### COMPOSE-2: Tag of the API image

Set `0.7.51` in both files, and add the point "set the tag in the
compose files" to the release list.

### COMPOSE-3: MariaDB

Set the new line in both files. Test before: a fresh install, and an
upgrade of an install with data made by 10.4.

### COMPOSE-4: Streams behind Traefik

After the test of ROLLOUT B5: the middleware or the timeout, or
nothing if STREAMLIMIT is done first.

### COMPOSE-5: Health checks for all containers

The checks to add, in both files (Traefik only in
`docker-compose-traefik.yml`):

| Container | Check |
|---|---|
| `api` | bash opens a connection to its own port 8080, asks for `/json/stats` and wants status 200. The stats need the database, so a lost database is noticed. The image has no `curl`, bash does it alone. |
| `cacheserver` (Redis) | `redis-cli ping` |
| `dbserver` (MariaDB) | `healthcheck.sh --connect --innodb_initialized`, the script that comes with the image |
| `reverse-proxy` (Traefik) | `traefik healthcheck --ping`, needs the new option `--ping=true` |

As text for the files:

```yaml
  api:
    healthcheck:
      test: ["CMD", "bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/8080 && printf 'GET /json/stats HTTP/1.0\\r\\n\\r\\n' >&3 && head -n 1 <&3 | grep -q ' 200 '"]
      interval: 30s
      timeout: 10s
      retries: 3
      start_period: 2m
  cacheserver:
    healthcheck:
      test: ["CMD", "redis-cli", "ping"]
      interval: 30s
      timeout: 5s
      retries: 3
      start_period: 30s
  dbserver:
    environment:
       - MARIADB_AUTO_UPGRADE=1
    command: ["--character-set-server=utf8mb4","--collation-server=utf8mb4_unicode_ci"]
    healthcheck:
      test: ["CMD", "healthcheck.sh", "--connect", "--innodb_initialized"]
      interval: 30s
      timeout: 10s
      retries: 5
      start_period: 10m
  reverse-proxy:
    command:
      - "--ping=true"
    healthcheck:
      test: ["CMD", "traefik", "healthcheck", "--ping"]
      interval: 30s
      timeout: 5s
      retries: 3
      start_period: 30s
```

Other changes needed for this:

- `version` is "3.8" (was "3.0" and "3.2"): `start_period` needs at
  least "3.4".
- MariaDB: `MARIADB_AUTO_UPGRADE=1`. It upgrades old data at the start
  and creates the user that the health check needs. Without it an
  install with data of 10.4 never becomes healthy.
- MariaDB: `command` without `mysqld` at the start. To check: the
  newer images do not have the old name of the program anymore. The
  start script of the image puts the right program in front.

What was tried while this package was written, and what was not:

- Tried: files with these changes are valid for Docker Compose
  (`docker compose config`). The check of `api`, exactly as written
  above, ends with 0 when a web server answers with 200 and with 1
  when nothing answers. This was tried against a small test server,
  not against the real API.
- **Not tried: starting the containers.** So nothing is known about
  Traefik 3 with the new options, MariaDB 12.3 with old data, the
  script of MariaDB, and the check inside the real image. All of this
  is part of the package.
- The maintainer does the work himself when he is back home. Nothing
  of this package was done in the repository.

To do:

- Start a fresh install by the README. All four containers must
  become "healthy" (`docker ps`).
- Stop the process of the API inside the container (`kill -STOP`).
  Swarm must replace the container.
- **MariaDB: be careful.** Swarm stops a container that is not
  healthy. A database that is recovering after a crash or upgrading
  for a long time must not be stopped in the middle. The proposal is
  a start period of 10 minutes for this reason. Check with the real size
  of the data whether that is enough.
- Swarm sends requests to a container only when it is healthy. So a
  check that is wrong means: no requests at all, and a container that
  is started again and again. Test before it goes into `master`.
- Later, better than the bash line: an option of the program itself
  (for example `radiobrowser-api-rust --healthcheck`). The same is
  useful for Kubernetes (liveness and readiness).

### COMPOSE-6: More than one copy of the API (later)

The maintainer named scaling as a reason for Swarm. Before `replicas`
of `api` is set above 1, check which jobs of the server may run more
than once on the same database (checks, pull, cleanup; see WORKER and
JOBS).

### Open decisions

- Health check of the API later as an option of the program, or keep
  the bash line?
- The times of the checks (interval 30 seconds, start period 2 minutes
  for the API and 10 minutes for MariaDB) are guesses.

### Not part of it

- The image of the API itself (`Dockerfile`).
- Kubernetes. The helm chart is somewhere else.

---

## ORG: The project should not depend on one person

**Not a code package.** Result of a discussion with the maintainer
(2026-12-06). Under "Said by the maintainer" is only what he said himself.
The facts about associations under "What is known" were checked on
2026-12-06 on oesterreich.gv.at and on the pages of the BMI and the BMF.
They are information, not legal or tax advice. Check them again before
acting, fees and rules change.

### Problem

- Code, servers, domains and the corrections of data depend on the
  maintainer alone.
- Many apps and other projects use the database as a building block. If
  the maintainer has less time or is not available, there is nobody who
  can keep it running.

### Said by the maintainer

- He has thought again and again about founding some kind of association
  (Verein), because everything depends on him.
- **The real obstacle is people.** At the moment he has nobody whom he
  trusts enough to hand things over and who also knows enough.
- Whoever takes over one day will work with AI. So what is written down
  counts.
- Small steps first, the association moves to the back as something for
  later.
- The automatic renewal of the domain is set already.
- He once tried Open Collective, which takes donations for projects and
  pays expenses against invoices. That would have made open bookkeeping
  much easier. It did not work out: there was one answer and then nothing
  more, and they asked for a GitHub page again and again. He gave up,
  also because he was moving to GitLab at that time.
- **Money is not the problem.** The project is a hobby, hobbies cost
  money, and the costs stay within limits even with more servers. The
  real problem is to find fellow contributors.
- He would like people he can meet in person, in Vienna, maybe in the
  style of a regulars' table (Stammtisch).
- **He is not looking for programmers.** He works through the packages
  with AI, and he expects programming to move towards AI in the long run
  anyway. That makes the implementation much easier already.
- **He is looking for two kinds of people:** people who want to operate
  it, for example somebody who runs a server of his own, and people to
  discuss ideas with. The question is less how to build something and
  more whether an idea makes sense, and where new ideas come from.
- Today donations come in over a "coffee" page. It says there that the
  main purpose is to get at least the costs of the servers back.
- The other two weak points he solves in other ways: several servers
  again after the current work, and the quality of the data by the vote
  packages. Data of an open project will always be uneven.
- **Where the journey goes (said on 2026-12-07, for information):**
  after the big packages of Radio Browser his next project is "Deploy
  Robot". It is started, it is on GitLab, and it works in parts with
  Hetzner.
  - A deploy tool that hides the differences of the cloud providers.
    One says "deploy this helm chart" and gives the logins of one or
    several providers. The tool picks the cheapest one and sets it up:
    with k3s for a helm chart, with plain Docker for a single
    container.
  - It has releases: an update with a new container, and a way back
    to an older setup if the new one does not work.
  - Everything is defined independent of the provider. Every provider
    with an API shall be possible as a plugin.
  - **The reason for it: he wants Radio Browser to be much easier to
    deploy.** Ansible and Terraform are interesting but always very
    specific. He wants a kind of one-click solution, first for Radio
    Browser, later for other things.

### Thoughts behind the steps (suggested, the maintainer agreed with the direction)

- **Trust and knowledge are two problems.** Knowledge can be written
  down. Trust does not have to be all or nothing.
- **Less is irreplaceable than it feels.** The code is open, the data is
  available as a daily backup. Somebody else could set both up again.
- **The domain is the one thing that can not be replaced.** All apps find
  the servers by its DNS names. If the domain runs out or nobody can
  reach it, every app stops, however good the rest is documented.
- **An association alone does not solve the problem.** It gives the
  project an owner that is not a person. It does not give it a second
  person who can operate it.

### ORG-1: Secure the domain

- Automatic renewal: done (2026-12-06).
- Still to check: a long registration period, a means of payment that
  does not expire unnoticed, and that the mails of the registrar reach an
  address that is read.
- DNS: is it hosted at the registrar or somewhere else? The same
  questions apply there.
- Recovery of the account (second factor, recovery codes) written down
  where the person of ORG-2 can find it.

### ORG-2: Access for emergencies

- The access data sealed with somebody the maintainer trusts as a person.
  That person does not have to understand the technology.
- One sheet with it: what this is, when to open it, and whom to give it
  to.
- A list of everything that only the maintainer can reach: registrar,
  DNS, servers, the group at GitLab, the files of db.radio-browser.info,
  backups, mail addresses.

### ORG-3: Write down the operation

- Where what runs, how a server is set up, what to do when it stops.
- The TODO says why things are the way they are. Missing is the
  operation (see also JOBS and WORKER).
- Written so that a person with AI help can follow it.

### ORG-4: Small rights for helpers

- Roles that can do little harm: restart a service, read logs. Nothing
  that deletes or changes data.
- A way to give and take such a role without giving everything.

### ORG-5: Find fellow contributors

Wanted are operators and people to discuss ideas with, not programmers
(see "Said by the maintainer"). Trust grows over working together and
over meeting people.

**Operators: two levels, with different trust**

- A private mirror: somebody pulls the data and runs a server for
  himself or his community. This needs no trust and is possible today.
- A server in the public pool that all apps use: this needs trust and
  agreements. The same version and settings as the others, switching
  together (see PREC and the vote packages, where all servers must
  agree), how IP addresses and voter hashes are handled, who gets a DNS
  name. See TRUST.
- A good path: somebody starts with a private mirror and moves into the
  pool after it ran well for some months.

**Where operators could come from**

- People who run the software already. There are installations by
  others. The logs of the servers show who pulls the data regularly.
  These people have done the work once and are the first to ask.
- The developers of apps with many users. Their own mirror protects
  their app.
- VideoLAN (VLC). The maintainer was asked by them how to integrate the
  API, and they wanted a server of their own because they expect a very
  high number of requests. He recommended to keep the address of the
  server open as a setting, so that the public servers can be used too.
  A module for Radio Browser is in the main branch of VLC since August
  2025, with the address as a setting and the public pool as default
  (checked 2026-12-06). They are an organisation that is there for the
  long run, they have infrastructure, and they said themselves that they
  want to run a server. See also the load: when a release of VLC ships
  this with the public pool as default, the number of requests can rise
  a lot. One more reason to have several servers again before that.
- Organisations that run infrastructure for the public anyway:
  hackerspaces, universities, community networks, operators of mirrors
  for free software.
- Meetups about operations in Vienna (checked 2026-12-06, look up the
  current dates):
  - Cloud Native Vienna: in person, usually two longer talks and time to
    talk, hosted by a different company each time.
    https://www.meetup.com/cloud-native-computing-vienna/
  - There are also a Vienna DevOps Meetup, a Platform Engineering Vienna
    Meetup and a Vienna DevOps and Security Meetup. Not looked at in
    detail.
  - The story "from Debian packages to Kubernetes, and how the servers
    mirror each other" fits there better than at a Rust meetup.

**Projects that use the API and stand on their own feet**

The maintainer's point: many people write an app once and never continue.
Interesting are projects that are there for the long run, like Home
Assistant, which has had the link for a long time and is trustworthy.
Found on 2026-12-06 (the list of users on www.radio-browser.info is the
better source, this is only what a search showed):

- Home Assistant: integration "Radio Browser".
- Music Assistant: Radio Browser is one of its music providers.
- openHAB: a binding for Radio Browser.
- Shortwave: the radio app of the GNOME world, marked with a star on the
  users page.
- SearXNG: a search engine for Radio Browser is built in.
- Kodi: add-ons by several people.
- Lyrion Music Server (formerly Logitech Media Server): a plugin by the
  community.
- Smaller, but run by groups: musicpod (Ubuntu Flutter community),
  upmpdcli.
- moOde audio: a request to add Radio Browser is discussed in their
  forum.

What to ask them, in this order:

1. A person to talk to, and a place where changes of the API are
   announced to them.
2. Their opinion on packages before they are built.
3. Later, and only where it fits: a mirror of their own. Their users
   depend on the DNS names of Radio Browser, that is the argument.

Big projects are careful with taking over operation. The first two
points cost them nothing and are the realistic start.

**People to discuss ideas with**

- The developers of the apps. They know what their users ask for.
- Put packages of this TODO up for comment before building them, in a
  public place. Whether an idea makes sense shows quickly when the
  people who would use it read it.
- A regulars' table for operators and app developers, in Vienna or
  online, a few times a year.

**Make it easy to run a server**

- A short text: what a mirror needs, how to install it (Debian package,
  Kubernetes), how to keep it up to date. See ORG-3, JOBS and WORKER.

**Meet people in Vienna** (facts checked on 2026-12-06, look up current
dates):

- Rust Vienna: meetups in person with about two talks, usually every
  other month, often at Metalab, free. They look for speakers. A talk
  about Radio Browser (a Rust backend in production that many apps use)
  is welcome there. End it with the invitation to run a mirror and to
  discuss ideas, not with programming tasks.
- Metalab: the hackerspace in the first district, a meeting place of the
  tech community of Vienna. Also a possible place for a regulars' table
  of one's own.
- The OpenStreetMap regulars' table in Vienna, about every three months:
  people who care about open data, and who know Wikidata (see WIKIDATA).
- Grazer Linuxtage, every April, the largest event for free software in
  Austria, with a call for talks.

**Talk at Rust Vienna (wanted by the maintainer)**

- Where to look for the next dates and calls. The last call for talks
  had ended when this was checked (2026-12-06), the maintainer will look
  again from time to time:
  - Meetup page with the announced events:
    https://www.meetup.com/rust-vienna/
  - Call for talks: https://sessionize.com/rust-vienna
  - Contact of the organisers: contact@rust.wien
- Talks there are about 30 to 45 minutes, with questions afterwards.
  Plan 30 minutes.
- The maintainer likes to give talks, that is no problem for him.
- Not a list of features. Problems, and how he dealt with them.
- What the maintainer wants to tell:
  - The vandalism, in any case: why editing was switched off, and how
    votes should bring it back.
  - The mirror concept: why it is built so that servers mirror each
    other and that anybody could set one up.
  - The DevOps side, which is also his job: running it as a platform,
    the move from plain Debian packages to Kubernetes, scaling.
  - How he works with AI now: design discussions that end in work
    packages, so that the project stays alive although he has less time.
  - The history of the project, from the FAQ of the website. The FAQ
    needs an update first (see DOC).
  - At the end: who has ideas is welcome, and who is interested can take
    part.
- Proposed outline for 30 minutes:
  1. Opening, 2 min: one sentence that shows how close the project is to
     the audience, two or three numbers (stations, requests per day,
     apps).
  2. What it is and how it started, 4 min.
  3. Three stories, 6 min each, each with the problem, what was tried,
     the solution and one slide of code or configuration: the vandalism,
     the mirrors (with the change id that every server calculates the
     same way), the operation (Debian packages to Kubernetes, scaling
     the worker).
  4. Less time, still alive, 3 min: the work with AI, shown with one
     real package of this TODO.
  5. How to take part, 3 min: run a mirror of your own, discuss the
     open ideas, and where to reach him. Leave this slide up during the
     questions.
- The change of the web framework (rouille to axum, with tests that
  compare the old and the new output) is a fourth story in reserve, for
  a longer slot or for questions.

**People who already depend on the project**

- The developers of the apps that use the API. They have a reason to
  care that it keeps running. A list or channel for them, where changes
  of the API are announced, is also the place to ask for help.
- Radio hobbyists (SDR, amateur radio) for the identifiers of BEARER.

### ORG-6: Association (idea for later)

Only when there are people. See "What is known". Steps then: decide the
purpose and what the association should own, statutes from the model of
the BMI, report the founding in Vienna, bank account, move domain and
contracts.

### ORG-7: Money without an association (to look at)

Facts checked on 2026-12-06, check again before applying.

**A fiscal host** takes donations for a project and pays its expenses
against invoices. No legal entity of one's own is needed.

- The maintainer tried Open Collective before (see above). The host for
  open source projects there is Open Source Collective.
- Their rules today: a project on GitLab can apply, with a form and a
  manual review instead of the automatic check for GitHub. They prefer
  two administrators and a repository that belongs to a group, not to a
  person. They keep a share of the donations as a fee.
- So the question of the second person comes up here too.
- As long as the coffee page covers the costs of the servers, there is
  no pressure to change this. What is missing is people, not money.
- Worth asking a tax adviser once: whether donations that a private
  person receives for a project need to be declared.

**Grants** pay for work on the project, not for running costs.

- netidee (Internet Stiftung, Austria): one call per year, up to 60,000
  Euro per project, open for private persons, and it also funds the
  upkeep and further development of existing internet projects. The
  results must be open source. In 2026 the whole call had 300,000 Euro,
  less than the years before.
- NLnet (Netherlands, European money): grants of 5,000 to 50,000 Euro
  for open internet projects. The NGI Zero Commons Fund had its last call
  in June 2026. Their page names 3 January 2027 as the next deadline of
  the programmes that follow. Read the current conditions there.
- The packages of this TODO are close to what a proposal needs: a
  problem, a plan in steps, and what is open.
- A grant could also pay a second developer for a while. That is one way
  to get to know somebody through work, see ORG-5.

### What is known about associations (Austria, checked 2026-12-06)

**Founding**

- An association is founded by agreeing on statutes. At least two persons
  are needed.
- The founders report the founding in writing to the association
  authority (Vereinsbehörde), with the statutes. In Vienna that is the
  Landespolizeidirektion, elsewhere the Bezirkshauptmannschaft.
- The authority has four weeks, in special cases six. If it does not
  declare the association unlawful in that time, the association exists
  as a legal person when the time is over. On request it can say earlier
  that it does not object.
- Fees: 21 Euro for the report plus 6 Euro per sheet of the statutes, and
  6.50 Euro for the earlier answer on request. (Older pages still show
  14.30 and 3.90 Euro.)
- The association gets a number in the central register of associations
  (ZVR). The number has to be shown in public communication, e.g. on the
  website.

**What the statutes must contain**

- Name, seat, purpose, the activities and how they are paid for, rules
  for membership, rights and duties of members, the organs, how decisions
  are made, how disputes are settled, what happens when the association
  is dissolved.
- The BMI offers model statutes (version of April 2024).

**Organs, and how many people that means**

- A general meeting of the members, at least every five years.
- A board (Leitungsorgan) of at least two natural persons.
- At least two auditors (Rechnungsprüfer). They must be independent and
  unbiased, so they can not be the board.
- In practice: four people. Two can found it, but two more are needed as
  auditors.

**Taxes and donations**

- An association is not tax privileged automatically. Only associations
  with a charitable (gemeinnützig), benevolent or church purpose can be,
  and the statutes must show it clearly. The BMF offers model statutes
  with the additions needed for that.
- Whether running an open directory of radio stations counts as
  charitable is not known. A question for a tax adviser or the tax
  office.
- Donations that donors can deduct from their tax: possible for
  charitable organisations in general since 2024, on application to the
  tax office, at the earliest one year after the founding.

**Liability**

- The association is liable with its own assets. Board members and
  auditors who work without pay are liable only in a limited way
  (according to the WKO; check the details).

### Open decisions

- Who is the person of ORG-2?
- What could the association own, if it comes: domains, contracts for
  servers, a bank account, the role of the responsible party in the
  imprint and for data protection, the accounts that own the
  repositories.
- Alternative to an association of one's own: an existing organisation
  that takes projects under its roof. Less work, less control.

### Not part of it

- A company (GmbH) or a foundation.
- Any change of the licence or of who owns the code.

---

## TLS: HTTPS for servers of other operators

Under "Decided" is only what the maintainer said himself. Everything
else is a proposal. Facts about Let's Encrypt and other software were
read on 2026-12-07, check them again before building.

### Problem

- A server in the pool needs two names in its certificate: its own name
  (e.g. `de1.api.radio-browser.info`) and the shared name
  `all.api.radio-browser.info`. Some clients use
  `https://all.api.radio-browser.info/` directly. VLC does by default.
- The certificate for the shared name can not be got by the normal
  check over HTTP: the check goes to the shared name and lands on any
  server of the pool.
- Today the maintainer gets it with the DNS challenge. That needs
  access to the DNS zone of the project. He can not give this access
  to another operator.
- So today nobody else can run a server in the public pool, even if
  everything else is ready. This blocks ORG-5 (more operators).
- A second, smaller point: who installs the Debian package has to set
  up HTTPS by hand. Docker Compose (Traefik) and Ansible (Nginx or
  Apache with Certbot) do it automatically.

### Decided

- **At the very beginning the certificates were copied by hand. Now
  the DNS challenge is used, and it works very well.**
- **Before, clients could not use `all.api.radio-browser.info` with
  HTTPS,** because the certificates did not contain this name. Since
  the DNS challenge it works.
- **The problem the maintainer sees:** if somebody else sets up a
  server, he can not give them the access.
- **Wait for way B** (the permanent DNS entry per operator). He hopes
  that it becomes common, maybe in 2027. **Until then he runs the
  servers of the public pool himself.** Decided on 2026-12-07.

Asked, not decided: is it a good idea to build the automatism of Let's
Encrypt into the backend, or should there always be a proxy in front?

### What exists

- `README.md`, section "SSL": "Radiobrowser does not yet support
  connecting with https to it directly." Example for Apache, link to
  Certbot.
- `docker-compose-traefik.yml`: Traefik in front, gets certificates
  itself (`SOURCE`, `EMAIL`).
- `ansible/`: playbook with Nginx or Apache and Certbot.
- `debian/`: `postinst` and `radiobrowser.service`. No proxy, no
  certificate.
- `src/api/calls.rs`, `dns_resolve`: the list of servers
  (`/json/servers`) is a DNS lookup of the fixed name
  `all.api.radio-browser.info`, then a reverse lookup of every address.
  So "the list of servers" and "the addresses behind the shared name"
  are the same thing today.

### Proposed details (suggested, confirm when implementing)

**One thought first**

Who is in the pool answers requests for the shared name anyway. The DNS
entry gives him that, not the certificate. So the certificate adds
little power. What must not be given away is the access to the DNS
zone, because with it everything of the project can be changed. The
ways below differ in how well these two things are separated, and in
what happens when an operator leaves.

**Part 1: HTTPS for the own name, with the Debian package**

- Not in the backend. Reasons:
  - Every weakness in the TLS library would need a new release of the
    backend. A proxy from the distribution gets its updates by itself.
    With one maintainer this weighs most.
  - A proxy brings limits for slow clients and for connections. In the
    backend they would have to be built.
  - In Kubernetes the ingress does it. The code would be used only in
    one of the ways to install.
- Instead: the package brings an optional, ready config for a proxy
  and a short text what to enter (name of the server, mail address).
  The proxy must pass on the address of the client (`X-Forwarded-For`,
  see ROLLOUT B4).
- **Which proxy: Nginx with Certbot** (proposal). The maintainer asked
  about Caddy or Nginx, and used mainly Apache before.
  - The reason for a proxy was: updates come from the distribution.
    That is true for Nginx and Apache. For Caddy it is not: Debian
    stable (trixie) has Caddy 2.6.2 from 2022, and its tracker lists
    open security issues for it. A current Caddy needs the backports
    or the package source of Caddy itself, so one more source that
    every operator has to trust and to keep.
  - The Ansible playbook already sets up Nginx (default) or Apache with
    Certbot. The package can use the same config. One way less to
    keep.
  - The DNS challenge for the shared name: Certbot has packages for
    many DNS providers. Caddy needs a self-built program with a module
    for the DNS provider.
  - With Nginx the program that gets the certificate can be changed
    (Certbot today, another one later for way B). With Caddy it is
    built in.
  - What speaks for Caddy: three lines of config and HTTPS without any
    further step. For a private mirror with only its own name this is
    the most comfortable way. It can be described in the docs as an
    alternative, but not be the way of the package.
  - Apache works as well. Nginx is proposed only because it is the
    default of the playbook.
  - To check with every proxy: how it handles the big lists that the
    new server sends as a stream without length (ROLLOUT B3). Nginx
    collects answers by default before it passes them on.
- This covers only the own name. The shared name can not be part of a
  general automatism (see part 2).

**Part 2: the shared name, the ways**

A. **Two lists.** The shared name holds only servers that have the
   certificate (today: the servers of the maintainer). Servers of
   other operators have only their own name and are found over a
   second list. Clients that ask for the list of servers reach all,
   clients with the fixed shared name reach the servers of the
   project.
   - Good: no key and no access leaves the project. Can be done today.
     Fits the two levels of operators of ORG-5.
   - Bad: clients with the fixed name never use the other servers, so
     these take less load away. `/json/servers` must change, because
     today it reads the shared name (see "What exists"). Old clients
     that build their list from the shared name see only the servers
     of the project. They keep working.

B. **A permanent DNS entry per operator** (`dns-persist-01`, a new
   kind of check). The maintainer adds one TXT entry to his zone that
   names the account of the operator at the certificate authority.
   After that the operator gets and renews the certificate himself,
   without any access to the zone. To end it, the maintainer removes
   the entry.
   - How it goes, step by step:
     1. The operator creates an account at the certificate authority
        with his program. The account has an address (a URL).
     2. He sends this address to the maintainer. It is no secret.
     3. The maintainer adds one TXT entry by hand:

        ```
        _validation-persist.all.api.radio-browser.info  TXT
          "letsencrypt.org; accounturi=https://acme-v02.api.letsencrypt.org/acme/acct/1234567890"
        ```

        It says: this authority may give certificates for this name
        to this account.
     4. From then on the program of the operator gets and renews the
        certificate alone. It never touches the DNS.
     5. The own name of the server is checked in the normal way,
        because it points only to this server.
   - Without the addition `policy=wildcard` the entry is valid only
     for exactly this name. Do not set it.
   - `persistUntil=<time>` gives the entry an end. Then the permission
     has to be renewed on purpose, for example once a year.
   - One entry per operator at the same name. The draft does not say
     outright that several accounts for one name and one authority are
     allowed, but its rules read like that. To check (TLS-0).
   - To end it: remove the entry. New checks fail then. What was
     checked shortly before stays valid for a while at the authority,
     and the last certificate until it ends. For "at once" the account
     has to be closed, and that only the operator can do.
   - What has to be kept safe is now the key of the account of the
     operator, no longer the access to the zone.
   - Good: exactly the separation that is wanted. One entry per
     operator, one line to remove him. No service to run.
   - Bad: new, and not ready. State on 2026-12-07, mostly from pages
     of others, to check:
     - Let's Encrypt: announced in February 2026 for the second
       quarter, not in production, no date. It waited for a change of
       the draft for security reasons. That change came in September
       2026.
     - Google Trust Services (free too): in production since
       2026-09-28, but with the older form of the entry.
     - Programs: lego since 5.0 (5.6 for Google), acme.sh since 3.1.4,
       Posh-ACME since 4.35. Certbot and cert-manager have no release
       with it.
     - The standard is a draft and still changes. The form of the
       entry changed in September 2026: the newer drafts put a value
       that the program of the operator computes (a hash) instead of
       the readable address of the account. The example above shows
       the older form. The steps stay the same: the operator gives a
       value, the maintainer enters it.
     - So: nothing to build on today. Look again when Let's Encrypt
       has it in production.

C. **A small zone only for the challenge.** The name
   `_acme-challenge.all.api.radio-browser.info` is handed over to a
   small DNS server of the project. Every operator gets his own key
   that may change only this one entry. Works with the DNS challenge
   of today and with all common programs.
   - Good: works now. A key per operator, can be taken away alone.
   - Bad: one more service that the project runs. If it is down, no
     certificate can be renewed (the servers keep running until the
     certificates end). It is a central piece.

D. **Copy the certificate and the key to the operators.** Not
   proposed. One key at many places, a leak hits all, and the
   maintainer would have to send it again for every renewal.

**Direction (decided, see above)**

- B, when Let's Encrypt and the common programs can do it. Until then
  the public pool has only servers of the maintainer.
- A and C are not followed for now. They stay here as the ways to
  take if B does not come.
- Other operators can run a server with its own name already today,
  outside of the pool (the first level of ORG-5). That needs nothing
  of this package.
- Look at the state of B again in the middle of 2027.

**When an operator leaves the pool**

- Remove his addresses from the DNS, and his entry (B) or his key (C).
- His last certificate stays valid until it ends. To check: how the
  owner of the domain can have it revoked, and whether shorter
  certificates are an option.

### TLS-0: Check

- The state of `dns-persist-01` at Let's Encrypt and in the programs
  in use.
- Which clients use the shared name with HTTPS directly (list of
  User-Agents, METUA), and how much of the load that is.
- How the access to the DNS zone is limited today (ROLLOUT C5a).

### TLS-1: Proxy with the Debian package

Optional config for Nginx with Certbot (the same as the Ansible
playbook uses), text in `README.md`, test on a fresh machine. Replace the sentence "does not
yet support" by the three ways that exist.

### TLS-2: The name of the pool as config

`dns_resolve` reads the name from the config instead of the fixed
text. Default as today. Needed for A, and useful for anybody who runs
an own group of servers.

### TLS-3: Shared name for other operators (way B)

When B is ready (TLS-0): a text for operators how to get the value
for the entry, where the maintainer keeps the list of entries, an end
date for every entry, and what is done when an operator leaves.

### TLS-4: Second list (way A), only if B does not come

Where the wide list of servers comes from (a second name or SRV
entries), what `/json/servers` returns, text in the docs for clients.

### Open decisions

- Proxy with the package instead of TLS in the backend: agreed?
- Nginx with Certbot as the proxy of the package: agreed?
- If B is not ready by the end of 2027: A or C?
- Who decides that a server of another operator goes into the shared
  name, and by which rules (ORG-5).

### Not part of it

- TLS between the servers when they pull from each other (they use the
  normal HTTPS of the other server).
- A certificate authority of the project.
- Changing the shared name or taking it away. Existing apps must keep
  working.

---

## ACMEZONE: A small zone for the DNS challenge

Under "Decided" is only what the maintainer said himself. Everything
else is a proposal. Facts about other software were read on
2026-12-07, check them again before building.

### Problem

- The certificates are got with the DNS challenge. For this
  cert-manager writes into the zone `radio-browser.info` at
  Cloudflare. So every cluster holds a key that can change entries of
  the main zone. A stolen key could point the whole project somewhere
  else.
- A second DNS provider (POOL-1) is not possible like this: the entry
  of the challenge would have to be written to both providers.
- When the zone is kept as a file in GitLab (POOL-1), the tool would
  remove the entries that cert-manager writes, unless they are
  excluded.

### Decided

- **Let's Encrypt is a base feature.** The certificates are made with
  cert-manager.
- **The small zone and `cnameStrategy: Follow` shall be done in any
  case.** Decided on 2026-12-07.
- **The small zone is created at deSEC from the start, as
  `acme.radio-browser.info`.** Decided on 2026-12-07, after the order
  in POOL-1 put deSEC first. It replaces the earlier decision of the
  same day (a second domain at Cloudflare).
  - He liked: no second domain, a key that can only write the
    entries of the challenge and can not cause a bill, no second
    move later.
  - He was told the price: the solver for Cloudflare that is built
    into cert-manager is replaced by a webhook of a single person.
    His answer was understood as: this part is then in his own
    hands, and that is fine.
- **CAA entries are wanted** (2026-12-07). As he understands them:
  entries that limit which certificates can be made. If that is so,
  he wants them. (It is so: they say which certificate authority may
  issue, and with the additions also which account and which kind of
  check.)
- **The webhook: if there is one for deSEC, that one is taken**
  (2026-12-07). No own one is written, **and no own image is built**
  either. The image that exists is used.
- **The alarm is done with Red Sift Certificates Lite** (decided on
  2026-12-07, last word of that day). Exactly this service. The
  maintainer sets it up himself.
  - How it came to this: first he said "at about half of the time",
    then that every own alarm logic is optional and for later (he
    has done without one for many years), then that a ready, free
    service from outside would be much better than something he
    has to build or run himself.
  - An own alarm (Prometheus, which he uses already) stays optional
    and for later. It is not a condition for any step.
- **A key that could buy domains is a no-go.**
- Cloudflare stays the provider of the main zone at the start
  (POOL).

### What exists

- The zone `radio-browser.info` is at Cloudflare. The domain is at
  domaindiscount24.
- cert-manager in the cluster, with the DNS challenge over Cloudflare.
  It gets certificates for the own name of a server and for the
  shared name `all.api.radio-browser.info` (ROLLOUT C5a).
- The setup of cert-manager is not in the repository of the server.
  Where it is written down: to check.

### Proposed details (suggested, confirm when implementing)

**How it works**

1. A small zone `acme.radio-browser.info` at deSEC. It holds nothing
   but the entries of the challenge.
2. In the main zone, two name server entries hand this part of the
   name over to deSEC:

   ```
   acme.radio-browser.info  NS  ns1.desec.io
   acme.radio-browser.info  NS  ns2.desec.org
   ```
3. In the main zone, one fixed entry per name that is in a
   certificate, for example:

   ```
   _acme-challenge.all.api.radio-browser.info  CNAME  all-api.acme.radio-browser.info
   _acme-challenge.de1.api.radio-browser.info  CNAME  de1-api.acme.radio-browser.info
   ```
4. cert-manager is told to follow such entries
   (`cnameStrategy: Follow` in the solver) and gets a key for the
   small zone only. It writes the entry of the challenge there.
5. Let's Encrypt asks for the name in the main zone, follows the
   CNAME, is sent on to deSEC and finds the entry.

Everything that is in `radio-browser.info` today stays as it is. Only
the entries of steps 2 and 3 are added.

**The small zone at deSEC**

- Cloudflare can hand over a part of a domain to another provider
  with name server entries, also in the free plan. It is the way the
  maintainer knows from AWS.
- To check: that deSEC takes `acme.radio-browser.info` as a domain of
  its own, while `radio-browser.info` is somewhere else. And later:
  that it still works when `radio-browser.info` is a domain in the
  same account (POOL, target).
- deSEC signs every zone (DNSSEC). Nothing of it is entered in the
  main zone (no DS entry). DNSSEC stays off.
- The entries of steps 2 and 3 are part of the file in GitLab
  (POOL-1). So every provider of the main zone has them. The small
  zone itself is not written by the pipeline.
- The lowest time to live at deSEC is 3600 seconds by default. For
  the entries of the challenge that is fine in itself. To check in
  ACMEZONE-3: how long cert-manager waits until it sees a new entry,
  and whether an old "not found" is remembered by resolvers for
  long.
- The small zone is at one provider only. If deSEC is down, a
  renewal waits and is tried again. A certificate is renewed weeks
  before it ends, so a short outage does not hurt.
- The small zone is not the backup zone. The backup is a copy of the
  main zone at a second provider (POOL-1). The small zone is what
  makes it possible: the copy then only needs the fixed entries.

**The key**

- At deSEC a key can be limited to single domains, names and types
  of entries (read on 2026-12-07). Proposal for the key of a
  cluster:
  - Nothing is allowed by default.
  - One rule: writing is allowed for the domain
    `acme.radio-browser.info`, type TXT.
  - To check: that the key can not create or delete domains, and
    what the webhook needs to read.
- deSEC sells nothing. A key can not buy and can not cause a bill.
  That answers the no-go.
- One key per cluster, so that one can be taken away alone.
- After the switch the old key with rights on the main zone is
  removed from the clusters and made invalid at Cloudflare.

**The webhook for cert-manager (the risk of this way)**

- cert-manager has no solver for deSEC built in. There are webhooks
  of single persons: `kmorning/cert-manager-webhook-desec` and
  `irreleph4nt/cert-manager-webhook-desec-http`. A newer build of
  the first one exists as an image of another person. To check
  which one is kept up.
- Because Let's Encrypt is a base feature:
  - Read the code once. It is small.
  - Use the image of the author (decided). Fix it by its digest, not
    only by a tag, so that it can not change without being seen.
  - A foreign image in the cluster is acceptable here because of the
    small key: all it holds is the right to write TXT entries in the
    small zone.
  - Test with the version of cert-manager that is in use, on the
    staging server of Let's Encrypt first.
  - Keep the issuer with Cloudflare until one real certificate was
    renewed over deSEC.
  - If the webhook is given up by its author some day: the fixed
    image still works for a while. Then the other webhook is
    tried. As a way back the solver for Cloudflare stays possible
    as long as the main zone is there.
- To check: the limits of deSEC for writes over the API, when
  several clusters ask at the same time.

**What a stolen key can do, and what not**

- It can write TXT entries into the small zone. With that it can get
  a certificate for the names whose challenge points there. To
  misuse such a certificate the thief also has to get between the
  clients and the servers.
- It can remove the entries of the small zone. Then renewals fail.
  That is seen in cert-manager, and at the latest by the mail of
  the service (ACMEZONE-6).
- It can not change where any name of the project points, it can not
  touch the main zone, and it can not cost money. Today's key can
  change the main zone.
- So it is clearly safer than today, but not without any risk.

**One more lock: say in the DNS who may get certificates**

- A CAA entry in the main zone says which certificate authority may
  issue for the domain. Let's Encrypt also reads two additions in it:
  the account that may ask, and the kind of check that is allowed.
- With these, a stolen key for the small zone is not enough: the
  thief would also need the key of the account at Let's Encrypt.
- The entry lies in the main zone, which the key of the small zone
  can not change.
- One entry per account, so one per cluster. A new server needs a new
  entry before its first certificate. Servers of other operators
  would need one too (TLS).
- The form, as shown in the forum of Let's Encrypt (read on
  2026-12-07). Let's Encrypt has enforced the additions in
  production since 2022:

  ```
  CAA 0 issue "letsencrypt.org; accounturi=https://acme-v02.api.letsencrypt.org/acme/acct/<number>; validationmethods=dns-01"
  ```
- **Where to put it: at `api.radio-browser.info`, not at
  `radio-browser.info`.** A CAA entry is valid for the name and
  everything below it, and the nearest one wins. At
  `api.radio-browser.info` it covers `all.api` and the servers, and
  nothing else.
- **Danger at the top name:** an entry at `radio-browser.info` is
  also valid for `www` and every other name. If the web page gets
  its certificate somewhere else (another authority, or Let's
  Encrypt with the account of a hoster), that would stop working.
  So first make a list of all certificates of the domain (the public
  logs, for example crt.sh) and who gets them. Only then a plain
  entry at the top, without account.
- The account number of a cluster is in the status of its issuer in
  cert-manager.
- To check: that cert-manager keeps its account when a cluster is
  set up again (the secret with the account key has to be kept,
  otherwise the entry has to be changed then).
- To check with POOL-4: the check for CAA follows a CNAME. If a name
  of a certificate becomes a CNAME to a name of a DNS provider some
  day, the CAA entries of that target count.
- For servers of other operators (TLS) and for the new challenge
  (dns-persist-01): each of their accounts needs an entry too.

**Several servers ask for the same name**

- Every server gets a certificate with its own name and the shared
  name. So two clusters can write an entry for the shared name at the
  same time. Several entries of this kind under one name are allowed.
  To check: that every webhook removes only its own entry and does
  not overwrite the one of another cluster.

**How the base feature stays safe during the change**

- The old and the new way can exist next to each other in
  cert-manager (two issuers or two solvers).
- First the test environment of Let's Encrypt and a name that nobody
  uses.
- Then one real certificate. Start a renewal by hand, do not wait for
  the date. Only then the others.
- After every step of the change: look at the end dates of the
  certificates by hand (`kubectl get certificate -A`). The service
  of ACMEZONE-6 is the net behind it.
- A certificate stays valid for weeks after a failed renewal, so
  there is time to go back.
- **The time gets shorter** (read on 2026-12-07): Let's Encrypt
  issues certificates for 64 days from 2027-02-10 and for 45 days
  from 2028-02-16, instead of 90 today. A passed check of a name is
  also remembered for a shorter time (10 days, later 7 hours). So
  the DNS challenge really runs at every renewal, and a broken
  webhook is felt sooner.

**Ways that were looked at and not taken**

- **A second domain at Cloudflare** (the first decision of
  2026-12-07). At Cloudflare the small zone would have to be a
  second, completely new domain, because Cloudflare can not hold a
  zone for a part of a domain in its free plan and a key there is
  valid for a whole zone. A paid plan does not help: a zone for a
  part of a domain and zone transfers exist only in the Enterprise
  plan. It would keep the built-in solver, but cost a domain per
  year that needs the same care as the first one, and a second move
  when Cloudflare is dropped.
- **Scaleway DNS.** It has zones for parts of a domain. A key there
  is limited to a project (`DomainsDNSFullAccess`), not to a zone or
  to entries. It was not settled whether such a key can buy domains
  over the registrar API of Scaleway
  (`POST /domain/v2beta1/buy-domains`): no page says it in words, so
  it has to be assumed that it can. That is the no-go. A test
  without cost would be a buy request that can not succeed, with a
  key that has only this right: "not allowed" (403) means the key
  may not buy. This matters again if Scaleway DNS is used as a copy
  of the main zone (POOL).

### ACMEZONE-0: Write down what is there

Which issuer and solver, which key and what it may change, which
names are in which certificate, in which cluster. This is also a part
of ORG-3.

### ACMEZONE-1: The small zone and its keys

- Needs the account at deSEC (POOL-1).
- The domain `acme.radio-browser.info` at deSEC.
- The two name server entries in the main zone. Test:
  `dig NS acme.radio-browser.info` from outside.
- One limited key per cluster. Test with `curl` that it can write a
  TXT entry in the small zone and nothing else.

### ACMEZONE-2: The CNAME entries

One per name in a certificate, in the main zone. They change nothing
as long as nobody follows them.

### ACMEZONE-3: The new way, tested

- Choose the webhook (one that exists, decided), read it, fix its
  version. Proposal to look at first:
  `irreleph4nt/cert-manager-webhook-desec-http`. It has a helm chart
  and says that it handles the limits of the API of deSEC. To check:
  when it was changed last, and whether it works with the version of
  cert-manager in use.
- A second issuer with `cnameStrategy: Follow`, the webhook and the
  new key, against the test environment of Let's Encrypt, with a
  certificate for a name that is not in use.
- Measure how long it takes. Try two clusters at the same time for
  one name.

### ACMEZONE-4: Switch the real certificates

One first, with a renewal started by hand, then the others. The new
server at Scaleway (ROLLOUT) is set up this way from the start.

### ACMEZONE-5: Take the old key away

Remove it from the clusters, make it invalid at Cloudflare.

### ACMEZONE-6: Alarm

**To do (decided on 2026-12-07): Red Sift Certificates Lite.** Done
by the maintainer. It does not depend on the other sub packages and
can be done first.

1. Make an account at Red Sift Certificates Lite (free, no credit
   card).
2. Enter the own name of every server
   (`de1.api.radio-browser.info`), and `all.api.radio-browser.info`.
   Other names of the project with a certificate too (for example
   `www`).
3. Set the address the mails go to. Best an address that more than
   one person reads, as soon as there is a second maintainer (ORG).
4. Look whether the service shows the certificates that are in use
   today, with the right end dates.
5. Write into the notes for a new server (ROLLOUT): enter its name
   here too.

Everything below is optional and for later (an own alarm). It is
kept so that the talk is not lost.

- In addition to the service: a look at the end dates after every
  change in this package.
- **Is it needed? (asked by the maintainer.) The view that was
  given: useful, but small.**
  - Let's Encrypt only issues. The renewal is done by cert-manager
    in the own cluster, with the webhook and the key. If one of
    them breaks, nobody outside notices.
  - Let's Encrypt sent a mail before a certificate ran out. It
    stopped that on 2025-06-04. Its own advice with the shorter
    lives is to have monitoring for certificates that are not
    renewed.
  - This package changes the way of the renewal (new provider, a
    webhook of a single person), and the life of a certificate gets
    shorter in 2027 and 2028. So the time to notice a problem by
    chance gets shorter too.
  - Without an alarm the first sign is that apps can not connect
    anymore, on all servers that share the broken part.
  - The cost is one rule. cert-manager has the numbers and
    Prometheus is there. No new software.
  - If no alarm is wanted: the least is a look at the end dates
    after every change in this package, and once a month.
- If it is done, when (said first: at about half of the time). How
  this is read (proposal, to confirm): cert-manager renews by
  itself when two thirds of the life of a certificate are over (to
  check for the version in use). An alarm at half of the whole life
  would fire before that, for every certificate, always. So: **the
  alarm fires when half of the time between the planned renewal and
  the end is over and the certificate is still the old one.**
  - Today (90 days): renewal at day 60, alarm when fewer than 15
    days are left.
  - From February 2027 (64 days): alarm at about 11 days.
  - From February 2028 (45 days): alarm at about 7 days.
- Not a fixed number of days, but a rule, so that it stays right
  when the life gets shorter. As a rule for Prometheus (names of the
  metrics from memory, to check):

  ```
  (certmanager_certificate_expiration_timestamp_seconds - time())
    < 0.5 * (certmanager_certificate_expiration_timestamp_seconds
             - certmanager_certificate_renewal_timestamp_seconds)
  ```
- A second alarm: a certificate that is "not ready" for more than a
  few hours.
- **How such an alarm is made** (asked by the maintainer on
  2026-12-07: does it come by mail, are there tools?). There are
  tools, nothing has to be written. Three ways, from small to big:
  1. **A check from outside.** A small program asks the servers
     over HTTPS like a client and reads the end date of the
     certificate that is really served. Open tools for this: Uptime
     Kuma (with a web page, has the alarm for certificates built
     in) and Gatus (one config file, fits to GitLab). Both send
     mail, and also push messages to the phone (ntfy, Telegram,
     Matrix and others).
  2. **A rule in Prometheus with Alertmanager.** The rule above.
     Alertmanager sends the mail. Only worth it if Alertmanager
     runs already. It sees more (also a renewal that fails), but it
     runs in the same cluster that may have the problem.
  3. **A ready service** of a company that does way 1. There are
     free ones, see below.
- **Said by the maintainer on 2026-12-07: a ready, free service
  that asks over HTTPS every day would be much better** than
  something he has to build or run himself. And the check has to
  come from outside, not from the cluster itself. So way 3 was
  proposed, and he decided for it:
  - **Red Sift Certificates Lite** (formerly Hardenize; read on
    2026-12-07). It is the service that Let's Encrypt itself names
    since it stopped its own mails. Free for up to 250 certificates,
    no credit card. It sends a mail 7 days before a certificate
    ends.
  - Setup: an account, and the names to watch. Enter the own name
    of every server (`de1.api.radio-browser.info`, later the one of
    the second server), not only the shared name. The certificate
    of a server holds both names, and behind the shared name a
    check reaches only one of the servers.
  - Limits: 7 days is fixed in the free plan, as far as read. Mail
    only. The company is from the United Kingdom, so Europe but not
    the EU. It learns the names of the servers, which are public
    anyway.
  - Let's Encrypt lists more services on its page about monitoring
    (for example TrackSSL). A search shows many small free ones of
    unknown origin. Not proposed without a closer look.
  - To check: a European service with a free plan. None was
    verified on 2026-12-07.
  - It costs nothing to keep and no work to run. So it can be set
    up at any time, also before the rest of this package.
- **Also said on 2026-12-07: he uses Prometheus already.** This is
  the second choice now, for the case that more is wanted than a
  mail 7 days before the end:
  - Way 2 as the base: the rule above, with the numbers of
    cert-manager.
  - The look from outside (way 1) with Prometheus too: the
    blackbox exporter asks a server over HTTPS and gives the end
    date of the certificate that is really served
    (`probe_ssl_earliest_cert_expiry`). It sees what the users see,
    also the shared name on every server.
  - To check: does Alertmanager run already, and where do its
    messages go? If not, it is the one piece to add. It sends mail
    and can call other services.
  - The weak point: a Prometheus that runs only in the cluster it
    watches is silent when that cluster is gone. With the second
    server: the Prometheus of each server also asks the other one
    (blackbox exporter). That is decentral and needs no place
    outside.
  - The same check tells when a server does not answer. POOL-2
    needs exactly this, from two places. So it is not an extra
    piece only for certificates.
  - Uptime Kuma or Gatus are then not needed. They stay the choice
    for an operator who has no Prometheus (TLS).
- Mail needs a mail server or a mail account that the tool may send
  with. To check what the project has. A push message to the phone
  (ntfy is open and can be run by oneself) needs none.
- The alarm should go to more than one person or place as soon as
  there is a second maintainer (ORG).

### ACMEZONE-7: CAA entries with the accounts

Decided: wanted. After the switch works.

1. The list of all certificates of the domain and who gets them.
2. An entry at `api.radio-browser.info` with the certificate
   authority only. Renew one certificate.
3. The same entry with the accounts of the clusters and the kind of
   check. Renew one certificate.
4. Test on the test environment that another account is refused.
5. Write down: a new cluster needs its entry before its first
   certificate (ROLLOUT).
6. Later, after the list: a plain entry at `radio-browser.info`.

### Open decisions

None for the work of this package. Only if an own alarm is added
one day: is the reading of "half of the time" agreed (ACMEZONE-6)?

### Not part of it

- A second DNS provider for the main zone (POOL-1). ACMEZONE makes it
  possible.
- The zone as a file in GitLab (POOL-1).
- Certificates for servers of other operators (TLS).

---

## POOL: How many servers, and where

Under "Decided" is only what the maintainer said himself. Everything
else is a proposal. Facts about hosters were read on 2026-12-07.

### Problem

- The service runs on one server at one hoster. That is not stable: a
  hoster can fail, a data centre can fail, an account can be locked.
- The question is how many servers, hosters and countries are needed
  until it can be called stable, and whether servers outside of Europe
  are needed.

### Decided

- **At least two data centres at two different hosters.** Several data
  centres of one hoster are not enough, also if that would be cheap
  (Hetzner).
- The first server is at Hetzner (Germany). The second is planned at
  Scaleway (France), see ROLLOUT. The maintainer likes Scaleway: he
  uses it at work, it has good features, and it is in Europe.
- **Exoscale (Austria) would please him very much.** It is rather
  expensive (ROLLOUT C7).
- Asked, not decided: does it need at least one server outside of
  Europe, one in Asia and one in the USA? Hetzner is in the USA too.
- **"Stable" also means that the time of a request is short.**
- **A plan he always had: clients get the nearest server by
  themselves.** The DNS shall answer with the address of a server
  that is near.
- **Where the DNS is today:** the zone is at Cloudflare. That was a
  good choice because Let's Encrypt works well with it, which is
  needed for the DNS challenge. The domain is rented at
  domaindiscount24, and Cloudflare is entered there as the host of
  the zone. The zone was moved several times before: it was at
  Hetzner once, and at another provider (heard as "Ultra").
- Cloudflare is good and big, but it can fail like any other. That
  already happened to him.
- **Cloudflare stays the main DNS provider at the start** (said on
  2026-12-07 with ACMEZONE). Later the zone or parts of it can be
  moved, or several copies of the same zone are kept as a fallback,
  as discussed here.
- **Asked on 2026-12-07, not decided:** could the main zone move to
  Scaleway first, with the backup zone at Hetzner? What he sees:
  Cloudflare has a big infrastructure with many name servers and is
  probably very good because of that. At Hetzner the DNS is a side
  product and probably less stable. With a backup zone at another
  provider that is probably not such a problem. Could there be any
  number of backup providers (Scaleway, Hetzner, "Ultra",
  DigitalOcean)? Would providers that only do DNS be the better
  choice?
- **Direction, said on 2026-12-07:**
  - He likes Bunny DNS very much (also the web page). Bunny DNS could
    become the main zone, or one of the active copies, and at some
    time Cloudflare is dropped completely. In the end he wants only
    European providers.
  - He would pay for Bunny DNS. That would be fine.
  - A gain he sees: the provider is there for one thing only, the
    DNS.
  - The backup zone would probably be at deSEC. He found them before
    and likes them, most of all how they manage that it costs
    nothing.
  - **First step in any case:** test the switch "Multi-provider DNS"
    at Cloudflare, when he is at home again and if he finds it.
- **Let's Encrypt is a base feature.** The certificates are made with
  cert-manager today. He knows that cert-manager can work with
  Cloudflare, and is not sure about Hetzner and Scaleway. This is very
  important to him.
- **A second DNS provider must also work with the DNS challenge of
  Let's Encrypt.** Asked: does that work with two providers at all,
  and does one have to script something?
- **A direction: prefer European services.** He wants to support
  services from here with his money, also if it is not much. He
  brought the same direction into his work.
- He likes Scaleway since the start, the system and the web page, and
  recommended it at work as an alternative to AWS. OVH always looked a
  bit old to him (he thinks they are bringing new pages now). Bunny
  DNS is interesting to him, also because it is European.
- **What he liked most at Constellix:** changes to the DNS could be
  collected and then be made active together, like a commit. Such a
  commit could be undone, and there was a history. He has seen this
  at no other provider, also not at Amazon: elsewhere a change of one
  entry is active at once, can not be undone and leaves no history.
  Asked: is there something with these features today?
- He once had a DNS provider, **Constellix**, that gave different
  addresses depending on where the client is. It was a bit more expensive but had good
  features. He still has an account there. He thinks they became more
  professional and do not take private persons anymore.

### What exists

- One server, in the pool `all.api.radio-browser.info`.
- `src/api/calls.rs`, `dns_resolve`: the list of servers is the list
  of addresses behind the shared name.
- `src/db/db_mysql/mod.rs` (about line 1194): a station counts as
  working as long as at least one server could connect to it. A note
  in the code says that the majority of the servers was used before
  and that this was not a good idea.
- ROLLOUT: the plan for the second server. TLS: other operators can
  not be in the shared name yet, so all servers of the pool are run
  by the maintainer for now.
- Hetzner has six places: Falkenstein, Nuremberg, Helsinki, Ashburn
  and Hillsboro (USA), Singapore. The places outside of Europe have
  other prices.

### Proposed details (suggested, confirm when implementing)

**What "stable" has to survive**

| What fails | What helps |
|---|---|
| One data centre | a second place |
| One hoster, or the account there (bill, complaint, lock) | a second hoster |
| The DNS of `radio-browser.info`, or the domain itself | a second DNS provider, ORG-1 |
| A bad release | never update all servers at once |
| The maintainer is away | ORG-2, ORG-3, and that a dead server leaves the pool by itself |

- The first two are what the maintainer named. The third is the one
  that is easy to miss: **if the DNS of the domain fails, all servers
  are gone at once, no matter how many there are.** The same is true
  for the certificate of the shared name, which depends on the DNS
  (ROLLOUT C5a).

**More servers alone do not remove the failure**

- The shared name gives a client several addresses. If one server is
  down, a client that takes one address and does not try the next one
  fails. With two servers that is half of these clients, with three a
  third.
- Clients that follow the docs (get the list, take one, try the next
  one on failure) are fine with two servers already.
- So what counts as much as the number: **a dead server has to leave
  the DNS fast, and without the maintainer.** Today that is a change
  by hand. With one person, who can be on holiday, this is the weak
  point.

**How many: three**

- Two servers survive one failure. But while one is updated or
  repaired, only one is left, and during that time nothing may fail.
- With three, one can be down for an update and one can fail, and the
  service still runs. A release can go to one server first (as in
  ROLLOUT), always.
- Proposal for "stable": **three servers, at least two hosters, three
  places.** More than three brings little and costs the time of the
  one person who runs them.
- The third hoster: best a third company, then a problem with one
  account never takes two servers. Candidates from ROLLOUT C7a, for
  one server with 8 GB: netcup in Vienna (about 14 to 17 € per month),
  Exoscale in Vienna (about 73 to 76 €), or a second place of Hetzner
  (cheap, but the same account).

**Answers by region (the plan of the maintainer)**

- How it works: the DNS server of the zone looks where the question
  comes from and answers with the addresses of the servers that are
  near. If a near server is down, it leaves it out and gives a far
  one. So this needs a health check in the DNS, which is the same as
  POOL-2. One mechanism does both.
- What it knows about the client: the address of the resolver that
  asks, or a part of the address of the client if the resolver sends
  it. Some big public resolvers do not send it (Cloudflare, for
  privacy), but they have so many places that the resolver is near
  the client anyway. For "which continent" this is good enough.
- **What it changes in Radio Browser, to check before building:**
  - `/json/servers` asks the DNS for the shared name itself
    (`dns_resolve`). With answers by region every server would only
    see the servers of its own region, and the list would be
    incomplete. The list needs another source then: a second name
    that always gives all servers, or a list in the config.
  - Clients that build their list from the shared name get only the
    near servers. That is wanted for speed, but they have fewer
    servers to fall back to. So the DNS has to give more than one
    address where it can, and far ones when the near ones are down.
  - The certificate of the shared name: the entry of the DNS
    challenge lies in the zone that the new DNS provider serves. The
    program that gets the certificate must be able to talk to this
    provider (ROLLOUT C5a).
- **It works against POOL-1.** Rules by region are a feature of one
  provider and can not be copied to a second DNS provider like normal
  entries. Way out: hand over only `api.radio-browser.info` to the
  provider with the regions, keep the rest of the zone where it is,
  and keep a plain list of all servers ready that can be switched on
  if the provider fails.
- Who offers it (read on 2026-12-07, to check):
  - **Scaleway DNS**: entries by continent or country with a default,
    and entries with a health check over HTTP. The account will exist
    anyway (ROLLOUT). To check: whether both can be used for the same
    name, and how many addresses an answer has.
  - **Bunny DNS** (Slovenia): entries by place or by measured delay,
    health checks that take dead entries out, several addresses per
    answer. Since June 2026 without a price per question.
  - Doing it oneself: a DNS server with regions and health checks on
    the own servers (for example PowerDNS or gdnsd). No company to
    depend on and it fits "everything decentral", but it is one more
    service that one person has to run and to understand.
  - **Constellix**, the provider the maintainer had and liked. It
    belongs to DigiCert now. DigiCert also owns DNS Made Easy and
    UltraDNS and is putting the three together. Its page for
    customers says: existing accounts keep working, there are no
    plans to end Constellix for now, and the DNS products are being
    reviewed. So the account can still be used, but it is not clear
    how long this product stays as it is. Not a base for something
    new.
- How much it brings: a request from another continent to Europe
  takes roughly 0.1 to 0.3 seconds longer per round trip, and a new
  HTTPS connection needs several. So about half a second to a second
  at the start of an app. Noticeable, not dramatic. The numbers of
  POOL-0 say how many users this concerns.

**A second DNS provider (asked by the maintainer: is a backup for
the DNS possible, or too expensive?)**

- Yes, and the DNS is built for it. A zone can have name servers at
  several companies. All of them are entered at the registrar. A
  resolver that gets no answer from one asks the next. It is not
  expensive: the price is the work, not the money.
- Two usual ways:
  - **Primary and secondary.** One provider holds the zone, the
    second one copies it by itself after every change (zone
    transfer). Many providers offer to be the secondary, some for
    free. Needs a first provider that allows the transfer.
  - **The same zone at two providers, written from one file.** The
    entries are a file in a repository, a tool writes them to both
    providers over their APIs (for example DNSControl or OctoDNS,
    both open). Works with every provider that has an API.
- The second way has a gain apart from the backup: the zone is
  written down and has a history. That helps the one who has to take
  over (ORG-3).
- What a second provider does not cover:
  - The domain itself at the registrar and the registry of `.info`.
    There is only one of each. That is ORG-1: automatic renewal, lock
    against transfer, a second factor for the login.
  - Rules by region and health checks. They belong to one provider
    and are not copied. If the second provider only has the plain
    list of all servers, a part of the questions gets the plain list.
    That is slower for some clients but never wrong. Alternative: the
    second provider is prepared but not entered at the registrar. Then
    the switch is by hand and takes up to a day or two until it is
    known everywhere.
  - DNSSEC, if it is used: two providers have to sign the same zone,
    which not all of them can do together.
- **The DNS challenge for the certificate (ROLLOUT C5a) gets harder.**
  Let's Encrypt asks any of the name servers. The entry of the
  challenge must be on both before the check. With the transfer that
  is a question of seconds, but it has to be tested. A common way
  out: the name of the challenge points with a CNAME to a small zone
  at one provider only.
- A point that pulls in two directions: a long time to live of the
  entries bridges a short outage of the DNS, because the resolvers
  still know the answer. A short one is needed so that a dead server
  leaves the pool fast (POOL-2). Proposal: short for the addresses of
  the pool, long for the entries of the name servers.
- Proposal for Radio Browser: the second way, with the plain entries
  at two providers. Regions come on top later (POOL-4), for the name
  of the pool only.

**Which providers for the zone, and how many** (asked by the
maintainer on 2026-12-07: main zone at Scaleway, backup at Hetzner?
Any number of backups? Better providers that only do DNS?)

- With the zone as a file (see "The zone in GitLab") there is no main
  zone and no backup zone anymore. Every provider gets the same
  entries from the same file. "Main" only means: the provider that
  holds what can not be copied, that is the rules by region (POOL-4)
  and the small zone (ACMEZONE). To move the "main zone" is then: add
  one provider to the file, later take one out.
- So yes: Scaleway first and Hetzner second is possible.
- What was read on 2026-12-07 (to check again before choosing):
  - **Cloudflare:** a very large network, the same name servers
    answer from many places in the world (anycast). Technically the
    strongest.
  - **Scaleway DNS:** two name servers. Nothing found that says they
    answer from many places. The status page shows two faults in
    autumn 2026: on 2026-10-11 the name servers gave different
    answers for a time, on 2026-11-09 one of them did not answer
    over IPv4 for about 13 minutes.
  - **Hetzner DNS:** three name servers, two in the network of
    Hetzner and one at noris network, all in Germany as far as seen.
    Free. A zone there may have name server entries of other
    providers beside the ones of Hetzner, so it fits to more than one
    provider. The entries of the Hetzner name servers can not be
    removed. No zone transfer to the outside (not needed with one
    file).
  - **Bunny DNS (Slovenia):** only DNS and CDN. Anycast, more than 36
    places, IPv4 and IPv6. Has rules by region. A forum post speaks
    of some outages in the last years (to check).
  - **deSEC (Germany, non-profit, open source):** only DNS. Anycast.
    No rules by region. Does not sell domains at all. A key can be
    limited to single names and types of entries.
  - **RcodeZero (Austria, belongs to nic.at):** only DNS. Anycast,
    more than 40 servers. Not checked: the price, and whether they
    take small customers.
  - **ClouDNS (Bulgaria):** only DNS. Anycast in the paid plans.
  - **UltraDNS (now DigiCert) and DigitalOcean:** from the USA. They
    do not fit to the direction "prefer European services".
- **What a weak provider costs.** Resolvers prefer the name server
  that answers fastest and ask another one when no answer comes. So a
  provider that is down costs a little time, not more. Worse is a
  provider that answers with old or wrong entries (as at Scaleway on
  2026-10-11): that answer is taken. This gets more likely with
  every provider that is added.
- **Name servers only in Europe** make the first question from
  another continent slower (guess: 100 to 300 ms). With a short time
  to live for the pool (POOL-2) this happens more often. It works
  against "the time of a request is short". So at least one active
  provider should answer from many places in the world.
- **How many: two active ones.** Reasons against more:
  - Every provider is one more key that can be stolen.
  - Every provider is one more place where the writing can fail.
    Then a part of the clients gets old entries, and that is hard to
    see.
  - Rules by region are at one provider only. With N active
    providers only about one of N questions gets the near server.
  - Measurements say that the gain is small after two anycast
    providers.
- **Any number is fine for copies that are not active.** The same
  file writes them, but their name servers are not entered at the
  registrar. They cost almost nothing and can not answer wrongly.
  If an active provider has to go, such a copy is ready.
- **Only DNS, or DNS as a side product?** For the two active ones, a
  provider whose main business is DNS is the better choice. The DNS
  of a hoster is good as the second one or as a copy.
- **The question of the key is the same at every provider:** what
  can the key do apart from DNS, and what can that cost?
  - Scaleway: can it buy domains? Not settled (ACMEZONE).
  - Hetzner: a key belongs to a project and may create servers in
    it, which cost money (from memory, to check). An own project for
    the zone limits the view, not the bill.
  - Bunny DNS: is there a key for DNS only, or one key for the whole
    account? To check.
  - deSEC: fits best, see above.
  - After ACMEZONE these keys are only in the GitLab pipeline, not in
    the clusters. That makes the question smaller, not void.
- **The target (direction of the maintainer, 2026-12-07): Bunny DNS
  and deSEC, no Cloudflare.** Both are active, both get the same
  entries from the file in GitLab. Bunny DNS holds the rules by
  region (POOL-4).
- **The way there, in this order:**
  1. Stay at Cloudflare (decided). Zone as a file, small zone
     (ACMEZONE).
  2. Test the switch "Multi-provider DNS" at Cloudflare (decided as
     the first step).
  3. If the switch is there: write the zone to Bunny DNS too, compare
     the answers, enter the name servers of Bunny DNS at the
     registrar beside the ones of Cloudflare. Later the same with
     deSEC. Then take Cloudflare out. At no time there is only one
     provider.
  4. If the switch is not there: Cloudflare can not be one of two.
     Then write the zone to Bunny DNS and to deSEC first, compare,
     and change the name servers at the registrar from Cloudflare to
     these two in one step. The small zone is at deSEC already
     (ACMEZONE), so nothing of the certificates has to move.
  - Scaleway with Hetzner alone works, but is not proposed: both
    have few name servers, and both only in Europe as far as seen.
    Both are fine as copies that are not active.
- **Bunny DNS, read on 2026-12-07:**
  - Cost: about 1 $ per month. News from June 2026 say that the
    questions are free now, for up to 500 zones, also the rules by
    region and the health checks. What stays is the lowest bill of
    1 $ per month for the account. The price page still showed the
    older prices (20 million plain questions free, then 0.10 $ per
    million; 1 million questions with rules free, then 0.30 $ per
    million). To check which one is valid. Both are small money.
  - The key: the documents do not agree. One page says there is one
    key for the whole account. Another page lists keys with roles.
    A plugin for Certbot says the keys are not limited. To check: is
    there a key that can only change DNS? What else can the account
    key do that costs money (CDN, storage)? From memory: Bunny works
    with money paid in before, which limits the damage. To check.
  - cert-manager: only a webhook of one person
    (`dexxiez/cert-manager-webhook-bunny`, last change October 2025),
    nothing from Bunny itself. With the small zone this does not
    matter: the clusters never talk to Bunny DNS.
  - DNSSEC: a comment says it is not up to date there. Not used
    here.
  - To check: does DNSControl know the rules by region of Bunny DNS,
    or do they have to be kept outside of the file (POOL-4)?
- **deSEC, read on 2026-12-07:**
  - Free, paid by donations and sponsors. On Liberapay: about 94 €
    per week from 125 people. Proposal that fits to "support
    services from here with money": give a regular donation.
  - It knows the case of several providers: the API shows for a
    domain whether it is delegated to deSEC alone or to deSEC and
    others.
  - There is a limit for the number of domains per account. It is
    raised on request.
  - A new domain can be created together with a zone file, the
    entries are imported then.
  - **The lowest time to live of a domain is 3600 seconds by
    default.** The support lowers it on request. This is needed for
    the entries of the pool (POOL-2 wants a short time). Ask before
    deSEC becomes active.
  - No rules by region. So with Bunny DNS and deSEC both active,
    about half of the questions get the plain list and not the near
    server. That is slower for some, never wrong. Decision for
    POOL-4: accept this, or keep deSEC as a copy that is not active
    and take a second provider with rules.
  - The key: can be limited to single names and types of entries.
    deSEC sells nothing, so a key can not cause a bill.
  - cert-manager: webhooks of single persons only
    (`kmorning/cert-manager-webhook-desec`,
    `irreleph4nt/cert-manager-webhook-desec-http`).
  - A small non-profit can stop some day. As one of two that is
    fine, because the other one still answers.
- To check before choosing: DNSControl works with the provider; the
  key (see above); deSEC signs every zone, is that a problem when
  the registrar has no entry for DNSSEC (it should not be); limits
  for free accounts; the price of RcodeZero.

**Collect changes, make them active together, undo them, history
(what the maintainer liked at Constellix)**

- The way "one file, two APIs" gives exactly this, with every
  provider, also with Cloudflare today:
  - Collect: the changes are edits of the file, in a branch or a
    merge request.
  - See before: `dnscontrol preview` shows which entries would be
    added, changed and removed. In GitLab this can be shown in the
    merge request by the pipeline.
  - Make active together: the merge starts `dnscontrol push`, all
    changes go out in one run.
  - Undo: `git revert`, and the same pipeline puts the old state
    back.
  - History: the history of the repository, with who and why.
- What it does not have: a web page to click in. And a change made by
  hand at the provider is not in the file. A pipeline that runs
  `preview` on a schedule shows such differences.
- The entries of the DNS challenge are written by another program
  and must not be removed by the tool. With the small zone of its own
  for the challenges (see below) they are not in the main zone at
  all, so there is nothing to exclude.
- Providers that keep versions of a zone by themselves (read on
  2026-12-07, to check): Scaleway DNS (list of versions, difference
  between two, restore, up to 100), OVH (history with compare and
  restore), Gandi (a copy before every change, restore), NS1 of IBM
  (up to three stored versions), UltraDNS of DigiCert (the same as
  Constellix: 100 versions and 10 kept copies). They have the history
  and the undo. Collecting several changes and making them active
  with one step in the web page was found at none of them.

**The zone in GitLab, step by step** (asked by the maintainer: how
does it work, and does it work with all providers of the short list?)

- It works with all of them. DNSControl lists Cloudflare, Scaleway,
  Bunny DNS and Hetzner DNS as providers (and also Constellix,
  netcup and Exoscale). OctoDNS, the other open tool of this kind,
  has modules for the same four.
- The steps:
  1. A repository in GitLab with two files: the zone
     (`dnsconfig.js`) and the names of the keys (`creds.json`, the
     keys themselves are variables of the pipeline, protected and
     masked).
  2. Fill the zone file from what is live: the tool can read the
     zone from Cloudflare and write it in its own format
     (`dnscontrol get-zones`).
  3. Exclude the entries of the DNS challenge (`_acme-challenge`) in
     the tool, so that it never removes what cert-manager writes.
  4. Proof: `dnscontrol preview` must show no change. Then the file
     and the live zone are the same.
  5. Pipeline: in a merge request a job runs `preview` and shows the
     difference. After the merge into the protected main branch a job
     runs `push`.
  6. A pipeline on a schedule runs `preview` and reports if somebody
     changed something by hand at a provider.
  7. A second provider is one more line in the zone file. From then
     on every push goes to both.
- A sketch of the zone file (syntax to check):

  ```js
  var REG = NewRegistrar("none");
  var CF  = NewDnsProvider("cloudflare");
  var SCW = NewDnsProvider("scaleway");

  D("radio-browser.info", REG,
    DnsProvider(CF), DnsProvider(SCW),
    A("de1.api", "192.0.2.1"),
    A("all.api", "192.0.2.1")
  );
  ```
- Keys: one per provider, with rights for this zone only. GitLab then
  holds keys that can change the DNS, so the login of GitLab needs a
  second factor, and it belongs into ORG-2.
- The repository can be public. The entries of a zone are public
  anyway, and an open zone file fits the project and helps the one
  who takes over. The keys are never in the files.
- **Versions at Scaleway and the history in GitLab are not either
  or** (the maintainer finds the 100 versions of Scaleway very good,
  and thinks the same in GitLab is clever for the case of a change of
  provider). Proposal: both.
  - GitLab is the source. It works with every provider and stays when
    a provider is changed.
  - The versions of Scaleway are a second net, for the case that
    something was changed by hand or the pipeline did something
    wrong.
- What probably can not be written in the neutral zone file: the
  entries by region and with health checks (POOL-4), because they are
  a feature of one provider. To check. If so: the one name of the
  pool is left out of the tool and is kept at the provider, where the
  versions of Scaleway are its history.

**What this means with Cloudflare** (read on 2026-12-07, to check)

- The zone is at Cloudflare today (see "Decided"). Cloudflare offers
  zone transfers, in both directions, only in its Enterprise plan. So
  the first way (primary and secondary) is not possible with the
  plan in use. The second way (one file, two APIs) is.
- DNSControl can send the same entries to several providers (see
  "The zone in GitLab").
- To check before the name servers of a second provider are entered
  at the registrar: whether Cloudflare keeps the zone active in the
  free plan when other name servers stand next to its own, and the
  setting "Multi-provider DNS" (without it Cloudflare ignores
  entries for other name servers in the zone).
- Candidates for the second provider without a new account: Hetzner
  DNS (account exists) or Scaleway DNS (account comes with the second
  server, and it can do regions).
- With the direction "prefer European services" the candidates are:
  Scaleway DNS (France), Bunny DNS (Slovenia), Hetzner DNS (Germany).
  Cloudflare, where the zone is today, is from the USA, as is
  DigiCert with Constellix and UltraDNS. Nothing has to be moved for
  this: a European second provider next to Cloudflare already fits
  the direction, and whether Cloudflare stays can be decided later.
- The hosters named for the servers (Hetzner, Scaleway, netcup,
  Exoscale) are all European.

**The backup zone at Scaleway: the exact steps** (asked by the
maintainer as the second step after ACMEZONE; read on 2026-12-07)

The backup zone is a full copy of `radio-browser.info` at a second
provider. Two ways to use it:

- **Active:** the name servers of both providers are entered at the
  registrar. Resolvers use both. If one provider fails, the other one
  answers, without anybody doing anything.
- **Standby:** the copy exists and is kept up to date, but is not
  entered at the registrar. In an emergency the name servers are
  changed by hand at the registrar, and it takes up to a day or two
  until this is known everywhere.

**The one rule that must not be broken:** at Cloudflare, a zone
without the setting "Multi-provider DNS" may have only the name
servers of Cloudflare at the registrar. Other name servers make the
check of Cloudflare fail, the zone gets the state "moved", and in the
free plan a moved zone is deleted after 7 days. So the setting comes
first, the registrar last.

Before starting:

- ACMEZONE is done (otherwise the DNS challenge breaks).
- The zone is a file in GitLab and is written by the tool (see "The
  zone in GitLab").

At Cloudflare:

1. DNSSEC: the maintainer says it is not on and never was. That is
   the easy case, nothing to do. **DNSSEC is not needed for a second
   provider. It would make it harder:** with two providers it needs a
   special setup on both sides ("multi-signer"). So it stays off, at
   least until the backup zone runs.
2. Look whether every entry is "DNS only". An entry that runs through
   the proxy of Cloudflare can not be copied, the copy would need the
   real address behind it.
3. Switch on "Multi-provider DNS" (DNS, Settings). **To check: whether
   the free plan has this switch.** The page of Cloudflare only says
   that it depends on the plan. What was found on 2026-12-07 does not
   agree:
   - In the forum of Cloudflare, answers from May 2024 say that it
     needs the Enterprise plan. One user saw the switch in a free
     zone, but switching it on ended with an error (code 1003).
   - A blog text from early 2026 describes switching it on in the
     settings of a zone as a way to add another provider, without
     naming a plan.
   - No price for the setting was found. It is a switch, not a
     product.
   - Trying it is harmless: switched on without foreign name servers
     it changes nothing. If it ends with an error, the free plan does
     not have it.
   - If it is not there, the active way is not possible with
     Cloudflare in the free plan. Then: the standby way, or later
     move the main zone to two providers that both allow it. With the
     zone as a file such a move is small.
   - How Cloudflare notices foreign name servers (asked by the
     maintainer): it looks up the list of name servers of the domain
     at the registry again and again. This list is public. It does
     not see a copy of the zone somewhere else, only this list. So a
     copy in standby is invisible to it and harmless.
4. Add name server entries for the domain itself that name the two
   name servers of Scaleway (`ns0.dom.scw.cloud`,
   `ns1.dom.scw.cloud`). With the setting of step 3 Cloudflare then
   answers with all four.

At Scaleway:

1. A project of its own, only for this.
2. Add `radio-browser.info` there as an "external domain". Scaleway
   shows a text that has to be entered as a TXT entry
   (`_scaleway-challenge`) at Cloudflare, as a proof. There is a time
   limit for this (48 hours by the page of the API).
3. An application with a key, with `DomainsDNSFullAccess` for this
   project only. **First the test whether such a key can buy domains
   (ACMEZONE).** This key is used only by the pipeline in GitLab,
   never on a server.
4. One more line in the zone file: Scaleway as a second provider. The
   tool then fills the zone at Scaleway with the same entries.
5. Name server entries for the domain itself that also name the two
   name servers of Cloudflare, so that both sides give the same list.
   To check: whether Scaleway allows foreign name servers there.
6. Compare: ask a name server of Cloudflare and one of Scaleway for
   every name, the answers must be the same.

Who points to whom (asked by the maintainer):

- Cloudflare does not pass anything on to Scaleway. The list of the
  name servers of a domain is kept by the registry of `.info`, and
  the registrar is the place where it is entered.
- A resolver asks the registry "who answers for
  `radio-browser.info`?", gets the list, picks one name server and
  asks it. If that one does not answer, it takes another one from the
  list.
- So for the active way all four name servers have to be entered at
  domaindiscount24: the two of Cloudflare that are there today, and
  the two of Scaleway.
- The name server entries inside the two zones (step 4 at Cloudflare,
  step 5 at Scaleway) are only there so that both zones give the same
  list as the registry.
- Different from ACMEZONE: when a part of a domain is handed over
  (`acme.radio-browser.info`), the pointer is an entry inside the
  zone at Cloudflare. For the domain itself the pointer is at the
  registrar.

At the registrar (domaindiscount24), only for the active way and only
after all of the above:

1. Add the two name servers of Scaleway next to the two of
   Cloudflare.
2. Watch the state of the zone at Cloudflare for some days. It must
   stay "active".
3. Test: block Cloudflare for the own resolver, the names must still
   be found.

Points to check:

- Whether Scaleway keeps an external domain whose name servers do not
  point to it. This matters for the standby way (see ACMEZONE: the
  page speaks of 14 days).
- The price of a zone at Scaleway.
- The key of Scaleway in GitLab has the same question as in ACMEZONE:
  what else can it do. Hetzner DNS is the other candidate. There a
  key is valid for a whole project too, and can create servers in
  it, which also costs money. So with both the key belongs only into
  the pipeline, in a project that holds nothing else.
- The small zone for the challenge stays at one provider. If that one
  is down, a renewal waits. That is fine.

**The DNS challenge with two providers: does it work, and does it
need a script?**

(The maintainer wants this in any case. It is a package of its own
now: ACMEZONE. The text here stays as the reasoning.)

- It works, and without a script, if the challenge is moved to one
  place:
  1. A small zone only for the challenges, at one provider, for
     example `acme.radio-browser.info`, handed over with name server
     entries.
  2. In the main zone a fixed entry at both providers:
     `_acme-challenge.all.api.radio-browser.info CNAME
     all-api.acme.radio-browser.info` (and one per own name of a
     server, or the own names are checked over HTTP).
  3. The program that gets the certificate writes only into the small
     zone. Let's Encrypt follows the CNAME, whichever name server of
     the main zone it asks.
- In the cluster this is a setting of cert-manager: by default it
  does not follow such a CNAME, with `cnameStrategy: Follow` it does.
  Certbot can not do this by itself (to check for the plugin in use).
- **A gain for safety:** the key in the clusters can then change only
  the small zone, not the main zone. Today a stolen key can change
  every entry of the project (ROLLOUT C5a).
- The small zone is at one provider only. If that one is down, a
  renewal waits. A certificate is renewed weeks before it ends, so
  this does not hurt.
- Cloudflare can not hold a zone for a part of a domain in the free
  plan. So the small zone has to be at the second provider, or under
  a second domain.
- The other way, to write the challenge to both providers at every
  renewal, would need an own script. Not proposed.

**cert-manager and the providers (the worry of the maintainer)**

- He is right: cert-manager brings only a few DNS providers itself.
  Cloudflare is one of them. New providers are added from outside, as
  a "webhook" that is installed next to cert-manager.
- **But with the small zone cert-manager talks to one provider only,**
  the one that holds the small zone. The second provider of the main
  zone needs no support in cert-manager at all. It only holds the
  fixed CNAME entry.
- For the short list (read on 2026-12-07, to check):
  - Cloudflare: built in. In use today.
  - Scaleway: a webhook from Scaleway itself
    (`scaleway/cert-manager-webhook-scaleway`, installed as a helm
    chart).
  - Hetzner: a webhook from Hetzner itself
    (`hetzner/cert-manager-webhook-hetzner`). It uses the new DNS API
    of Hetzner. The old one was announced to end in May 2026.
  - Bunny DNS and deSEC: only webhooks of single persons (see
    "Which providers for the zone").
- **Where the small zone is: decided on 2026-12-07, at deSEC as
  `acme.radio-browser.info`** (ACMEZONE). The ways with a second
  domain at Cloudflare and with Scaleway were looked at and not
  taken, ACMEZONE says why.
- **How the base feature stays safe while this is changed:**
  - As long as the main zone is only at Cloudflare, nothing has to
    change for the certificates. The zone in GitLab does not touch
    cert-manager.
  - One trap in between: the tool removes entries that are not in the
    zone file. The entries of the DNS challenge are written by
    cert-manager and are not in the file. They have to be excluded in
    the tool (a rule for `_acme-challenge`), from the first run on
    and until the small zone exists.
  - Try the new way first with the test environment of Let's Encrypt
    and a name that nobody uses.
  - The old and the new way can exist next to each other in
    cert-manager. Switch one certificate, wait for one renewal, then
    the others.
  - A certificate is valid for weeks after a failed renewal. A free
    service from outside (Red Sift Certificates Lite) sends a mail
    before a certificate ends (decided on 2026-12-07, ACMEZONE-6).

**Outside of Europe**

- Not needed against outages. Three servers in Europe at different
  hosters fail independently of each other.
- For speed it helps only together with the answers by region. With
  the pool of today the shared name gives every client all addresses,
  without looking where the client is. A client in the USA would get
  the server in the USA only sometimes, and a client in Europe would
  sometimes get the far one. On average it gets slower, not faster.
- So the order is: first the answers by region with the servers in
  Europe (it changes nothing for the users, but shows that it works),
  then a server on another continent.
- One more reason for it: **the checks.** A station counts as working
  if one server can connect. A server in the USA or in Asia reaches
  stations that only answer in their region, and they would count as
  working. Whether that is wanted is a question of its own: such a
  station is then shown as working to everybody, also to those who
  can not play it.
- Before deciding: where are the users (addresses in the access log
  by continent), and how many stations are marked broken only because
  they are checked from Europe.
- To check for a server outside of Europe: the traffic that is
  included is smaller there at Hetzner.

### POOL-0: Numbers first

- Share of requests by continent, from the access log.
- Share of clients that use the shared name directly (METUA).
- How long the last outages lasted and what the cause was.

### POOL-1: The DNS as a single point

**The order, decided by the maintainer on 2026-12-07:**

1. The automatic way first: the zone as a file in GitLab, and a
   pipeline that writes it to deSEC. No import by hand.
2. When that works and deSEC can be asked: the same file is written
   to Bunny DNS too, and that is tested.
3. Then the certificates: everything with cert-manager has to be
   solved (ACMEZONE). This is important to him and comes before the
   main zone is touched.
4. Only then: how the main zone is switched.

Proposals to this order:

- The switch "Multi-provider DNS" at Cloudflare can be looked for at
  any time, it changes nothing. Its answer decides how step 4 looks
  (see "The way there"). So look for it early.
- In steps 1 and 2 Cloudflare is still the truth: cert-manager
  writes there, and changes are made there by hand. Proposal:
  - The file is made once from Cloudflare (`dnscontrol get-zones`,
    or from the export below).
  - The pipeline **writes** only to deSEC, later also to Bunny DNS.
  - Cloudflare is in the file as a provider with a key that can
    only **read**, and the pipeline only shows the differences
    (`dnscontrol preview`), every night. So a change made by hand
    at Cloudflare that is not in the file is seen.
  - Cloudflare is written by the pipeline only after ACMEZONE, and
    with the entries `_acme-challenge` left out. Otherwise the tool
    removes what cert-manager writes.
- The keys in GitLab: as protected and masked variables, only for
  the protected branch.
  - deSEC: a key limited to this domain. To check: it shall not be
    able to create or delete domains.
  - Bunny DNS: the key seems to be for the whole account (to
    check). So an account with nothing else in it and little money
    paid in.
- Asking a provider works before anything is entered at the
  registrar: `dig @ns1.desec.io <name>`, `dig @kiki.bunny.net
  <name>`.
- The pipeline as in "The zone in GitLab, step by step": a merge
  request shows the changes, a merge writes them.

**The first steps in detail** (asked by the maintainer on
2026-12-07: export the zone at Cloudflare and import it at deSEC?)

Nothing of it changes anything for the outside, as long as the name
servers at the registrar stay as they are.

1. Export the zone at Cloudflare: page "DNS Records", "Import and
   Export". Or over the API:
   `GET /zones/<zone id>/dns_records/export`. The result is a zone
   file (BIND format). Put it into a repository in GitLab as the
   first state.
2. Read the file once, by hand:
   - Entries with the proxy of Cloudflare switched on, if there are
     any: the file has the real address, the proxy is lost at
     another provider.
   - A CNAME at the name of the domain itself: Cloudflare allows it,
     others do not.
   - Old TXT entries `_acme-challenge`: do not take them over.
   - A time to live of 1 means "automatic" at Cloudflare (from
     memory, to check). Write a real number.
   - The NS and SOA entries are the ones of Cloudflare. Every
     provider sets its own.
3. Make an account at deSEC (free, with a mail address). Create the
   domain `radio-browser.info` there, empty. The pipeline writes
   the entries. (deSEC could also import the zone file when the
   domain is created. Not used, see the order above.)
4. Ask the support of deSEC to lower the lowest time to live for
   this domain (see above), and say what the project is.
5. Compare the answers of both, name by name, for example
   `dig @ns1.desec.io all.api.radio-browser.info` against the same
   question to a name server of Cloudflare.
6. deSEC shows keys for DNSSEC (DS entries). Do **not** enter them
   at the registrar. DNSSEC stays off.
7. Do **not** enter the name servers of deSEC at the registrar yet.
   First the test of "Multi-provider DNS" at Cloudflare.

8. The same for Bunny DNS: an account, the zone, the pipeline writes
   to it, compare the answers.

A copy made by hand would get old with the next change (for example
the second server). That is why the file and the pipeline come
first.

- Write down whether DNSSEC is on for `radio-browser.info`, and which
  key the clusters use for the DNS challenge and what it may change.
- Put the entries of the zone into a file in a repository (DNSControl
  can read them from Cloudflare) and let the tool write them. Nothing
  changes for the outside by this step.
- Move the DNS challenge to a small zone of its own (see "The DNS
  challenge with two providers"). This is useful also with one
  provider, because of the smaller key. Get one certificate this way
  before going on.
- Choose the second provider (see "Which providers for the zone, and
  how many"), write the same entries to it, compare the answers of
  both.
- Optional: one more provider as a copy that is not active.
- Only then enter its name servers at the registrar
  (domaindiscount24), after the points to check for Cloudflare.
- Test: block one provider for the own resolver, the names must still
  be found.
- The time to live of the entries of the pool (ROLLOUT, phase 3).
- Together with ORG-1 (the domain).

### POOL-2: A dead server leaves the pool by itself

- A small check from at least two places that asks every server and
  takes its address out of the shared name when it does not answer,
  and puts it back when it answers again.
- Rules against mistakes: never remove the last server, never remove
  more than one at a time without a second look, write down every
  change.
- It needs access to the DNS zone, so it has to run at a place the
  maintainer controls. It is a central piece, but only for the list
  of addresses: if it fails, nothing changes.
- Needs a decision first.

### POOL-3: The third server

After the second one runs in the pool. Which hoster, which place.

### POOL-4: Answers by region

- Choose the provider or the own DNS server (see above), after the
  open points are checked.
- First: give `/json/servers` a source that does not depend on the
  shared name (see TLS-2, the name of the pool as config).
- Hand over `api.radio-browser.info`, set up the regions and the
  health checks, with the servers in Europe only.
- Test from several continents that the answers are right and that a
  stopped server leaves the answers.
- The plain list as a way back, and how it is switched on.

### POOL-5: Server outside of Europe

Only after POOL-0, POOL-4 and a decision.

### Open decisions

- Three servers as the target: agreed?
- The third hoster.
- POOL-2 and POOL-4: a provider (which one), or an own DNS server?
- The target Bunny DNS with deSEC and no Cloudflare is a direction
  of the maintainer. Final after the test of "Multi-provider DNS"
  and the points to check (key at Bunny DNS, price).
- deSEC has no rules by region: active (half of the questions get
  the plain list) or only a copy that is not active?
- Outside of Europe: where first, and shall the checks from there
  count?

### Not part of it

- Servers of other operators in the shared name (TLS).
- A load balancer or a network in front of all servers. It would be a
  new single point and a dependency on one company.

---

## CDN: A cache network in front of the lists

Under "Decided" is only what the maintainer said himself. Everything
else is a proposal. Facts about other software were read on
2026-12-07, check them again before building.

### Problem

- Clients far away from Europe wait longer, most of all for the
  complete station list.
- The complete list is the biggest answer of the API. All of this
  traffic leaves from the own servers.

### Decided

- **Decided against the idea for now** (2026-12-07). The package
  stays in the list as a record: that it was talked about, and why
  it is not done at the moment. Nothing of it is to be built.
- The reasons that were on the table when he decided:
  - His own doubt (see below): the complete list is already a
    compressed file, and there is already a lot of caching.
  - It does not save money. The traffic of the own servers costs
    almost nothing, the cache network costs per GB.
  - In front of everything it would be a single point and a
    dependency on one company, and it does not fit to how the
    clients find the servers.
  - Searches (POST), clicks and votes can not go over it, and the
    metrics per client (METUA) would get holes.
  - The only real gain would be speed for clients far away, and
    only for the lists. Whether that is needed is not known without
    numbers.
- Bunny DNS as DNS provider is not touched by this (POOL).

How it came up, said by the maintainer on 2026-12-07:

- Bunny DNS was interesting to him also because Bunny has a content
  delivery network.
- **Idea:** at some time all incoming connections, or at least a part
  of them, are cached by Bunny. For example the things that are asked
  for most often, like the complete station list.
- **His doubt:** he does not know whether it pays off. The complete
  list is already sent as a file, compressed, and there is already a
  lot of caching. The only difference he sees: the traffic would then
  leave from Bunny and not from his servers.

### What exists

- The complete list as files (`list-files-dir`, written again every
  `list-files-interval`, default 10 minutes). The answer has `ETag`,
  `Last-Modified`, `Cache-Control: public, max-age=<rest of the
  interval>` and `Vary: Accept-Encoding`, and answers `304 Not
  Modified`. So this answer is ready for any cache network today,
  without a change of the code (`src/api_axum/list_files.rs`).
- Other answers come from the own cache (`cache-type`, `cache-ttl`).
  They are sent without a header that allows a cache outside. The
  own cache also keeps answers of POST requests
  (`src/api_axum/cache.rs`). A cache network can not do that.
- Answers that must not be kept (clicks, votes, changes) say so:
  `Cache-Control: no-cache, no-store, must-revalidate`
  (`src/api_axum/other.rs`).
- The address of the client is taken from `X-Forwarded-For` as it
  is. A function that knows the trusted proxies is still open
  (TODO.md, V-0).
- Clients find the servers over the shared name and its list of
  addresses. Many choose one server from the list by themselves.

### Proposed details (suggested, confirm when implementing)

**Does it pay off? For the money: no**

- Bunny CDN costs per GB (read on 2026-12-07): 0.01 $ in Europe and
  North America, 0.03 $ in Asia and Oceania, 0.045 $ in South
  America, 0.06 $ in the Middle East and Africa. The cheaper network
  (0.005 $ per GB) has only 10 places.
- The traffic of the own servers costs almost nothing today: at
  Hetzner a lot is included, at Scaleway it is included (ROLLOUT C7,
  C8).
- So moving the traffic to Bunny makes the bill bigger, not smaller.
  1 TB per month is about 10 $ in Europe and about 30 $ in Asia.
- This turns around only at a hoster where traffic is expensive.
  Such a hoster is not planned.

**What it could really bring**

- **Speed for clients far away.** The list is then sent from a place
  near the client. That is the same goal as a server outside of
  Europe (POOL-5), but without running a server there. It works only
  for answers that can be kept: the complete list and the small
  lists (countries, languages, tags, codecs).
- **Slow clients do not hold places.** The cache network takes the
  answer fast and sends it slowly by itself. That is what Nginx does
  with its buffer (ROLLOUT B5). The list from files does not use a
  stream place anyway, so the gain is small here.
- **Peaks.** Many requests for the list at once do not reach the
  servers.

**What speaks against it in front of everything**

- It would be a network in front of all servers. POOL says under
  "Not part of it": a new single point and a dependency on one
  company. If Bunny holds the DNS and the cache and one account,
  one problem with this account stops everything.
- The clients that choose a server from the list by themselves would
  not go over the cache at all, unless the list of addresses is
  changed. Then `/json/servers` and old apps are affected.
- Searches are often sent as POST, and searches by name are
  different every time. Almost nothing of them can be kept outside.
- Clicks and votes count by the address of the client. Behind a
  cache network all requests come from its addresses. That needs
  V-0 (trusted proxies) first, with the list of addresses of the
  network.
- Requests that are answered by the cache network never reach the
  server. METUA (metrics per client) would not see them. The
  statistics of who uses Radio Browser would get holes.
- The addresses of all users go to one more company.
- The certificate of the name is then at this company too.

**Proposal: not in front of the shared name. If at all, an own name
only for the lists**

- A new, optional name, for example `lists.radio-browser.info`. The
  cache network gets the lists from the pool. Only GET of the
  complete list and of the small lists is allowed there, everything
  else is refused or passed to the pool.
- Old apps do not change. New apps can use the name for the big
  download and the pool for everything else.
- If the cache network fails or is given up: the name is pointed to
  the pool directly. Then it is slower, never broken.
- The answer already has the standard headers (RFC 9111). So it
  works with every cache network, not only with Bunny. No operator
  is forced to use one.
- For the small lists the server would have to send
  `Cache-Control: public, max-age=...` too. As a config value, off
  by default.
- To check: how the counts of these downloads get back into the own
  statistics (Bunny has logs and numbers, the User-Agent is in the
  logs).

**When it is worth a test**

- Only if POOL-0 shows: a clear share of the requests comes from
  outside of Europe, and a clear share of the traffic is the
  complete list.
- Then it competes with POOL-5: a cache network for the lists is
  less work than a server on another continent, but it helps only
  for the lists. A server there helps for everything.

### Sub packages

None of them is to be done now. They are the way, if the idea is
taken up again.

### CDN-0: Numbers

- From the access log: traffic per endpoint, share of the complete
  list, share of GET and POST, share by continent. Together with
  POOL-0.
- How long the download of the complete list takes from Asia, North
  America and South America today.

### CDN-1: Decision

Cache network for the lists, or a server outside of Europe (POOL-5),
or none of both.

### CDN-2: A test with an own name (only after CDN-1)

- The name, the cache network in front, the lists from the pool.
- Rules: only GET, only the list paths, the time from the header of
  the server.
- Measure the download from three continents, before and after.
- A limit for the cost per month in the account, if the provider has
  one.

### CDN-3: Headers for the small lists (only after CDN-1)

Config value for `Cache-Control` of the small lists. Off by default.

### Open decisions

None at the moment. If the idea is taken up again:

- Do the numbers give a reason?
- An own name for the lists: agreed, or shall it be the shared name
  in the end?
- Is it fine that one more company sees the addresses of the users
  of this name?

### Not part of it

- A cache network in front of the shared name
  `all.api.radio-browser.info`.
- Clicks, votes and changes over a cache network.
- Protection against attacks as a reason. That would be a package of
  its own.
