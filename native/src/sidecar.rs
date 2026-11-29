use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const STATE_FILENAME: &str = ".lumiere_state.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageState {
    #[serde(default)]
    pub rotation: i32,
    #[serde(default)]
    pub flip_h: bool,
    #[serde(default)]
    pub starred: bool,
}

impl ImageState {
    pub fn is_default(&self) -> bool {
        self.rotation.rem_euclid(360) == 0 && !self.flip_h && !self.starred
    }
}

pub struct FolderStateStore {
    cache: HashMap<PathBuf, HashMap<String, ImageState>>,
}

impl FolderStateStore {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    fn load_folder(&mut self, folder: &Path) -> &mut HashMap<String, ImageState> {
        if !self.cache.contains_key(folder) {
            let file = folder.join(STATE_FILENAME);
            let map = fs::read_to_string(&file)
                .ok()
                .and_then(|s| serde_json::from_str::<HashMap<String, ImageState>>(&s).ok())
                .unwrap_or_default();
            self.cache.insert(folder.to_path_buf(), map);
        }
        self.cache.get_mut(folder).expect("folder inserted")
    }

    pub fn get(&mut self, path: &Path) -> ImageState {
        let Some(parent) = path.parent() else {
            return ImageState::default();
        };
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return ImageState::default();
        };
        self.load_folder(parent)
            .get(name)
            .cloned()
            .unwrap_or_default()
    }

    pub fn set(&mut self, path: &Path, mut state: ImageState) {
        let Some(parent) = path.parent() else {
            return;
        };
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return;
        };
        state.rotation = state.rotation.rem_euclid(360);
        let folder_map = self.load_folder(parent);
        if state.is_default() {
            folder_map.remove(name);
        } else {
            folder_map.insert(name.to_string(), state);
        }
        let state_file = parent.join(STATE_FILENAME);
        if folder_map.is_empty() {
            let _ = fs::remove_file(state_file);
        } else if let Ok(json) = serde_json::to_string_pretty(folder_map) {
            let _ = fs::write(state_file, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_roundtrip_and_cleanup() {
        let tmp = std::env::temp_dir().join("lumiere_native_sidecar_test");
        let _ = fs::create_dir_all(&tmp);
        let img = tmp.join("sample.png");
        let mut store = FolderStateStore::new();

        let st = ImageState {
            rotation: 270,
            flip_h: true,
            starred: true,
        };
        store.set(&img, st.clone());

        let mut store2 = FolderStateStore::new();
        assert_eq!(store2.get(&img), st);

        store2.set(&img, ImageState::default());
        assert!(!tmp.join(STATE_FILENAME).exists());
        let _ = fs::remove_dir_all(&tmp);
    }
}
