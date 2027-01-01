# ViaProxy as it is released, on a usual JVM
FROM eclipse-temurin:25-jre@sha256:daac5882d913911e9e6a8636545b89fa774963a97a2f18f57825d288246ff15a
ADD --chmod=644 --checksum=sha256:d2e5a69bea90e3b5d9e1c8be182070f9af22b008d1ba2ddae998bd3961be660c \
  https://github.com/ViaVersion/ViaProxy/releases/download/v3.5.1/ViaProxy-3.5.1.jar /viaproxy.jar
RUN install -d -o 65532 -g 65532 /data
USER 65532
WORKDIR /data
ENTRYPOINT ["java"]
