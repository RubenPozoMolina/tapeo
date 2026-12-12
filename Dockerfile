# Multi-stage Dockerfile for Tapeo
# Produces a minimal production image

# =============================================================================
# Build Stage
# =============================================================================
FROM rust:1.75-slim-bookworm AS builder

# Install build dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Create app user
RUN useradd -r -u 1000 -g 0 builduser

# Create app directory
WORKDIR /app

# Copy manifests first for caching
COPY Cargo.toml Cargo.lock* ./

# Create a dummy src to get build cache working
RUN mkdir -p src && echo "fn main() {}" > src/main.rs
RUN cargo build --release 2>/dev/null || true

# Now copy actual source
COPY . .

# Build the application
RUN cargo build --release --locked

# =============================================================================
# Production Stage
# =============================================================================
FROM debian:bookworm-slim AS production

# Install runtime dependencies only
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/* \
    && apt-get clean

# Create non-root user
RUN useradd -r -u 1000 -g 0 -s /usr/sbin/nologin tapeo

# Create directories
RUN mkdir -p /app/static /app/migrations && \
    chown -R tapeo:tapeo /app

# Copy binary from builder
COPY --from=builder --chown=tapeo:tapeo /app/target/release/tapeo /app/tapeo

# Copy static files and migrations
COPY --chown=tapeo:tapeo static/ /app/static/
COPY --chown=tapeo:tapeo migrations/ /app/migrations/

WORKDIR /app

# Switch to non-root user
USER tapeo

# Expose port
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

# Set environment defaults
ENV BIND_ADDRESS=0.0.0.0:8080 \
    RUST_LOG=info

# Run the application
CMD ["/app/tapeo"]

# =============================================================================
# Alternative: Production Stage with Distroless (even smaller)
# Uncomment to use instead of above production stage
# =============================================================================
# FROM gcr.io/distroless/cc-debian12 AS production-distless
# 
# COPY --from=builder --chown=0:0 /app/target/release/tapeo /tapeo
# COPY --chown=0:0 static/ /static/
# COPY --chown=0:0 migrations/ /migrations/
# 
# USER nonroot:nonroot
# EXPOSE 8080
# HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
#     CMD ["/tapeo", "--health-check"]
# ENV BIND_ADDRESS=0.0.0.0:8080
# CMD ["/tapeo"]
