# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
* METRICS: `stations_extended_info`, the number of stations whose stream sends the headers of its owner (`has_extended_info` of a station). With it Grafana shows how many owners use the headers over time. The numbers of working and broken stations and this one are read with one query now, a scrape needs one query less than before
* CONFIG: `trusted-proxies` (`TRUSTED_PROXIES`), the number of proxies in front of the server that write the header `X-Forwarded-For`, default 1. 0 means there is no proxy: the header is ignored and the address of the connection is the client

* CONFIG: `vote-window` (`VOTE_WINDOW`), the time a vote counts, default 90 days. Shown in `/json/config` as `vote_window_seconds`
* CONFIG: `vote-fetch-interval` (`VOTE_FETCH_INTERVAL`), how often the local votes of the other servers are fetched, default 1 day, and `vote-peer-timeout` (`VOTE_PEER_TIMEOUT`), after which time the numbers of a server that does not answer are removed, default 7 days
* API: field `local_votes` of a station, the votes that the server took itself. It is the last column of the csv output
* API: `/{format}/stations/local` (json, xml, csv): `stationuuid` and `local_votes` of every station that has local votes. Always the complete list, `limit` and `offset` do not apply. This is what the servers fetch from each other
* DATABASE: new tables `StationVote` (one row per station and voter), `ServerSecret` (the salt of the voter hash) and `StationPeerNumbers` (the local votes of the other servers), new column `Station.LocalVotes`. The table `IPVoteCheck` is removed. A server of an older version that still runs on the same database during the upgrade can not take votes anymore
* TEST: `scripts/vote-test.sh`, the votes with two servers

### Changed
* API: **`votes` of a station has a new meaning: the number of voters within `vote-window`** (default 90 days), on all servers together. Until now it was a number that did only ever grow. **The upgrade sets the votes of all stations to 0**, the old numbers are not kept. `topvote` and `order=votes` start empty and fill with the votes from then on
* WORKER: votes are not synced between servers anymore. Every server counts its own votes and adds the `local_votes` that it fetches from every pull server. The pull does not load the list of all stations for the votes anymore (it took only the first `api-default-limit` stations of it, so most votes were never synced). All servers of a group must pull from each other, and all of them need this version: a server of an older version does not offer `/json/stations/local`, its votes are not counted by the others
* API: a client has one vote per station. The first vote counts, voting again for the same station within `vote-window` is answered with the same message as before ("you are voting for the same station too often") and renews the vote. Until now every client could add a vote to the same station once in 24 hours
* API: the address of a voter is not stored anymore, only a hash of it with a salt that is made by the server and stays in its database. Until now the address was stored for 24 hours
* API: the address of a client (votes, clicks, ip blacklist, access log) is a parsed IP address now. Until now it was the complete text of the header `X-Forwarded-For`, so a client that sent the header itself with an invented value was a new client with every request. Now only the entry that the outermost trusted proxy wrote counts (`trusted-proxies`). An entry that is not an address, or a missing header, gives the address of the connection. An entry of `ip-blacklist` must be an address in the form the server prints it in the access log
* API: a vote belongs to the IPv4 address or, for IPv6, to the /64 network of the address. A device changes the second half of its IPv6 address by itself, so the full address was a new voter every time

### Fixed
* WORKER: the STATS line of the cleanup showed stations that were not checked as "Checks/Hour" and "Checks/Day". It now says "not checked locally in the last hour .., in the last day ..". The value "to do" was the same as "Checks/Day" and is gone
* CONFIG: with `no-migrations` a version that is older than the database started on it, the check compared a value with itself (since 0.7.34). Now it does not start, as with a database that misses migrations
* SERVER: a start that is refused because of the migrations (`no-migrations`, or a downgrade that is not allowed) ends the process with exit code 1. Until now the process stayed and answered nothing
* CONFIG: `allow-database-downgrade` and `no-migrations` are comments in `etc/config-example.toml`, the config file of the Docker image. Set there, they could not be changed by the environment or the command line

## [0.8.2] 2026-12-12
### Fixed
* API: the lists of countries, country codes, languages, tags, states and codecs take booleans and numbers as text in a json body again (`{"hidebroken":"true"}`, `{"limit":"10"}`). Since 0.8.0 they answered with 400, so RadioDroid could not load its lists of tags, countries and languages anymore
* API: in the same lists a parameter that can not be read (`hidebroken=1`, `limit=abc`, `reverse=`) counts as not sent again, as in all lists of stations. Since 0.8.0 the answer was 400
* API: in the same lists a POST request without a body and without `Content-Type` is answered with the parameters of the query string again. Since 0.8.0 the answer was 415

### Added
* TEST: `scripts/client-requests-test.sh`, the forms of requests that old clients send (RadioDroid 0.86)

## [0.8.1] 2026-12-11
### Added
* WORKER: warning at start if `clicks-timeout` is shorter than 2 days. `clicktrend` is the clicks of the last 24 hours minus the clicks of the 24 hours before, with less than 2 days of clicks it is the same as the clicks of the last 24 hours
* CONFIG: `check-step-log-max-size` (`CHECK_STEP_LOG_MAX_SIZE`), max size in bytes of the log and the url of a check step, default 16384. A longer one is cut and ends with `... (cut)`. Never more than 65535, the size of the column

### Fixed
* WORKER: a server that could not load the state replace table yet (file missing, url not reachable at start) did remove every state that is not a name of the ISO 3166-2 list, also the ones the table would have translated (`Bavaria`). Now no state is removed as unknown until the table was loaded once. A warning in the log tells it
* WORKER: a station whose check result could not be written completely was never marked as checked. It was checked again in every round and did block the check of all other stations. This happened with streams that answer with a very long text, for example the request as JSON: the log of the check was longer than the column of the check steps. Now a station is always marked as checked: the check steps are written last and an error there is only logged, a check that can not be written is written as broken
* WORKER: the log of a check step is cut to `check-step-log-max-size` before it is written
* API (axum): the lists of countries, country codes, languages, tags, states and codecs use `api-default-limit` and `api-max-limit` again. Without the parameter `limit` they returned 100 rows only, the old web server returned up to `api-default-limit` rows (all 235 countries with the default of 1000)
* DOCS: `clickcount` is the number of clicks within the time the server keeps them (`clicks-timeout`), not of the last 24 hours. `clicktrend` is described as it is calculated

## [0.8.0] 2026-12-10
### Added
* API (axum): every endpoint of the old web server (rouille) is available in axum now, with the same answers. Not supported in axum: `multipart/form-data` and the old form `/v2/<format>/url/<uuid>`
* API (axum): all station lists (search, by.., top lists, byuuid, byurl) are sent as a stream with constant memory
* API (axum): ip blacklist, `OPTIONS` requests and unknown paths behave like in rouille
* API (axum): station list `/{format}/stations` in all output formats, sent as a stream with constant memory. Same output as the rouille endpoint. Not routed by default
* API (axum): the complete station list is written to files regularly and answered from them, with `ETag`, `304 Not Modified`, `Last-Modified`, `Cache-Control` and a gzip variant. Off by default
* CONFIG: `list-files-dir`, `list-files-interval`, `list-files-formats` for the files of the complete station list
* METRICS: `list_file_hits`, requests for the complete station list that were answered from a file
* METRICS: `api_calls_by_client` with the labels `client` and `status`, requests by client and class of the status code (`2xx`, `4xx`, ..). The client is the name of the first product in the header `User-Agent` in lowercase (`radiodroid2` for `RadioDroid2/0.86`), `browser` for everything that starts with `Mozilla/`, `none` without the header. A name is a value of its own only after a minimum of requests, everything else is `other`
* METRICS: `api_client_versions` with the labels `client` and `version`, requests by client and the first two parts of its version (`3.0` for `3.0.21`)
* CONFIG: `metrics-client-min-requests` (default 100), `metrics-clients-max` (default 200), `metrics-client-versions` (default 10, 0 switches the versions off), `metrics-client-candidates-max` (default 10000), `metrics-client-candidates-interval` (default 1 day) keep the number of values of the labels `client` and `version` bounded
* DEPLOYMENT: Grafana dashboard has a row "Clients": requests by client, share of errors by client, versions of a client
* CONFIG: `cache-max-size`, max size of an answer that is stored in the cache (axum), default 1 MB
* CONFIG: `api-max-parallel-streams`, max number of station lists that are streamed at the same time (axum), default 16
* WORKER: state replace table (`state-replace.csv`), corrects the free text of `state` when a station is added and with every check, like the tables for tags and languages. Source `state-replace` in station changes. Stations with a known ISO 3166-2 code are not changed
* CONFIG: `replace-state-file` (`REPLACE_STATE_FILE`), path or url of the state replace table
* DATA: `etc/state-replace.csv` with values that are no state in any country (`unknown`, `internet`, `web radio`, ..), they are removed
* WORKER: the state of a station is always a name of the ISO 3166-2 list. With the country code of the station the state is searched in the list: as name, as code (`CA` for a station of the US) or as part of a text (`Boston MA`, `Miami, Florida`). The station gets the code in `iso_3166_2` and the name of the list as state, when it is added and with every check. Source `state-code` in station changes
* WORKER: a state that can not be assigned to an entry of the ISO 3166-2 list of the country is removed. Source `state-unknown`. Only for countries that have entries in the list
* DATA: the ISO 3166-2 list has a third column `parent`. If a name exists twice in a country, the entry the other one belongs to is taken
* API: field `source` in station changes, tells what did trigger the change
* API: field `replace_tables_hash` in config
* WORKER: warning if an entry of the static update list is ignored because the owner sets stream headers
* WORKER: warning if a favicon set by stream headers or static update list can not be loaded

### Removed
* API: parameters as `multipart/form-data` are not supported anymore (status 415). Use a query string, `application/x-www-form-urlencoded` or `application/json`
* API: the old form `/v2/<format>/url/<uuid>` is not supported anymore (status 404)

### Changed
* DATA: `etc/iso_3166_2.csv` is generated from the package `iso-codes` of Debian / Ubuntu (`scripts/iso-3166-2-from-iso-codes.py`) and has all 5046 subdivisions instead of 25. Its names are the standard for the state of a station
* WORKER: the state of a station with a known `iso_3166_2` code gets the name of the ISO 3166-2 list with the check of the station, as a change with source `state-code`. The hourly SQL that did this without a change entry and rewrote old changes is removed
* DATABASE: column `Subcountry` (state) of stations and station changes is `VARCHAR(250)` instead of `VARCHAR(50)`
* DATABASE: column `Language` of stations and station changes is `TEXT` instead of `VARCHAR(100)`. Stations with a list of languages longer than 100 characters could not be added, checked or pulled
* METRICS: the label `url` of `api_calls` only has the fixed part of known endpoints as values, every other path is counted as `other`
* API: the lists of changes, checks and clicks (`/json/stations/changed`, `/json/checks`, `/json/clicks`) are sent as a stream with constant memory, like the lists of stations
* API: a POST with a content type that is neither `application/x-www-form-urlencoded` nor `application/json` is answered with status 415. The old web server ignored the body
* API: the old web server (rouille) is removed. The new one (axum) answers on `listen-port`, the second port (`listen-port` + 1) does not exist anymore
* API: content types follow the standards: `application/json` without charset, `text/xml; charset=utf-8`, `text/csv; charset=utf-8` (was `text/plain`), `text/turtle; charset=utf-8`, `text/html; charset=utf-8`. Before, the two web servers sent different ones
* API: `vote` answers with headers that forbid caching, like the other endpoints that change data
* CONFIG: `threads` is the number of worker threads of the web server now, the number of requests that are answered at the same time
* API: `vote` and the access log take the address of the client from `X-Forwarded-For` like every other endpoint, not from `Forwarded`
* API (axum): the cache passes answers on as a stream and only stores answers up to `cache-max-size`
* API (axum): the order of parameters does not matter for the cache anymore
* API (axum): cached answers are stored as they are instead of json inside json. Old entries are ignored and expire
* API (axum): a request body with parameters is limited to 2 MB
* API: new stations are normalized when they are added (tags, languages, language codes, iso_3166_2, state), not with the first check or cleanup
* WORKER: country codes and subdivision codes from stream headers and static update list are uppercased, source `country-normalize`
* SYNC: country codes and subdivision codes of pulled changes are uppercased
* WORKER: static update list creates regular changes instead of rewriting the history
* WORKER: stream headers of the owner have priority over the static update list
* WORKER: values of the static update list are normalized like all other values (replace tables)
* WORKER: change uuid of automatic changes is derived from the content, same change on multiple servers gets the same uuid
* SYNC: source of pulled changes is kept
* DB: sources in station history renamed: INITIAL -> new, AUTO -> auto, PULL -> pull

### Fixed
* SYNC: if several changes of one station were pulled at once, only the last one was written to the history of the pulling server
* DOCS: default of the parameter `limit` is 1000, not 100000
* SYNC: language codes of pulled changes were not stored
* SYNC: a missing subdivision code did arrive as empty text on the pulling server, which could cause an extra change by the static update list
* CLI: reset of the history did write `{}` as source instead of `new`
* Language of a language code does not depend on hashmap ordering anymore

## [0.7.51] 2026-11-21
### Added
* API: countrycode in states list endpoint
* API: states can be filtered by countrycode

### Changed
* API: country filter of states endpoint ignores case

## [0.7.50] 2026-11-11
### Changed
* WORKER: check stations that were never checked first, even if recheck is enabled

## [0.7.49] 2026-11-11
### Changed
* WORKER: check results are written station by station, a single failing station does not block the others

## [0.7.48] 2026-11-10
### Added
* CONFIG: max length of url, homepage and favicon of added stations (max-url-len)

### Changed
* API: stations with an url that already exists can not be added anymore

### Fixed
* CONFIG: readonly database url parameter

## [0.7.47] 2026-11-08
### Added
* WORKER: delete stations with duplicated urls, keep a single one
* CONFIG: chunk size for search of duplicates (chunk-size-duplicates)

### Changed
* Upgraded rust to 1.99.1
* Upgraded ubuntu base image
* Upgraded dependencies

## [0.7.46] 2026-10-11
### Changed
* WORKER: delete old checks and clicks in chunks
* Upgraded dependencies

## [0.7.45] 2026-08-21
### Added
* AXUM: endpoints for countrycodes, codecs, languages, states, tags and vote
* CONFIG: max length of items in tag and language lists (max-cache-item-len)

### Changed
* WORKER: a station is marked as working if at least one server could connect to it, instead of majority vote
* AXUM: cache respects content of POST requests
* Upgraded dependencies

## [0.7.44] 2026-03-07
### Added
* API: soundtouch requests are counted as clicks
* AXUM: countries endpoint
* AXUM: prometheus endpoint
* AXUM: response cache
* METRICS: more metrics, requests by content type

### Changed
* Upgraded dependencies

## [0.7.43] 2026-02-05
### Added
* API: basic soundtouch support

## [0.7.42] 2026-01-18
### Added
* API: basic AXUM support

## [0.7.41] 2026-01-16
### Added
* CONFIG: blacklist ips
* CONFIG: blacklist message
* WORKER: value of 0 means disable on delete configs

## [0.7.40] 2026-01-15
### Added
* Use anyhow instead of dyn error

### Fixed
* Use Dbwrite for vote and click endpoints
* Output error if click failed

## [0.7.39] 2026-01-14
### Added
* Exit if config file cannot be loaded

## [0.7.38] 2026-01-13
### Changed
* API: limit default to 1000

## [0.7.37] 2026-01-13
### Added
* Separate database url for readonly connections, this will help with scaling
* CLI: separate worker mode
* CONFIG: rechecking switch to enable/disable station rechecking

## [0.7.36] 2026-01-12
### Fixed
* useragent config settings works now for av checks

## [0.7.35] 2026-01-11
### Changed
* Upgraded AV check library
* Default prefix for prometheus metrics

## [0.7.34] 2026-01-10
### Added
* CONFIG: enable-check-sync

### Changed
* Upgraded deps

### Removed
* BUILD: ubuntu 20.04 deb is not supported anymore

## [0.7.33] 2025-04-16
### Added
* API: limit for clicks

### Changed
* use u64 instead of u32 for API parameters
* CONFIG: mirror is an array now

### Fixed
* Autobackup did not work sometimes because of NULL in database
* DEB: create the backup dir correctly

## [0.7.32] 2025-04-15
### Added
* BACKUP: Added automatic backup system for database
* NGINX: Added Nginx configuration template for Ansible deployment
* ANSIBLE: Added Redis server installation and configuration to deployment 
* ANSIBLE: Configure RadioBrowser to use Redis cache by default
* ANSIBLE: Configure web servers to keep both HTTP and HTTPS available without redirect

## [0.7.31] 2024-12-20
### Added
* API: Advanced station search does support geo distance search
* API: Resulting stations have a distance attribute in the advanced search, if geo_lat and geo_long were set in the request

## [0.7.30] 2024-12-20
### Fixed
* Update streaming stations in database correctly

## [0.7.29] 2024-12-08
### Added
* Added streamingstations to docs
### Changed
* Updated dependencies, especially icecast server lib to fix decode bug
* Save separate fields for streaming stations in database instead of full result json

## [0.7.28] 2024-11-09
### Added
* ISO-3166-2 mapping file
* ISO-3166-2 visible in history API
* ISO-3166-2 in station add API
### Changed
* mark config files as such in debian package
* update file does not expect changeuuid anymore
* update all history entries for a station if there is a station change from a file

## [0.7.27] 2024-11-09
### Added
* Update stations bu uuid from remote
### Changed
* deps upgraded
* use ubuntu 24.04 as base image
* use new db.radio-browser.info for station updates
* use new db.radio-browser.info for station deletes

## [0.7.26] 2024-04-03
### Added
* Delete stations by uuid from remote
### Changed
* deps upgraded

## [0.7.25] 2024-01-21
### Added
* Unused streaming servers are removed after this timespan (unused-streaming-server-timeout)
* Delete older station history items, 0 deactivates deletion (max-station-history)
### Changed
* deps upgraded

## [0.7.24] 2022-05-01
### Fixed
* CLI: cleanup history did not correctly find duplicates
* CHECK: update all fields for stations
* CHECK: do check first and then local corrections

## [0.7.23] 2022-04-18
### Added
* CLI: basic cli commands for database maintenance
* API: countrycode field to countries endpoint (#148)
### Changed
* API: Deprecated countrycodes endpoint
* API: support uppercase stationuuids (#147)
### Fixed
* CHECK: Station compare and update does not create new history entries if not needed anymore

## [0.7.22] 2021-11-10
### Fixed
* CHECK: check for http result code for favicons
* PULL: insert duplicates

## [0.7.21] 2021-11-09
### Added
* CHECK: check websites for favicons, if favicon is currently empty
* CLEANUP: recheck favicon every day if still existing and delete from station if not
* CONFIG: regular automatic load/download of config
* CONFIG: reload main config on HUP and regular automatic config reload (does not get used for db connection and api, but for regular jobs)
* CONFIG: added error log level, now there are 5 log levels, 0-4
* CHECK: tags replace
* API: added identifier and image tags to xspf output

### Changed
* CLEANUP: add station change entries into the database for language and favicon updates
* DB: use transactions for migrations
* DB: allow update of existing stations with pulled changes

### Fixed
* CONFIG: replace config in shared memory

## [0.7.20] 2021-10-16
### Added
* CLEANUP: language replace, language to code
* API: iso 639 code output to language list
* DB: use binary collation for tags to fix compare
* CONFIG: allow pulling of replacement csv info from web
* CONFIG: reload csv list files on HUP signal

## [0.7.19] 2021-10-11
### Changed
* DOCKER: use alpine as base image

### Fixed
* CHECK: update stations with new languagecodes
* DB: check for empty lists in streaming servers api
* DB: collect streaming servers only if enabled

## [0.7.18] 2021-10-10
### Changed
* DB: removed fragment and query from streaming server urls
* CHECK: removed fragment and query from streaming server urls
* CLEANUP: remove unreferenced streaming server after 1 day

## [0.7.17] 2021-10-10
### Added
* API: new order type "changetimestamp"
* API: streaming servers
* DB: streaming servers
* CHECK: streaming servers

## [0.7.16] 2021-09-29
### Fixed
* DB: save geolat and geolong to checks table

## [0.7.15] 2021-09-05
### Added
* API: search by extended info marker
* API: search by is_https
* API: exposed iso_3166_2 in station lists

### Fixed
* DB: countrysubdivisioncode is now able to hold full 6 chars

### Updated
* dependencies

## [0.7.14] 2021-05-31
### Fixed
* CHECK: new av-stream-info version does fix handling of depth limit for playlists

## [0.7.13] 2021-05-02
### Added
* API: limit and offset parameters to countries, countrycodes, languages, tags, states, codecs endpoints
* PULL: automatically remove duplicates from database

## [0.7.12] 2021-04-22
### Added
* API: multiple station endpoints do not support limit,offset and hidebroken parameters
* DOCS: added missing hidebroken to advanced search

### Fixed
* API: accept numbers in json post

### Removed
* API: /stations/improvable

## [0.7.11] 2021-04-16
### Fixed
* CHECK: insert of station checks did not always use pregenerated uuids

## [0.7.10] 2021-04-16
### Added
* API: fields server_location and server_country_code to /json/config and /xml/config
* CHECK: added attribute ssl_error to /json/checks endpoint
* API: /json/checksteps, /xml/checksteps, /csv/checksteps
* API: languagecodes, geo_lat, geo_long
* CHECK: extract languagecodes, geo_lat, geo_long
* API: iso 8601 datetime fields

### Changed
* CHECK: do not ignore streams with broken ssl, just mark them
* Dependency upgrade: av-stream-info-rust 0.10.0

### Fixed
* CHECK: do not throw away important check

## [0.7.9] 2021-04-07
### Fixed
* PULL: fixed importing external extra check info

## [0.7.8] 2021-04-07
### Added
* DB: save more information from checks (ServerSoftware, Sampling, LanguageCodes, TimingMs, CountrySubdivisionCode)
* API: add more information for checks

## [0.7.7] 2021-04-05
### Added
* CLEAN: clean urls in db
### Changed
* API: check url and homepage on insert if correct
* CHECK: always ignore text/html urls

## [0.7.6] 2021-04-03
### Added
* API: limit parameter for format/station/changed
* API: limit parameter for format/checks 
* PULL: parameter chunk-size-changes
* PULL: parameter chunk-size-checks

### Fixed
* DB: database name is now allowed to be different from "radio"
* CHECK: bitrate detection of stream works now on multiple bitrate headers
* PULL: try to import stations that are not existing locally for pulled checks
* PULL: votes syncing (#111)

### Changed
* Dependency upgrade: prometheus 0.12.0
* Dependency upgrade: redis 0.20.0
* Dependency upgrade: reqwest 0.11.2
* Dependency upgrade: av-stream-info-rust 0.8.2

## [0.7.5] 2021-01-05
### Changed
* Use do-not-index header of streams to delete them from the database
* Override "Url" field in database if stream override is set
* Support additional stream headers from https://www.stream-meta.info/version_2_headers.html

### Fixed
* DOCKER: added root certificates to container

## [0.7.4] 2020-12-11
### Changed
- PKG: removed mysql dependency from deb package, this enables use of mariadb
### Fixed
* Docker build

## [0.7.3] 2020-12-08
### Added
- API: CSV output

### Changed
- API: ignore country parameter on station add. it is autogenerated from countrycode (ISO 3166-1 Alpha2).
- API: allow only countrycodes with the exact length of 2 on insert.
- API: ignore case on subtable selects (/format/codecs, /format/countries, /format/countrycodes)
- CLEAN: calculate country column in database from countrycode every cleanup cycle
- CLEAN: remove stations from history, that do not have an active entry in main station table

## [0.7.2] 2020-09-14
### Fixed
- API: clicks are counted correctly

## [0.7.1] 2020-06-17
### Added
- API: endpoint for fetching multiple streams by uuid
- PULL: use correct user agent

### Fixed
- CACHE: shorter keys to make memcached work

## [0.7.0] 2020-06-15
### Added
- API: Response caching with builtin, redis and memcached

### Changed
- LOG: Ignore content-type nothing in requests

## [0.6.16] 2020-05-27
### Fixed
- METRICS: do not expose search information in call counts

## [0.6.15] 2020-05-27
### Added
- Support for JSON log format
- Show api call timing information in log file
- Split up api calls in prometheus endpoint with tags

### Fixed
- CLI: Verbose did not work
- Fixed station voting from IPv6 address (Fixed: #69)

### Changed
- DEPENDENCY: Use fern logger instead of env_logger
- API: Use limit parameter if limit is not otherwise provided (Fixed: #64)

### Removed
- API: Old style click count from metrics

## [0.6.14] 2020-04-13
### Fixed
- PLS files had title and file content reversed

## [0.6.13] 2020-04-13
### Fixed
- Always add CORS header, even on errors

### Added
- Answer OPTIONS requests for better support of CORS

## [0.6.12] 2020-04-12
### Added
- METRICS: station_clicks, api_calls
- API: codec parameter to advanced search

### Fixed
- Use utc timestamp for clicks in database

## [0.6.11] 2020-02-17
### Added
- API: Added stationuuid to m3u output

### Fixed
- API: Filter order column for extra tables

## [0.6.10] 2020-02-01
### Fixed
- API: Wrong links in docs
- API: Faster select from stationcheck view with added index
- SYNC: Only update stations with changed votes
- SYNC: Faster update of station's clicks with added index

## [0.6.9] 2020-02-01
### Added
- DEB: logrotate config
- API: more exports to metrics
- API: config endpoint

### Fixed
- API: return change lists (stations, checks, clicks) from start if lastuuid not found

### Changed
- CLEANUP: remove all non http/https content from favicon field of stations
- ANSIBLE: disabled all apache2 logging by default
- CONFIG: type errors do not get ignored with default value
- CONFIG: use human readable durations instead of fixed seconds or hours

## [0.6.8] 2020-01-22
### Fixed
- Fixed wrong sql delete
- Ignore station checks and clicks on pull, when there is no station

### Added
- Show "hidebroken" in docs for station query

## [0.6.7] 2020-01-19
### Fixed
- Migrations on mysql

## [0.6.6] 2020-01-19
### Added
- Simple sync of votes, may drop some votes

### Fixed
- Broken stations were not marked
- Make foreign keys of StationClick and StationCheckHistory on delete cascade

## [0.6.5] 2020-01-18
### Added
- Ansible role and example playbook for debian/ubuntu

### Fixed
- Station checks
- Always use UTC time in database
- Faster check insert with mysql 5.7

### Changed
- Default install paths changed
- IPs for clicks are only kept until not needed anymore (default 24 hours)

## [0.6.4] 2020-01-14
### Fixed
- Insert of checks does now ignore duplicates
- Resuse checkuuids of pullserver, do not generate new ones on pull
- Incremental results of /format/stations/changed, /format/checks and /format/clicks do work reliably

### Changed
- Replaced StationCheck table with view on StationCheckHistory
- Migration deletes contents of StationCheckHistory, to remove unconnected uuids
- Migration deletes contents of PullServers to force re-pulling of every server

## [0.6.3] 2020-01-12
### Added
- Script for building distribution file

### Changed
- Debian package
- Improved readme

## [0.6.2] 2020-01-11
### Added
- Sync for clicks
- Api for clicks /format/clicks

### Changed
- Document "/format/url" endpoint as station click endpoint
- Document returned structs "station", "checks"
- Faster sync

### Fixed
- Clickcount calculation for each station
- Error in /format/stations/changed endpoint

## [0.6.1] 2020-01-08
### Added
- Prometheus docs

### Fixed
- SQL error in endpoint /checks?seconds=x
- Database column mixup for state and language

### Changed
- Run as non root user in docker by default

## [0.6.0] - 2020-01-06
### Added
- Changelog
- Check fields: "metainfo_overrides_database", "public", "name", "description", "tags", "countrycode", "homepage", "favicon", "loadbalancer"

### Removed
- "id" from all of the API, because database id should not be exposed
- Endpoint /stations/broken 

### Changed
- Faster station import from pull source
- Restructured more code to the new style of connecting to the database, this should enable other types of databases (e.g.: postgresql) on the long term, this means also more error checking and use of transactions.

### Fixed
- Output lastchangetime and countrycode in /json/stations/changed
- Correctly collect and summarize different sources of station checks
- "numberofentries" added to pls output
- Less usages of "unwrap()"

## [0.5.1] - 2019-12-11
### Added
- "url_resolved" field to station lists
- "random" order to station lists

### Removed
- "negativevotes" field from station lists

### Fixed
- Fixed json result of vote endpoint
- Clean up tag and language fields on import
- Documentation cleanup and extensions

## [0.5.0] - 2019-12-08
### Added
- First documented release :)
