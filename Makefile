# Convenience targets. Backend/frontend run natively; only Postgres + Redis run in Docker.
SHELL := /bin/bash

.PHONY: help up down db-reset migrate backend frontend test test-backend test-frontend validate fmt lint

help: ## List targets
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

up: ## Start Postgres + Redis (docker compose)
	docker compose up -d

down: ## Stop containers (keeps the DB volume)
	docker compose down

db-reset: ## Wipe the DB volume and start fresh containers (fresh DB => exactly 3 tasks for James)
	docker compose down -v
	docker compose up -d

migrate: ## Run migrations manually (needs sqlx-cli; the API also migrates on startup)
	cd backend && sqlx migrate run

backend: ## Run the API on :8080
	cd backend && cargo run

frontend: ## Run the Vite dev server on :5173
	cd frontend && npm run dev

test: test-backend test-frontend ## Run all tests

test-backend: ## cargo test (needs DATABASE_URL to a Postgres that allows CREATE DATABASE)
	cd backend && cargo test

test-frontend: ## vitest
	cd frontend && npm test

validate: ## Run the end-to-end curl walk-through against a running API
	./scripts/validate.sh

fmt: ## Format backend code
	cd backend && cargo fmt --all

lint: ## Clippy with warnings as errors
	cd backend && cargo clippy --all-targets -- -D warnings
