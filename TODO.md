# TODO

Open work for radiobrowser-api-rust, written so that a new contributor (or a new
Claude Code session) can continue without re-asking questions that are already
decided. Everything under "Decided" was agreed with the maintainer. Everything
under "Open decision" must be asked before implementing.

State (2026-11-22):

- Branch `feature/change-source-sync-fix` holds everything that is marked
  as done below (CS, NORM, FILES, the axum endpoints, ..), including
  `TODO.md` and `scripts/`. Not merged to master.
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
- **Pull means full trust.** A server that is pulled from can change any
  station. Today all servers are run by the maintainer. Decisions must never
  depend on what another server claims, only on what this server verified.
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
list files (one database, about 4 minutes, 618 checks). Needs a binary of
that version as reference, built once:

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

Test with real streams (needs internet access, one database, about 4 minutes):

```bash
scripts/real-stream-test.sh
```

## Overview of work packages

| Id | Title | State |
|---|---|---|
| CS | Change source and sync fix | done and tested, not merged |
| NORM | Normalize stations when they are added | done |
| V | Votes with time window | decided, not started |
| CLICKS | Local click numbers instead of the sync of single clicks | proposal after an idea of the maintainer, not decided, do it together with V |
| FAV | Favourite lists across devices | decided, not started |
| CTRY | Remove country name column | decided, not started |
| CHK | Explain why a station is marked as broken | proposal, not decided |
| GEO | Detect geoblocking with several checkers | decided, details of detection are proposals, not started |
| BOT | Identifiable checker with a page for operators | decided, not started |
| HLS | Metadata and opt out for owners of HLS streams | decided, not started |
| PG | PostgreSQL and SQLite as database backends | decided except the driver, not started |
| MEM | Read only instances that hold everything in memory | dropped by the maintainer for now, see FILES |
| FILES | Pre generated files for big lists | done for the complete station list, off by default |
| AXUM | Port all endpoints of rouille to axum | done, axum is the only web server |
| NOROUILLE | Remove rouille, axum becomes the main endpoint | done and tested, not rolled out |
| DISKCACHE | Big answers of any endpoint in files | idea of the maintainer, assessed, not decided |
| SCHEME | http and https as features of a station | in discussion, not decided |
| BAK | Import of backups by CLI | decided, not started |
| MET | More metrics for Grafana | accepted, label `url` bounded (MET-0) done, rest not started |
| TRUST | Trust levels for pull servers | idea, only when needed |
| DOC | Outdated documentation and FAQ | not started |
| API | Memory of big answers, limit and paging | station list streamed in axum and cache rebuilt, not routed yet |
| LANG | Language column as TEXT | done and tested, check the collation in production before the rollout |
| STATE | State replace table, code from country and state | done and tested, first entries see STATE_AT, not rolled out |
| STATE_AT | First state replace file, Austria | done, 9 entries, not rolled out |
| STATE_DE | State replace entries for Germany | done, 127 entries, not rolled out |
| STATE_CH | State replace entries for Switzerland | done, 21 entries, not rolled out |
| STATE_IT | State replace entries for Italy | done, 34 entries, not rolled out |
| STATE_FR | State replace entries for France | done, 60 entries and 6 general ones, not rolled out |
| STATE_ES | State replace entries for Spain | done, open points settled by STATERULE |
| STATE_PT | State replace entries for Portugal | done, 16 entries, not rolled out |
| STATE_BE | State replace entries for Belgium | done, open points settled by STATERULE |
| STATE_NL | State replace entries for the Netherlands | done, 114 entries, not rolled out |
| STATE_GB | State replace entries for the United Kingdom | done, London and the counties become England (STATERULE) |
| STATE_DK | State replace entries for Denmark | done, 37 entries, not rolled out |
| STATE_EU | State replace entries for the other 18 countries of the EU | done, open points settled by STATERULE |
| STATE_US | State replace entries for the United States | done, codes and patterns are rules now (STATERULE) |
| STATE_EUROPE | State replace entries for the other 14 countries of Europe | done, open points settled by STATERULE |
| STATE_WORLD | State replace entries for the rest of the world (88 countries) | done, 616 entries |
| ISOLIST | ISO 3166-2 list of iso-codes, state by rule instead of hourly SQL | done and tested, not rolled out |
| STATERULE | The state is always a name of the list: assign or remove | done and tested, not rolled out |
| MISC | Smaller findings | not started |

Suggested order: finish CS, then V (together with CLICKS, they share the
endpoint and the table of V-3), then FAV. CTRY, DOC, MET and BAK are independent.
MET-0 and MET-1 are small and useful early.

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

Everything is committed on the branch. Merge to master when the maintainer
wants.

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

Other repository (`radiobrowser-web-angular`): show `source` in the change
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

### V-0: Client IP for axum

One function used by all axum endpoints: configurable number of trusted
proxies, parse to an IP address, IPv6 reduced to its /64 network. Use it in
`src/api_axum/vote.rs`. Do not change rouille.

Open question for the maintainer: which paths does the production ingress
route to axum (it listens on `listen_port + 1`)? Not visible in this repo.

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
  `local_votes = count of votes in window (+ living public lists, see FAV-4)`.
- New column `Station.LocalVotes`, exported as `local_votes` in the station
  struct (additive field).
- `Station.Votes = LocalVotes + sum of the last known local_votes of every
  other server`.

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

- Old vote numbers: set to zero at the switch (recommended) or save them once
  in an own column. Not answered yet.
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

**The docs and the code disagree about `clickcount`**: `static/docs.hbs`
says "Clicks within the last 24 hours", the code counts all stored clicks,
which is the window `clicks-timeout` (5 days by default). What production
has set is not known here.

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
- **Window of `clickcount`**: keep what the code does (`clicks-timeout`),
  or make it the 24 hours of the docs? With local numbers the window must
  be the same on all servers, otherwise the sum mixes windows. Proposal:
  export the counters per 24 hours and let `clickcount` be the last 24
  hours, as the docs say.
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
  - **public**: anybody who knows the address can read it, only the key
    owner can change it. Counts for votes. "Public" means unlisted: no
    endpoint that enumerates lists, lists are not part of backups.
  - **private**: encrypted on the client, the server stores an opaque blob.
    Does not count for votes.
- Lists are deleted when they are not used for a configurable time, default
  90 days. Two timestamps are enough: last change and last read access.
- The server is a sync cache, not the source of truth. Clients keep a local
  copy and upload it again with the same key if the server does not know the
  list anymore.
- Crypto must be easy in many languages and in the browser: Ed25519
  signatures, HKDF-SHA256 for key derivation from the seed, AES-256-GCM for
  private lists. Sign the payload as bytes, never as re-serialized JSON.
  Version byte in the format, test vectors in the docs.
- Entries contain station uuid plus name and stream url, so a client can
  still show a station that was deleted on the server.
- Multiple lists per user are fine (comes for free). **No directory and no
  ranking of public lists** for now: free text titles are an attack surface
  (see the vandalism of 2018 in the FAQ), and popular lists are a new target
  for manipulation. Sharing happens by link.
- Only own lists count for votes, not subscribed ones.
- Lists are stored only on the server where they were created, no sync
  between servers for now. The signed format allows it later.
- Endpoints only in axum.

### Proposed details (suggested, maintainer did not object, confirm when implementing)

- Limits, all configurable: `list-timeout` 90 days, `list-max-entries` 500,
  `list-max-bytes` 32 KB, `list-create-limit-per-day` per IP (/64 for IPv6),
  `list-vote-min-age` 14 days.
- Timestamps with day precision only.
- Private blobs padded to fixed size steps, so the size does not reveal the
  number of favourites.
- For deletion any access counts. For votes only a signed access of the
  owner inside the vote window counts, otherwise foreign reads keep dead
  votes alive.
- Switching the kind later: private to public is unproblematic. Public to
  private must warn that copies may exist. The maintainer mentioned switching
  as nice to have, the explicit choice at creation is the firm requirement.

### FAV-1: Protocol specification

Byte format of the signed envelope (version, kind, counter, payload), key
derivation, QR link format, test vectors generated by a Rust test. Write it
before the server code, third party developers need it.

### FAV-2: Server storage

Tables: list (public key, kind, version counter, signed payload, signature,
timestamps, hash of creator IP) and list items for public lists (public key,
station uuid) for counting. New dependency for Ed25519 verification, e.g.
`ed25519-dalek` (needs network for cargo). The server only verifies
signatures and sizes, it can never decrypt.

### FAV-3: Endpoints

Under a new prefix, e.g. `/v1/lists/{pubkey}`: signed write (create/update,
counter must increase), read for anybody with the address, signed keep-alive
of the owner, signed delete. Uncached router, body size limit. For public
lists accept only valid station uuids, otherwise it becomes an anonymous
file store.

### FAV-4: Expiry and votes

Cleanup worker deletes expired lists. Living public lists count into
`local_votes` (V-2), each list once per station.

### FAV-5: Clients (other repositories)

Website first (`radiobrowser-web-angular`), then RadioDroid and the Rust
client crate.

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

**Proposal only.** The maintainer asked what could be improved, nothing is
decided. Ask before implementing.

Problem: users do not understand why a station is marked as broken. The
station only has `lastcheckok` 0/1, the real error is free text in the check
steps (`/json/checksteps`).

Ideas, in suggested order:

1. **Machine readable reason per check**, e.g. `dns`, `connect`, `tls`,
   `http-403`, `http-404`, `http-5xx`, `redirect`, `playlist-empty`,
   `not-audio`, `timeout`, plus the HTTP status. Export the last reason on
   the station (e.g. `lastcheckerror`). Not checked yet whether the library
   `av-stream-info-rust` returns structured errors or only text.
2. **Separate "broken" from "not reachable from our check server"**. Checks
   run from a datacenter in Germany. Three states: working / not reachable
   from the check servers (403, 451, or still gets clicks) / dead (DNS error
   or 404 for several days). Always say from where it was checked.
3. **Do not switch on the first failure**, only after several failed checks
   in a row, and show since when it fails.
4. **Website**: check history per station as a chain (redirect, playlist,
   stream), a plain sentence per reason with what the owner can do, and a
   rate limited "check again" button.
5. **More check locations** (see GEO). The code merges checks of several sources and a
   station is ok if at least one check is ok, but there is only one location
   now. A pure check agent would not need to be a full API server.

Also fix the docs: the description of the field `error` of a check step is
a copy of the homepage description.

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
- Helm chart: remove the routing of single urls to axum.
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
  Open question for the maintainer: is the worker a separate process in
  production? Not visible in this repo.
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
- number of stations with owner headers (`ExtendedInfo`)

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

**Done (2026-11-22).** The maintainer decided for `TEXT`. Before the
rollout check the collation in production, see "What to take care of".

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

## MISC: Smaller findings

- **MISC-1 Client IP in rouille**: rouille keeps using the raw
  `X-Forwarded-For` text as IP (clicks, IP blacklist). Left as is because of
  the rouille rule. Solved when these endpoints move to axum (V-0).
- **MISC-2 Precedence per field**: stream headers win for the whole station.
  If the owner only sets name and genre, the static list can not fix the
  coordinates. Per field would be more exact and more work. Not requested.
- **MISC-3 Deletions leave no trace**: when a station is deleted, its history
  is deleted too. The reason (duplicate, static delete list, broken) is not
  visible anywhere. Not requested.
- **MISC-5 Replace tables on several servers**: tables are loaded from
  db.radio-browser.info by the helm chart. Servers with different versions
  differ for at most one `refresh-config-interval` (default 1 day). Real
  flapping only happens if a rule is reversed. Compare `replace_tables_hash`
  in `/json/config` to see whether all servers have the same tables.
