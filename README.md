# PdfCmd

`PdfCmd` is a Rust command-line utility to merge PDF files and compress PDFs.

## Requirements

- Rust toolchain (stable)

## Install

### Build from source

```bash
cargo build --release
```

The binary will be available at:

```bash
./target/release/pdfcmd
```

## Usage

Merge two or more files:

```bash
pdfcmd -m one.pdf two.pdf -o merged.pdf
```

Merge with explicit page ranges (`start end` pair for each file):

```bash
pdfcmd -m a.pdf b.pdf -r 0 2 1 3 -o merged.pdf
```

Merge and compress output:

```bash
pdfcmd -m a.pdf b.pdf -o merged.pdf --compress
```

Compress a single PDF in place:

```bash
pdfcmd -f input.pdf --compress
```

Compress a single PDF and write to another file:

```bash
pdfcmd -f input.pdf -o compressed.pdf --compress
```

Compression prints exact byte delta and percent gain.

## Local quality checks

```bash
make fmt
make lint
make test
make build
```

## Release flow

- Bump version in `Cargo.toml`.
- Add release notes to `CHANGELOG.md`.
- Create and push a version tag (`vX.Y.Z`).
- GitHub Actions validates the tag/version match and creates the release.