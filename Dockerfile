# syntax=docker/dockerfile:1

# ---------- build stage ----------
FROM rust:1-slim-bookworm AS build

WORKDIR /app

# Cache dependencies first: copy manifests and build with stub sources.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && echo "pub fn main() {}" > src/main.rs \
    && echo "" > src/lib.rs \
    && cargo build --release 2>/dev/null || true

# Copy the real sources and build the application.
COPY src ./src
RUN touch src/main.rs src/lib.rs && cargo build --release

# ---------- runtime stage ----------
FROM debian:bookworm-slim

# Explicit non-root group and user for the application.
RUN groupadd --gid 1001 tapeo \
    && useradd --uid 1001 --gid tapeo --shell /usr/sbin/nologin --create-home tapeo \
    && apt-get update \
    && apt-get install --no-install-recommends -y ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=build /app/target/release/tapeo /usr/local/bin/tapeo
COPY static ./static
COPY templates ./templates
COPY migrations ./migrations

# Container health check: probe the /health endpoint of the local server.
RUN printf '#!/bin/sh\ncurl -fsS "http://127.0.0.1:${PORT:-8080}/health" > /dev/null\n' \
    > /usr/local/bin/tapeo-healthcheck \
    && chmod +x /usr/local/bin/tapeo-healthcheck

ENV STATIC_PATH=/app/static \
    MIGRATIONS_PATH=/app/migrations \
    TEMPLATES_PATH=/app/templates \
    LISTEN_ADDR=0.0.0.0:8080 \
    RUST_LOG=info

USER tapeo

EXPOSE 8080

HEALTHCHECK --interval=10s --timeout=5s --start-period=20s --retries=5 \
    CMD ["/usr/local/bin/tapeo-healthcheck"]

ENTRYPOINT ["/usr/local/bin/tapeo"]