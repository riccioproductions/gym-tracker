FROM node:22-bookworm-slim AS frontend
WORKDIR /frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

FROM rust:1-slim-bookworm AS backend
WORKDIR /app
COPY backend/Cargo.toml backend/Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && cargo build --release && rm -rf src
COPY backend/migrations ./migrations
COPY backend/src ./src
RUN touch src/main.rs && cargo build --release
RUN cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" /app/RUST-COPYRIGHT.html

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=backend /app/target/release/gymtracker ./gymtracker
COPY --from=frontend /frontend/dist ./static
COPY --from=backend /app/RUST-COPYRIGHT.html ./
COPY LICENSE THIRD-PARTY-LICENSES.txt ./
COPY LICENSE THIRD-PARTY-LICENSES.txt ./static/
EXPOSE 8080
ENTRYPOINT ["./gymtracker"]
