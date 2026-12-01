use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

fn port_file_path() -> PathBuf {
    std::env::temp_dir().join("lumiere-viewer-ipc.port")
}

/// Attempts to forward `path` to an already running instance.
/// Returns `true` if another instance accepted the message.
pub fn try_send_to_existing(path: Option<&Path>) -> bool {
    let Ok(raw) = std::fs::read_to_string(port_file_path()) else {
        return false;
    };
    let Ok(port) = raw.trim().parse::<u16>() else {
        return false;
    };
    let addr = format!("127.0.0.1:{}", port);
    let Ok(mut stream) = TcpStream::connect_timeout(
        &addr.parse().expect("valid loopback addr"),
        Duration::from_millis(120),
    ) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
    let payload = match path {
        Some(p) => {
            let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            format!("{}\n", abs.to_string_lossy())
        }
        None => "FOCUS\n".to_string(),
    };
    stream.write_all(payload.as_bytes()).is_ok()
}

/// Starts a background loopback listener for incoming file-open requests.
pub fn start_listener(ctx: egui_ctx_wake::WakeHandle) -> Option<Receiver<Option<PathBuf>>> {
    let listener = TcpListener::bind("127.0.0.1:0").ok()?;
    let port = listener.local_addr().ok()?.port();
    let _ = std::fs::write(port_file_path(), port.to_string());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            if reader.read_line(&mut line).is_ok() {
                let trimmed = line.trim();
                let msg = if trimmed.is_empty() || trimmed == "FOCUS" {
                    None
                } else {
                    Some(PathBuf::from(trimmed))
                };
                if tx.send(msg).is_ok() {
                    ctx.wake();
                }
            }
        }
    });
    Some(rx)
}

pub mod egui_ctx_wake {
    use eframe::egui;

    #[derive(Clone)]
    pub struct WakeHandle(pub egui::Context);

    impl WakeHandle {
        pub fn wake(&self) {
            self.0.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_file_is_in_temp_dir() {
        let p = port_file_path();
        assert!(p.ends_with("lumiere-viewer-ipc.port"));
    }
}
