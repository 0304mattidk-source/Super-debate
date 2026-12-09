# Multi-stage image: compile the Rust API once, then ship a small runtime image.
FROM rust:1-bookworm AS builder
WORKDIR /workspace
COPY . .
RUN cargo build --release -p super-debate-server

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /workspace/target/release/super-debate-server /app/super-debate-server
ENV PORT=10000 \
    RUST_LOG=info
EXPOSE 10000
CMD ["/app/super-debate-server"]
