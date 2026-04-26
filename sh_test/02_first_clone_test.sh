#!/bin/bash

set -e

TEST_DIR="$(dirname "${BASH_SOURCE[0]}")"
source "$TEST_DIR/common/test_utils.sh"
source "$TEST_DIR/common/git_utils.sh"

start_test "02_first_clone_test"

log_info "Testing first git clone"

if test_git_clone "git@git-server:/srv/git/repo.git" "cloned-repo" "First clone test"; then
    log_success "First clone completed - filtered repo should now be cached"

    if verify_file_absent "cloned-repo/image2.png" "Role2 filtering verification"; then
        log_success "Role2 filtering working correctly"
    else
        end_test 20
        exit 20
    fi
else
    log_error "First clone failed"
    end_test 20
    exit 20
fi

end_test 0
exit 0
