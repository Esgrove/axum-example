#!/usr/bin/env bash
set -euo pipefail

# Build and run the axum-example container locally on loopback and smoke-test its routes.

DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=./common.sh
source "$DIR/common.sh"

DOCKER_IMAGE="axum-runtime"
DOCKER_CONTAINER="axum-example"
FORCE=false
HOST_PORT=8080

# shellcheck disable=SC2034
USAGE="Usage: $0 [OPTIONS]

Run axum-example in Docker bound to host loopback (127.0.0.1).

OPTIONS: All options are optional
    -h | --help             Display these instructions.
    -f | --force            Rebuild and replace an existing container.
    -p | --port <NUMBER>    Host loopback port to publish. Default is 8080.
    -v | --verbose          Display commands being executed.
"

# Parse and validate CLI flags.
parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -h | --help)
                print_usage_and_exit
                ;;
            -f | --force)
                FORCE=true
                ;;
            -p | --port)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                HOST_PORT="$2"
                shift
                ;;
            -v | --verbose)
                set -x
                ;;
            *)
                print_usage_and_exit "Unknown option: $1"
                ;;
        esac
        shift
    done

    if ! [[ "$HOST_PORT" =~ ^[0-9]+$ ]] || ((10#$HOST_PORT <= 0 || 10#$HOST_PORT > 65535)); then
        print_usage_and_exit "Port must be an integer between 1 and 65535, got '$HOST_PORT'"
    fi
    HOST_PORT=$((10#$HOST_PORT))
}

# Start the container published on host loopback and wait for /health to return 200.
start_container() {
    print_magenta "Running API on http://127.0.0.1:$HOST_PORT..."
    docker run --detach \
        --name "$DOCKER_CONTAINER" \
        --publish "127.0.0.1:${HOST_PORT}:8080" \
        "$DOCKER_IMAGE:latest"

    echo "Waiting for container to start..."
    local timeout=15
    while ! curl -fs "http://127.0.0.1:${HOST_PORT}/health" > /dev/null 2>&1; do
        sleep 1
        timeout=$((timeout - 1))
        if [ "$timeout" -le 0 ]; then
            docker logs "$DOCKER_CONTAINER" >&2 || true
            print_error_and_exit "Container failed to become healthy"
        fi
    done
    print_green "API is running on http://127.0.0.1:$HOST_PORT"
}

# Ensure the container is running (rebuilding when absent or forced) and smoke-test it.
run_container() {
    cd "$REPO_ROOT"
    require_docker

    if [ -z "$(docker ps --quiet --filter "name=^/${DOCKER_CONTAINER}$")" ]; then
        "$DIR/docker-build.sh"
        if [ -n "$(docker ps --all --quiet --filter "name=^/${DOCKER_CONTAINER}$")" ]; then
            print_yellow "Deleting stopped container $DOCKER_CONTAINER"
            docker rm -f "$DOCKER_CONTAINER" > /dev/null
        fi
        start_container
    elif [ "$FORCE" = true ]; then
        print_yellow "Replacing running container $DOCKER_CONTAINER"
        docker rm -f "$DOCKER_CONTAINER" > /dev/null
        "$DIR/docker-build.sh"
        start_container
    else
        echo "Docker container $DOCKER_CONTAINER is already running, skipping build..."
    fi

    "$DIR/test-routes.sh" --url "http://127.0.0.1" --port "$HOST_PORT"
}

parse_args "$@"
run_container
