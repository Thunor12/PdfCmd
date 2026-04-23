# Baseline Behavior and Fixtures

This document records the expected CLI behavior used to preserve compatibility during modernization.

## Core behavior baseline

- The CLI is merge-focused: without `--merge`, it prints help and exits successfully.
- Merging requires at least two input files.
- `--outputfile` is required whenever `--merge` is used.
- `--ranges` must contain exactly two integers per merged file.
- Invalid ranges (`start >= end`) fail with a descriptive message.
- Missing source files fail with a descriptive error.
- `--compress` rewrites the merged output with compressed content streams.

## Representative fixtures strategy

Tests and benchmarks generate PDFs on demand instead of committing binary fixtures:

- `small`: 1 page per file (argument/flow correctness)
- `medium`: 5-10 pages per file (normal use case)
- `large`: 30+ pages per file (performance smoke checks)

Generated fixtures are deterministic and isolated per test run via temporary directories.
