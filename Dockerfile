FROM rust:1-slim-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
RUN cargo build --locked --release --no-default-features --features web --bin eh-study-web

FROM oven/bun:1-slim
WORKDIR /app
COPY --from=build /app/target/release/eh-study-web /app/eh-study-web
COPY web/ web/
# The bind mount, not the host's native storage preferences, selects the library.
RUN printf '%s\n' '{"data_dir":"/app/data","use_native_storage":false}' > eh-study.json
ENV EH_STUDY_WEB_BRIDGE=/app/eh-study-web EH_STUDY_CONFIG=/app/eh-study.json
CMD ["bun", "web/server.js"]
