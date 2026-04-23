import os
import tempfile
from pathlib import Path

from pypdf import PdfReader, PdfWriter

from .models import MergeRangeError, PdfCmdError, PdfMergeRange


def merge_pdf(mergers: list[PdfMergeRange], output_path: Path) -> None:
    writer = PdfWriter()
    for merge_range in mergers:
        _append_range_to_writer(writer, merge_range)

    with output_path.open("wb") as output_file:
        writer.write(output_file)


def compress_pdf(source_path: Path, output_path: Path | None = None) -> tuple[int, int]:
    if not source_path.exists():
        raise FileNotFoundError(f"Incorrect path to input file '{source_path}'")

    destination = output_path or source_path
    source_size = source_path.stat().st_size
    temp_path = _temp_path_for(destination)

    try:
        reader = PdfReader(str(source_path))
        writer = PdfWriter()

        for page in reader.pages:
            writer.add_page(page)
            writer_page = writer.pages[-1]
            if writer_page.get_contents() is None:
                continue

            try:
                writer_page.compress_content_streams()
            except Exception:
                # Keep the page in output without compression if stream rewriting fails.
                continue

        with temp_path.open("wb") as file_buffer:
            writer.write(file_buffer)

        temp_path.replace(destination)
        destination_size = destination.stat().st_size
        return source_size, destination_size
    except Exception:
        if temp_path.exists():
            temp_path.unlink()
        raise


def _temp_path_for(destination: Path) -> Path:
    file_descriptor, temp_file_name = tempfile.mkstemp(
        dir=str(destination.parent),
        prefix=f".{destination.name}.",
        suffix=".tmp",
    )
    os.close(file_descriptor)
    return Path(temp_file_name)


def _append_range_to_writer(writer: PdfWriter, merge_range: PdfMergeRange) -> None:
    if not merge_range.path.exists():
        raise FileNotFoundError(f"Incorrect path to merge file '{merge_range.path}'")

    if not merge_range.has_page_window():
        writer.append(str(merge_range.path))
        return

    if merge_range.merge_start is None or merge_range.merge_end is None:
        raise PdfCmdError("Both range bounds are required when using page ranges")

    if merge_range.merge_start < 0 or merge_range.merge_end < 0:
        raise MergeRangeError(merge_range, "Merge ranges must be non-negative")

    if merge_range.merge_start >= merge_range.merge_end:
        raise MergeRangeError(merge_range)

    writer.append(
        str(merge_range.path),
        pages=(merge_range.merge_start, merge_range.merge_end),
    )
