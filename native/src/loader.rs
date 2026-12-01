use eframe::egui::ColorImage;
use image::ImageReader;
use std::cmp::Ordering;
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "apng", "webp", "gif", "avif", "heic", "heif", "jxl",
    "svg", "bmp", "dib", "ico", "cur", "tiff", "tif", "tga", "pnm", "ppm", "pgm", "pbm",
];

pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut ia, mut ib) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ia.peek(), ib.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut na = 0u64;
                while let Some(&c) = ia.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    na = na.saturating_mul(10).saturating_add((c as u8 - b'0') as u64);
                    ia.next();
                }
                let mut nb = 0u64;
                while let Some(&c) = ib.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    nb = nb.saturating_mul(10).saturating_add((c as u8 - b'0') as u64);
                    ib.next();
                }
                match na.cmp(&nb) {
                    Ordering::Equal => {}
                    ord => return ord,
                }
            }
            (Some(ca), Some(cb)) => {
                let la = ca.to_ascii_lowercase();
                let lb = cb.to_ascii_lowercase();
                match la.cmp(&lb) {
                    Ordering::Equal => {
                        ia.next();
                        ib.next();
                    }
                    ord => return ord,
                }
            }
        }
    }
}

pub fn scan_folder(target: &Path) -> (Vec<PathBuf>, usize) {
    let target_abs = fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let folder = if target_abs.is_dir() {
        target_abs.clone()
    } else {
        match target_abs.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        }
    };
    let mut files: Vec<PathBuf> = fs::read_dir(&folder)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_supported_image(p))
        .collect();

    files.sort_by(|a, b| {
        let na = a.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let nb = b.file_name().and_then(|s| s.to_str()).unwrap_or("");
        natural_cmp(na, nb)
    });

    let idx = if target_abs.is_file() {
        files
            .iter()
            .position(|p| {
                fs::canonicalize(p).map(|cp| cp == target_abs).unwrap_or(false)
                    || p.file_name() == target_abs.file_name()
            })
            .unwrap_or(0)
    } else {
        0
    };
    (files, idx)
}

pub fn decode_image(path: &Path) -> Result<ColorImage, String> {
    let orient = read_exif(path).orientation;
    if let Ok(reader) = ImageReader::open(path) {
        if let Ok(reader) = reader.with_guessed_format() {
            if let Ok(dyn_img) = reader.decode() {
                let oriented = apply_exif_orientation(dyn_img, orient);
                let rgba = oriented.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                return Ok(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()));
            }
        }
    }

    // FFmpeg fallback for AVIF / HEIC / JXL / SVG / RAW
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png", "-"]);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    if let Ok(out) = cmd.output() {
        if out.status.success() && !out.stdout.is_empty() {
            if let Ok(dyn_img) = image::load_from_memory_with_format(&out.stdout, image::ImageFormat::Png) {
                let rgba = dyn_img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                return Ok(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()));
            }
        }
    }

    Err(format!(
        "Cannot decode {}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
    ))
}

#[derive(Clone, Debug, Default)]
pub struct ExifInfo {
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub exposure: Option<String>,
    pub aperture: Option<String>,
    pub iso: Option<String>,
    pub focal: Option<String>,
    pub date: Option<String>,
    pub orientation: u32,
}

fn clean_exif_str(s: &str) -> Option<String> {
    let t = s.trim().trim_matches('"').trim();
    if t.is_empty() { None } else { Some(t.to_string()) }
}

pub fn read_exif(path: &Path) -> ExifInfo {
    let mut info = ExifInfo { orientation: 1, ..Default::default() };
    let Ok(file) = fs::File::open(path) else { return info; };
    let mut buf = std::io::BufReader::new(file);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut buf) else { return info; };

    let get_str = |tag: exif::Tag| -> Option<String> {
        exif.get_field(tag, exif::In::PRIMARY)
            .and_then(|f| clean_exif_str(&f.display_value().with_unit(&exif).to_string()))
    };

    if let Some(f) = exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY) {
        if let Some(v) = f.value.get_uint(0) {
            info.orientation = v;
        }
    }
    let make = get_str(exif::Tag::Make);
    let model = get_str(exif::Tag::Model);
    info.camera = match (make, model) {
        (Some(mk), Some(md)) => {
            if md.to_lowercase().starts_with(&mk.to_lowercase()) {
                Some(md)
            } else {
                Some(format!("{} {}", mk, md))
            }
        }
        (None, Some(md)) => Some(md),
        (Some(mk), None) => Some(mk),
        _ => None,
    };
    info.lens = get_str(exif::Tag::LensModel);
    info.exposure = get_str(exif::Tag::ExposureTime);
    info.aperture = get_str(exif::Tag::FNumber);
    info.iso = get_str(exif::Tag::PhotographicSensitivity);
    info.focal = get_str(exif::Tag::FocalLength);
    info.date = get_str(exif::Tag::DateTimeOriginal).or_else(|| get_str(exif::Tag::DateTime));
    info
}

fn apply_exif_orientation(img: image::DynamicImage, orient: u32) -> image::DynamicImage {
    match orient {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

pub struct DecodedPayload {
    pub path: PathBuf,
    pub result: Result<ColorImage, String>,
    pub is_thumb: bool,
}

pub struct AsyncLoader {
    tx: Sender<DecodedPayload>,
    pub rx: Receiver<DecodedPayload>,
    pending: HashSet<(PathBuf, bool)>,
    queue: VecDeque<(PathBuf, bool)>,
    active_workers: usize,
    max_workers: usize,
    lru: VecDeque<(PathBuf, ColorImage, usize)>,
    total_bytes: usize,
    max_bytes: usize,
}

impl AsyncLoader {
    pub fn new(max_bytes: usize) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            pending: HashSet::new(),
            queue: VecDeque::new(),
            active_workers: 0,
            max_workers: 4,
            lru: VecDeque::new(),
            total_bytes: 0,
            max_bytes,
        }
    }

    pub fn get_cached(&mut self, path: &Path) -> Option<ColorImage> {
        if let Some(pos) = self.lru.iter().position(|(p, _, _)| p == path) {
            let item = self.lru.remove(pos).unwrap();
            let img = item.1.clone();
            self.lru.push_back(item);
            return Some(img);
        }
        None
    }

    pub fn insert_cache(&mut self, path: PathBuf, img: ColorImage) {
        let bytes = img.pixels.len() * 4;
        if let Some(pos) = self.lru.iter().position(|(p, _, _)| p == &path) {
            let old = self.lru.remove(pos).unwrap();
            self.total_bytes = self.total_bytes.saturating_sub(old.2);
        }
        self.lru.push_back((path, img, bytes));
        self.total_bytes += bytes;
        while self.total_bytes > self.max_bytes && self.lru.len() > 1 {
            if let Some(old) = self.lru.pop_front() {
                self.total_bytes = self.total_bytes.saturating_sub(old.2);
            }
        }
    }

    pub fn request(&mut self, path: PathBuf, is_thumb: bool) {
        let key = (path, is_thumb);
        if self.pending.contains(&key) {
            return;
        }
        self.pending.insert(key.clone());
        self.queue.push_back(key);
        self.pump_queue();
    }

    fn pump_queue(&mut self) {
        while self.active_workers < self.max_workers {
            let Some((path, is_thumb)) = self.queue.pop_front() else {
                break;
            };
            self.active_workers += 1;
            let tx = self.tx.clone();
            thread::spawn(move || {
                let result = decode_image(&path).map(|img| {
                    if is_thumb && (img.size[0] > 160 || img.size[1] > 120) {
                        let dyn_img = image::DynamicImage::ImageRgba8(
                            image::RgbaImage::from_raw(
                                img.size[0] as u32,
                                img.size[1] as u32,
                                img.as_raw().to_vec(),
                            )
                            .unwrap_or_default(),
                        );
                        let thumb = dyn_img.thumbnail(148, 104).to_rgba8();
                        ColorImage::from_rgba_unmultiplied(
                            [thumb.width() as usize, thumb.height() as usize],
                            thumb.as_raw(),
                        )
                    } else {
                        img
                    }
                });
                let _ = tx.send(DecodedPayload {
                    path,
                    result,
                    is_thumb,
                });
            });
        }
    }

    pub fn mark_done(&mut self, path: &Path, is_thumb: bool) {
        self.pending.remove(&(path.to_path_buf(), is_thumb));
        self.active_workers = self.active_workers.saturating_sub(1);
        self.pump_queue();
    }

    pub fn invalidate(&mut self, path: &Path) {
        if let Some(pos) = self.lru.iter().position(|(p, _, _)| p == path) {
            let old = self.lru.remove(pos).unwrap();
            self.total_bytes = self.total_bytes.saturating_sub(old.2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort_orders_numbers_correctly() {
        let mut names = vec!["img_10.png", "img_2.png", "img_1.png"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, vec!["img_1.png", "img_2.png", "img_10.png"]);
    }

    #[test]
    fn decode_real_png() {
        let tmp = std::env::temp_dir().join("lumiere_native_decode_test.png");
        let img = image::RgbaImage::from_pixel(32, 24, image::Rgba([40, 120, 220, 255]));
        img.save(&tmp).unwrap();
        let decoded = decode_image(&tmp).unwrap();
        assert_eq!(decoded.size, [32, 24]);
        let _ = fs::remove_file(&tmp);
    }
}
