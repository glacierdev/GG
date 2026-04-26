#!/bin/bash

echo "Docker rebuild script"
echo ""

show_usage() {
    echo "Usage: ./rebuild.sh [option]"
    echo ""
    echo "Options:"
    echo "  all        - Rebuild everything (server + client)"
    echo "  server     - Rebuild only server container"
    echo "  client     - Rebuild only client container"
    echo "  force      - Force rebuild without cache (clearing all Docker cache)"
    echo ""
    echo "Examples:"
    echo "  ./rebuild.sh all        # Full rebuild after changing dockers scripts code"
    echo "  ./rebuild.sh server     # After changing git-custom/ or rust-server/"
    echo "  ./rebuild.sh client     # After changing client scripts"
    echo "  ./rebuild.sh force      # Complete clean rebuild"
}

cleanup_containers() {
    echo "Cleaning up existing containers and volumes"
    docker-compose down -v 2>/dev/null
    echo "Cleanup complete"
    echo ""
}

rebuild_all() {
    echo "Rebuilding all containers"
    cleanup_containers
    docker-compose build --no-cache
    echo "All containers rebuilt"
}

rebuild_server() {
    echo "Rebuilding server container"
    cleanup_containers
    docker-compose build --no-cache server
    echo "Server container rebuilt"
}

rebuild_client() {
    echo "Rebuilding client container"
    cleanup_containers
    docker-compose build --no-cache client
    echo "Client container rebuilt"
}

rebuild_force() {
    echo "Force rebuilding"
    cleanup_containers
    echo "Removing all unused Docker images"
    docker system prune -f
    docker-compose build --no-cache --pull
    echo "Force rebuild complete"
}

case "${1:-all}" in
    "all")
        rebuild_all
        ;;
    "server")
        rebuild_server
        ;;
    "client")
        rebuild_client
        ;;
    "force")
        rebuild_force
        ;;
    "help"|"-h"|"--help")
        show_usage
        exit 0
        ;;
    *)
        echo "Unknown option: $1"
        echo ""
        show_usage
        exit 1
        ;;
esac

echo ""
echo "Run: ./run-test.sh"
