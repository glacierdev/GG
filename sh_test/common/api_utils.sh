#!/bin/bash

source "$(dirname "${BASH_SOURCE[0]}")/test_utils.sh"
source "$(dirname "${BASH_SOURCE[0]}")/ssh_utils.sh"

export API_BASE="http://git-server:3031"

test_api_connectivity() {
    log_info "Testing API connectivity"

    if curl -f "$API_BASE/hello" -X POST -H "Content-Type: application/json" -d '{"command":"test"}' 2>/dev/null; then
        log_success "Main server (3031) is responding"
    else
        log_error "Main server not responding"
        return 1
    fi

    if curl -f "$API_BASE/whitelist/get" -X GET 2>/dev/null; then
        log_success "Auth server (3031) is responding"
        return 0
    else
        log_error "Auth server not responding"
        return 1
    fi
}

update_user_role() {
    local new_role="$1"
    local ssh_key
    ssh_key=$(get_ssh_public_key)

    log_info "Updating user role to: $new_role"

    local response
    response=$(curl -X POST "$API_BASE/user/update-role" \
        -H "Content-Type: application/json" \
        -d "{\"ssh_key\":\"$ssh_key\",\"new_role\":\"$new_role\"}" \
        -s)

    if echo "$response" | grep -q '"status":"success"'; then
        log_success "Role updated successfully to $new_role"
        return 0
    else
        log_error "Failed to update role to $new_role"
        log_error "Response: $response"
        return 1
    fi
}

check_storage_status() {
    local repo_path="$1"
    local role="$2"

    log_info "Checking storage status for $repo_path with role $role"

    local response
    response=$(curl -X POST "$API_BASE/storage/status" \
        -H "Content-Type: application/json" \
        -d "{\"repo_path\":\"$repo_path\",\"role\":\"$role\"}" \
        -s)

    echo "$response"
}
