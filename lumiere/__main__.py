"""CLI entry point for Lumiere Image Viewer with single-instance IPC."""

from __future__ import annotations

import sys
from pathlib import Path

from PySide6.QtWidgets import QApplication

from .ipc import SingleInstanceServer, try_send_to_existing
from .viewer_window import LumiereWindow


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    raw_arg = args[0].strip() if args else ""
    target_str = str(Path(raw_arg).resolve()) if raw_arg else ""

    app = QApplication(sys.argv)
    app.setApplicationName("Lumiere Viewer")

    if target_str and try_send_to_existing(target_str):
        return 0

    server = SingleInstanceServer(app)
    target = Path(target_str) if target_str else None
    win = LumiereWindow(target)
    server.open_requested.connect(win.open_from_ipc)
    win.show()
    rc = app.exec()
    server.close()
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
