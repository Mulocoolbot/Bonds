FROM node:22-bookworm-slim AS frontend-builder

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci

COPY vite.config.ts tsconfig.json ./
COPY resources ./resources
COPY public ./public

RUN npm run build

FROM rust:slim-bookworm AS backend-builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential cmake pkg-config ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY database ./database
COPY resources/views ./resources/views

RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 bonds \
    && useradd --system --uid 10001 --gid bonds --home-dir /app --shell /usr/sbin/nologin bonds

WORKDIR /app

COPY --from=backend-builder /app/target/release/bonds /app/bonds
COPY --from=frontend-builder /app/public ./public
COPY --from=backend-builder /app/resources/views ./resources/views
COPY --from=backend-builder /app/database/migrations ./database/migrations

RUN mkdir -p /app/storage/logs /app/storage/framework/sessions \
    && chown -R bonds:bonds /app

ENV APP_ENV=production \
    APP_DEBUG=false \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000

EXPOSE 8000

USER bonds

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8000/health || exit 1

ENTRYPOINT ["/app/bonds"]
CMD ["serve"]
