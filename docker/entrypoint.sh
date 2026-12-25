#!/bin/sh
set -eu

export SERVER_PORT="${PORT:-${SERVER_PORT:-8000}}"
export SERVER_HOST="0.0.0.0"

if [ "$#" -eq 0 ]; then
    set -- serve
fi

if [ "$1" != "serve" ]; then
    exec /app/bonds "$@"
fi

if [ "${RUN_MIGRATIONS:-true}" = "true" ]; then
    /app/bonds migrate --force
fi

if [ "${RUN_EMBEDDED_WORKER:-false}" = "true" ]; then
    WORKER_PID=""
    SERVER_PID=""

    shutdown() {
        if [ -n "$SERVER_PID" ]; then
            kill -TERM "$SERVER_PID" 2>/dev/null || true
        fi
        if [ -n "$WORKER_PID" ]; then
            kill -TERM "$WORKER_PID" 2>/dev/null || true
        fi
        if [ -n "$SERVER_PID" ]; then
            wait "$SERVER_PID" 2>/dev/null || true
        fi
        if [ -n "$WORKER_PID" ]; then
            wait "$WORKER_PID" 2>/dev/null || true
        fi
        exit 0
    }

    trap shutdown TERM INT

    /app/bonds queue:work &
    WORKER_PID=$!

    /app/bonds "$@" &
    SERVER_PID=$!

    wait "$SERVER_PID"
    STATUS=$?
    kill -TERM "$WORKER_PID" 2>/dev/null || true
    wait "$WORKER_PID" 2>/dev/null || true
    exit "$STATUS"
fi

exec /app/bonds "$@"
