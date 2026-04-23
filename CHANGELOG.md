# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Full Rust CLI implementation in `src/main.rs`.
- Rust-native build and quality commands (`cargo fmt`, `cargo clippy`, `cargo test`).
- Compression result reporting with exact byte and percentage delta.
- Atomic output writes for compression operations.
- Rust CI and release workflows.

### Changed
- Replaced the Python implementation with a Rust implementation.
- Migrated release/version source of truth from `pyproject.toml` to `Cargo.toml`.
