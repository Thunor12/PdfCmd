"""Lightweight benchmark for merge and compress workflows."""

from __future__ import annotations

import tempfile
import time
from pathlib import Path

from pypdf import PdfWriter

from pdfcmd.models import PdfMergeRange
from pdfcmd.pdf_ops import compress_pdf, merge_pdf


def create_pdf(path: Path, page_count: int) -> Path:
    writer = PdfWriter()
    for _ in range(page_count):
        writer.add_blank_page(width=300, height=300)

    with path.open("wb") as file_buffer:
        writer.write(file_buffer)

    return path


def benchmark_case(file_count: int, pages_per_file: int) -> tuple[float, float]:
    with tempfile.TemporaryDirectory() as tmpdir:
        base = Path(tmpdir)
        input_files = [
            create_pdf(base / f"input-{idx}.pdf", page_count=pages_per_file)
            for idx in range(file_count)
        ]
        output = base / "merged.pdf"

        merge_start = time.perf_counter()
        merge_pdf([PdfMergeRange(path=f) for f in input_files], output)
        merge_elapsed = time.perf_counter() - merge_start

        compress_start = time.perf_counter()
        compress_pdf(output)
        compress_elapsed = time.perf_counter() - compress_start

        return merge_elapsed, compress_elapsed


def main() -> int:
    cases = {
        "small": (2, 1),
        "medium": (3, 8),
        "large": (4, 30),
    }

    print("PdfCmd benchmark")
    print("================")
    for case_name, (file_count, pages_per_file) in cases.items():
        merge_elapsed, compress_elapsed = benchmark_case(file_count, pages_per_file)
        print(
            f"{case_name:>6} | files={file_count} pages/file={pages_per_file:>2} "
            f"| merge={merge_elapsed:.4f}s compress={compress_elapsed:.4f}s"
        )

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
