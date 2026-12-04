#!/usr/bin/env bash
set -euo pipefail

# Smoke-test a running axum-example instance across HTTP, admin, rate-limit, and MCP routes.

DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=./common.sh
source "$DIR/common.sh"

API_KEY="${API_KEY:-axum-api-key}"
PORT="${PORT:-3000}"
URL="${URL:-http://127.0.0.1}"
TIMING=false
SILENT=false
EXPECT_COMMIT=""
EXPECT_DEPLOY_TAG=""
RESPONSE_FILE=""
TOTAL_TIME_SUM=0
SERVER_PROCESSING_TIME_SUM=0
REQUEST_COUNT=0
LAST_HTTP_CODE=""

# shellcheck disable=SC2034
USAGE="Usage: $0 [OPTIONS]

Smoke-test a running axum-example server.

OPTIONS: All options are optional
    -h | --help                     Display these instructions.
    -k | --key <KEY>                API key to use. Default is axum-api-key.
    -p | --port <NUMBER>            Specify port number to use. Default is 3000.
    -l | --local                    Use local Docker defaults (http://127.0.0.1:8080).
    -u | --url <URL>                Specify base URL without port. Default is http://127.0.0.1.
    -t | --timing                   Show timing information and averages.
    -s | --silent                   Suppress response bodies and per-request output.
    --expect-commit <COMMIT>        Assert /version git_commit matches this value.
    --expect-deploy-tag <TAG>       Assert /version deploy_tag matches this value.
    -v | --verbose                  Display commands being executed.
"

# Parse CLI flags.
parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -h | --help)
                print_usage_and_exit
                ;;
            -k | --key)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                API_KEY="$2"
                shift
                ;;
            -p | --port)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                PORT="$2"
                shift
                ;;
            -l | --local)
                PORT=8080
                URL="http://127.0.0.1"
                API_KEY="axum-api-key"
                ;;
            -u | --url)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                URL="$2"
                shift
                ;;
            -t | --timing)
                TIMING=true
                ;;
            -s | --silent)
                SILENT=true
                ;;
            --expect-commit)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                EXPECT_COMMIT="$2"
                shift
                ;;
            --expect-deploy-tag)
                [ $# -ge 2 ] || print_usage_and_exit "Missing value for $1"
                EXPECT_DEPLOY_TAG="$2"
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

# Remove the temporary response file on exit.
cleanup_response_file() {
    if [ -n "$RESPONSE_FILE" ] && [ -f "$RESPONSE_FILE" ]; then
        rm -f "$RESPONSE_FILE"
    fi
}

# Execute one HTTP request, record timings, and optionally assert the expected status code.
request() {
    local method="$1"
    local url="$2"
    local data="${3:-}"
    local api_key="${4:-}"
    local expected_status="${5:-}"
    local extra_accept="${6:-}"

    if [ "$SILENT" = false ]; then
        print_cyan "$method: $url"
    fi

    local curl_args=(
        -s
        -X "$method"
        -w '{"http_code":%{http_code},"time_namelookup":%{time_namelookup},"time_connect":%{time_connect},"time_pretransfer":%{time_pretransfer},"time_redirect":%{time_redirect},"time_starttransfer":%{time_starttransfer},"time_total":%{time_total}}'
        -o "$RESPONSE_FILE"
    )
    if [ -n "$api_key" ]; then
        curl_args+=(-H "api-key: $api_key")
    fi
    if [ -n "$data" ]; then
        curl_args+=(-H "Content-Type: application/json" -d "$data")
    fi
    if [ -n "$extra_accept" ]; then
        curl_args+=(-H "Accept: $extra_accept")
    fi

    local metrics
    metrics=$(curl "${curl_args[@]}" "$url")
    print_response "$metrics"

    if [ -n "$expected_status" ] && [ "$LAST_HTTP_CODE" != "$expected_status" ]; then
        print_error_and_exit "$method $url returned HTTP $LAST_HTTP_CODE (expected $expected_status)"
    fi
}

# Print rate-limit and request-id headers for a GET request.
rate_limit_headers() {
    local url="$1"
    if [ "$SILENT" = false ]; then
        print_cyan "HEADERS: $url"
        curl -s -o /dev/null -D - "$url" | grep -i -E '^(ratelimit-|retry-after|x-request-id)' || true
    fi
}

# Send one JSON-RPC request to the MCP endpoint.
mcp() {
    local data="$1"
    request "POST" "$URL:$PORT/mcp" "$data" "" "200" "application/json, text/event-stream"
}

# Format and record curl timing metrics and response body.
print_response() {
    local response="$1"
    local http_code time_namelookup time_connect time_pretransfer time_redirect time_starttransfer time_total
    http_code=$(echo "$response" | jq -r '.http_code')
    time_namelookup=$(echo "$response" | jq -r '.time_namelookup')
    time_connect=$(echo "$response" | jq -r '.time_connect')
    time_pretransfer=$(echo "$response" | jq -r '.time_pretransfer')
    time_redirect=$(echo "$response" | jq -r '.time_redirect')
    time_starttransfer=$(echo "$response" | jq -r '.time_starttransfer')
    time_total=$(echo "$response" | jq -r '.time_total')
    LAST_HTTP_CODE="$http_code"

    local server_processing_time
    server_processing_time=$(awk "BEGIN { printf \"%.6f\", $time_starttransfer - $time_pretransfer }")

    if [ "$SILENT" = false ]; then
        if [[ "$http_code" =~ ^2 ]]; then
            echo "Status code: $(green "$http_code")"
        elif [[ "$http_code" =~ ^[45] ]]; then
            echo "Status code: $(red "$http_code")"
        else
            echo "Status code: $http_code"
        fi
    fi

    if [ "$TIMING" = true ] && [ "$SILENT" = false ]; then
        echo "time_namelookup:    ${time_namelookup}s"
        echo "time_connect:       ${time_connect}s"
        echo "time_pretransfer:   ${time_pretransfer}s"
        echo "time_redirect:      ${time_redirect}s"
        echo "time_starttransfer: ${time_starttransfer}s"
        echo "time_total:         ${time_total}s"
        echo "time_server:        ${server_processing_time}s"
    fi

    if [ "$SILENT" = false ]; then
        local output
        output=$(jq --color-output < "$RESPONSE_FILE" 2> /dev/null || cat "$RESPONSE_FILE")
        if [ "$(echo "$output" | wc -l)" -gt 1 ]; then
            echo "Response:"
            echo "$output"
        else
            echo "Response: $output"
        fi
    fi

    TOTAL_TIME_SUM=$(awk "BEGIN { printf \"%.6f\", $TOTAL_TIME_SUM + $time_total }")
    SERVER_PROCESSING_TIME_SUM=$(awk "BEGIN { printf \"%.6f\", $SERVER_PROCESSING_TIME_SUM + $server_processing_time }")
    REQUEST_COUNT=$((REQUEST_COUNT + 1))
}

# Print mean total and server processing times across all requests.
calculate_averages() {
    local average_total_time average_server_time
    average_total_time=$(awk "BEGIN { printf \"%.3f\", $TOTAL_TIME_SUM / $REQUEST_COUNT }")
    average_server_time=$(awk "BEGIN { printf \"%.3f\", $SERVER_PROCESSING_TIME_SUM / $REQUEST_COUNT }")
    printf "Average total time:             %ss\n" "$average_total_time"
    printf "Average server processing time: %ss\n" "$average_server_time"
}

# Exercise all HTTP, admin, rate-limit, and MCP smoke checks against the server.
run_smoke_tests() {
    RESPONSE_FILE=$(mktemp "${TMPDIR:-/tmp}/axum-example-response.XXXXXX.json")
    trap cleanup_response_file EXIT

    if ! curl -s -o /dev/null -w "%{http_code}" "$URL:$PORT/health" | grep -q '^2'; then
        print_error_and_exit "Failed to call API at $URL:$PORT/health, is it running?"
    fi

    if [ "$SILENT" = false ]; then
        print_magenta "Testing routes..."
    fi

    request "GET" "$URL:$PORT" "" "" "200"
    request "GET" "$URL:$PORT/health" "" "" "200"
    request "GET" "$URL:$PORT/status" "" "" "200"
    request "GET" "$URL:$PORT/version" "" "" "200"

    if [ -n "$EXPECT_COMMIT" ]; then
        local actual_commit
        actual_commit=$(jq -r '.git_commit' < "$RESPONSE_FILE")
        if [ "$actual_commit" != "$EXPECT_COMMIT" ]; then
            print_error_and_exit "Expected /version git_commit '$EXPECT_COMMIT', got '$actual_commit'"
        fi
    fi

    if [ -n "$EXPECT_DEPLOY_TAG" ]; then
        local actual_tag
        actual_tag=$(jq -r '.deploy_tag' < "$RESPONSE_FILE")
        if [ "$actual_tag" != "$EXPECT_DEPLOY_TAG" ]; then
            print_error_and_exit "Expected /version deploy_tag '$EXPECT_DEPLOY_TAG', got '$actual_tag'"
        fi
    fi

    request "GET" "$URL:$PORT/metrics" "" "" "200"
    request "GET" "$URL:$PORT/items" "" "" "200"
    request "POST" "$URL:$PORT/items" '{"name":"esgrove"}' "" "201"
    request "GET" "$URL:$PORT/item?name=esgrove" "" "" "200"
    request "POST" "$URL:$PORT/items" '{"name":"esgrove"}' "" "409"
    request "POST" "$URL:$PORT/items" '{"name":"five","id":5555}' "" "201"
    request "POST" "$URL:$PORT/items" '{"name":"error","id":1}' "" "400"
    request "GET" "$URL:$PORT/item?name=pizzalover9000" "" "" "404"

    local name
    for name in pizzalover9000 akseli swanson; do
        request "POST" "$URL:$PORT/items" "{\"name\":\"$name\"}" "" "201"
    done

    request "GET" "$URL:$PORT/items" "" "" "200"
    request "GET" "$URL:$PORT/items?skip=1&limit=2" "" "" "200"

    # Unsupported method returns structured JSON 405.
    request "GET" "$URL:$PORT/admin/remove/pizzalover" "" "" "405"

    # Admin routes require a valid API key.
    request "DELETE" "$URL:$PORT/admin/remove/pizzalover" "" "" "401"
    request "DELETE" "$URL:$PORT/admin/remove/pizzalover" "" "$API_KEY" "404"
    request "DELETE" "$URL:$PORT/admin/remove/pizzalover9000" "" "$API_KEY" "200"
    request "DELETE" "$URL:$PORT/admin/clear_items" "" "$API_KEY" "200"
    request "GET" "$URL:$PORT/items" "" "" "200"

    rate_limit_headers "$URL:$PORT/items"

    if [ "$SILENT" = false ]; then
        print_magenta "Testing MCP endpoint..."
    fi
    mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test-routes","version":"1.0.0"}}}'
    mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}'
    mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"health","arguments":{}}}'
    mcp '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"create_item","arguments":{"name":"mcp-item"}}}'
    mcp '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"list_items","arguments":{}}}'
    mcp '{"jsonrpc":"2.0","id":6,"method":"resources/list","params":{}}'
    request "DELETE" "$URL:$PORT/admin/clear_items" "" "$API_KEY" "200"

    if [ "$TIMING" = true ]; then
        calculate_averages
    fi
}

parse_args "$@"
run_smoke_tests
