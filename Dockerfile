FROM node:22-bookworm AS web
WORKDIR /src
COPY web/package*.json web/
RUN npm --prefix web ci
COPY web web
RUN npm --prefix web run build

FROM rust:1.95-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY apps apps
COPY crates crates
COPY xtask xtask
COPY --from=web /src/web/dist web/dist
RUN cargo build --release -p daemon

FROM debian:bookworm-slim AS runtime
RUN useradd --system --create-home --uid 7319 miracle-dashboard
COPY --from=builder /src/target/release/daemon /usr/local/bin/miracle-dashboard
USER miracle-dashboard
EXPOSE 7319
ENTRYPOINT ["/usr/local/bin/miracle-dashboard"]
CMD ["--bind", "0.0.0.0:7319"]
