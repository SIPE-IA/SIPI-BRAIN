.DEFAULT_GOAL := help
.PHONY: help install build dev start stop restart status test check clean rebuild \
        dev-ui dev-backend ayuda instalar sync compilar up run ejecutar \
        ui web web-dev server api servidor limpiar lint

NPM := npm --prefix frontend
DEV := node scripts/dev.mjs
export SIPIBRAIN_MAKE := $(MAKE)

help:
	@echo make install                 Install locked Rust and Vue dependencies
	@echo make build                   Build backend and frontend
	@echo make dev                     Run API on 8080 and Vite on 5173
	@echo make dev-backend / dev-ui    Run only one component
	@echo make start                   Serve the built application on 8080
	@echo make stop / restart          Stop this worktree / stop then run dev
	@echo make status                  Check the shared ports
	@echo make test / check / clean    Test, type-check, or clean build output

install:
	cargo fetch --locked --manifest-path backend/Cargo.toml
	$(NPM) ci

build:
	cargo build --locked --manifest-path backend/Cargo.toml --target-dir backend/target
	$(NPM) run build

dev start dev-backend dev-ui:
	$(DEV) $@

stop status:
	$(DEV) $@

restart:
	$(MAKE) stop
	$(MAKE) dev

test:
	cargo test --locked --manifest-path backend/Cargo.toml
	$(NPM) test -- --run

check:
	cargo check --locked --manifest-path backend/Cargo.toml --all-targets
	$(NPM) run typecheck

clean:
	cargo clean --manifest-path backend/Cargo.toml
	node -e "require('node:fs').rmSync('frontend/dist', {recursive:true, force:true})"

.NOTPARALLEL: rebuild
ayuda: help
instalar: install
sync: install
compilar: build
up: dev
run: dev
ejecutar: dev
ui web web-dev: dev-ui
server api servidor: dev-backend
limpiar: clean
lint: check
rebuild: clean build
