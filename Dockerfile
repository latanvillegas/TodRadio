ARG RUST_IMAGE=rust:1.99.1-trixie@sha256:8a4e90c7946b74626488b1446f712c0fe0ed1a596cbd3d871684bc9c5433ae07
ARG RUNTIME_IMAGE=debian:trixie-20261123-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
FROM ${RUST_IMAGE} AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY . .
RUN cargo build --release --locked --bin radiobrowser-api-rust
FROM ${RUNTIME_IMAGE} AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends libssl3t64 ca-certificates curl && rm -rf /var/lib/apt/lists/* \
    && groupadd -g 10001 radiobrowser && useradd -u 10001 -g 10001 --no-create-home radiobrowser \
    && install -d -o 10001 -g 10001 /var/log/radiobrowser /var/backups/radiobrowser /var/lib/radiobrowser
COPY --from=builder /app/target/release/radiobrowser-api-rust /usr/bin/
COPY --from=builder /app/static/ /usr/lib/radiobrowser/static/
COPY --from=builder /app/etc/*.csv /etc/radiobrowser/
COPY deploy/container.toml /etc/radiobrowser/config.toml
COPY deploy/empty-updates.json deploy/empty-deletes.csv /etc/radiobrowser/
WORKDIR /var/lib/radiobrowser
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["/usr/bin/radiobrowser-api-rust"]
CMD ["-f", "/etc/radiobrowser/config.toml"]
