#!/bin/bash

export TEST_DIR="/app/sh_test"
export LOG_DIR="/tmp/test_logs"
export SSH_KEY_PATH="/root/.ssh/id_rsa"

mkdir -p "$LOG_DIR"

declare -g CURRENT_TEST=""
declare -g TEST_START_TIME=""

log_info() {
    echo "[$(date '+%H:%M:%S')] [INFO] $1" | tee -a "$LOG_DIR/test.log"
}

log_error() {
    echo "[$(date '+%H:%M:%S')] [ERROR] $1" | tee -a "$LOG_DIR/test.log"
}

log_success() {
    echo "[$(date '+%H:%M:%S')] [SUCCESS] $1" | tee -a "$LOG_DIR/test.log"
}

start_test() {
    CURRENT_TEST="$1"
    TEST_START_TIME=$(date +%s)
    log_info "Starting test: $CURRENT_TEST"
}

end_test() {
    local exit_code=$1
    local end_time=$(date +%s)
    local duration=$((end_time - TEST_START_TIME))

    if [ $exit_code -eq 0 ]; then
        log_success "Test $CURRENT_TEST completed successfully in ${duration}s"
    else
        log_error "Test $CURRENT_TEST failed with exit code $exit_code after ${duration}s"
    fi
}

verify_file_exists() {
    local file_path="$1"
    local description="$2"

    if [ -f "$file_path" ]; then
        log_success "$description: File $file_path exists"
        return 0
    else
        log_error "$description: File $file_path missing"
        return 1
    fi
}

verify_file_absent() {
    local file_path="$1"
    local description="$2"

    if [ ! -f "$file_path" ]; then
        log_success "$description: File $file_path correctly filtered"
        return 0
    else
        log_error "$description: File $file_path should be filtered but is present"
        return 1
    fi
}
