#!/bin/bash

set -e

echo "Git client test suite starting"

TEST_DIR="/app/sh_test"
CONFIG_FILE="/app/tests_conf.json"
LOG_DIR="/tmp/test_logs"

mkdir -p "$LOG_DIR"

if [ ! -f "$CONFIG_FILE" ]; then
    echo "Test configuration file not found: $CONFIG_FILE"
    exit 5
fi

get_config_value() {
    local key="$1"
    grep "\"$key\":" "$CONFIG_FILE" | head -1 | sed 's/.*"'$key'":[[:space:]]*\([^,}]*\).*/\1/' | tr -d '"'
}

is_test_enabled() {
    local test_name="$1"
    local enabled_value
    enabled_value=$(grep -A 20 "\"$test_name\":" "$CONFIG_FILE" | grep "\"enabled\":" | head -1 | sed 's/.*"enabled":[[:space:]]*\([^,}]*\).*/\1/')
    [ "$enabled_value" = "true" ]
}

get_test_timeout() {
    local test_name="$1"
    local timeout_value
    timeout_value=$(grep -A 20 "\"$test_name\":" "$CONFIG_FILE" | grep "\"timeout\":" | head -1 | sed 's/.*"timeout":[[:space:]]*\([^,}]*\).*/\1/')
    echo "${timeout_value:-300}"
}

run_test() {
    local test_script="$1"
    local test_name=$(basename "$test_script" .sh)
    local timeout
    timeout=$(get_test_timeout "$test_name")

    echo ""
    echo "Running $test_name (timeout: ${timeout}s)"

    if [ ! -f "$test_script" ]; then
        echo "Test script not found: $test_script"
        return 1
    fi

    if ! is_test_enabled "$test_name"; then
        echo "Skipped: $test_name is disabled in configuration"
        return 0
    fi

    if timeout "$timeout" bash "$test_script"; then
        echo "$test_name passed"
        return 0
    else
        local exit_code=$?
        echo "$test_name failed with exit code $exit_code"
        return $exit_code
    fi
}

echo "Loading test configuration from $CONFIG_FILE"
echo "Test execution directory: $TEST_DIR"

TESTS=(
    "$TEST_DIR/01_connectivity_test.sh"
    "$TEST_DIR/02_first_clone_test.sh"
    "$TEST_DIR/03_caching_test.sh"
    "$TEST_DIR/04_role_change_test.sh"
    "$TEST_DIR/05_fetch_multi_commit_test.sh"
    "$TEST_DIR/06_push_authorization_test.sh"
    "$TEST_DIR/07_backup_restore_test.sh"
)

TOTAL_TESTS=${#TESTS[@]}
PASSED_TESTS=0
FAILED_TESTS=0

echo "Executing $TOTAL_TESTS test modules"

for test_script in "${TESTS[@]}"; do
    if run_test "$test_script"; then
        PASSED_TESTS=$((PASSED_TESTS + 1))
    else
        FAILED_TESTS=$((FAILED_TESTS + 1))

        if [ "$(get_config_value 'cleanup_on_failure')" = "true" ]; then
            echo "Test failed and cleanup_on_failure is enabled"
        fi

        echo "Stopping test execution due to failure"
        break
    fi
done

echo ""
echo "Test execution summary"
echo "Total tests: $TOTAL_TESTS"
echo "Passed: $PASSED_TESTS"
echo "Failed: $FAILED_TESTS"

if [ $FAILED_TESTS -eq 0 ]; then
    echo "All tests passed"
    exit 0
else
    echo "Tests failed"
    exit 1
fi
