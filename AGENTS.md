# TodRadio engineering policy

- DEV_FIRST: only implement on `dev`. `main` is protected; integration requires explicit owner approval and a reviewed PR. Do not rewrite history, delete inherited refs, or publish releases/images/packages without explicit authorization.
- Keep GitHub Actions disabled until owner approves the revised validation workflow. No production deployments or live data during validation.
- Preserve upstream AGPL-3.0 license, attribution and public source obligations. Base tag: `0.8.3` (`872ec131d34c9b713aa605b056bffd2dac703125`).
- Inspect repository instructions, manifests, lockfile, Git status, and diffs before editing. Preserve unrelated work and API behavior. Use `--locked`; never regenerate Cargo.lock or upgrade crates incidentally.
- Use explicit secrets, not default passwords. Never log connection URLs or print secret-bearing environment/config. Do not include `.env`, database files, or keys in commits, images, or logs.
- Keep DB/cache on private networks. Validate external URL processing against SSRF before exposing the API or enabling stream checks. Separate migrations from runtime privileges before production.
- Run Rustfmt, Clippy, Cargo checks/tests, RustSec, and isolated integration for MariaDB and MySQL on native AMD64 and ARM64. Report failures; do not silence checks or skip migrations to make tests pass.
- Old upstream integration scripts may drop tables. Never run them on non-disposable databases. Never share MySQL and MariaDB data volumes.
- Image tags and toolchain versions are intentionally fixed; record OCI manifest digests and package repository snapshots before claiming bit-reproducible images. No tag `latest` for validated infrastructure.
