#!/usr/bin/env python3
"""Create local, URL-safe secrets; never overwrite an existing environment file."""
import argparse
import os
from pathlib import Path
import secrets


def create(path: Path) -> None:
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as output:
        output.write("TODRADIO_DB_PASSWORD=" + secrets.token_hex(32) + "\n")
        output.write("TODRADIO_DB_ROOT_PASSWORD=" + secrets.token_hex(32) + "\n")
    print(f"Created {path} (0600); do not commit or share it.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=Path(".env"))
    args = parser.parse_args()
    try:
        create(args.output)
    except FileExistsError:
        parser.exit(1, "Refusing to overwrite existing secret file.\n")
