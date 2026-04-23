PYTHON ?= python

.PHONY: lint format test typecheck build benchmark

lint:
	$(PYTHON) -m ruff check src tests scripts

format:
	$(PYTHON) -m ruff format src tests scripts

test:
	$(PYTHON) -m pytest

typecheck:
	$(PYTHON) -m mypy

build:
	$(PYTHON) -m build

benchmark:
	$(PYTHON) scripts/benchmark.py
