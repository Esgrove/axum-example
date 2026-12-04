#!/usr/bin/env bash
set -euo pipefail

# Create annotated Git version tags for Cargo.toml version bumps.

DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=./common.sh
source "$DIR/common.sh"

DRYRUN=false
PUSH=false
FORCE=false

# shellcheck disable=SC2034
USAGE="Usage: $0 [OPTIONS]

Create git version tags for a Rust project.

OPTIONS: All options are optional
    -h | --help       Display these instructions.
    -d | --dryrun     Only print commands instead of executing them.
    -f | --force      Force create tags and push if specified.
    -p | --push       Push tags to remote.
    -v | --verbose    Display commands being executed.
"

# Parse CLI flags.
parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -h | --help)
                print_usage_and_exit
                ;;
            -d | --dryrun)
                DRYRUN=true
                ;;
            -f | --force)
                FORCE=true
                ;;
            -p | --push)
                PUSH=true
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

# Walk Cargo.toml history and create (and optionally push) a tag for each new version.
tag_versions() {
    local current_tag=""
    local commit_hash version_line version_number tag
    while IFS= read -r commit_hash; do
        [ -n "$commit_hash" ] || continue
        version_line=$(git show "$commit_hash":Cargo.toml | grep '^version = ' || true)
        if [ -n "$version_line" ]; then
            version_number=$(echo "$version_line" | awk -F'"' '/version = / {print $2}')
            if [ "$current_tag" = "$version_number" ]; then
                print_yellow "Skip $version_number: $commit_hash"
                continue
            fi
            current_tag="$version_number"
            print_magenta "Version $version_number"
            if [ -n "$version_number" ]; then
                tag="v$version_number"
                if [ "$FORCE" = true ]; then
                    run_command git tag -af "$tag" "$commit_hash" -m "Rust version $version_number"
                elif git tag -l | grep -q "^${tag}$"; then
                    print_red "Tag $tag already exists, skipping..."
                    continue
                else
                    run_command git tag -a "$tag" "$commit_hash" -m "Rust version $version_number"
                fi
                if [ "$PUSH" = true ]; then
                    if [ "$FORCE" = true ]; then
                        run_command git push --force origin "$tag"
                    else
                        run_command git push origin "$tag"
                    fi
                fi
            fi
        fi
    done < <(git log --format="%H" --reverse -- Cargo.toml)
}

parse_args "$@"
tag_versions
