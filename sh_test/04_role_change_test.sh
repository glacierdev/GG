#!/bin/bash

set -e

TEST_DIR="$(dirname "${BASH_SOURCE[0]}")"
source "$TEST_DIR/common/test_utils.sh"
source "$TEST_DIR/common/api_utils.sh"
source "$TEST_DIR/common/git_utils.sh"

start_test "04_role_change_test"

log_info "Testing dynamic role changes"

if ! update_user_role "role1"; then
    end_test 23
    exit 23
fi

if test_git_clone "git@git-server:/srv/git/repo.git" "cloned-repo-3" "Third clone test (role1)"; then

    if verify_file_exists "cloned-repo-3/image2.png" "Role1 full access verification"; then
        log_success "Role change test successful - role1 has full access"
    else
        log_error "Role change may not have worked - image2.png missing"
        end_test 24
        exit 24
    fi
else
    log_error "Third clone failed after role change"
    end_test 25
    exit 25
fi

end_test 0
exit 0
