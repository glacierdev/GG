#!/bin/bash

set -e

TEST_DIR="$(dirname "${BASH_SOURCE[0]}")"
source "$TEST_DIR/common/test_utils.sh"
source "$TEST_DIR/common/api_utils.sh"
source "$TEST_DIR/common/git_utils.sh"

start_test "06_push_authorization_test"

log_info "Testing git push authorization"

log_info "Testing push with restricted role (role2)"

cd cloned-repo-2
if add_and_commit_file "." "push_test.txt" "test push content" "Test push with restricted access"; then

    if test_git_push "." "Restricted role push test" "false"; then
        log_success "Push correctly denied for restricted role"
    else
        cd ..
        end_test 1
        exit 1
    fi
else
    cd ..
    end_test 1
    exit 1
fi

cd ..

log_info "Testing push with unrestricted role (role1)"

if ! update_user_role "role1"; then
    end_test 1
    exit 1
fi

if test_git_clone "git@git-server:/srv/git/repo.git" "cloned-repo-push-test" "Push test with role1"; then
    cd cloned-repo-push-test

    if add_and_commit_file "." "push_test_role1.txt" "test push with unrestricted role" "Test push with unrestricted role1"; then

        if test_git_push "." "Unrestricted role push test" "true"; then
            log_success "Push correctly allowed for unrestricted role"
        else
            cd ..
            end_test 1
            exit 1
        fi
    else
        cd ..
        end_test 1
        exit 1
    fi

    cd ..
else
    end_test 1
    exit 1
fi

log_success "Git push authorization tests completed"
end_test 0
exit 0
