#!/usr/bin/env bash
set -euo pipefail

# Run cargo-mutants against `axum-example` using `.cargo/mutants.toml` and `cargo-nextest`.
# Lowers `PROPTEST_CASES` during mutation sweeps so property tests stay fast per mutant.
# Skips with a notice when `cargo-mutants` or `cargo-nextest` is missing unless `--require` is passed.

DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=./common.sh
source "$DIR/common.sh"

PROPTEST_CASES_DEFAULT=16
MUTANTS_PROPTEST_CASES=${MUTANTS_PROPTEST_CASES:-$PROPTEST_CASES_DEFAULT}
MUTANTS_REQUIRED=${MUTANTS_REQUIRED:-false}
DIFF_TARGET=""
SHARD_SPEC=""
JOBS=""
LIST_ONLY=false
FILE_GLOBS=()
EXTRA_ARGS=()
TEMP_DIFF=""

# shellcheck disable=SC2034
USAGE="Usage: $0 [OPTIONS] [-- EXTRA_CARGO_MUTANTS_ARGS...]

Run cargo-mutants against axum-example using .cargo/mutants.toml.
Needs cargo-mutants and cargo-nextest, and skips with a notice when either is missing.
The MUTANTS_PROPTEST_CASES and MUTANTS_REQUIRED environment variables set the defaults
of --proptest-cases and --require.

OPTIONS: All options are optional
    -h | --help
        Display these instructions.

    -r | --require
        Fail instead of skipping when cargo-mutants or cargo-nextest is missing.

    -f | --file <GLOB>
        Limit mutations to files matching GLOB. May be repeated.

    -d | --in-diff <FILE|GIT_REF>
        Limit mutations to lines changed in a diff file or against a Git ref (for example main).

    -s | --shard <K/N>
        Run only zero-based shard K of N using round-robin sharding (0/N through (N-1)/N, for example 0/4).

    -j | --jobs <N>
        Number of parallel build/test jobs for cargo-mutants.

    -p | --proptest-cases <N>
        Number of proptest cases per property during mutation testing. Defaults to $PROPTEST_CASES_DEFAULT.

    -l | --list
        List matching mutants without building or running tests.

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
                MUTANTS_REQUIRED=true
                ;;
            -f | --file)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                FILE_GLOBS+=("$2")
                shift
                ;;
            -d | --in-diff)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                DIFF_TARGET="$2"
                shift
                ;;
            -s | --shard)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                SHARD_SPEC="$2"
                shift
                ;;
            -j | --jobs)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                JOBS="$2"
                shift
                ;;
            -p | --proptest-cases)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                MUTANTS_PROPTEST_CASES="$2"
                shift
                ;;
            -l | --list)
                LIST_ONLY=true
                ;;
            -v | --verbose)
                set -x
                ;;
            --)
                shift
                while [ $# -gt 0 ]; do
                    EXTRA_ARGS+=("$1")
                    shift
                done
                break
                ;;
            *)
                print_usage_and_exit "Unknown option: $1"
                ;;
        esac
        shift
    done

    if ! [[ "$MUTANTS_PROPTEST_CASES" =~ ^[0-9]+$ ]] || ((10#$MUTANTS_PROPTEST_CASES <= 0)); then
        print_usage_and_exit "Proptest cases needs a positive whole number, got '$MUTANTS_PROPTEST_CASES'"
    fi
    MUTANTS_PROPTEST_CASES=$((10#$MUTANTS_PROPTEST_CASES))

    if [ -n "$JOBS" ]; then
        if ! [[ "$JOBS" =~ ^[0-9]+$ ]] || ((10#$JOBS <= 0)); then
            print_usage_and_exit "Jobs needs a positive whole number, got '$JOBS'"
        fi
        JOBS=$((10#$JOBS))
    fi
}

# Return success when both `cargo-mutants` and `cargo-nextest` are installed.
mutants_available() {
    cargo mutants --version > /dev/null 2>&1 && cargo nextest --version > /dev/null 2>&1
}

# Remove any temporary diff file generated for `--in-diff <GIT_REF>`.
cleanup_temp_diff() {
    if [ -n "$TEMP_DIFF" ] && [ -f "$TEMP_DIFF" ]; then
        rm -f "$TEMP_DIFF"
    fi
}

# Assemble arguments and execute cargo-mutants.
run_mutants() {
    if ! mutants_available; then
        if [ "$MUTANTS_REQUIRED" = true ]; then
            print_error_and_exit "Mutation testing needs cargo-mutants and cargo-nextest: cargo install --locked cargo-mutants cargo-nextest"
        fi
        print_yellow "Skipping mutation testing: install cargo-mutants and cargo-nextest to run it"
        return 0
    fi

    trap cleanup_temp_diff EXIT

    # Resolve caller-relative patch file paths before changing to the crate directory.
    local resolved_diff_file=""
    if [ -n "$DIFF_TARGET" ] && [ -f "$DIFF_TARGET" ]; then
        local diff_dir
        diff_dir=$(cd -- "$(dirname -- "$DIFF_TARGET")" && pwd)
        resolved_diff_file="$diff_dir/$(basename -- "$DIFF_TARGET")"
    fi

    cd "$DIR"
    local cmd=(cargo mutants)

    if [ "$LIST_ONLY" = true ]; then
        cmd+=(--list)
    else
        cmd+=(--cargo-arg=--locked)
    fi

    if [ "${#FILE_GLOBS[@]}" -gt 0 ]; then
        local glob
        for glob in "${FILE_GLOBS[@]}"; do
            cmd+=(--file "$glob")
        done
    fi

    if [ -n "$DIFF_TARGET" ]; then
        if [ -n "$resolved_diff_file" ]; then
            cmd+=(--in-diff "$resolved_diff_file")
        elif [ -f "$DIFF_TARGET" ]; then
            cmd+=(--in-diff "$DIFF_TARGET")
        elif git rev-parse --verify "$DIFF_TARGET" > /dev/null 2>&1; then
            TEMP_DIFF=$(mktemp "${TMPDIR:-/tmp}/axum-example-mutants.XXXXXX.diff")
            git diff --relative "$DIFF_TARGET" -- . > "$TEMP_DIFF"
            cmd+=(--in-diff "$TEMP_DIFF")
        else
            print_usage_and_exit "Diff target '$DIFF_TARGET' is neither an existing file nor a valid Git ref"
        fi
    fi

    if [ -n "$SHARD_SPEC" ]; then
        cmd+=(--shard "$SHARD_SPEC" --sharding round-robin)
    fi

    if [ -n "$JOBS" ]; then
        cmd+=(--jobs "$JOBS")
    fi

    if [ "${#EXTRA_ARGS[@]}" -gt 0 ]; then
        cmd+=("${EXTRA_ARGS[@]}")
    fi

    if [ "$LIST_ONLY" = true ]; then
        "${cmd[@]}"
    else
        print_magenta "Running cargo-mutants with PROPTEST_CASES=$MUTANTS_PROPTEST_CASES"
        PROPTEST_CASES="$MUTANTS_PROPTEST_CASES" "${cmd[@]}"
    fi
}

parse_args "$@"
run_mutants
