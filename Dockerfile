FROM rust:slim-bookworm AS builder

WORKDIR /app
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential pkg-config \
    && rm -rf /var/lib/apt/lists/*

COPY . .
RUN cargo build --release -p super-debate-server

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libgcc-s1 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/super-debate-server /usr/local/bin/super-debate-server

ENV PORT=10000 \
    RUST_LOG=info
EXPOSE 10000
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/super-debate-server"]
