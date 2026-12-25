# Stage 1: build the web dashboard
FROM node:22-slim AS ui
WORKDIR /app
COPY app/package.json app/package-lock.json ./
RUN npm ci
COPY app/ ./
RUN npm run build

# Stage 2: build the server with the dashboard embedded
FROM rust:1-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY --from=ui /app/dist ./app/dist
RUN cargo build --release --locked

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=builder /build/target/release/tagcache /build/target/release/bench_tcp /usr/local/bin/
# /data holds tagcache.conf; mount a volume there to keep credentials and settings
WORKDIR /data
ENV TAGCACHE_CONFIG=/data/tagcache.conf
USER nonroot:nonroot
# HTTP API + dashboard, TagCache TCP protocol, Redis-compatible protocol
EXPOSE 8888 1984 6379
ENTRYPOINT ["/usr/local/bin/tagcache"]
CMD ["server"]
