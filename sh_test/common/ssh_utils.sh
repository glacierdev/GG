#!/bin/bash

source "$(dirname "${BASH_SOURCE[0]}")/test_utils.sh"

get_ssh_public_key() {
    if [ -f "$SSH_KEY_PATH.pub" ]; then
        cat "$SSH_KEY_PATH.pub"
    else
        log_error "SSH public key not found at $SSH_KEY_PATH.pub"
        return 1
    fi
}

test_ssh_connectivity() {
    local max_retries=${1:-18}
    local retry_count=0

    log_info "Testing SSH connectivity to git-server:22"

    while [ $retry_count -lt $max_retries ]; do
        if nc -z git-server 22; then
            log_success "SSH service is running"
            return 0
        fi
        sleep 1
        retry_count=$((retry_count + 1))
    done

    log_error "SSH service not reachable after $max_retries seconds"
    return 1
}

test_ssh_auth() {
    log_info "Testing SSH authentication"
    if ssh -o ConnectTimeout=10 -o StrictHostKeyChecking=no git@git-server "echo 'SSH test'"; then
        log_success "SSH authentication successful"
        return 0
    else
        log_error "SSH authentication failed"
        return 1
    fi
}
