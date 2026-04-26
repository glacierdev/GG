#!/bin/bash

set -e

TEST_DIR="$(dirname "${BASH_SOURCE[0]}")"
source "$TEST_DIR/common/test_utils.sh"
source "$TEST_DIR/common/ssh_utils.sh"
source "$TEST_DIR/common/api_utils.sh"

start_test "01_connectivity_test"

log_info "Testing connection"

if ! test_ssh_connectivity 18; then
    end_test 10
    exit 10
fi

if ! test_api_connectivity; then
    end_test 11
    exit 11
fi

log_success "All connectivity tests passed"
end_test 0
exit 0
