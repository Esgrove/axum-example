#!/usr/bin/env bash
set -euo pipefail

# Build the local Docker image, passing Git and build-time metadata through build arguments.

DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=./common.sh
source "$DIR/common.sh"

# shellcheck disable=SC2034
USAGE="Usage: $0 [OPTIONS]

Build the axum-example Docker image.

OPTIONS: All options are optional
    -h | --help             Display these instructions.
    -p | --platform <SPEC>  Target platform passed to docker build (for example linux/arm64).
    -t | --tag <TAG>        Override the DEPLOY_TAG build argument.
    -v | --verbose          Display commands being executed.
"

PLATFORM=""
DEPLOY_TAG=""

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

cd "$REPO_ROOT"
require_docker

DOCKER_IMAGE="axum-runtime"
GIT_COMMIT=$(git rev-parse --short HEAD 2> /dev/null || echo "unknown")
GIT_BRANCH=$(git rev-parse --abbrev-ref HEAD 2> /dev/null || echo "unknown")
BUILD_TIME=$(date -u "+%Y-%m-%d_%H:%M:%S")
if [ -z "$DEPLOY_TAG" ]; then
    DEPLOY_TAG="$(date -u "+%Y-%m-%d")-${GIT_COMMIT}"
fi

build_args=(
    --pull
    --build-arg "BUILD_TIME=$BUILD_TIME"
    --build-arg "DEPLOY_TAG=$DEPLOY_TAG"
    --build-arg "GIT_BRANCH=$GIT_BRANCH"
    --build-arg "GIT_COMMIT=$GIT_COMMIT"
    --tag "$DOCKER_IMAGE:latest"
    --target "$DOCKER_IMAGE"
    --file Dockerfile
)

if [ -n "$PLATFORM" ]; then
    build_args+=(--platform "$PLATFORM")
fi

print_magenta "Building Docker image $DOCKER_IMAGE:latest (DEPLOY_TAG=$DEPLOY_TAG, GIT_COMMIT=$GIT_COMMIT)..."
docker build "${build_args[@]}" .
