# shellcheck shell=bash
set -euo pipefail

# Shared shell helpers sourced by local build, run, test, fuzz, and mutation scripts.

REPO_ROOT=$(git rev-parse --show-toplevel 2> /dev/null || (cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd) )
export REPO_ROOT

case "$(uname -s)" in
    "Darwin")
        export BASH_PLATFORM="mac"
        ;;
    "MINGW"*)
        export BASH_PLATFORM="windows"
        ;;
    *)
        export BASH_PLATFORM="linux"
        ;;
esac

# Print a message in bold.
print_bold() {
    printf "\e[1;49;37m%s\e[0m\n" "$1"
}

# Format text with green color without a trailing newline.
green() {
    printf "\e[1;49;32m%s\e[0m" "$1"
}

# Print a message with green color.
print_green() {
    printf "\e[1;49;32m%s\e[0m\n" "$1"
}

# Print a message with cyan color.
print_cyan() {
    printf "\e[1;49;36m%s\e[0m\n" "$1"
}

# Print a message with magenta color.
print_magenta() {
    printf "\e[1;49;35m%s\e[0m\n" "$1"
}

# Format text with red color without a trailing newline.
red() {
    printf "\e[1;49;31m%s\e[0m" "$1"
}

# Print a message with red color.
print_red() {
    printf "\e[1;49;31m%s\e[0m\n" "$1"
}

# Print a message with yellow color.
print_yellow() {
    printf "\e[1;49;33m%s\e[0m\n" "$1"
}

# Print an error to stderr and exit with the optional status code (default 1).
print_error_and_exit() {
    print_red "ERROR: $1" >&2
    exit "${2:-1}"
}

# Print script usage text and exit, with an optional error message and exit code.
# shellcheck disable=SC2120 # The message and exit code arguments are optional.
print_usage_and_exit() {
    local code=0
    if [ $# -ge 1 ] && [ -n "$1" ]; then
        print_red "ERROR: $1" >&2
        code="${2:-1}"
    fi
    if [ -z "${USAGE:-}" ]; then
        print_red "No usage text provided in variable USAGE" >&2
        exit 1
    fi
    echo "$USAGE"
    exit "$code"
}

# Ensure the Docker daemon is reachable without attempting to launch desktop apps.
require_docker() {
    if ! command -v docker > /dev/null 2>&1; then
        print_error_and_exit "Docker CLI is not installed or not on PATH"
    fi
    if ! docker info > /dev/null 2>&1; then
        print_error_and_exit "Docker daemon is not running. Start Docker first and retry."
    fi
}

# Run a command unless DRY_RUN or DRYRUN is set to true.
run_command() {
    if [ "${DRY_RUN:-false}" = true ] || [ "${DRYRUN:-false}" = true ]; then
        echo "DRYRUN: $*"
    else
        echo "Running: $*"
        "$@"
    fi
}
