"""Local-First per-folder sidecar state (.lumiere_state.json) for rotation, flip, and stars."""

from __future__ import annotations

import json
from dataclasses import asdict, dataclass
from pathlib import Path

STATE_FILENAME = ".lumiere_state.json"


@dataclass
class ImageState:
    rotation: int = 0
    flip_h: bool = False
    starred: bool = False

    def is_default(self) -> bool:
        return (self.rotation % 360) == 0 and not self.flip_h and not self.starred


class FolderStateStore:
    """Reads and persists non-destructive per-image viewer state per folder."""

    def __init__(self) -> None:
        self._cache: dict[Path, dict[str, dict]] = {}

    def _load_folder(self, folder: Path) -> dict[str, dict]:
        if folder in self._cache:
            return self._cache[folder]
        state_file = folder / STATE_FILENAME
        data: dict[str, dict] = {}
        if state_file.is_file():
            try:
                raw = json.loads(state_file.read_text(encoding="utf-8"))
                if isinstance(raw, dict):
                    data = raw
            except (OSError, ValueError):
                data = {}
        self._cache[folder] = data
        return data

    def get(self, path: Path) -> ImageState:
        folder_data = self._load_folder(path.parent)
        entry = folder_data.get(path.name)
        if not isinstance(entry, dict):
            return ImageState()
        return ImageState(
            rotation=int(entry.get("rotation", 0)) % 360,
            flip_h=bool(entry.get("flip_h", False)),
            starred=bool(entry.get("starred", False)),
        )

    def set(self, path: Path, state: ImageState) -> None:
        folder = path.parent
        folder_data = self._load_folder(folder)
        if state.is_default():
            folder_data.pop(path.name, None)
        else:
            folder_data[path.name] = asdict(state)
        state_file = folder / STATE_FILENAME
        try:
            if not folder_data:
                state_file.unlink(missing_ok=True)
            else:
                state_file.write_text(
                    json.dumps(folder_data, ensure_ascii=False, indent=2),
                    encoding="utf-8",
                )
        except OSError:
            pass
