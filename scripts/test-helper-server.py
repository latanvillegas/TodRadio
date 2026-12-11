#!/usr/bin/env python3
"""Helper for scripts/sync-test-two-servers.sh, not part of the server.

Serves on 127.0.0.1:<port>:

* fake streams, only headers matter for the check
    /plain.mp3   stream without headers of the owner
    /owner.mp3   stream whose owner sets the override headers (icy-index-metadata)
    /icon.mp3    stream for the favicon tests
* /home/        homepage with a link to an icon, /home/icon.png the icon
* answers that are no stream (TODO.md CHKSTUCK)
    /echo/..     the request as JSON, like httpbin.org/anything. The check
                 reads it as a playlist and follows every line
    /biglog.m3u  playlist with 400 entries that do not exist, the log of its
                 check is longer than a TEXT column (64 KB)
    /dead/..     404
* /old/json/..  what an old server without the field "source" answers on pull.
                It offers one change with lowercase country codes, or the
                changes of the json file that is given as second argument.

Usage: test-helper-server.py [port] [file with changes]
"""
import json
import struct
import sys
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, parse_qs

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 18070
BASE = "http://127.0.0.1:%d" % PORT

OLD_STATION_UUID = "0d0d0d0d-0000-4000-8000-000000000001"
OLD_CHANGE_UUID = "0d0d0d0d-0000-4000-8000-0000000000c1"


def png(size):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    row = b"\x00" + b"\x20\x60\xa0" * size
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(row * size))
        + chunk(b"IEND", b"")
    )


ICON = png(128)

STREAMS = {
    "/plain.mp3": {"icy-name": "Name From Plain Header", "icy-br": "128"},
    "/icon.mp3": {"icy-br": "128"},
    "/owner.mp3": {
        "icy-index-metadata": "1",
        "icy-version": "2",
        "icy-name": "Owner Radio",
        "icy-genre": "Rock,80's",
        "icy-url": BASE + "/home/",
        "icy-country-code": "AT",
        "icy-country-subdivision-code": "at-9",
        "icy-language-codes": "de",
        "icy-br": "128",
    },
    # owner headers with so many language codes that the names of the
    # languages are longer than 100 characters (TODO.md LANG)
    "/manylang.mp3": {
        "icy-index-metadata": "1",
        "icy-version": "2",
        "icy-name": "Many Languages Radio",
        "icy-language-codes": "ab,aa,af,ak,sq,am,ar,an,hy,as,av,ae,ay,az,bm,ba,eu,be,bn,bi,bs,br,bg,my,ca",
        "icy-br": "128",
    },
}

OLD_CHANGES = [
    {
        "changeuuid": OLD_CHANGE_UUID,
        "stationuuid": OLD_STATION_UUID,
        "name": "Station From Old Server",
        "url": BASE + "/old-station.mp3",
        "homepage": "",
        "favicon": "",
        "tags": "jazz",
        "country": "Austria",
        "countrycode": "at",
        "iso_3166_2": "at-9",
        "state": "Vienna",
        "language": "german",
        "languagecodes": "de",
        "votes": 0,
        "lastchangetime": "2026-01-01 00:00:00",
        "lastchangetime_iso8601": "2026-01-01T00:00:00Z",
        "geo_lat": None,
        "geo_long": None,
    }
]

# optional second argument: file with the changes that the old server offers
if len(sys.argv) > 2:
    OLD_CHANGES = json.load(open(sys.argv[2]))

OLD_STATS = {
    "supported_version": 1,
    "software_version": "0.7.0",
    "status": "OK",
    "stations": 1,
    "stations_broken": 0,
    "tags": 0,
    "clicks_last_hour": 0,
    "clicks_last_day": 0,
    "languages": 0,
    "countries": 0,
}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        sys.stderr.write("%s %s\n" % (self.command, self.path))

    def answer(self, code, content_type, body, headers=None):
        self.send_response(code)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        for key, value in (headers or {}).items():
            self.send_header(key, value)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def answer_json(self, value):
        self.answer(200, "application/json", json.dumps(value).encode())

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        url = urlparse(self.path)
        path = url.path
        query = parse_qs(url.query)
        if path in STREAMS:
            self.answer(200, "audio/mpeg", b"\xff\xfb\x90\x00" * 2048, STREAMS[path])
        elif path.startswith("/echo/"):
            echo = {
                "args": {key: value[0] for key, value in query.items()},
                "data": "",
                "files": {},
                "form": {},
                "headers": dict(self.headers.items()),
                "json": None,
                "method": self.command,
                "origin": self.client_address[0],
                "url": BASE + self.path,
            }
            self.answer(200, "application/json", json.dumps(echo, indent=2).encode())
        elif path == "/biglog.m3u":
            lines = ["#EXTM3U"] + ["%s/dead/%03d/%s" % (BASE, i, "x" * 150) for i in range(400)]
            self.answer(200, "audio/x-mpegurl", "\n".join(lines).encode())
        elif path == "/home/":
            html = b'<html><head><link rel="icon" type="image/png" sizes="128x128" href="/home/icon.png"></head><body>home</body></html>'
            self.answer(200, "text/html", html)
        elif path == "/home/icon.png":
            self.answer(200, "image/png", ICON)
        elif path == "/old/json/stats":
            self.answer_json(OLD_STATS)
        elif path == "/old/json/stations/changed":
            self.answer_json([] if "lastchangeuuid" in query else OLD_CHANGES)
        elif path.startswith("/old/json/stations/changed/"):
            uuid = path.rsplit("/", 1)[1]
            self.answer_json([c for c in OLD_CHANGES if c["stationuuid"] == uuid])
        elif path in ("/old/json/checks", "/old/json/clicks", "/old/json/stations"):
            self.answer_json([])
        else:
            self.answer(404, "text/plain", b"not found")


ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
