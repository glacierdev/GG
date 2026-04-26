#!/bin/bash

source "$(dirname "${BASH_SOURCE[0]}")/test_utils.sh"

setup_git_config() {
    local repo_dir="$1"

    if [ -n "$repo_dir" ] && [ -d "$repo_dir" ]; then
        cd "$repo_dir"
    fi

    git config user.email "test@gg.local"
    git config user.name "Test User"
    log_info "Git configuration set up"
}

test_git_clone() {
    local repo_url="$1"
    local target_dir="$2"
    local description="$3"

    log_info "$description: Cloning $repo_url to $target_dir"

    rm -rf "$target_dir"

    if git clone "$repo_url" "$target_dir"; then
        log_success "$description: Clone successful"

        log_info "Repository contents:"
        ls -la "$target_dir/" | tee -a "$LOG_DIR/test.log"
        return 0
    else
        log_error "$description: Clone failed"
        return 1
    fi
}

test_git_push() {
    local repo_dir="$1"
    local description="$2"
    local should_succeed="$3"

    local original_dir=$(pwd)

    cd "$repo_dir"
    setup_git_config "$repo_dir"

    log_info "$description: Attempting git push"

    set +e
    local push_output
    push_output=$(git push origin master 2>&1)
    local push_exit_code=$?
    set -e

    local result=0
    if [ "$should_succeed" = "true" ]; then
        if [ $push_exit_code -eq 0 ]; then
            log_success "$description: Push succeeded as expected"
        else
            log_error "$description: Push failed but should have succeeded"
            log_error "Output: $push_output"
            result=1
        fi
    else
        if echo "$push_output" | grep -q "Push denied"; then
            log_success "$description: Push correctly denied"
        else
            log_error "$description: Push should have been denied"
            log_error "Output: $push_output"
            result=1
        fi
    fi

    cd "$original_dir"
    return $result
}

add_and_commit_file() {
    local repo_dir="$1"
    local filename="$2"
    local content="$3"
    local commit_message="$4"

    local original_dir=$(pwd)

    cd "$repo_dir"
    setup_git_config "$repo_dir"

    echo "$content" > "$filename"
    git add "$filename"

    local result=0
    if git commit -m "$commit_message"; then
        log_success "Added and committed $filename"
    else
        log_error "Failed to commit $filename"
        result=1
    fi

    cd "$original_dir"
    return $result
}
