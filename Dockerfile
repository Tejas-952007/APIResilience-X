# Stage 1: Build React + TypeScript console
FROM node:20.18-bookworm-slim AS web-builder
WORKDIR /build/web
COPY web/package*.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

# Stage 2: Build Rust workspace binary
FROM rust:1.100-bookworm AS rust-builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release -p arx-cli

# Stage 3: Minimal unprivileged runtime
FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --shell /usr/sbin/nologin arx

WORKDIR /app
COPY --from=rust-builder /build/target/release/arx /app/arx
COPY --from=web-builder /build/web/dist /app/web/dist
COPY scripts/start_render.sh /app/start_render.sh

RUN chmod +x /app/start_render.sh && mkdir -p /app/data /app/audit && chown -R arx:arx /app
USER arx

ENV ARX_DB_PATH=/app/data/arx.db \
    ARX_AUDIT_DIR=/app/audit \
    PORT=8080

EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
  CMD curl -fsS "http://127.0.0.1:${PORT:-8080}/healthz" || exit 1

CMD ["/app/start_render.sh"]
