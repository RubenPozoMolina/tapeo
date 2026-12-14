# Build stage
FROM rust:1.89-bookworm AS builder

WORKDIR /build

# Copy manifest files first for better caching
COPY Cargo.toml Cargo.lock* ./

# Copy source code
COPY src/ ./src/
COPY migrations/ ./migrations/
COPY static/ ./static/

# Build release binary
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    wget \
    && rm -rf /var/lib/apt/lists/* \
    && addgroup --gid 1000 tapeo \
    && adduser --uid 1000 --gid 1000 --home /app --shell /bin/bash tapeo

WORKDIR /app

# Copy built binary
COPY --from=builder /build/target/release/tapeo /app/tapeo

# Copy static assets and migrations
COPY --from=builder /build/static /app/static
COPY --from=builder /build/migrations /app/migrations

# Set ownership
RUN chown -R tapeo:tapeo /app

# Switch to non-root user
USER tapeo

# Expose port
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD wget --no-verbose --spider http://127.0.0.1:8080/health || exit 1

# Start the application
CMD ["/app/tapeo"]
