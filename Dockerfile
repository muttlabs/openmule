# openmuled: headless openmule with the web UI. See docs/adr/0008-container-deployment.md.
#
#   docker build -t openmule .
#   docker run -d -p 4662:4662 -p 4672:4672/udp -p 4680:4680 \
#     -v openmule-config:/config -v ./downloads:/data/incoming openmule
#
# Multi-arch: docker buildx build --platform linux/amd64,linux/arm64 -t openmule .

FROM --platform=$BUILDPLATFORM node:22-alpine AS ui
WORKDIR /ui
COPY ui/package.json ui/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY ui/ ./
RUN npm run build

# shortcut: builds natively per target platform (QEMU when cross-building); switch to
# cargo-zigbuild on $BUILDPLATFORM if multi-arch builds get too slow.
FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock rustfmt.toml ./
COPY crates ./crates
# Only the manifest and sources of the desktop member: cargo loads every member.
COPY apps/desktop/Cargo.toml apps/desktop/build.rs ./apps/desktop/
COPY apps/desktop/src ./apps/desktop/src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p openmule-daemon \
 && cp target/release/openmuled /openmuled \
 && mkdir -p /out/config /out/data/temp /out/data/incoming

# Alpine for its ffmpeg: the web UI's player converts what browsers can't play.
# tzdata so that TZ sets the hours of the speed schedule.
FROM alpine:3
RUN apk add --no-cache ca-certificates ffmpeg tzdata
COPY --from=build /openmuled /usr/bin/openmuled
# Volume mount points owned by the image's non-root user (65532), so named volumes are writable.
COPY --from=build --chown=65532:65532 /out/ /
COPY --from=ui /ui/dist /usr/share/openmule/ui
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
