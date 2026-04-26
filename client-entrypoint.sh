#!/bin/bash

set -e

echo "Client container starting"

echo "Generating SSH key pair for client"
if ! ssh-keygen -t rsa -b 2048 -f /root/.ssh/id_rsa -N "" -C "git-client-$(hostname)"; then
    echo "Failed to generate SSH key"
    exit 1
fi

echo "SSH key generated"

echo "Waiting for server to be ready"
timeout=60
while [ $timeout -gt 0 ]; do
    if curl -f http://git-server:3031/hello -X POST -d '{"command": "test"}' -H "Content-Type: application/json" >/dev/null 2>&1; then
        echo "Server is responding"
        break
    fi
    sleep 1
    ((timeout--))
done

if [ $timeout -gt 0 ]; then
    echo "Server health check passed"

    echo "Waiting for server to be ready"
    sleep 5

    echo "Registering SSH key with server whitelist"
    pub_key=$(cat /root/.ssh/id_rsa.pub)

    whitelist_success=false
    for attempt in 1 2 3; do
        response=$(curl -s -X POST http://git-server:3031/whitelist/add \
            -H "Content-Type: application/json" \
            -d "{\"ssh_key\": \"$pub_key\", \"role\": \"role2\"}" \
            -w "%{http_code}" \
            -o /tmp/whitelist_response.txt)

        if [ "$response" = "200" ]; then
            echo "SSH key registered with whitelist"
            whitelist_success=true
            break
        else
            echo "Failed to register SSH key with whitelist (HTTP: $response) - attempt $attempt"
            if [ -f /tmp/whitelist_response.txt ]; then
                echo "Response: $(cat /tmp/whitelist_response.txt)"
            fi
            if [ $attempt -lt 3 ]; then
                echo "Retrying in 2 seconds"
                sleep 2
            fi
        fi
    done

    if [ "$whitelist_success" = false ]; then
        echo "Failed to register SSH key with whitelist after 3 attempts"
        exit 4
    fi

    echo "Uploading rules configuration to server"
    rules_success=false
    for attempt in 1 2 3; do
        response=$(curl -s -X POST http://git-server:3031/rules/upload \
            -H "Content-Type: application/json" \
            -d @/app/rules.json \
            -w "%{http_code}" \
            -o /tmp/rules_response.txt)

        if [ "$response" = "200" ]; then
            echo "Rules configuration uploaded"
            rules_success=true
            break
        else
            echo "Failed to upload rules configuration (HTTP: $response) - attempt $attempt"
            if [ -f /tmp/rules_response.txt ]; then
                echo "Response: $(cat /tmp/rules_response.txt)"
            fi
            if [ $attempt -lt 3 ]; then
                echo "Retrying in 2 seconds"
                sleep 2
            fi
        fi
    done

    if [ "$rules_success" = false ]; then
        echo "Failed to upload rules configuration after 3 attempts"
        exit 6
    fi

else
    echo "Timeout waiting for server to be ready"
    exit 5
fi

echo "Starting Git clone test"
exec /app/test-clone.sh
