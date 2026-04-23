.PHONY: fmt lint test build run

fmt:
	cargo fmt

lint:
	cargo clippy --all-targets --all-features -- -D warnings

test:
	cargo test

build:
	cargo build --release

run:
	cargo run -- $(ARGS)
