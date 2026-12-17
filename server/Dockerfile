FROM rust:1.82-bookworm AS builder
WORKDIR /build
COPY Cargo.toml ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl     && rm -rf /var/lib/apt/lists/*     && useradd --system --uid 10001 --create-home app     && mkdir -p /app/data     && chown -R app:app /app
WORKDIR /app
COPY --from=builder /build/target/release/safetube-server /usr/local/bin/safetube-server
USER app
ENV BIND_ADDR=0.0.0.0:5055
ENV DATABASE_URL=sqlite:/app/data/safetube.db
EXPOSE 5055
CMD ["safetube-server"]
