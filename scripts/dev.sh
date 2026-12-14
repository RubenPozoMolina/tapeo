#!/bin/bash
# Development helper script for Tapeo

set -e

case "$1" in
    start)
        echo "Starting development environment..."
        docker compose up -d postgres
        echo "Waiting for PostgreSQL to be ready..."
        sleep 5
        echo ""
        echo "To run the application locally:"
        echo "  1. Configure .env file (copy from .env.example)"
        echo "  2. cargo run --release"
        echo ""
        echo "Or use hot-reload:"
        echo "  cargo watch -x run"
        ;;
    
    stop)
        echo "Stopping development environment..."
        docker compose down
        ;;
    
    logs)
        docker compose logs -f "$2"
        ;;
    
    test)
        echo "Running tests..."
        cargo test "$2"
        ;;
    
    smoke)
        echo "Running smoke tests..."
        ./scripts/smoke-test.sh
        ;;
    
    shell)
        echo "Starting database shell..."
        docker compose exec postgres psql -U tapeo -d tapeo
        ;;
    
    migrations)
        echo "Checking migrations..."
        docker compose exec postgres psql -U tapeo -d tapeo -c "SELECT * FROM schema_migrations ORDER BY applied_at DESC LIMIT 10;"
        ;;
    
    *)
        echo "Tapeo Development Helper"
        echo ""
        echo "Usage: $0 <command>"
        echo ""
        echo "Commands:"
        echo "  start     Start PostgreSQL container"
        echo "  stop      Stop all containers"
        echo "  logs      View container logs"
        echo "  test      Run Rust tests"
        echo "  smoke     Run end-to-end smoke tests"
        echo "  shell     Open PostgreSQL shell"
        echo "  migrations  Check migration status"
        echo ""
        echo "Examples:"
        echo "  $0 start          # Start PostgreSQL"
        echo "  $0 shell          # Database shell"
        echo "  $0 test -- --nocapture  # Run tests with output"
        ;;
esac
