use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
pub const IMAGE_EXTENSIONS: &[&str] = &[
    ".jpg", ".jpeg", ".jpe", ".jfif", ".png", ".apng",
    ".webp", ".gif", ".bmp", ".ico", ".tiff", ".tif", ".tga",
];

#[cfg(target_os = "linux")]
const IMAGE_MIMES: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/gif",
    "image/bmp",
    "image/tiff",
    "image/x-tga",
    "image/x-icon",
    "image/vnd.microsoft.icon",
];

pub fn move_to_trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("Trash error: {}", e))
}

pub fn reveal_in_file_manager(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .args(["-R", &path.to_string_lossy()])
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(parent) = path.parent() {
            let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
        }
    }
}

pub fn print_image(path: &Path) -> Result<(), String> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32.exe")
            .arg("shimgvw.dll,ImageView_PrintTo")
            .arg(&abs)
            .arg("")
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-a", "Preview"])
            .arg(&abs)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("lpr")
            .arg(&abs)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub fn register_only() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    {
        register_windows_associations(&exe)?;
        Ok(format!("Registered associations for {}", exe.display()))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = exe;
        install_self()
    }
}

pub fn install_self() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    {
        let local_app = std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| "LOCALAPPDATA not set".to_string())?;
        let install_dir = PathBuf::from(local_app).join("LumiereViewer");
        std::fs::create_dir_all(&install_dir).map_err(|e| e.to_string())?;
        let target_exe = install_dir.join("lumiere-native.exe");
        if exe != target_exe {
            std::fs::copy(&exe, &target_exe).map_err(|e| format!("Copy exe: {}", e))?;
        }
        register_windows_associations(&target_exe)?;
        create_windows_shortcut(&target_exe);
        Ok(format!("Installed to {}", target_exe.display()))
    }
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var_os("HOME").ok_or_else(|| "HOME not set".to_string())?;
        let bin_dir = PathBuf::from(&home).join(".local/bin");
        let app_dir = PathBuf::from(&home).join(".local/share/applications");
        let icon_dir = PathBuf::from(&home).join(".local/share/icons/hicolor/256x256/apps");
        std::fs::create_dir_all(&bin_dir).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&icon_dir).map_err(|e| e.to_string())?;

        let target_bin = bin_dir.join("lumiere-viewer");
        if exe != target_bin {
            std::fs::copy(&exe, &target_bin).map_err(|e| format!("Copy bin: {}", e))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&target_bin, std::fs::Permissions::from_mode(0o755));
            }
        }
        let icon_bytes = include_bytes!("../../assets/icon_256.png");
        let _ = std::fs::write(icon_dir.join("lumiere-viewer.png"), icon_bytes);

        let desktop = format!(
            "[Desktop Entry]\n\
            Type=Application\n\
            Name=Lumiere Viewer\n\
            Comment=Fast frameless native image viewer\n\
            Exec={} %F\n\
            Icon=lumiere-viewer\n\
            Terminal=false\n\
            Categories=Graphics;Viewer;Photography;\n\
            MimeType={};\n",
            target_bin.display(),
            IMAGE_MIMES.join(";")
        );
        std::fs::write(app_dir.join("lumiere-viewer.desktop"), desktop).map_err(|e| e.to_string())?;
        let _ = std::process::Command::new("update-desktop-database").arg(&app_dir).status();
        apply_xdg_mime_defaults();
        Ok(format!("Installed & set default at {}", target_bin.display()))
    }
    #[cfg(target_os = "macos")]
    {
        register_macos_launchservices(&exe);
        let _ = apply_macos_duti();
        Ok(format!("Registered {}", exe.display()))
    }
}

pub fn uninstall_self() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        for key in [
            r"HKCU\Software\Classes\LumiereViewer.Image",
            r"HKCU\Software\Classes\Applications\lumiere-native.exe",
            r"HKCU\Software\LumiereViewer",
        ] {
            let _ = run_reg(&["delete", key, "/f"]);
        }
        let _ = run_reg(&["delete", r"HKCU\Software\RegisteredApplications", "/v", "LumiereViewer", "/f"]);
        for ext in IMAGE_EXTENSIONS {
            let k = format!(r"HKCU\Software\Classes\{}\OpenWithProgids", ext);
            let _ = run_reg(&["delete", &k, "/v", "LumiereViewer.Image", "/f"]);
        }
        notify_windows_shell();
        Ok("Unregistered Lumiere Viewer from HKCU.".to_string())
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let h = PathBuf::from(home);
            let _ = std::fs::remove_file(h.join(".local/bin/lumiere-viewer"));
            let _ = std::fs::remove_file(h.join(".local/share/applications/lumiere-viewer.desktop"));
            let _ = std::fs::remove_file(h.join(".local/share/icons/hicolor/256x256/apps/lumiere-viewer.png"));
        }
        Ok("Removed Lumiere Viewer from ~/.local.".to_string())
    }
    #[cfg(target_os = "macos")]
    {
        Ok("Remove Lumiere Viewer.app from /Applications to uninstall.".to_string())
    }
}

#[cfg(target_os = "linux")]
fn apply_xdg_mime_defaults() {
    for mime in IMAGE_MIMES {
        let _ = std::process::Command::new("xdg-mime")
            .args(["default", "lumiere-viewer.desktop", mime])
            .status();
    }
}

#[cfg(target_os = "macos")]
fn register_macos_launchservices(exe: &Path) {
    if let Some(app_bundle) = exe.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
        if app_bundle.extension().and_then(|s| s.to_str()) == Some("app") {
            let lsreg = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
            let _ = std::process::Command::new(lsreg)
                .args(["-f", &app_bundle.to_string_lossy()])
                .status();
        }
    }
}

#[cfg(target_os = "macos")]
fn apply_macos_duti() -> bool {
    let utis = [
        "public.jpeg", "public.png", "org.webmproject.webp",
        "com.compuserve.gif", "com.microsoft.bmp", "public.tiff", "com.microsoft.ico",
    ];
    let mut any_ok = false;
    for uti in utis {
        if let Ok(st) = std::process::Command::new("duti")
            .args(["-s", "io.github.makehorizont.lumiere-viewer", uti, "all"])
            .status()
        {
            if st.success() {
                any_ok = true;
            }
        }
    }
    any_ok
}

pub fn set_as_default_viewer() -> Result<String, String> {
    crate::i18n::mark_default_prompted();
    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        register_windows_associations(&exe)?;
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "", "ms-settings:defaultapps?registeredAppUser=LumiereViewer"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        Ok("Click 'Set default' in the opened Windows Settings card.".to_string())
    }
    #[cfg(target_os = "linux")]
    {
        let _ = install_self();
        apply_xdg_mime_defaults();
        Ok("Set as default image viewer via xdg-mime.".to_string())
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(exe) = std::env::current_exe() {
            register_macos_launchservices(&exe);
        }
        if apply_macos_duti() {
            Ok("Set as default image viewer via duti.".to_string())
        } else {
            Ok("Finder: Get Info on an image -> Open With -> Lumiere Viewer -> Change All.".to_string())
        }
    }
}

#[cfg(target_os = "windows")]
fn run_reg(args: &[&str]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let out = std::process::Command::new("reg.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}

#[cfg(target_os = "windows")]
fn register_windows_associations(exe: &Path) -> Result<(), String> {
    let exe_str = exe.to_string_lossy();
    let cmd_val = format!("\"{}\" \"%1\"", exe_str);
    let icon_val = format!("\"{}\",0", exe_str);

    // ProgId
    run_reg(&["add", r"HKCU\Software\Classes\LumiereViewer.Image", "/ve", "/d", "Lumiere Viewer Image", "/f"])?;
    run_reg(&["add", r"HKCU\Software\Classes\LumiereViewer.Image\DefaultIcon", "/ve", "/d", &icon_val, "/f"])?;
    run_reg(&["add", r"HKCU\Software\Classes\LumiereViewer.Image\shell\open\command", "/ve", "/d", &cmd_val, "/f"])?;

    // Applications entry (for Open With)
    run_reg(&["add", r"HKCU\Software\Classes\Applications\lumiere-native.exe", "/v", "FriendlyAppName", "/d", "Lumiere Viewer", "/f"])?;
    run_reg(&["add", r"HKCU\Software\Classes\Applications\lumiere-native.exe\shell\open\command", "/ve", "/d", &cmd_val, "/f"])?;

    // Capabilities + RegisteredApplications (required by Windows Default Apps)
    run_reg(&["add", r"HKCU\Software\LumiereViewer\Capabilities", "/v", "ApplicationName", "/d", "Lumiere Viewer", "/f"])?;
    run_reg(&["add", r"HKCU\Software\LumiereViewer\Capabilities", "/v", "ApplicationDescription", "/d", "Fast frameless Picasa-style image viewer", "/f"])?;
    for ext in IMAGE_EXTENSIONS {
        let assoc_key = r"HKCU\Software\LumiereViewer\Capabilities\FileAssociations";
        run_reg(&["add", assoc_key, "/v", ext, "/d", "LumiereViewer.Image", "/f"])?;
        let ext_class = format!(r"HKCU\Software\Classes\{}", ext);
        let _ = run_reg(&["add", &ext_class, "/ve", "/d", "LumiereViewer.Image", "/f"]);
        let ow_key = format!(r"HKCU\Software\Classes\{}\OpenWithProgids", ext);
        run_reg(&["add", &ow_key, "/v", "LumiereViewer.Image", "/t", "REG_NONE", "/d", "", "/f"])?;
    }
    run_reg(&[
        "add",
        r"HKCU\Software\RegisteredApplications",
        "/v",
        "LumiereViewer",
        "/d",
        r"Software\LumiereViewer\Capabilities",
        "/f",
    ])?;
    notify_windows_shell();
    Ok(())
}

#[cfg(target_os = "windows")]
fn notify_windows_shell() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
    }
}

#[cfg(target_os = "windows")]
fn create_windows_shortcut(exe: &Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let ps = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
        $lnk = $ws.CreateShortcut((Join-Path $env:APPDATA 'Microsoft\\Windows\\Start Menu\\Programs\\Lumiere Viewer.lnk')); \
        $lnk.TargetPath = '{}'; \
        $lnk.IconLocation = '{},0'; \
        $lnk.Save()",
        exe.to_string_lossy().replace('\'', "''"),
        exe.to_string_lossy().replace('\'', "''"),
    );
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

#[cfg(target_os = "windows")]
pub fn active_work_area() -> Option<(f32, f32, f32, f32)> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        let _ = GetCursorPos(&mut pt);
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if hmon.is_null() {
            return None;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi) == 0 {
            return None;
        }
        let RECT { left, top, right, bottom } = mi.rcWork;
        let w = (right - left).max(320) as f32;
        let h = (bottom - top).max(240) as f32;
        Some((left as f32, top as f32, w, h))
    }
}

#[cfg(target_os = "windows")]
pub fn set_dark_window_brush(hwnd_raw: isize) {
    use windows_sys::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetClassLongPtrW, GCLP_HBRBACKGROUND};

    if hwnd_raw == 0 {
        return;
    }
    unsafe {
        let brush = GetStockObject(BLACK_BRUSH as i32);
        SetClassLongPtrW(hwnd_raw as *mut _, GCLP_HBRBACKGROUND, brush as isize);
    }
}
