# The release image, assembled from the static binaries the release workflow already built
# (docker/out/<arch>/openmuled and docker/out/ui), so no Rust compiles under QEMU.
# Same layout and settings as ../Dockerfile, which builds from source.
FROM --platform=$BUILDPLATFORM busybox AS dirs
RUN mkdir -p /out/config /out/data/temp /out/data/incoming

# Alpine for its ffmpeg: the web UI's player converts what browsers can't play.
FROM alpine:3
RUN apk add --no-cache ca-certificates ffmpeg tzdata
ARG TARGETARCH
ARG TARGETVARIANT
COPY --chmod=755 out/${TARGETARCH}${TARGETVARIANT}/openmuled /usr/bin/openmuled
COPY --from=dirs --chown=65532:65532 /out/ /
COPY out/ui /usr/share/openmule/ui
ENV OPENMULE_DATA_DIR=/config \
    OPENMULE_TEMP_DIR=/data/temp \
    OPENMULE_INCOMING_DIR=/data/incoming \
    OPENMULE_API_BIND=0.0.0.0:4680 \
    OPENMULE_WEB_DIR=/usr/share/openmule/ui
USER 65532:65532
VOLUME ["/config", "/data/temp", "/data/incoming"]
EXPOSE 4662/tcp 4672/udp 4680/tcp
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD ["/usr/bin/openmuled", "health"]
STOPSIGNAL SIGTERM
ENTRYPOINT ["/usr/bin/openmuled"]
