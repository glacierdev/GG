#!/bin/bash

set -e

echo "Git server container starting"

if [ ! -f /etc/ssh/ssh_host_rsa_key ]; then
    echo "Generating SSH host keys"
    if ! ssh-keygen -A; then
        echo "Failed to generate SSH host keys"
        exit 30
    fi
fi

echo "Starting SSH daemon"
/usr/sbin/sshd -D &
SSH_PID=$!
if [ $? -ne 0 ]; then
    echo "Failed to start SSH daemon"
    exit 31
fi

sleep 2

export DATABASE_URL="postgres://gg_user:gg_password_secure_2024@gg-database:5432/gg_backup"
echo "Database URL configured: postgres://gg_user:***@gg-database:5432/gg_backup"

echo "Starting GG server"
RUST_LOG=${RUST_LOG:-info} /app/gg-server &
GG_PID=$!
if [ $? -ne 0 ]; then
    echo "Failed to start GG server"
    exit 32
fi

echo "Waiting for servers to start"
sleep 3

echo "Initializing repository cache"
if ! curl -X POST http://localhost:3031/repo/init \
  -H "Content-Type: application/json" \
  -d '{"repo_path": "/srv/git/repo.git"}'; then
    echo "Failed to initialize repo cache"
    exit 34
fi

echo "Server setup complete"
echo "SSH server running"
echo "GG server running on port 3031"
echo "Git repository initialized"
echo "Repository cache initialized"
echo "Waiting for client to upload rules configuration"

wait
