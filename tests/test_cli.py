from pathlib import Path

from pdfcmd.cli import main
from pdfcmd.models import PdfCmdError


def test_main_prints_help_without_merge(capsys) -> None:
    exit_code = main([])
    captured = capsys.readouterr()

    assert exit_code == 0
    assert "usage:" in captured.out


def test_main_requires_output_when_merging(sample_pdfs: tuple[Path, Path], capsys) -> None:
    first, second = sample_pdfs

    exit_code = main(["-m", str(first), str(second)])
    captured = capsys.readouterr()

    assert exit_code == 2
    assert "Need to specify an output file" in captured.err


def test_main_merges_and_compresses(sample_pdfs: tuple[Path, Path], read_page_count) -> None:
    first, second = sample_pdfs
    output = first.parent / "merged-compressed.pdf"

    exit_code = main(
        ["-m", str(first), str(second), "-o", str(output), "--compress"],
    )

    assert exit_code == 0
    assert read_page_count(output) == 5


def test_main_validates_ranges_count(sample_pdfs: tuple[Path, Path], capsys) -> None:
    first, second = sample_pdfs
    output = first.parent / "merged.pdf"

    exit_code = main(["-m", str(first), str(second), "-o", str(output), "-r", "0", "2"])
    captured = capsys.readouterr()

    assert exit_code == 1
    assert "Did not specify all ranges to merge" in captured.err


def test_main_compresses_single_file_in_place(
    sample_pdfs: tuple[Path, Path], read_page_count
) -> None:
    first, _ = sample_pdfs

    exit_code = main(["-f", str(first), "--compress"])

    assert exit_code == 0
    assert read_page_count(first) == 2


def test_main_compresses_single_file_to_output(
    sample_pdfs: tuple[Path, Path], read_page_count, capsys
) -> None:
    first, _ = sample_pdfs
    output = first.parent / "compressed-copy.pdf"

    exit_code = main(["-f", str(first), "-o", str(output), "--compress"])
    captured = capsys.readouterr()

    assert exit_code == 0
    assert output.exists()
    assert read_page_count(output) == 2
    assert "Compression result:" in captured.out


def test_main_requires_compress_flag_for_single_file(
    sample_pdfs: tuple[Path, Path], capsys
) -> None:
    first, _ = sample_pdfs

    exit_code = main(["-f", str(first)])
    captured = capsys.readouterr()

    assert exit_code == 2
    assert "Use --compress with --file" in captured.err


def test_main_single_file_compress_failure_does_not_create_output(
    sample_pdfs: tuple[Path, Path], monkeypatch, capsys
) -> None:
    first, _ = sample_pdfs
    output = first.parent / "should-not-exist.pdf"

    def _raise_compression_error(_source: Path, _output: Path | None = None) -> None:
        raise PdfCmdError("compression failed")

    monkeypatch.setattr("pdfcmd.cli.compress_pdf", _raise_compression_error)

    exit_code = main(["-f", str(first), "-o", str(output), "--compress"])
    captured = capsys.readouterr()

    assert exit_code == 1
    assert "compression failed" in captured.err
    assert not output.exists()
