# syntax=docker/dockerfile:1

FROM rust:1.88-slim AS builder
WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY cmd ./cmd
COPY crates ./crates

RUN cargo build --release --bin ethrex-scan

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/ethrex-scan /usr/local/bin/ethrex-scan

EXPOSE 3000
ENV ETHREX_SCAN_BIND=0.0.0.0:3000
ENV RUST_LOG=info

HEALTHCHECK --interval=15s --timeout=3s --start-period=5s \
  CMD curl -fsS http://127.0.0.1:3000/healthz || exit 1

ENTRYPOINT ["/usr/local/bin/ethrex-scan"]
