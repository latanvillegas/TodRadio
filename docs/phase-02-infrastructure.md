# Phase 02 — candidate infrastructure

Scope: development only, upstream Rust API 0.8.3 unchanged except removal of the insecure database default and full-config logging. The new infrastructure is not production-ready.

## Local development

Requires Linux with Docker Engine and Compose v2, Python 3 and Bash. Termux without a Linux Docker host is not a supported runtime. Generate distinct random credentials once:

```sh
python3 scripts/init-local-env.py
docker compose -p todradio-local up --build --wait
curl --fail http://127.0.0.1:8080/json/stats
```

Use `docker compose -p todradio-local down` to stop without deleting data. `.env` has mode 0600; keep generated hex passwords unmodified or URL-encode them. Docker administrators can inspect container environment variables; use a real external secret manager before production. Do not print `docker compose config` without `--quiet`.

MySQL candidate (different volume/project): `docker compose -p todradio-mysql -f docker-compose.yml -f docker-compose-mysql.yml up --build --wait`. Stop the MariaDB stack first or choose another loopback port with `TODRADIO_PORT`. Do not reuse an existing upstream `dbdata` directory. Schema and binary names remain `radio` / `radiobrowser-api-rust` to avoid premature branding and migration changes. For native setups use `init.sql` to create the DB, then a DBA must provision a separate user and grant required schema-level migration permissions, and set `DATABASE_URL` or the config `database` field explicitly. Migration role separation remains pending.

The old Docker Swarm/automatic Let's Encrypt setup is replaced by an optional local-only reverse proxy (`-f docker-compose-traefik.yml` with the base file). This is a deliberate safety restriction: no public exposure, Docker socket, or ACME requests. Public TLS, firewall, authentication, SSRF defenses and worker enablement belong to later phases. Old upstream deployment instructions below the README warning are historical; do not use them for TodRadio.

## Validation (only when authorized)

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo check --locked --all-targets
cargo test --locked
cargo install cargo-audit --version 0.23.0 --locked
cargo audit
bash scripts/integration-compose.sh mariadb
bash scripts/integration-compose.sh mysql
```

The integration scripts generate unique temporary project names and credentials, create a fresh DB, start migrations, test stats and station create/read, restart the API and verify persistence. They remove only the generated project's volumes on exit. The worker is disabled and the fixture uses a reserved invalid domain. No real stations are imported. The GitHub workflow is gated to dev and read-only permissions; its push trigger is inert while Actions is disabled. GitHub manual dispatch requires the workflow to exist on the default branch, so do not assume dispatch from dev will work while main contains the old file. After owner approval, a dev-only push can trigger validation. Do not enable Actions without reviewing inherited workflows on other branches.

## Pins and limitations

Rust 1.99.1 (upstream CI version), MariaDB 12.3.4, MySQL 8.4.13, Redis 8.8.6, Traefik 3.7.22, Debian trixie dated base, checkout commit de0fac2e4500dabe0009e67214ff5f5447ce83dd and Cargo.lock. Image references are pinned to OCI index digests. Both Linux platform manifests were fetched and checked against their SHA-256 digests and sizes. Apt packages are not snapshot-pinned; this is not bit-reproducible yet. No image signatures, image contents, runtime tests or vulnerability scans were verified by this check. Both engines may fail on historical migrations; do not enable ignore-migration-errors. Existing Rust formatting and Clippy violations may fail quality jobs: report and fix in dev separately. The GitLab pipeline is deliberately non-publishing and does not claim Docker integration coverage.

## OCI index and platform manifest evidence

Registry: `registry-1.docker.io`.

### `rust:1.99.1-trixie`

- Index: `sha256:8a4e90c7946b74626488b1446f712c0fe0ed1a596cbd3d871684bc9c5433ae07`
- linux/amd64: `sha256:3ddd9771c00ed2c214d75ba497ad28691ebeaf2279476068dd191cf39b4be033`
- linux/arm64: `sha256:38618e9e8971729f1b9f25bf93aaff2dc7b7ff22a6cde1930d96fb8226756029`

### `debian:trixie-20261123-slim`

- Index: `sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0`
- linux/amd64: `sha256:ab3b3c8c5159eebfca4376430132d53c4d425f869c765ecbe47177a030da575d`
- linux/arm64: `sha256:65d15c0ac2dd6639a130a05ffaf36b9d60697ef8d07125d79aecaaa9871bc97b`

### `mariadb:12.3.4`

- Index: `sha256:627879448e584e4483ca080e2278c504e222324a745185b4e313a4e9a5ae3bba`
- linux/amd64: `sha256:c4186ae3f2e420e9e378fdea6b641a17f353174bfc2f13317bb8c2adcc3164e5`
- linux/arm64: `sha256:67311ed6b0550c66cfa5c49ac9acb34c58e38fa97bec36f36b3218ccf6ea9774`

### `mysql:8.4.13`

- Index: `sha256:32e5836cf9530d670b55a27114f647c7d6bca27efacb87b47f83b41e7362c378`
- linux/amd64: `sha256:d749cff259216c79bc22f77d1f1cbbe8a4673cfa22d9ad810fa4119b03e183e1`
- linux/arm64: `sha256:2873e8d2292fdea6a376f8abb7b09ec40f9b9a89ceb670c5a876402f74b0e61a`

### `redis:8.8.6-trixie`

- Index: `sha256:21936f689294e38107b841665d8c454d15d369a769c3ffdd36df16e82ac6c413`
- linux/amd64: `sha256:5f036ea2a84a3849da8f5b04cebc39d5ce0c727fa8eddc8d61ff51047ff6a0c1`
- linux/arm64: `sha256:cc130192ce0fed9ce0db6d1fb8823080dad4ec2a938982fe88e589a3180c3186`

### `traefik:v3.7.22`

- Index: `sha256:bf60d74737622fa3afae634d6d438eb3504befd8c31ea0d89728455e66f57cc2`
- linux/amd64: `sha256:0d3c135ae1cf51db3be9b6245972f08fd49811886c44f35e393cf2b25937a6a6`
- linux/arm64: `sha256:7c13a2d3a410f9975d5034608139ec78f46e01a87998dc5259f6c11edab593db`
