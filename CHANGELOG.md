# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Modern `src` package layout and `pyproject.toml` packaging metadata.
- `pdfcmd` console script entrypoint and compatibility wrapper in `main.py`.
- Test suite for merge, range validation, and CLI behavior.
- Lint, format, and type-check configuration with `ruff` and `mypy`.
- Benchmark script for merge/compress performance smoke checks.
- GitHub Actions CI and release workflows.

### Changed
- Migrated PDF dependency from `PyPDF2` to `pypdf`.
- Improved CLI error handling and validation logic.
