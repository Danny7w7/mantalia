# syntax=docker/dockerfile:1

# 1. Compilar el panel de operación (React + TypeScript + Vite)
FROM node:24-alpine AS frontend
WORKDIR /app/frontend

COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci

COPY frontend/ ./
RUN npm run build

# 2. Compilar el servidor en Rust (Askama y migraciones quedan dentro del binario)
FROM rust:1-slim-bookworm AS backend
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY crates/core/Cargo.toml crates/core/Cargo.toml
COPY crates/server/Cargo.toml crates/server/Cargo.toml

# Precompilar dependencias para aprovechar la caché de capas de Docker
RUN mkdir -p crates/core/src crates/server/src \
    && echo "" > crates/core/src/lib.rs \
    && echo "fn main() {}" > crates/server/src/main.rs \
    && cargo build --release --bin mantalia \
    && rm -rf crates/core/src crates/server/src \
       target/release/mantalia* \
       target/release/deps/libmantalia* target/release/deps/mantalia* \
       target/release/.fingerprint/mantalia*

COPY migrations ./migrations
COPY crates ./crates

RUN touch crates/core/src/lib.rs crates/server/src/main.rs \
    && cargo build --release --bin mantalia

# 3. Imagen final liviana sin herramientas de compilación
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 1000 --home-dir /app --shell /usr/sbin/nologin mantalia

WORKDIR /app

COPY --from=backend /app/target/release/mantalia /app/mantalia
COPY --from=backend /app/crates/server/static /app/static
COPY --from=frontend /app/frontend/dist /app/panel

RUN mkdir -p /app/uploads && chown -R mantalia:mantalia /app

ENV BIND_ADDR=0.0.0.0:3000 \
    STATIC_DIR=/app/static \
    PANEL_DIR=/app/panel \
    UPLOAD_DIR=/app/uploads \
    RUST_LOG=mantalia=info,tower_http=info

USER mantalia
EXPOSE 3000

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:3000/login > /dev/null || exit 1

CMD ["/app/mantalia"]
