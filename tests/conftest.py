from collections.abc import Callable
from pathlib import Path

import pytest
from pypdf import PdfReader, PdfWriter


def create_pdf(path: Path, page_count: int) -> Path:
    writer = PdfWriter()
    for _ in range(page_count):
        writer.add_blank_page(width=300, height=300)

    with path.open("wb") as file_buffer:
        writer.write(file_buffer)

    return path


@pytest.fixture()
def sample_pdfs(tmp_path: Path) -> tuple[Path, Path]:
    first = create_pdf(tmp_path / "first.pdf", page_count=2)
    second = create_pdf(tmp_path / "second.pdf", page_count=3)
    return first, second


@pytest.fixture()
def read_page_count() -> Callable[[Path], int]:
    def _read_page_count(path: Path) -> int:
        return len(PdfReader(str(path)).pages)

    return _read_page_count
