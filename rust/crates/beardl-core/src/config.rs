use crate::error::CoreError;
use crate::models::AppSettings;
use std::path::{Path, PathBuf};

pub fn resolve_data_dir_for_args<S: AsRef<str>>(
    args: &[S],
    exe_path: Option<&Path>,
    system_config_dir: Option<PathBuf>,
) -> PathBuf {
    let is_portable = args
        .iter()
        .any(|arg| arg.as_ref().trim().eq_ignore_ascii_case("--portable"));
    if is_portable
        && let Some(exe) = exe_path
        && let Some(parent) = exe.parent()
    {
        let root = if parent
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("Release"))
        {
            parent.parent().unwrap_or(parent)
        } else {
            parent
        };
        return root.join("data");
    }

    system_config_dir
        .unwrap_or_else(|| PathBuf::from("."))
        .join("BearDL")
}

pub fn default_data_dir() -> PathBuf {
    let args: Vec<String> = std::env::args().collect();
    let exe_path = std::env::current_exe().ok();
    resolve_data_dir_for_args(&args, exe_path.as_deref(), dirs::config_dir())
}

pub fn default_config_path() -> PathBuf {
    default_data_dir().join("rust-settings.json")
}

pub fn load_settings(path: &Path) -> AppSettings {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return AppSettings::default().normalized();
    };
    serde_json::from_str::<AppSettings>(raw.trim_start_matches('\u{feff}'))
        .unwrap_or_default()
        .normalized()
}

pub fn save_settings(path: &Path, settings: &AppSettings) -> Result<(), CoreError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let normalized = settings.clone().normalized();
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|err| CoreError::ConfigError(err.to_string()))?;

    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)?;
    if std::fs::rename(&tmp_path, path).is_err() {
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        std::fs::rename(&tmp_path, path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Language, LayoutMode, MediaFileType, ThemeMode};
    use tempfile::tempdir;

    #[test]
    fn missing_file_returns_defaults() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("missing.json");
        let settings = load_settings(&path);
        assert_eq!(settings.language, Language::Arabic);
        assert_eq!(settings.theme, ThemeMode::System);
        assert_eq!(settings.layout_mode, LayoutMode::Modern);
        assert_eq!(settings.max_concurrent_downloads, 3);
        assert!(settings.warn_before_duplicate_download);
        assert!(settings.auto_use_keyring_credentials);
        assert!(settings.embed_metadata);
        assert!(settings.embed_subtitles);
        assert_eq!(
            settings.previous_download.file_type,
            MediaFileType::Mp4
        );
    }

    #[test]
    fn corrupt_json_falls_back_to_defaults() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("corrupt.json");
        std::fs::write(&path, "{ invalid json !!!").unwrap();
        let settings = load_settings(&path);
        assert_eq!(settings.max_concurrent_downloads, 3);
        assert_eq!(settings.language, Language::Arabic);
    }

    #[test]
    fn mvp_six_field_json_deserializes_with_defaults() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mvp-settings.json");
        let mvp_json = r#"{
            "download_dir": "D:\\Downloads\\Videos",
            "language": "English",
            "theme": "Dark",
            "max_concurrent_downloads": 6,
            "ytdlp_path": "C:\\tools\\yt-dlp.exe",
            "ffmpeg_path": null
        }"#;
        std::fs::write(&path, mvp_json).unwrap();

        let settings = load_settings(&path);
        assert_eq!(settings.download_dir, PathBuf::from(r"D:\Downloads\Videos"));
        assert_eq!(settings.language, Language::English);
        assert_eq!(settings.theme, ThemeMode::Dark);
        assert_eq!(settings.max_concurrent_downloads, 6);
        assert_eq!(
            settings.ytdlp_path,
            Some(PathBuf::from(r"C:\tools\yt-dlp.exe"))
        );
        assert_eq!(settings.ffmpeg_path, None);

        // Verify expanded fields populated with BearDL defaults
        assert_eq!(settings.layout_mode, LayoutMode::Modern);
        assert!(settings.warn_before_duplicate_download);
        assert!(settings.auto_use_keyring_credentials);
        assert!(settings.overwrite_existing_files);
        assert!(settings.use_part_files);
        assert_eq!(settings.speed_limit_kib, 1024);
        assert_eq!(settings.aria_max_connections_per_server, 16);
        assert_eq!(settings.aria_min_split_size_mib, 20);
        assert!(settings.embed_metadata);
        assert!(settings.embed_subtitles);
        assert_eq!(
            settings.previous_download.file_type,
            MediaFileType::Mp4
        );
    }

    #[test]
    fn round_trip_preserves_arabic_paths_and_clamps_bounds() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BearDL").join("rust-settings.json");

        let mut settings = AppSettings {
            download_dir: PathBuf::from(r"C:\Users\Test\تنزيلات الفيديو\My Folder"),
            language: Language::English,
            theme: ThemeMode::Dark,
            max_concurrent_downloads: 99,
            speed_limit_kib: 100,
            aria_max_connections_per_server: 64,
            aria_min_split_size_mib: 5000,
            postprocessing_threads: 9999,
            proxy_url: "  http://127.0.0.1:8080  ".to_string(),
            ytdlp_path: Some(PathBuf::from(r"C:\tools\yt-dlp.exe")),
            ffmpeg_path: Some(PathBuf::from("")),
            deno_path: Some(PathBuf::from("")),
            aria2c_path: Some(PathBuf::from("")),
            cookies_path: Some(PathBuf::from("")),
            ..AppSettings::default()
        };

        save_settings(&path, &settings).unwrap();
        let loaded = load_settings(&path);
        assert_eq!(loaded.download_dir, settings.download_dir);
        assert_eq!(loaded.language, Language::English);
        assert_eq!(loaded.theme, ThemeMode::Dark);
        assert_eq!(loaded.max_concurrent_downloads, 10);
        assert_eq!(loaded.speed_limit_kib, 512);
        assert_eq!(loaded.aria_max_connections_per_server, 16);
        assert_eq!(loaded.aria_min_split_size_mib, 1024);
        assert!(loaded.postprocessing_threads >= 1);
        assert_eq!(loaded.proxy_url, "http://127.0.0.1:8080");
        assert_eq!(loaded.ytdlp_path, settings.ytdlp_path);
        assert_eq!(loaded.ffmpeg_path, None);
        assert_eq!(loaded.deno_path, None);
        assert_eq!(loaded.aria2c_path, None);
        assert_eq!(loaded.cookies_path, None);

        settings.max_concurrent_downloads = 0;
        settings.speed_limit_kib = 99999;
        settings.aria_max_connections_per_server = 0;
        settings.aria_min_split_size_mib = 0;
        settings.postprocessing_threads = 0;
        save_settings(&path, &settings).unwrap();
        let loaded_low = load_settings(&path);
        assert_eq!(loaded_low.max_concurrent_downloads, 1);
        assert_eq!(loaded_low.speed_limit_kib, 10240);
        assert_eq!(loaded_low.aria_max_connections_per_server, 1);
        assert_eq!(loaded_low.aria_min_split_size_mib, 1);
        assert_eq!(loaded_low.postprocessing_threads, 1);
    }

    #[test]
    fn load_settings_strips_utf8_bom_prefix() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("bom-settings.json");
        let content = "\u{feff}{\"theme\":\"Light\",\"layout_mode\":\"Classic\"}";
        std::fs::write(&path, content.as_bytes()).unwrap();

        let loaded = load_settings(&path);
        assert_eq!(loaded.theme, ThemeMode::Light);
        assert_eq!(loaded.layout_mode, LayoutMode::Classic);
    }

    #[test]
    fn resolve_data_dir_supports_normal_and_portable_modes() {
        let exe_release = PathBuf::from(r"C:\Portable\BearDL\Release\BearDL.exe");
        let exe_flat = PathBuf::from(r"C:\Tools\BearDL.exe");
        let sys_cfg = Some(PathBuf::from(r"C:\Users\Test\AppData\Roaming"));

        let normal = resolve_data_dir_for_args(&["BearDL.exe"], Some(&exe_release), sys_cfg.clone());
        assert_eq!(normal, PathBuf::from(r"C:\Users\Test\AppData\Roaming\BearDL"));

        let portable_release = resolve_data_dir_for_args(
            &["BearDL.exe", "--portable"],
            Some(&exe_release),
            sys_cfg.clone(),
        );
        assert_eq!(portable_release, PathBuf::from(r"C:\Portable\BearDL\data"));

        let portable_flat =
            resolve_data_dir_for_args(&["BearDL.exe", "--PORTABLE"], Some(&exe_flat), sys_cfg);
        assert_eq!(portable_flat, PathBuf::from(r"C:\Tools\data"));
    }
}
