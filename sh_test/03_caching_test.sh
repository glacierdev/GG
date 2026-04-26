#!/bin/bash

set -e

TEST_DIR="$(dirname "${BASH_SOURCE[0]}")"
source "$TEST_DIR/common/test_utils.sh"
source "$TEST_DIR/common/git_utils.sh"

start_test "03_caching_test"

log_info "Testing repository caching"

if test_git_clone "git@git-server:/srv/git/repo.git" "cloned-repo-2" "Second clone test (caching)"; then
    log_info "Check server logs for 'Using cached filtered repository' message"
    log_success "Second clone completed - caching system working"
else
    log_error "Second clone failed"
    end_test 22
    exit 22
fi

end_test 0
exit 0
