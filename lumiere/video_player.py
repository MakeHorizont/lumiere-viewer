"""Telegram-inspired video player with Qt6 QMediaPlayer + FFmpeg frame capture & fallback."""

from __future__ import annotations

import shutil
import subprocess
import tempfile
from pathlib import Path

from PySide6.QtCore import QUrl, Signal
from PySide6.QtMultimedia import QAudioOutput, QMediaPlayer
from PySide6.QtMultimediaWidgets import QVideoWidget
from PySide6.QtWidgets import QVBoxLayout, QWidget


class VideoPlayerWidget(QWidget):
    """Video playback surface with speed, mute, frame-step, and FFmpeg frame export."""

    position_changed = Signal(int, int)  # pos_ms, duration_ms
    state_changed = Signal(bool)  # is_playing
    media_error = Signal(str)

    def __init__(self, parent: QWidget | None = None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        self._video_widget = QVideoWidget(self)
        self._video_widget.setStyleSheet("background-color: #000000;")
        layout.addWidget(self._video_widget)

        self._audio = QAudioOutput(self)
        self._audio.setVolume(0.85)

        self._player = QMediaPlayer(self)
        self._player.setAudioOutput(self._audio)
        self._player.setVideoOutput(self._video_widget)

        self._current_path: Path | None = None
        self._remux_fallback_tried = False
        self._temp_files: list[Path] = []

        self._player.positionChanged.connect(self._on_pos)
        self._player.durationChanged.connect(self._on_dur)
        self._player.playbackStateChanged.connect(self._on_state)
        self._player.errorOccurred.connect(self._on_error)

    def load(self, path: Path, autoplay: bool = True) -> None:
        self._current_path = path
        self._remux_fallback_tried = False
        self._player.setSource(QUrl.fromLocalFile(str(path)))
        if autoplay:
            self._player.play()

    def stop(self) -> None:
        self._player.stop()
        self._player.setSource(QUrl())

    def toggle_play(self) -> None:
        if self._player.playbackState() == QMediaPlayer.PlaybackState.PlayingState:
            self._player.pause()
        else:
            self._player.play()

    def is_playing(self) -> bool:
        return self._player.playbackState() == QMediaPlayer.PlaybackState.PlayingState

    def seek(self, ms: int) -> None:
        self._player.setPosition(max(0, min(ms, self._player.duration())))

    def step_frame(self, direction: int) -> None:
        """Approximate frame-by-frame step (~33ms)."""
        if self.is_playing():
            self._player.pause()
        self.seek(self._player.position() + direction * 33)

    def set_volume(self, vol_0_to_100: int) -> None:
        self._audio.setVolume(max(0.0, min(1.0, vol_0_to_100 / 100.0)))
        if vol_0_to_100 > 0 and self._audio.isMuted():
            self._audio.setMuted(False)

    def volume(self) -> int:
        return int(round(self._audio.volume() * 100))

    def toggle_mute(self) -> bool:
        muted = not self._audio.isMuted()
        self._audio.setMuted(muted)
        return muted

    def is_muted(self) -> bool:
        return self._audio.isMuted()

    def set_speed(self, rate: float) -> None:
        self._player.setPlaybackRate(rate)

    def speed(self) -> float:
        return self._player.playbackRate()

    def capture_frame_png(self, out_path: Path) -> bool:
        """Use ffmpeg to extract the exact current timestamp frame losslessly as PNG."""
        if not self._current_path:
            return False
        ffmpeg = shutil.which("ffmpeg")
        if not ffmpeg:
            return False
        pos_sec = self._player.position() / 1000.0
        proc = subprocess.run(
            [
                ffmpeg,
                "-y",
                "-v",
                "error",
                "-ss",
                f"{pos_sec:.3f}",
                "-i",
                str(self._current_path),
                "-frames:v",
                "1",
                str(out_path),
            ],
            capture_output=True,
            timeout=10,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        return proc.returncode == 0 and out_path.exists()

    def _on_pos(self, pos: int) -> None:
        self.position_changed.emit(pos, self._player.duration())

    def _on_dur(self, dur: int) -> None:
        self.position_changed.emit(self._player.position(), dur)

    def _on_state(self, state: QMediaPlayer.PlaybackState) -> None:
        self.state_changed.emit(state == QMediaPlayer.PlaybackState.PlayingState)

    def _on_error(self, _err, err_str: str) -> None:
        # Automatic FFmpeg remux fallback for exotic MKV/AVI/streams
        if not self._remux_fallback_tried and self._current_path:
            ffmpeg = shutil.which("ffmpeg")
            if ffmpeg:
                self._remux_fallback_tried = True
                tmp = (
                    Path(tempfile.gettempdir())
                    / f"lumiere_remux_{self._current_path.stem}.mp4"
                )
                proc = subprocess.run(
                    [
                        ffmpeg,
                        "-y",
                        "-v",
                        "error",
                        "-i",
                        str(self._current_path),
                        "-c:v",
                        "copy",
                        "-c:a",
                        "aac",
                        "-movflags",
                        "+faststart",
                        str(tmp),
                    ],
                    capture_output=True,
                    timeout=20,
                    creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                )
                if proc.returncode == 0 and tmp.exists():
                    self._temp_files.append(tmp)
                    self._player.setSource(QUrl.fromLocalFile(str(tmp)))
                    self._player.play()
                    return
        self.media_error.emit(err_str or "Playback error")

    def cleanup(self) -> None:
        self.stop()
        for p in self._temp_files:
            try:
                p.unlink(missing_ok=True)
            except Exception:
                pass
        self._temp_files.clear()
