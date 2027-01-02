FROM docker.io/library/rust:1.100-slim-bookworm@sha256:47145dcd375f5f2a29b245a79009b5a341c6001cf42e9bff5f5e5ab9f4abf16a AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
COPY packages/core-rs ./packages/core-rs
COPY third_party ./third_party
RUN cargo build --release --locked -p ardios-sync-link --features daemon --bin ardios-sync-server
RUN mkdir -m 700 /empty

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
COPY --from=build /src/target/release/ardios-sync-server /usr/local/bin/ardios-sync-server
COPY --from=build --chown=65532:65532 /empty /data
ENV ARDIOS_SYNC_DATA=/data ARDIOS_SYNC_PORT=4717
VOLUME /data
EXPOSE 4717/udp
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/ardios-sync-server"]
CMD ["run"]
