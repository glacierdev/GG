#!/bin/bash

set -e

echo "Running git server test"
echo ""

echo "Cleaning up previous test runs"
if ! docker compose down -v; then
    echo "Failed to clean up previous test runs"
    exit 40
fi

echo ""
echo "Starting containers"
docker compose up --build &
COMPOSE_PID=$!
if [ $? -ne 0 ]; then
    echo "Failed to start containers"
    exit 41
fi

echo "Waiting for containers to be created"
timeout=120
counter=0
while ! docker ps -q --filter "name=git-client" | grep -q .; do
    sleep 1
    counter=$((counter + 1))
    if [ $counter -ge $timeout ]; then
        echo "Timeout waiting for containers to be created"
        docker compose down
        exit 42
    fi
done

echo "Waiting for client to complete"

timeout=300
start_time=$(date +%s)
while true; do
    current_time=$(date +%s)
    elapsed=$((current_time - start_time))

    if [ $elapsed -ge $timeout ]; then
        echo "Timeout waiting for client to complete"
        docker compose down
        exit 43
    fi

    if docker ps -a --format "table {{.Names}}\t{{.Status}}" | grep -q "git-client"; then
        CLIENT_STATUS=$(docker ps -a --format "{{.Status}}" --filter "name=git-client")
        echo "Client status: $CLIENT_STATUS"

        if echo "$CLIENT_STATUS" | grep -q "Exited"; then
            CLIENT_EXIT_CODE=$(docker inspect git-client --format='{{.State.ExitCode}}' 2>/dev/null)
            echo "Client container completed with exit code: $CLIENT_EXIT_CODE"
            break
        fi
    else
        echo "Client container not found"
        docker compose down
        exit 44
    fi

    sleep 3
done

echo ""
echo "Test result"
if [ "$CLIENT_EXIT_CODE" = "0" ]; then
    echo "Client test passed"
    echo "Git clone successful"
else
    echo "Client test failed (exit code: $CLIENT_EXIT_CODE)"
fi

echo ""
echo "Stopping containers"
if ! docker compose down; then
    echo "Failed to stop containers cleanly"
fi

echo ""
if [ "$CLIENT_EXIT_CODE" = "0" ]; then
    echo "All tests passed"
    exit 0
else
    echo "Test failed with client error (exit code: $CLIENT_EXIT_CODE)"
    exit "$CLIENT_EXIT_CODE"
fi
