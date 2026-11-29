"""Single-instance local IPC (QLocalServer/QLocalSocket) for instant repeat opens."""

from __future__ import annotations

from PySide6.QtCore import QObject, Signal
from PySide6.QtNetwork import QLocalServer, QLocalSocket

SERVER_NAME = "lumiere_viewer_ipc_v1"


def try_send_to_existing(path_str: str, timeout_ms: int = 150) -> bool:
    """If an instance is already listening, send `path_str` and return True."""
    sock = QLocalSocket()
    sock.connectToServer(SERVER_NAME)
    if not sock.waitForConnected(timeout_ms):
        return False
    payload = (path_str + "\n").encode("utf-8")
    sock.write(payload)
    sock.flush()
    sock.waitForBytesWritten(timeout_ms)
    sock.disconnectFromServer()
    return True


class SingleInstanceServer(QObject):
    """Listens for newline-delimited file paths sent by secondary CLI invocations."""

    open_requested = Signal(str)

    def __init__(self, parent: QObject | None = None):
        super().__init__(parent)
        self._server = QLocalServer(self)
        self._buffers: dict[int, bytes] = {}
        # Clean up stale socket left by an unclean exit
        QLocalServer.removeServer(SERVER_NAME)
        self._listening = self._server.listen(SERVER_NAME)
        self._server.newConnection.connect(self._on_new_connection)

    @property
    def is_listening(self) -> bool:
        return self._listening

    def _on_new_connection(self) -> None:
        while self._server.hasPendingConnections():
            sock = self._server.nextPendingConnection()
            if sock is None:
                continue
            sid = id(sock)
            self._buffers[sid] = b""
            sock.readyRead.connect(lambda s=sock, k=sid: self._read_socket(s, k))
            sock.disconnected.connect(lambda s=sock, k=sid: self._cleanup_socket(s, k))

    def _read_socket(self, sock: QLocalSocket, sid: int) -> None:
        buf = self._buffers.get(sid, b"") + bytes(sock.readAll())
        if b"\n" not in buf:
            self._buffers[sid] = buf
            return
        lines, rest = buf.rsplit(b"\n", 1)
        self._buffers[sid] = rest
        for raw_line in lines.decode("utf-8", errors="ignore").splitlines():
            line = raw_line.strip()
            if line:
                self.open_requested.emit(line)
        sock.disconnectFromServer()

    def _cleanup_socket(self, sock: QLocalSocket, sid: int) -> None:
        rem = self._buffers.pop(sid, b"").decode("utf-8", errors="ignore").strip()
        if rem:
            self.open_requested.emit(rem)
        sock.deleteLater()

    def close(self) -> None:
        self._server.close()
        QLocalServer.removeServer(SERVER_NAME)
