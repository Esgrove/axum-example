# syntax=docker/dockerfile:1

# Pin builder toolchain to match Cargo.toml `rust-version`.
FROM rust:1.99-bookworm AS builder
ARG BUILD_TIME=""
ARG DEPLOY_TAG="docker"
ARG GIT_BRANCH=""
ARG GIT_COMMIT=""

WORKDIR /api

COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY docs/openapi ./docs/openapi

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/api/target \
    BUILD_TIME="${BUILD_TIME}" \
    DEPLOY_TAG="${DEPLOY_TAG}" \
    GIT_BRANCH="${GIT_BRANCH}" \
    GIT_COMMIT="${GIT_COMMIT}" \
    cargo build --locked --release && \
    cp /api/target/release/axum-example /usr/local/bin/axum-example

FROM ubuntu:24.04 AS axum-runtime
RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates curl && \
    rm -rf /var/lib/apt/lists/*

COPY --from=builder /usr/local/bin/axum-example /usr/local/bin/axum-example

ENV RUST_BACKTRACE=1
EXPOSE 8080

CMD ["axum-example", "--host", "0.0.0.0", "--port", "8080"]

HEALTHCHECK --interval=1m --timeout=3s \
    CMD curl -fs http://127.0.0.1:8080/health || exit 1
