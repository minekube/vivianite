# syntax=docker/dockerfile:1

# Alpine makes the static program, the one that Gate downloads and that the benchmarks measure. rustup is in the image, and
# installs the Rust of rust-toolchain.toml if this is another one
FROM rust:1.100-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
RUN apk add --no-cache build-base
WORKDIR /build
COPY . .
# How many processors to use, all of them by default
ARG CARGO_BUILD_JOBS
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/build/target \
    if [ -z "$CARGO_BUILD_JOBS" ]; then unset CARGO_BUILD_JOBS; fi \
    && cargo build --release --locked --package vivianite-proxy \
    && install -D --strip -t /image/usr/local/bin target/release/vivianite \
    # Who passes the program on has to pass them on as well
    && install -d /image/usr/share/doc/vivianite \
    && tools/licenses.sh > /image/usr/share/doc/vivianite/licenses.txt

# Has the certificates for telemetry and nothing else, not even a shell. Runs as the user 65532
FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab
COPY --from=build /image /
EXPOSE 25566/tcp
ENTRYPOINT ["vivianite"]
