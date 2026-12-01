use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    En,
    Ru,
    Zh,
    Hi,
    Es,
    De,
    Fr,
    Pt,
    Ja,
}

impl Lang {
    pub const ALL: [Lang; 9] = [
        Lang::En, Lang::Ru, Lang::Zh, Lang::Hi, Lang::Es, Lang::De, Lang::Fr, Lang::Pt, Lang::Ja,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Ru => "RU",
            Lang::Zh => "ZH",
            Lang::Hi => "HI",
            Lang::Es => "ES",
            Lang::De => "DE",
            Lang::Fr => "FR",
            Lang::Pt => "PT",
            Lang::Ja => "JA",
        }
    }

    pub fn detect() -> Self {
        if let Some(loc) = sys_locale::get_locale() {
            let lower = loc.to_lowercase();
            if lower.starts_with("ru") { return Lang::Ru; }
            if lower.starts_with("zh") { return Lang::Zh; }
            if lower.starts_with("hi") { return Lang::Hi; }
            if lower.starts_with("es") { return Lang::Es; }
            if lower.starts_with("de") { return Lang::De; }
            if lower.starts_with("fr") { return Lang::Fr; }
            if lower.starts_with("pt") { return Lang::Pt; }
            if lower.starts_with("ja") { return Lang::Ja; }
        }
        Lang::En
    }
}

#[derive(Serialize, Deserialize, Default)]
struct AppConfig {
    lang: Option<Lang>,
    #[serde(default)]
    default_prompted: bool,
}

fn config_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(|p| PathBuf::from(p).join("lumiere-viewer").join("config.json"))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|p| p.join("lumiere-viewer").join("config.json"))
    }
}

fn load_config() -> AppConfig {
    if let Some(p) = config_path() {
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                return cfg;
            }
        }
    }
    AppConfig::default()
}

fn save_config(cfg: &AppConfig) {
    if let Some(p) = config_path() {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(cfg) {
            let _ = std::fs::write(p, json);
        }
    }
}

pub fn load_lang() -> Lang {
    load_config().lang.unwrap_or_else(Lang::detect)
}

pub fn save_lang(lang: Lang) {
    let mut cfg = load_config();
    cfg.lang = Some(lang);
    save_config(&cfg);
}

pub fn take_first_run_default_flag() -> bool {
    let mut cfg = load_config();
    if cfg.default_prompted {
        return false;
    }
    cfg.default_prompted = true;
    save_config(&cfg);
    true
}

pub fn mark_default_prompted() {
    let mut cfg = load_config();
    if !cfg.default_prompted {
        cfg.default_prompted = true;
        save_config(&cfg);
    }
}

pub struct Strings {
    pub zoom_out: &'static str,
    pub zoom_in: &'static str,
    pub actual_11: &'static str,
    pub previous: &'static str,
    pub slideshow: &'static str,
    pub next: &'static str,
    pub rotate_left: &'static str,
    pub rotate_right: &'static str,
    pub flip_h: &'static str,
    pub star: &'static str,
    pub compare: &'static str,
    pub crop: &'static str,
    pub info: &'static str,
    pub open: &'static str,
    pub delete: &'static str,
    pub close: &'static str,
    pub image_info: &'static str,
    pub file_label: &'static str,
    pub dimensions_label: &'static str,
    pub size_label: &'static str,
    pub language_label: &'static str,
    pub set_default_btn: &'static str,
    pub install_btn: &'static str,
    pub drop_hint: &'static str,
    pub empty_btn: &'static str,
    pub camera_label: &'static str,
    pub lens_label: &'static str,
    pub exposure_label: &'static str,
    pub aperture_label: &'static str,
    pub iso_label: &'static str,
    pub focal_label: &'static str,
    pub date_label: &'static str,
    pub favorites_label: &'static str,
    pub starred_only: &'static str,
    pub export_starred: &'static str,
    pub tools_label: &'static str,
    pub eyedropper: &'static str,
    pub print_btn: &'static str,
    pub copy_btn: &'static str,
    pub disable_fav_banner: &'static str,
}

pub fn strings(lang: Lang) -> Strings {
    match lang {
        Lang::En => Strings {
            zoom_out: "Zoom Out (-)",
            zoom_in: "Zoom In (+)",
            actual_11: "1:1 (1)",
            previous: "Previous (A / Left)",
            slideshow: "Slideshow (S)",
            next: "Next (D / Right)",
            rotate_left: "Rotate Left ([)",
            rotate_right: "Rotate Right (])",
            flip_h: "Flip Horizontal (H)",
            star: "Star (B)",
            compare: "Compare (C)",
            crop: "Crop (X)",
            info: "Info & Settings (I)",
            open: "Open (Ctrl+O)",
            delete: "Move to Trash (Del)",
            close: "Close (Esc)",
            image_info: "Image Info & Settings",
            file_label: "File",
            dimensions_label: "Dimensions",
            size_label: "Size",
            language_label: "Language",
            set_default_btn: "Set as Default Viewer",
            install_btn: "Install to System",
            drop_hint: "Drop an image here or click Open",
            empty_btn: "Open Image (Ctrl+O)",
            camera_label: "Camera",
            lens_label: "Lens",
            exposure_label: "Shutter",
            aperture_label: "Aperture",
            iso_label: "ISO",
            focal_label: "Focal Length",
            date_label: "Date Taken",
            favorites_label: "Favorites",
            starred_only: "Starred only",
            export_starred: "Export Starred...",
            tools_label: "Quick Tools",
            eyedropper: "Eyedropper (P)",
            print_btn: "Print (Ctrl+P)",
            copy_btn: "Copy (Ctrl+C)",
            disable_fav_banner: "Starred filter active  ·  Disable?",
        },
        Lang::Ru => Strings {
            zoom_out: "Уменьшить (-)",
            zoom_in: "Увеличить (+)",
            actual_11: "Масштаб 1:1 (1)",
            previous: "Назад (A / Влево)",
            slideshow: "Слайд-шоу (S)",
            next: "Вперед (D / Вправо)",
            rotate_left: "Повернуть влево ([)",
            rotate_right: "Повернуть вправо (])",
            flip_h: "Отразить по горизонтали (H)",
            star: "Избранное (B)",
            compare: "Сравнение (C)",
            crop: "Обрезать (X)",
            info: "Сведения и настройки (I)",
            open: "Открыть (Ctrl+O)",
            delete: "Удалить в корзину (Del)",
            close: "Закрыть (Esc)",
            image_info: "Сведения о фото",
            file_label: "Файл",
            dimensions_label: "Размер",
            size_label: "Объем",
            language_label: "Язык",
            set_default_btn: "Сделать основным",
            install_btn: "Установить в систему",
            drop_hint: "Перетащите фото сюда или нажмите Открыть",
            empty_btn: "Открыть фото (Ctrl+O)",
            camera_label: "Камера",
            lens_label: "Объектив",
            exposure_label: "Выдержка",
            aperture_label: "Диафрагма",
            iso_label: "ISO",
            focal_label: "Фокусное",
            date_label: "Дата съемки",
            favorites_label: "Избранное",
            starred_only: "Только избранные",
            export_starred: "Экспорт избранных...",
            tools_label: "Инструменты",
            eyedropper: "Пипетка (P)",
            print_btn: "Печать (Ctrl+P)",
            copy_btn: "Копировать (Ctrl+C)",
            disable_fav_banner: "Режим только избранного  ·  Отключить?",
        },
        Lang::Zh => Strings {
            zoom_out: "缩小 (-)",
            zoom_in: "放大 (+)",
            actual_11: "1:1 原始大小 (1)",
            previous: "上一张 (A / 左)",
            slideshow: "幻灯片 (S)",
            next: "下一张 (D / 右)",
            rotate_left: "向左旋转 ([)",
            rotate_right: "向右旋转 (])",
            flip_h: "水平翻转 (H)",
            star: "星标 (B)",
            compare: "对比 (C)",
            crop: "裁剪 (X)",
            info: "信息与设置 (I)",
            open: "打开 (Ctrl+O)",
            delete: "移至回收站 (Del)",
            close: "关闭 (Esc)",
            image_info: "图片信息与设置",
            file_label: "文件",
            dimensions_label: "分辨率",
            size_label: "大小",
            language_label: "语言",
            set_default_btn: "设为默认看图软件",
            install_btn: "安装到系统",
            drop_hint: "将图片拖放到此处或点击打开",
            empty_btn: "打开图片 (Ctrl+O)",
            camera_label: "相机",
            lens_label: "镜头",
            exposure_label: "快门",
            aperture_label: "光圈",
            iso_label: "ISO",
            focal_label: "焦距",
            date_label: "拍摄日期",
            favorites_label: "收藏夹",
            starred_only: "仅看星标",
            export_starred: "导出星标...",
            tools_label: "快捷工具",
            eyedropper: "取色器 (P)",
            print_btn: "打印 (Ctrl+P)",
            copy_btn: "复制 (Ctrl+C)",
            disable_fav_banner: "仅看星标模式  ·  关闭？",
        },
        Lang::Hi => Strings {
            zoom_out: "छोटा करें (-)",
            zoom_in: "बड़ा करें (+)",
            actual_11: "1:1 आकार (1)",
            previous: "पिछला (A / Left)",
            slideshow: "स्लाइडशो (S)",
            next: "अगला (D / Right)",
            rotate_left: "बाएं घुमाएं ([)",
            rotate_right: "दाएं घुमाएं (])",
            flip_h: "क्षैतिज पलटें (H)",
            star: "पसंदीदा (B)",
            compare: "तुलना (C)",
            crop: "काटें (X)",
            info: "जानकारी और सेटिंग्स (I)",
            open: "खोलें (Ctrl+O)",
            delete: "ट्रैश में भेजें (Del)",
            close: "बंद करें (Esc)",
            image_info: "फ़ोटो जानकारी",
            file_label: "फ़ाइल",
            dimensions_label: "आकार",
            size_label: "माप",
            language_label: "भाषा",
            set_default_btn: "डिफ़ॉल्ट व्यूअर बनाएं",
            install_btn: "सिस्टम में इंस्टॉल करें",
            drop_hint: "यहाँ छवि छोड़ें या खोलें पर क्लिक करें",
            empty_btn: "छवि खोलें (Ctrl+O)",
            camera_label: "कैमरा",
            lens_label: "लेंस",
            exposure_label: "शटर",
            aperture_label: "अपर्चर",
            iso_label: "ISO",
            focal_label: "फोकल लंबाई",
            date_label: "तिथि",
            favorites_label: "पसंदीदा",
            starred_only: "केवल पसंदीदा",
            export_starred: "पसंदीदा निर्यात करें...",
            tools_label: "त्वरित उपकरण",
            eyedropper: "आईड्रॉपर (P)",
            print_btn: "प्रिंट (Ctrl+P)",
            copy_btn: "कॉपी (Ctrl+C)",
            disable_fav_banner: "पसंदीदा फ़िल्टर सक्रिय  ·  बंद करें?",
        },
        Lang::Es => Strings {
            zoom_out: "Alejar (-)",
            zoom_in: "Acercar (+)",
            actual_11: "Escala 1:1 (1)",
            previous: "Anterior (A / Izq)",
            slideshow: "Presentacion (S)",
            next: "Siguiente (D / Der)",
            rotate_left: "Girar izquierda ([)",
            rotate_right: "Girar derecha (])",
            flip_h: "Voltear horizontal (H)",
            star: "Favorito (B)",
            compare: "Comparar (C)",
            crop: "Recortar (X)",
            info: "Info y ajustes (I)",
            open: "Abrir (Ctrl+O)",
            delete: "Mover a papelera (Del)",
            close: "Cerrar (Esc)",
            image_info: "Info y ajustes",
            file_label: "Archivo",
            dimensions_label: "Dimensiones",
            size_label: "Tamano",
            language_label: "Idioma",
            set_default_btn: "Visor predeterminado",
            install_btn: "Instalar en sistema",
            drop_hint: "Arrastra una imagen aqui o pulsa Abrir",
            empty_btn: "Abrir imagen (Ctrl+O)",
            camera_label: "Camara",
            lens_label: "Lente",
            exposure_label: "Obturacion",
            aperture_label: "Apertura",
            iso_label: "ISO",
            focal_label: "Focal",
            date_label: "Fecha",
            favorites_label: "Favoritos",
            starred_only: "Solo favoritos",
            export_starred: "Exportar favoritos...",
            tools_label: "Herramientas",
            eyedropper: "Cuentagotas (P)",
            print_btn: "Imprimir (Ctrl+P)",
            copy_btn: "Copiar (Ctrl+C)",
            disable_fav_banner: "Solo favoritos activo  ·  Desactivar?",
        },
        Lang::De => Strings {
            zoom_out: "Verkleinern (-)",
            zoom_in: "Vergrossern (+)",
            actual_11: "1:1 Original (1)",
            previous: "Zuruck (A / Links)",
            slideshow: "Diashow (S)",
            next: "Weiter (D / Rechts)",
            rotate_left: "Links drehen ([)",
            rotate_right: "Rechts drehen (])",
            flip_h: "Horizontal spiegeln (H)",
            star: "Favorit (B)",
            compare: "Vergleichen (C)",
            crop: "Zuschneiden (X)",
            info: "Info & Einstellungen (I)",
            open: "Offnen (Ctrl+O)",
            delete: "In Papierkorb (Del)",
            close: "Schliessen (Esc)",
            image_info: "Bildinfo & Einstellungen",
            file_label: "Datei",
            dimensions_label: "Auflosung",
            size_label: "Grosse",
            language_label: "Sprache",
            set_default_btn: "Als Standard festlegen",
            install_btn: "Im System installieren",
            drop_hint: "Bild hierher ziehen oder Offnen klicken",
            empty_btn: "Bild offnen (Ctrl+O)",
            camera_label: "Kamera",
            lens_label: "Objektiv",
            exposure_label: "Belichtung",
            aperture_label: "Blende",
            iso_label: "ISO",
            focal_label: "Brennweite",
            date_label: "Datum",
            favorites_label: "Favoriten",
            starred_only: "Nur Favoriten",
            export_starred: "Favoriten exportieren...",
            tools_label: "Werkzeuge",
            eyedropper: "Pipette (P)",
            print_btn: "Drucken (Ctrl+P)",
            copy_btn: "Kopieren (Ctrl+C)",
            disable_fav_banner: "Favoritenfilter aktiv  ·  Deaktivieren?",
        },
        Lang::Fr => Strings {
            zoom_out: "Zoom arriere (-)",
            zoom_in: "Zoom avant (+)",
            actual_11: "Taille 1:1 (1)",
            previous: "Precedent (A / Gauche)",
            slideshow: "Diaporama (S)",
            next: "Suivant (D / Droite)",
            rotate_left: "Pivoter a gauche ([)",
            rotate_right: "Pivoter a droite (])",
            flip_h: "Symetrie horizontale (H)",
            star: "Favori (B)",
            compare: "Comparer (C)",
            crop: "Rogner (X)",
            info: "Infos et parametres (I)",
            open: "Ouvrir (Ctrl+O)",
            delete: "Mettre a la corbeille (Del)",
            close: "Fermer (Esc)",
            image_info: "Infos de l'image",
            file_label: "Fichier",
            dimensions_label: "Dimensions",
            size_label: "Taille",
            language_label: "Langue",
            set_default_btn: "Definir par defaut",
            install_btn: "Installer",
            drop_hint: "Deposez une image ici ou cliquez sur Ouvrir",
            empty_btn: "Ouvrir une image (Ctrl+O)",
            camera_label: "Appareil",
            lens_label: "Objectif",
            exposure_label: "Vitesse",
            aperture_label: "Ouverture",
            iso_label: "ISO",
            focal_label: "Focale",
            date_label: "Date",
            favorites_label: "Favoris",
            starred_only: "Favoris uniquement",
            export_starred: "Exporter les favoris...",
            tools_label: "Outils rapides",
            eyedropper: "Pipette (P)",
            print_btn: "Imprimer (Ctrl+P)",
            copy_btn: "Copier (Ctrl+C)",
            disable_fav_banner: "Filtre favoris actif  ·  Desactiver ?",
        },
        Lang::Pt => Strings {
            zoom_out: "Reduzir (-)",
            zoom_in: "Ampliar (+)",
            actual_11: "Escala 1:1 (1)",
            previous: "Anterior (A / Esq)",
            slideshow: "Apresentacao (S)",
            next: "Proximo (D / Dir)",
            rotate_left: "Girar a esquerda ([)",
            rotate_right: "Girar a direita (])",
            flip_h: "Inverter horizontal (H)",
            star: "Favorito (B)",
            compare: "Comparar (C)",
            crop: "Cortar (X)",
            info: "Info e definicoes (I)",
            open: "Abrir (Ctrl+O)",
            delete: "Mover para lixeira (Del)",
            close: "Fechar (Esc)",
            image_info: "Informacoes da imagem",
            file_label: "Arquivo",
            dimensions_label: "Dimensoes",
            size_label: "Tamanho",
            language_label: "Idioma",
            set_default_btn: "Definir como padrao",
            install_btn: "Instalar no sistema",
            drop_hint: "Arraste uma imagem ou clique em Abrir",
            empty_btn: "Abrir imagem (Ctrl+O)",
            camera_label: "Camera",
            lens_label: "Lente",
            exposure_label: "Obturador",
            aperture_label: "Abertura",
            iso_label: "ISO",
            focal_label: "Focal",
            date_label: "Data",
            favorites_label: "Favoritos",
            starred_only: "Somente favoritos",
            export_starred: "Exportar favoritos...",
            tools_label: "Ferramentas",
            eyedropper: "Conta-gotas (P)",
            print_btn: "Imprimir (Ctrl+P)",
            copy_btn: "Copiar (Ctrl+C)",
            disable_fav_banner: "Filtro de favoritos ativo  ·  Desativar?",
        },
        Lang::Ja => Strings {
            zoom_out: "縮小 (-)",
            zoom_in: "拡大 (+)",
            actual_11: "等倍 1:1 (1)",
            previous: "前へ (A / 左)",
            slideshow: "スライドショー (S)",
            next: "次へ (D / 右)",
            rotate_left: "左に回転 ([)",
            rotate_right: "右に回転 (])",
            flip_h: "左右反転 (H)",
            star: "お気に入り (B)",
            compare: "比較 (C)",
            crop: "切り抜き (X)",
            info: "情報と設定 (I)",
            open: "開く (Ctrl+O)",
            delete: "ゴミ箱へ移動 (Del)",
            close: "閉じる (Esc)",
            image_info: "画像情報と設定",
            file_label: "ファイル",
            dimensions_label: "解像度",
            size_label: "サイズ",
            language_label: "言語",
            set_default_btn: "既定のビューアに設定",
            install_btn: "システムにインストール",
            drop_hint: "画像をここにドロップまたは開く",
            empty_btn: "画像を開く (Ctrl+O)",
            camera_label: "カメラ",
            lens_label: "レンズ",
            exposure_label: "シャッター",
            aperture_label: "絞り",
            iso_label: "ISO",
            focal_label: "焦点距離",
            date_label: "撮影日時",
            favorites_label: "お気に入り",
            starred_only: "お気に入りのみ",
            export_starred: "お気に入りを書き出し...",
            tools_label: "クイックツール",
            eyedropper: "スポイト (P)",
            print_btn: "印刷 (Ctrl+P)",
            copy_btn: "コピー (Ctrl+C)",
            disable_fav_banner: "お気に入りのみ表示中  ·  解除？",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_have_non_empty_strings() {
        for &lang in &Lang::ALL {
            let s = strings(lang);
            assert!(!s.image_info.is_empty());
            assert!(!s.set_default_btn.is_empty());
            assert!(!s.install_btn.is_empty());
        }
    }
}
