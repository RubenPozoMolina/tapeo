# Build stage
FROM rust:latest AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy project files
COPY Cargo.toml Cargo.lock* ./
COPY src/ ./src/
COPY migrations/ ./migrations/
COPY static/ ./static/
COPY templates/ ./templates/

# Build the application
RUN cargo build --release

# Production stage
FROM debian:bookworm-slim AS production

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/* \
    && apt-get clean

# Create non-root user and group explicitly
RUN groupadd --gid 1000 tapeo \
    && useradd --uid 1000 --gid 1000 --create-home --shell /bin/bash tapeo

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/tapeo /usr/local/bin/tapeo

# Copy migrations and static files
COPY --from=builder /app/migrations /app/migrations
COPY --from=builder /app/static /app/static
COPY --from=builder /app/templates /app/templates

# Set ownership to non-root user
RUN chown -R tapeo:tapeo /app

USER tapeo

# Environment variables with defaults
ENV PORT=8080
ENV HOST=0.0.0.0
ENV STATIC_PATH=/app/static
ENV MIGRATIONS_PATH=/app/migrations
ENV RUST_LOG=info

# Expose port
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

# Run the application
CMD ["tapeo"]
