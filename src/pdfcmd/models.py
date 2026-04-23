from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class PdfMergeRange:
    path: Path
    merge_start: int | None = None
    merge_end: int | None = None

    def has_page_window(self) -> bool:
        return self.merge_start is not None and self.merge_end is not None


class PdfCmdError(Exception):
    """Base exception for expected CLI errors."""


class MergeRangeError(PdfCmdError):
    def __init__(self, pdf_merge_range: PdfMergeRange, message: str | None = None) -> None:
        self.pdf_merge_range = pdf_merge_range
        self.message = message or "Specified a wrong merge range"
        super().__init__(self.message)

    def __str__(self) -> str:
        return (
            f"{self.message} for path {self.pdf_merge_range.path}: "
            f"{self.pdf_merge_range.merge_start} >= {self.pdf_merge_range.merge_end}"
        )
