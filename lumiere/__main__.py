"""CLI entry point for Lumiere Viewer."""

from __future__ import annotations

import sys
from pathlib import Path

from PySide6.QtWidgets import QApplication

from .viewer_window import LumiereWindow


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    app = QApplication(sys.argv)
    app.setApplicationName("Lumiere Viewer")

    target = Path(args[0]) if args else None
    win = LumiereWindow(target)
    win.show()
    return app.exec()


if __name__ == "__main__":
    raise SystemExit(main())
