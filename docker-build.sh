#!/usr/bin/env bash
set -euo pipefail

# Build the local Docker image, passing Git and build-time metadata through build arguments.

DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=./common.sh
source "$DIR/common.sh"

DOCKER_IMAGE="axum-runtime"
PLATFORM=""
DEPLOY_TAG=""

# shellcheck disable=SC2034
USAGE="Usage: $0 [OPTIONS]

Build the axum-example Docker image.

OPTIONS: All options are optional
    -h | --help             Display these instructions.
    -p | --platform <SPEC>  Target platform passed to docker build (for example linux/arm64).
    -t | --tag <TAG>        Override the DEPLOY_TAG build argument.
    -v | --verbose          Display commands being executed.
"

# Parse CLI flags for the Docker build.
parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -h | --help)
                print_usage_and_exit
                ;;
            -p | --platform)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                PLATFORM="$2"
                shift
                ;;
            -t | --tag)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                DEPLOY_TAG="$2"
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
}

# Build the Docker image from the repository root with revision metadata.
build_image() {
    cd "$REPO_ROOT"
    require_docker

    local git_commit git_branch build_time deploy_tag
    git_commit=$(git rev-parse --short HEAD 2> /dev/null || echo "unknown")
    git_branch=$(git rev-parse --abbrev-ref HEAD 2> /dev/null || echo "unknown")
    build_time=$(date -u "+%Y-%m-%d_%H:%M:%S")
    deploy_tag="$DEPLOY_TAG"
    if [ -z "$deploy_tag" ]; then
        deploy_tag="$(date -u "+%Y-%m-%d")-${git_commit}"
    fi

    local build_args=(
        --pull
        --build-arg "BUILD_TIME=$build_time"
        --build-arg "DEPLOY_TAG=$deploy_tag"
        --build-arg "GIT_BRANCH=$git_branch"
        --build-arg "GIT_COMMIT=$git_commit"
        --tag "$DOCKER_IMAGE:latest"
        --target "$DOCKER_IMAGE"
        --file Dockerfile
    )

    if [ -n "$PLATFORM" ]; then
        build_args+=(--platform "$PLATFORM")
    fi

    print_magenta "Building Docker image $DOCKER_IMAGE:latest (DEPLOY_TAG=$deploy_tag, GIT_COMMIT=$git_commit)..."
    docker build "${build_args[@]}" .
}

parse_args "$@"
build_image
