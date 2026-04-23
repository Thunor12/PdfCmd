import argparse
import logging
import sys
from collections.abc import Sequence
from pathlib import Path

from .models import PdfCmdError, PdfMergeRange
from .pdf_ops import compress_pdf, merge_pdf


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="PdfCmd",
        description="A CLI tool to merge PDFs and compress PDF files",
    )
    parser.add_argument("-o", "--outputfile", type=Path, help="the output file")
    parser.add_argument("-m", "--merge", type=Path, nargs="+", help="the files to merge")
    parser.add_argument("-f", "--file", type=Path, help="a single file to compress")
    parser.add_argument(
        "-r",
        "--ranges",
        type=int,
        nargs="+",
        help="page ranges in pairs: start end for each input file",
    )
    parser.add_argument(
        "-c",
        "--compress",
        action="store_true",
        help="compress the merged output file",
    )
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    logging.getLogger("pypdf").setLevel(logging.ERROR)

    try:
        if args.merge:
            if args.outputfile is None:
                print("Need to specify an output file", file=sys.stderr)
                return 2

            if len(args.merge) <= 1:
                print("Need to select at least two files to merge", file=sys.stderr)
                return 2

            merge_ranges = parse_merge_ranges(args.merge, args.ranges)
            merge_pdf(merge_ranges, args.outputfile)

            if args.compress:
                before_size, after_size = compress_pdf(args.outputfile)
                print(format_compression_summary(before_size, after_size))
            return 0

        if args.file:
            if not args.compress:
                print("Use --compress with --file to compress a single PDF", file=sys.stderr)
                return 2
            compress_single_file(args.file, args.outputfile)
            return 0

        parser.print_help()
        return 0
    except (PdfCmdError, FileNotFoundError, OSError) as err:
        print(err, file=sys.stderr)
        return 1


def parse_merge_ranges(merge_files: list[Path], ranges: list[int] | None) -> list[PdfMergeRange]:
    if ranges is None:
        return [PdfMergeRange(path=file_path) for file_path in merge_files]

    if len(ranges) != 2 * len(merge_files):
        raise PdfCmdError("Did not specify all ranges to merge")

    merge_ranges: list[PdfMergeRange] = []
    for idx, file_path in enumerate(merge_files):
        start = ranges[2 * idx]
        end = ranges[(2 * idx) + 1]
        merge_ranges.append(PdfMergeRange(path=file_path, merge_start=start, merge_end=end))

    return merge_ranges


def compress_single_file(source_path: Path, output_path: Path | None) -> None:
    before_size, after_size = compress_pdf(source_path, output_path)
    print(format_compression_summary(before_size, after_size))


def format_compression_summary(before_size: int, after_size: int) -> str:
    delta = before_size - after_size
    pct = (delta / before_size * 100) if before_size else 0.0
    sign = "-" if delta >= 0 else "+"
    return (
        f"Compression result: {before_size} -> {after_size} bytes "
        f"({sign}{abs(delta)} bytes, {sign}{abs(pct):.2f}%)"
    )
