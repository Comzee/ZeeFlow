# SPDX-License-Identifier: MIT
# The player as a container image: docker build -t zeeflow-player .
FROM ghcr.io/astral-sh/uv:0.14 AS uv

FROM python:3.13-slim-trixie AS build
COPY --from=uv /uv /usr/local/bin/uv
ENV UV_COMPILE_BYTECODE=1 UV_LINK_MODE=copy UV_NO_CACHE=1 UV_PYTHON_DOWNLOADS=never UV_PROJECT_ENVIRONMENT=/app/.venv
WORKDIR /app
# The packages first: this layer is kept until uv.lock changes.
COPY pyproject.toml uv.lock README.md ./
RUN uv sync --frozen --no-dev --extra postgres --no-install-project
COPY src ./src
RUN uv sync --frozen --no-dev --extra postgres --no-editable

FROM python:3.13-slim-trixie
# tini clears up after helper programs; ffmpeg turns what is not FLAC into FLAC.
RUN apt-get update && apt-get install -y --no-install-recommends tini ffmpeg && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/.venv /app/.venv
RUN install -d -o 1000 -g 1000 /data /cache
# Inside a container 0.0.0.0 is only the container's own network: what others reach is what you publish.
ENV PATH=/app/.venv/bin:$PATH PYTHONUNBUFFERED=1 \
    UI_BIND=0.0.0.0 STREAM_BIND=0.0.0.0 MUSIC_ROOT=/music DATA_DIR=/data STREAM_CACHE_DIR=/cache
USER 1000:1000
EXPOSE 8877 8878
ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["zeeflow-player"]
