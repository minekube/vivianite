# The program as it is released, for Gate to start it
FROM debian:bookworm-slim
ARG ARCH SHA256
ADD --chmod=755 --checksum=sha256:${SHA256} https://github.com/minekube/vialite/releases/download/v0.3.15/vialite-linux-${ARCH} /vialite
RUN install -d -o 65532 -g 65532 /data
USER 65532
WORKDIR /data
ENTRYPOINT ["/vialite"]
