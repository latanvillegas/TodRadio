#!/usr/bin/env python3
"""Helper for scripts/real-stream-test.sh, not part of the server.

Fetches stations from a real radio-browser server and picks a few of every
category that the check has to deal with (playlists, HLS, redirects, codecs,
headers of the owner, broken stations, ..).

Usage: real-stream-select.py <output dir> [api url] [stations per category]

Writes into the output dir:
  selection.json  the picked stations as the API returned them, with "categories"
  changes.json    the same stations as changes, for test-helper-server.py
"""
import json
import sys
import urllib.request

OUT = sys.argv[1]
API = sys.argv[2] if len(sys.argv) > 2 else "https://de1.api.radio-browser.info"
PER_CATEGORY = int(sys.argv[3]) if len(sys.argv) > 3 else 3


def get(path):
    req = urllib.request.Request(API + path, headers={"User-Agent": "radiobrowser-test/1.0"})
    with urllib.request.urlopen(req, timeout=120) as response:
        return json.load(response)


top = get("/json/stations/search?order=clickcount&reverse=true&limit=4000&hidebroken=false")
owner = get("/json/stations/search?has_extended_info=true&order=clickcount&reverse=true&limit=50&hidebroken=false")
broken = get("/json/stations/broken?limit=50")


def path(s):
    return s["url"].lower().split("?")[0]


def is_playlist(s):
    return path(s).endswith((".pls", ".m3u", ".m3u8", ".asx")) or s["hls"] == 1


def has_port(s):
    host = s["url"].split("/")[2] if s["url"].count("/") >= 2 else ""
    return ":" in host


CATEGORIES = [
    ("owner-headers", owner, lambda s: True),
    ("hls", top, lambda s: s["hls"] == 1),
    ("playlist-pls", top, lambda s: path(s).endswith(".pls")),
    ("playlist-m3u", top, lambda s: path(s).endswith(".m3u")),
    ("redirect", top, lambda s: s["url"] != s["url_resolved"] and not is_playlist(s)),
    ("https-direct", top, lambda s: s["url"].startswith("https://") and s["url"] == s["url_resolved"] and not is_playlist(s)),
    ("http-direct", top, lambda s: s["url"].startswith("http://") and s["url"] == s["url_resolved"] and not is_playlist(s) and not has_port(s)),
    ("http-with-port", top, lambda s: s["url"].startswith("http://") and has_port(s) and not is_playlist(s)),
    ("codec-aac", top, lambda s: s["codec"] == "AAC" and s["hls"] == 0),
    ("codec-aac+", top, lambda s: s["codec"] == "AAC+" and s["hls"] == 0),
    ("codec-ogg", top, lambda s: s["codec"] == "OGG"),
    ("codec-flac", top, lambda s: s["codec"] == "FLAC"),
    ("codec-video", top, lambda s: "," in s["codec"] or s["codec"] in ("MP4", "FLV")),
    ("codec-unknown", top, lambda s: s["codec"] == "UNKNOWN" and s["lastcheckok"] == 1),
    ("ssl-error", top, lambda s: s.get("ssl_error", 0) == 1),
    ("broken", broken + top, lambda s: s["lastcheckok"] == 0),
    ("no-favicon-with-homepage", top, lambda s: not s["favicon"] and s["homepage"] and s["lastcheckok"] == 1),
    ("language-without-code", top, lambda s: s["language"] and not s["languagecodes"] and s["lastcheckok"] == 1),
    ("has-subdivision-code", top, lambda s: s["iso_3166_2"] and s["lastcheckok"] == 1),
]

picked = {}
for name, source, test in CATEGORIES:
    count = 0
    for station in source:
        if count >= PER_CATEGORY:
            break
        try:
            match = test(station)
        except (KeyError, IndexError):
            match = False
        if not match:
            continue
        uuid = station["stationuuid"]
        if uuid in picked:
            # a station counts for the category it was picked for first
            continue
        picked[uuid] = dict(station, categories=[name])
        count += 1
    print("%-26s %d" % (name, count))

selection = list(picked.values())
FIELDS = ["changeuuid", "stationuuid", "name", "url", "homepage", "favicon", "tags", "country",
          "countrycode", "iso_3166_2", "state", "language", "languagecodes", "votes",
          "lastchangetime", "lastchangetime_iso8601", "geo_lat", "geo_long"]
json.dump(selection, open(OUT + "/selection.json", "w"), indent=1)
json.dump([{f: s.get(f) for f in FIELDS} for s in selection], open(OUT + "/changes.json", "w"), indent=1)
print("picked %d stations" % len(selection))
