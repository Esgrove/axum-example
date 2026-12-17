#!/usr/bin/env bash
set -euo pipefail

# Fuzz each cargo-fuzz target in `fuzz/` for a fixed time,
# wiring per-target dictionaries and seed corpora automatically.
# Fuzzing needs the nightly toolchain and `cargo-fuzz`, and skips with a notice
# when either is missing unless `--require` is passed.

DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=./common.sh
source "$DIR/common.sh"

FUZZ_SECONDS_DEFAULT=30
FUZZ_JOBS_DEFAULT=4
FUZZ_SECONDS=${FUZZ_SECONDS:-$FUZZ_SECONDS_DEFAULT}
FUZZ_JOBS=${FUZZ_JOBS:-$FUZZ_JOBS_DEFAULT}
FUZZ_MINIMIZE=${FUZZ_MINIMIZE:-false}
FUZZ_REQUIRED=${FUZZ_REQUIRED:-false}
SELECTED_TARGET=""

# shellcheck disable=SC2034
USAGE="Usage: $0 [OPTIONS]

Fuzz each cargo-fuzz target in fuzz/ for a fixed time.
Needs the nightly toolchain and cargo-fuzz, and skips fuzzing with a notice when either is missing.
The FUZZ_SECONDS, FUZZ_JOBS, FUZZ_MINIMIZE, and FUZZ_REQUIRED environment variables set the defaults
of --fuzz-time, --jobs, --minimize, and --require.

OPTIONS: All options are optional
    -h | --help
        Display these instructions.

    -r | --require
        Fail instead of skipping when nightly or cargo-fuzz is missing.

    -t | --fuzz-time <SECONDS>
        Seconds to fuzz each target. Defaults to $FUZZ_SECONDS_DEFAULT.

    -j | --jobs <N>
        Number of concurrent libFuzzer worker jobs per target. Defaults to $FUZZ_JOBS_DEFAULT.

    -m | --minimize
        Minimize each passing target's corpus with cargo-fuzz cmin after fuzzing.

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
            -j | --jobs)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                FUZZ_JOBS="$2"
                shift
                ;;
            -m | --minimize)
                FUZZ_MINIMIZE=true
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

    if ! [[ "$FUZZ_JOBS" =~ ^[0-9]+$ ]] || ((10#$FUZZ_JOBS <= 0)); then
        print_usage_and_exit "Jobs needs a positive whole number, got '$FUZZ_JOBS'"
    fi
    FUZZ_JOBS=$((10#$FUZZ_JOBS))

    if [ "$FUZZ_MINIMIZE" != true ] && [ "$FUZZ_MINIMIZE" != false ]; then
        print_usage_and_exit "FUZZ_MINIMIZE must be 'true' or 'false', got '$FUZZ_MINIMIZE'"
    fi
}

# Return success when both the nightly Rust toolchain and `cargo-fuzz` are installed.
fuzzing_available() {
    rustup run nightly rustc --version > /dev/null 2>&1 && cargo +nightly fuzz --version > /dev/null 2>&1
}

# Remove libFuzzer multi-worker log files created in the fuzz workspace directory.
cleanup_worker_logs() {
    local log_file
    for log_file in "$DIR"/fuzz/fuzz-*.log; do
        if [ -f "$log_file" ]; then
            rm -f "$log_file"
        fi
    done
}

# Print crash diagnostics captured in libFuzzer multi-worker log files after a target failure.
report_worker_logs() {
    local log_file found_crash=false
    for log_file in "$DIR"/fuzz/fuzz-*.log; do
        if [ ! -f "$log_file" ]; then
            continue
        fi
        if grep -E -q 'ERROR:|SUMMARY:|Test unit written to|panicked at' "$log_file"; then
            found_crash=true
            print_red "--- Crash excerpt from $(basename "$log_file") ---"
            grep -E -C 5 'ERROR:|SUMMARY:|Test unit written to|panicked at' "$log_file" | tail -n 60 >&2 || true
        fi
    done

    if [ "$found_crash" = false ]; then
        for log_file in "$DIR"/fuzz/fuzz-*.log; do
            if [ -s "$log_file" ]; then
                print_red "--- Tail of $(basename "$log_file") ---"
                tail -n 30 "$log_file" >&2 || true
            fi
        done
    fi
}

# Print the seed fixture directories appropriate for the given fuzz target.
seed_directories_for_target() {
    local target="$1"
    if [ -d "$DIR/fuzz/seeds/$target" ]; then
        printf '%s\n' "$DIR/fuzz/seeds/$target"
    fi
}

# Minimize a non-empty target corpus in place with `cargo-fuzz cmin`.
minimize_target_corpus() {
    local target="$1"
    local corpus="$2"
    if [ -z "$(find "$corpus" -maxdepth 1 -type f -print -quit)" ]; then
        return 0
    fi
    print_cyan "Minimizing corpus for $target"
    cargo +nightly fuzz cmin "$target" "$corpus"
}

# Discover and run every selected fuzz target, reporting all failures at the end.
run_fuzz_targets() {
    if ! fuzzing_available; then
        if [ "$FUZZ_REQUIRED" = true ]; then
            print_error_and_exit "Fuzzing needs the nightly toolchain and cargo-fuzz: rustup toolchain install nightly && cargo install --locked cargo-fuzz"
        fi
        print_yellow "Skipping fuzzing: install the nightly toolchain and cargo-fuzz to run it"
        return 0
    fi

    trap cleanup_worker_logs EXIT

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

    local target corpus seed_dir dict_file
    local failed_targets=()
    for target in "${targets[@]}"; do
        cleanup_worker_logs
        print_magenta "Fuzzing $target for $FUZZ_SECONDS seconds with $FUZZ_JOBS worker(s)"
        corpus="corpus/$target"
        mkdir -p "$corpus"

        local run_args=()
        if ((FUZZ_JOBS > 1)); then
            run_args+=(--jobs "$FUZZ_JOBS")
        fi
        run_args+=("$target" "$corpus")
        while IFS= read -r seed_dir; do
            if [ -d "$seed_dir" ]; then
                run_args+=("$seed_dir")
            fi
        done < <(seed_directories_for_target "$target")

        # `cargo-fuzz --jobs` enables libFuzzer fork mode, which ignores timeouts and OOMs by default.
        # Disable suppression so timeout, OOM, and crash regressions all fail the target and trigger artifact upload.
        local libfuzzer_args=(
            -max_total_time="$FUZZ_SECONDS"
            -ignore_crashes=0
            -ignore_timeouts=0
            -ignore_ooms=0
        )
        dict_file="dictionaries/$target.dict"
        if [ -f "$dict_file" ]; then
            libfuzzer_args+=(-dict="$dict_file")
        fi

        if ! cargo +nightly fuzz run "${run_args[@]}" -- "${libfuzzer_args[@]}"; then
            report_worker_logs
            print_red "Fuzz target $target failed; crash inputs are in $DIR/fuzz/artifacts/$target"
            print_red "Reproduce with: cd fuzz && cargo +nightly fuzz run $target artifacts/$target/<file>"
            failed_targets+=("$target")
            cleanup_worker_logs
            continue
        fi
        cleanup_worker_logs

        if [ "$FUZZ_MINIMIZE" = true ]; then
            if ! minimize_target_corpus "$target" "$corpus"; then
                print_red "Corpus minimization failed for $target"
                failed_targets+=("$target (cmin)")
            fi
        fi
    done

    if [ "${#failed_targets[@]}" -gt 0 ]; then
        print_red "Fuzzing failed for target(s): ${failed_targets[*]}"
        return 1
    fi

    print_green "All fuzz targets completed cleanly"
}

parse_args "$@"
run_fuzz_targets
