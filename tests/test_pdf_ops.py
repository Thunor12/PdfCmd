from pathlib import Path

import pytest
from pypdf import PdfWriter

from pdfcmd.models import MergeRangeError, PdfMergeRange
from pdfcmd.pdf_ops import compress_pdf, merge_pdf


def test_merge_pdf_merges_all_pages(sample_pdfs: tuple[Path, Path], read_page_count) -> None:
    first, second = sample_pdfs
    output = first.parent / "merged.pdf"

    merge_pdf([PdfMergeRange(first), PdfMergeRange(second)], output)

    assert output.exists()
    assert read_page_count(output) == 5


def test_merge_pdf_applies_ranges(sample_pdfs: tuple[Path, Path], read_page_count) -> None:
    first, second = sample_pdfs
    output = first.parent / "ranged.pdf"

    merge_pdf(
        [
            PdfMergeRange(first, merge_start=0, merge_end=1),
            PdfMergeRange(second, merge_start=1, merge_end=3),
        ],
        output,
    )

    assert read_page_count(output) == 3


def test_merge_pdf_rejects_invalid_ranges(sample_pdfs: tuple[Path, Path]) -> None:
    first, _ = sample_pdfs
    output = first.parent / "bad.pdf"

    with pytest.raises(MergeRangeError, match=str(first)):
        merge_pdf([PdfMergeRange(first, merge_start=2, merge_end=2)], output)


def test_merge_pdf_fails_for_missing_file(tmp_path: Path) -> None:
    output = tmp_path / "missing.pdf"

    with pytest.raises(FileNotFoundError):
        merge_pdf([PdfMergeRange(tmp_path / "does-not-exist.pdf")], output)


def test_compress_pdf_keeps_pdf_readable(sample_pdfs: tuple[Path, Path], read_page_count) -> None:
    first, _ = sample_pdfs

    compress_pdf(first)

    assert first.exists()
    assert read_page_count(first) == 2


def test_compress_pdf_sanitizes_when_internal_compression_fails(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source = tmp_path / "source.pdf"
    output = tmp_path / "output.pdf"

    writer = PdfWriter()
    writer.add_blank_page(width=100, height=100)
    with source.open("wb") as file_buffer:
        writer.write(file_buffer)

    def _raise(_self: object) -> None:
        raise AttributeError("indirect_reference")

    monkeypatch.setattr("pypdf._page.PageObject.compress_content_streams", _raise)

    compress_pdf(source, output)

    assert output.exists()
