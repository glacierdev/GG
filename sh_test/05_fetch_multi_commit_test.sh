#!/bin/bash

set -e

TEST_DIR="$(dirname "${BASH_SOURCE[0]}")"
source "$TEST_DIR/common/test_utils.sh"
source "$TEST_DIR/common/api_utils.sh"
source "$TEST_DIR/common/git_utils.sh"

start_test "05_fetch_multi_commit_test"

log_info "Testing fetch scenario"

log_info "Step 1: Adding new file 'test' to original repository"

if test_git_clone "git@git-server:/srv/git/repo.git" "temp-update-repo" "Temporary clone for updates"; then
    if add_and_commit_file "temp-update-repo" "test" "This is a test file for fetch testing" "Add test file for fetch scenario"; then
        cd temp-update-repo
        if git push origin master; then
            log_success "Successfully added 'test' file to original repository"
            cd ..
            rm -rf temp-update-repo
        else
            log_error "Failed to push test file"
            cd ..
            rm -rf temp-update-repo
            end_test 26
            exit 26
        fi
    else
        rm -rf temp-update-repo
        end_test 26
        exit 26
    fi
else
    end_test 26
    exit 26
fi

log_info "Step 2: Checking storage status"
storage_response=$(check_storage_status "/srv/git/repo.git" "role2")
log_info "Storage status: $storage_response"

if ! update_user_role "role2"; then
    end_test 26
    exit 26
fi

log_info "Step 4: Testing git fetch from existing clone"

cd cloned-repo-2
git fetch origin
if git merge origin/master || git pull origin master; then
    if verify_file_exists "test" "Fetch test file verification"; then
        log_success "Git fetch and merge successful"
    else
        cd ..
        end_test 27
        exit 27
    fi

    if verify_file_absent "image2.png" "Role2 filtering after fetch"; then
        log_success "Filtering maintained after fetch"
    else
        cd ..
        end_test 27
        exit 27
    fi
else
    log_error "Git fetch/merge failed"
    cd ..
    end_test 28
    exit 28
fi

cd ..

log_info "Multi-commit cherry-pick test"

if ! update_user_role "role1"; then
    end_test 33
    exit 33
fi

if test_git_clone "git@git-server:/srv/git/repo.git" "temp-multi-commit-repo" "Multi-commit temporary clone"; then
    cd temp-multi-commit-repo

    for i in {1..5}; do
        if add_and_commit_file "." "multi_test_$i" "Content for multi-commit test file $i" "Add multi_test_$i - commit $i of 5"; then
            log_success "Commit $i/5 (multi_test_$i) added"
        else
            cd ..
            rm -rf temp-multi-commit-repo
            end_test 33
            exit 33
        fi
    done

    if git push origin master; then
        log_success "All 5 multi-commit changes pushed to original repository"
        cd ..
        rm -rf temp-multi-commit-repo
    else
        cd ..
        rm -rf temp-multi-commit-repo
        end_test 33
        exit 33
    fi
else
    end_test 33
    exit 33
fi

if ! update_user_role "role2"; then
    end_test 33
    exit 33
fi

log_info "Step-by-step processing verification"

log_info "Verifying incremental processing"
storage_response=$(check_storage_status "/srv/git/repo.git" "role2")
log_info "Storage state during processing: $storage_response"

if test_git_clone "git@git-server:/srv/git/repo.git" "partial-verification-repo" "Partial verification clone"; then
    cd partial-verification-repo

    if verify_file_exists "multi_test_1" "First multi-commit file verification"; then
        log_success "First commit processed successfully"
    else
        log_error "First commit not processed"
        cd ..
        rm -rf partial-verification-repo
        end_test 33
        exit 33
    fi
    cd ..
    rm -rf partial-verification-repo
else
    end_test 33
    exit 33
fi

if test_git_clone "git@git-server:/srv/git/repo.git" "cloned-repo-multi-commit-test" "Multi-commit cherry-pick test"; then
    cd cloned-repo-multi-commit-test

    files_found=0
    for i in {1..5}; do
        if verify_file_exists "multi_test_$i" "Multi-commit test file $i"; then
            files_found=$((files_found + 1))
            log_success "File multi_test_$i found (commit $i processed)"
        else
            log_error "File multi_test_$i missing (commit $i not processed)"
        fi
    done

    if [ $files_found -eq 5 ]; then
        log_success "Multi-commit cherry-pick successful - all 5 commits processed"
    else
        log_error "Multi-commit cherry-pick failed - only $files_found/5 commits processed"
        cd ..
        end_test 34
        exit 34
    fi

    log_info "Verifying Git history preservation"

    commit_count=$(git rev-list --count HEAD)
    log_info "Total commits in filtered repo: $commit_count"

    found_commits=0
    for i in {1..5}; do
        if git log --oneline | grep -q "Cherry-picked and filtered"; then
            found_commits=$((found_commits + 1))
            break
        fi
    done

    trailer_count=$(git log --format="%B" | grep -c "^commit-hash: [0-9a-f]\{40\}$" || echo "0")

    if [ $trailer_count -ge 5 ]; then
        log_success "Multi-commit history preserved - found $trailer_count commits with trailers"
    else
        log_error "Multi-commit history not preserved - only found $trailer_count commits with trailers"
        cd ..
        end_test 34
        exit 34
    fi

    log_info "Verifying commit trailers"

    trailer_check_failed=0
    commit_hashes=($(git log --format="%H" | while read hash; do
        if git log --format="%B" -n 1 "$hash" | grep -q "^commit-hash: [0-9a-f]\{40\}$"; then
            echo "$hash"
        fi
    done))

    for commit_hash in "${commit_hashes[@]}"; do
        commit_body=$(git log --format="%B" -n 1 "$commit_hash")

        if echo "$commit_body" | grep -q "^commit-hash: [0-9a-f]\{40\}$"; then
            original_hash=$(echo "$commit_body" | grep "^commit-hash:" | cut -d' ' -f2)
            log_success "Commit $commit_hash has valid trailer: commit-hash: $original_hash"
        else
            log_error "Commit $commit_hash missing or invalid commit-hash trailer"
            trailer_check_failed=1
        fi
    done

    if [ $trailer_check_failed -eq 0 ]; then
        log_success "All filtered commits have valid commit-hash trailers"
    else
        log_error "Some commits missing commit-hash trailers"
        cd ..
        end_test 35
        exit 35
    fi

    if verify_file_absent "image2.png" "Role2 filtering during multi-commit"; then
        log_success "Filtering maintained during multi-commit processing"
    else
        cd ..
        end_test 36
        exit 36
    fi

    cd ..
else
    end_test 37
    exit 37
fi

log_success "All fetch and multi-commit tests (5 commits) completed successfully"
end_test 0
exit 0
