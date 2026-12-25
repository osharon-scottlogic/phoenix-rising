# Headless Phoenix Rising server. Build from the repository root:
#   docker build -f crates/server/Dockerfile -t phoenix-server .
FROM rust:1-slim AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p phoenix-server

FROM debian:stable-slim
COPY --from=build /src/target/release/phoenix-server /usr/local/bin/phoenix-server
EXPOSE 9001
ENV PHOENIX_BIND=0.0.0.0:9001
USER nobody
ENTRYPOINT ["phoenix-server"]
