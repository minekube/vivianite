# syntax=docker/dockerfile:1

# The image only has to be Debian 12 with rustup, which installs the Rust of rust-toolchain.toml if this is another one
FROM rust:1.100-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS build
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

# Has glibc, but no shell. Runs as the user 65532
FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
COPY --from=build /image /
EXPOSE 25566/tcp
ENTRYPOINT ["vivianite"]
