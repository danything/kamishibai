# syntax=docker/dockerfile:1
# design/ の道具のイメージ: Rust で組んだ 1 本 (design) + 静的な ffmpeg (声の大きさの loudnorm と、render の MP4)。
# ホストには何も入れない。run.sh が kamishibai:<版>-<中身の hash> の名前で作る (中身が変わったら作り直す)。
# 実行のイメージは distroless (cc: glibc と libgcc だけ。シェルは無い)。cargo の取ったものと target は cache の mount に置く
# run.sh が rust-toolchain.toml の版を渡す
ARG RUST
ARG FFMPEG=9.1
FROM mwader/static-ffmpeg:${FFMPEG} AS ffmpeg

FROM rust:${RUST}-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY src src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked && cp target/release/design /design

FROM gcr.io/distroless/cc-debian13
COPY --from=ffmpeg /ffmpeg /ffprobe /usr/local/bin/
COPY --from=build /design /usr/local/bin/design
# root のまま: run.sh がマウントする作品の out/・build/ に前の回の root のものがあり、uid を替えると上書きできない
# trivy:ignore:DS-0002
USER root
ENTRYPOINT ["/usr/local/bin/design"]
