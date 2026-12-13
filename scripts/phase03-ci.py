#!/usr/bin/env python3
"""Build and test phase 03 candidates in an isolated GitHub runner worktree."""
import hashlib
import io
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys
import tarfile
import tomllib
import urllib.request

BASE = "2849ce4846e92384158d3f563e3623da361be730"
CRATES = {
    "playlist-decoder": ("0.10.1", "50038a3b0742572472654bd3494db8fb6f8ca526aadcd213351a4ffe6f978dca"),
    "website-icon-extract": ("0.5.6", "e73bd4d492fc61128797ce8acc3fd2e52db430f768ce61ff8b198462b39df7fe"),
}
OUT = Path(sys.argv[1]).resolve()
OUT.mkdir(parents=True, exist_ok=True)

def run(*args, capture=False, check=True):
    print("+", *args, flush=True)
    p = subprocess.run(args, text=True, stdout=subprocess.PIPE if capture else None, check=check)
    return p.stdout.strip() if capture else p.returncode

def require(condition, msg):
    if not condition:
        raise RuntimeError(msg)

def lock():
    return {(p["name"], p["version"]): p for p in tomllib.loads(Path("Cargo.lock").read_text())["package"]}

def save_commit(name, message):
    run("git", "add", "--all")
    # Preserve original vendored archive bytes (including upstream whitespace).
    run("git", "diff", "--cached", "--check", "--", ".", ":(exclude)vendor/**")
    run("git", "diff", "--cached", "--stat")
    if run("git", "diff", "--cached", "--quiet", check=False) == 0:
        return
    run("git", "-c", "user.name=TodRadio CI", "-c", "user.email=ci@users.noreply.github.com", "commit", "-m", message)
    with (OUT / name).open("wb") as f:
        subprocess.run(["git", "format-patch", "-1", "--stdout", "--binary", "HEAD"], stdout=f, check=True)

def unpack(name, version, digest):
    with urllib.request.urlopen(f"https://static.crates.io/crates/{name}/{name}-{version}.crate", timeout=60) as response:
        data = response.read(16_000_001)
    require(len(data) <= 16_000_000 and hashlib.sha256(data).hexdigest() == digest, "Archive identity mismatch")
    dest = Path("vendor") / name
    dest.mkdir(parents=True, exist_ok=False)
    seen = set()
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        for item in archive.getmembers():
            p = PurePosixPath(item.name)
            require(p.parts and p.parts[0] == f"{name}-{version}" and not p.is_absolute() and ".." not in p.parts, "Unsafe archive path")
            if item.isdir():
                continue
            require(item.isfile() and len(p.parts) > 1 and 0 <= item.size <= 16_000_000, "Unsafe archive entry")
            rel = Path(*p.parts[1:])
            require(rel not in seen, "Duplicate archive entry")
            seen.add(rel)
            if rel == Path("Cargo.lock"):
                continue
            target = dest / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(archive.extractfile(item).read())
    m = dest / "Cargo.toml"
    original = m.read_text()
    d = tomllib.loads(original)
    require(d["package"]["name"] == name and d["package"]["version"] == version and d["package"]["license"] == "MIT" and (dest / "LICENSE").is_file(), "Invalid upstream identity")
    new, n = re.subn(r'(?m)(^\[dependencies\.quick-xml\]\s*\nversion\s*=\s*)"0\.39\.1"', r'\g<1>"=0.41.0"', original)
    if n == 0:
        new, n = re.subn(r'(?m)^(quick-xml\s*=\s*)"0\.39\.1"', r'\g<1>"=0.41.0"', original)
    require(n == 1 and tomllib.loads(new)["dependencies"]["quick-xml"] in ("=0.41.0", {"version": "=0.41.0"}), "Unexpected quick-xml manifest")
    m.write_text(new)
    print("PASS: verified original crate archive and MIT license", name, flush=True)

def verify_lock(old, new):
    require(set(old) - set(new) == {("quick-xml", "0.39.4")} and not (set(new) - set(old)), "Unexpected lock graph changes")
    for key, value in new.items():
        expected = dict(old[key])
        actual = dict(value)
        if key[0] in CRATES:
            expected.pop("source", None)
            expected.pop("checksum", None)
        if "dependencies" in expected:
            deps = ["quick-xml" if x in ("quick-xml 0.39.4", "quick-xml 0.41.0") else x for x in expected["dependencies"]]
            if key[0] == "radiobrowser-api-rust":
                deps.append("playlist-decoder")
            expected["dependencies"] = sorted(deps)
        if "dependencies" in actual:
            actual["dependencies"] = sorted(actual["dependencies"])
        require(expected == actual, f"Unrelated dependency change: {key}")
    print("PASS: only expected lock changes; quick-xml 0.41.0 exclusively", flush=True)

REGRESSION = r'''use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn phase03_playlists() {
    let url = "https://example.invalid/stream";
    let asx = format!(r#"<asx version="3.0"><entry><ref href="{url}"/></entry></asx>"#);
    let xspf = format!(r#"<playlist xmlns="http://xspf.org/ns/0/"><trackList><track><location>{url}</location></track></trackList></playlist>"#);
    for xml in [asx, xspf] {
        assert_eq!(playlist_decoder::decode(&xml).unwrap(), vec![url.to_owned()]);
    }
}

#[test]
fn phase03_favicon() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let server = thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(20);
        let mut count = 0;
        let gif = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x21\xf9\x04\x01\x00\x00\x00\x00\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b";
        while count < 3 && Instant::now() < end {
            let (mut socket, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                }
                Err(e) => panic!("accept: {e}"),
            };
            socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            socket.set_write_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut req = Vec::new();
            let mut buf = [0; 1024];
            while !req.ends_with(b"\r\n\r\n") && req.len() < 8192 {
                let n = socket.read(&mut buf).unwrap();
                if n == 0 { break; }
                req.extend_from_slice(&buf[..n]);
            }
            let (kind, body): (&str, &[u8]) = if req.starts_with(b"GET / HTTP/") {
                ("text/html", b"<html><link rel=\"icon\" href=\"/icon.gif\"/></html>")
            } else { ("image/gif", gif) };
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            socket.write_all(body).unwrap();
            count += 1;
        }
        count
    });
    let images = website_icon_extract::ImageLink::from_website(format!("http://{addr}/"), "TodRadio-test", 3);
    assert_eq!(server.join().unwrap(), 3);
    assert!(images.unwrap().iter().any(|i| i.url.path() == "/icon.gif" && i.width == 1 && i.height == 1));
}
'''

def main():
    require(run("git", "rev-parse", "HEAD", capture=True) == BASE, "Wrong candidate base")
    require(not run("git", "status", "--porcelain", "--untracked-files=all", capture=True), "Dirty candidate tree")
    require(run("rustc", "--version", capture=True).startswith("rustc 1.99.1 "), "Wrong Rust toolchain")
    old = lock()
    for name, (version, digest) in CRATES.items():
        require(old[(name, version)]["checksum"] == digest, "Base checksum mismatch")
    manifest = Path("Cargo.toml")
    original = manifest.read_text()
    require(not set(tomllib.loads(original)) & {"patch", "workspace", "dev-dependencies"}, "Unexpected manifest tables")
    run("cargo", "fetch", "--locked")
    for name, (version, digest) in CRATES.items():
        unpack(name, version, digest)
    manifest.write_text(original.rstrip() + '\n\n[dev-dependencies]\nplaylist-decoder = "=0.10.1"\n\n[patch.crates-io]\nplaylist-decoder = { path = "vendor/playlist-decoder" }\nwebsite-icon-extract = { path = "vendor/website-icon-extract" }\n')
    Path("tests").mkdir()
    Path("tests/phase03_xml.rs").write_text(REGRESSION)
    run("rustfmt", "--edition", "2024", "tests/phase03_xml.rs")
    doc = "# Phase 03 XML remediation\n\nRUSTSEC-2026-0194 and RUSTSEC-2026-0195. Verified original MIT crate archives with local quick-xml requirement =0.41.0; no advisory exemptions.\n\n"
    for name, (version, digest) in CRATES.items():
        doc += f"- {name} {version}: upstream archive SHA-256 {digest}.\n"
    doc += "\nRegression: ASX/XSPF playlists and favicon discovery over loopback. Chrono and humantime are separate maintenance reviews.\n"
    Path("docs/phase-03-security.md").write_text(doc)
    run("cargo", "update", "--offline", "-p", "playlist-decoder", "-p", "website-icon-extract")
    verify_lock(old, lock())
    run("cargo", "check", "--locked", "--all-targets")
    run("cargo", "test", "--locked")
    run("cargo", "audit")
    save_commit("01-security.patch", "Fix vulnerable XML dependencies and add regression tests")
    run("cargo", "fmt", "--all")
    run("cargo", "fmt", "--all", "--", "--check")
    run("cargo", "test", "--locked")
    save_commit("02-format.patch", "Normalize Rust formatting")
    run("cargo", "clippy", "--fix", "--locked", "--all-targets")
    run("cargo", "fmt", "--all")
    run("cargo", "fmt", "--all", "--", "--check")
    run("cargo", "clippy", "--locked", "--all-targets", "--", "-D", "warnings")
    run("cargo", "check", "--locked", "--all-targets")
    run("cargo", "test", "--locked")
    run("cargo", "audit")
    save_commit("03-quality.patch", "Resolve Rust quality diagnostics")
    (OUT / "status.txt").write_text("PASS: candidate security, format, strict Clippy, check, tests and audit. Integration matrix still required.\n")

if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        (OUT / "status.txt").write_text(f"FAIL: {error}\nUncommitted changes are not approved.\n")
        with (OUT / "unverified-diff.patch").open("wb") as f:
            subprocess.run(["git", "diff", "--binary", "HEAD"], stdout=f, check=False)
        raise
