# PdfCmd

`PdfCmd` is a small command-line utility to merge PDF files and optionally compress the merged output.

## Requirements

- Python 3.10+

## Install

### Development install

```bash
python -m venv .venv
source .venv/bin/activate
pip install -e ".[dev]"
```

### Runtime-only install

```bash
pip install .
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

If compression fails, no file is written to the output path.

Use the legacy entrypoint if needed:

```bash
python main.py -m a.pdf b.pdf -o merged.pdf
```

## Local quality checks

```bash
make lint
make test
make typecheck
```

## Release flow

- Bump version in `pyproject.toml`.
- Add release notes to `CHANGELOG.md`.
- Create and push a version tag (`vX.Y.Z`).
- GitHub Actions validates the tag/version match and creates the release.