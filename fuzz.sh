#!/usr/bin/env bash
set -euo pipefail

# Fuzz each cargo-fuzz target in `fuzz/` for a fixed time.
# Fuzzing needs the nightly toolchain and `cargo-fuzz`, and skips with a notice
# when either is missing unless `--require` is passed.

DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=./common.sh
source "$DIR/common.sh"

FUZZ_SECONDS_DEFAULT=30
FUZZ_SECONDS=${FUZZ_SECONDS:-$FUZZ_SECONDS_DEFAULT}
FUZZ_REQUIRED=${FUZZ_REQUIRED:-false}
SELECTED_TARGET=""

# shellcheck disable=SC2034
USAGE="Usage: $0 [OPTIONS]

Fuzz each cargo-fuzz target in fuzz/ for a fixed time.
Needs the nightly toolchain and cargo-fuzz, and skips fuzzing with a notice when either is missing.
The FUZZ_SECONDS and FUZZ_REQUIRED environment variables set the defaults of --fuzz-time and --require.

OPTIONS: All options are optional
    -h | --help
        Display these instructions.

    -r | --require
        Fail instead of skipping when nightly or cargo-fuzz is missing.

    -t | --fuzz-time <SECONDS>
        Seconds to fuzz each target. Defaults to $FUZZ_SECONDS_DEFAULT.

    -T | --target <NAME>
        Fuzz only the named target instead of every target in fuzz/.

    -v | --verbose
        Display commands being executed.
"

# Parse and validate CLI flags.
parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -h | --help)
                print_usage_and_exit
                ;;
            -r | --require)
                FUZZ_REQUIRED=true
                ;;
            -t | --fuzz-time)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                FUZZ_SECONDS="$2"
                shift
                ;;
            -T | --target)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                SELECTED_TARGET="$2"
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

    if ! [[ "$FUZZ_SECONDS" =~ ^[0-9]+$ ]] || ((10#$FUZZ_SECONDS <= 0)); then
        print_usage_and_exit "Fuzz time needs a positive whole number of seconds, got '$FUZZ_SECONDS'"
    fi
    FUZZ_SECONDS=$((10#$FUZZ_SECONDS))
}

# Return success when both the nightly Rust toolchain and `cargo-fuzz` are installed.
fuzzing_available() {
    rustup run nightly rustc --version > /dev/null 2>&1 && cargo +nightly fuzz --version > /dev/null 2>&1
}

# Discover and run the selected fuzz targets.
run_fuzz_targets() {
    if ! fuzzing_available; then
        if [ "$FUZZ_REQUIRED" = true ]; then
            print_error_and_exit "Fuzzing needs the nightly toolchain and cargo-fuzz: rustup toolchain install nightly && cargo install --locked cargo-fuzz"
        fi
        print_yellow "Skipping fuzzing: install the nightly toolchain and cargo-fuzz to run it"
        return 0
    fi

    cd "$DIR/fuzz"
    local available_targets=()
    local candidate
    while IFS= read -r candidate; do
        if [ -n "$candidate" ]; then
            available_targets+=("$candidate")
        fi
    done < <(cargo +nightly fuzz list)
    if [ "${#available_targets[@]}" -eq 0 ]; then
        print_error_and_exit "No fuzz targets found in $DIR/fuzz"
    fi

    local targets=()
    if [ -n "$SELECTED_TARGET" ]; then
        local matched=false
        for candidate in "${available_targets[@]}"; do
            if [ "$candidate" = "$SELECTED_TARGET" ]; then
                matched=true
                targets+=("$candidate")
                break
            fi
        done
        if [ "$matched" = false ]; then
            print_usage_and_exit "Unknown fuzz target '$SELECTED_TARGET'. Available targets: ${available_targets[*]}"
        fi
    else
        targets=("${available_targets[@]}")
    fi

    local target corpus
    for target in "${targets[@]}"; do
        print_magenta "Fuzzing $target for $FUZZ_SECONDS seconds"
        corpus="corpus/$target"
        mkdir -p "$corpus"
        if ! cargo +nightly fuzz run "$target" "$corpus" -- -max_total_time="$FUZZ_SECONDS"; then
            print_red "Fuzz target $target failed; crash inputs are in $DIR/fuzz/artifacts/$target"
            print_red "Reproduce with: cd fuzz && cargo +nightly fuzz run $target artifacts/$target/<file>"
            return 1
        fi
    done

    print_green "All fuzz targets completed cleanly"
}

parse_args "$@"
run_fuzz_targets
