# TempMail Combined Dockerfile
# Builds both SMTP and HTTP servers

# Build stage
FROM rust:1.86-slim AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    build-essential \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy ALL workspace members
COPY Cargo.toml Cargo.lock ./
COPY database/ ./database/
COPY http/ ./http/
COPY smtp/ ./smtp/

# Build binaries (from workspace root to properly resolve all dependencies)
RUN cargo build --release --workspace

# Runtime stage
FROM debian:bookworm-slim

WORKDIR /app

# Install runtime dependencies (OpenSSL for rustls, ca-certificates for TLS)
RUN apt-get update && apt-get install -y \
    ca-certificates \
    openssl \
    curl \
    netcat-openbsd \
    tini \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -m -u 1000 appuser

# Copy binaries from builder
COPY --from=builder /app/target/release/smtp /app/smtp
COPY --from=builder /app/target/release/http /app/http
COPY scripts/run-services.sh /usr/local/bin/run-services

# Change ownership
RUN chmod 755 /usr/local/bin/run-services && chown -R appuser:appuser /app

USER appuser

# Expose ports
EXPOSE 25 3000

HEALTHCHECK --interval=10s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:3000/readyz && nc -z 127.0.0.1 25 || exit 1

ENTRYPOINT ["/usr/bin/tini", "-g", "--"]
CMD ["/usr/local/bin/run-services"]
