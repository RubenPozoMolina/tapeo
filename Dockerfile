# Multi-stage Dockerfile for Tapeo
# Stage 1: Build application
FROM rust:1.85-slim AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    cmake \
    make \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy Cargo.toml and Cargo.lock first for dependency caching
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src
RUN echo 'fn main() {}' > src/main.rs



# Copy all source code
COPY . .

# Build the application (using locked dependency versions from Cargo.lock)
RUN cargo build --release --locked

# Stage 2: Runtime image
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user and group
RUN groupadd --gid 1000 appgroup && \
    useradd --uid 1000 --gid 1000 --create-home --shell /bin/bash appuser

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/tapeo /app/tapeo

# Copy migrations
COPY --from=builder /app/migrations /app/migrations

# Set ownership
RUN chown -R appuser:appgroup /app

# Switch to non-root user
USER appuser

# Expose port
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

# Environment variables (override at runtime)
ENV LISTEN_ADDR=0.0.0.0:8080
ENV LOG_LEVEL=info
ENV NODE_ENV=production

# Run the application
CMD ["/app/tapeo"]
