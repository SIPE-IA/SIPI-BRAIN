# SIPI Brain: web UI, Rust server and local semantic search. Build from the repository root.
FROM node:24-trixie-slim AS ui
WORKDIR /ui
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

FROM rust:1.98-slim-trixie AS server
WORKDIR /src/backend
COPY backend/ ./
RUN cargo build --release --locked --bin sipibrain

FROM python:3.13-slim-trixie
COPY scripts/semantic-inference/ /src/scripts/semantic-inference/
RUN pip install --no-cache-dir -r /src/scripts/semantic-inference/requirements.txt \
 && python /src/scripts/semantic-inference/download_model.py /opt/model
# The server finds the worker relative to its build directory, so that path must exist.
RUN mkdir -p /src/backend
COPY --from=server /src/backend/target/release/sipibrain /usr/local/bin/sipibrain
COPY --from=ui /ui/dist /app/dist
ENV SIPIBRAIN_PYTHON=/usr/local/bin/python \
    SIPIBRAIN_SEMANTIC_MODEL_DIR=/opt/model
USER nobody
CMD ["sipibrain", "serve", "--bind", "127.0.0.1:8080", "--static-dir", "/app/dist"]
