//! ui localization with persistent language preference.

mod catalog;

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Ru,
    Uk,
    De,
}

impl Lang {
    pub const ALL: [Self; 4] = [Self::En, Self::Ru, Self::Uk, Self::De];

    pub fn from_code(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|lang| lang.code().eq_ignore_ascii_case(code.trim()))
            .unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ru => "Русский",
            Self::Uk => "Українська",
            Self::De => "Deutsch",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Ru => "RU",
            Self::Uk => "UK",
            Self::De => "DE",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::En => "Language",
            Self::Ru => "Язык",
            Self::Uk => "Мова",
            Self::De => "Sprache",
        }
    }
}

#[inline]
pub fn tr(lang: Lang, en: &'static str, ru: &'static str) -> &'static str {
    match lang {
        Lang::En => en,
        Lang::Ru => ru,
        Lang::Uk | Lang::De => catalog::text(lang, en),
    }
}

pub fn text(lang: Lang, key: &str) -> &str {
    catalog::text(lang, key)
}

fn lang_pref_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("nullcleaner").join("lang.txt"))
}

pub fn load_saved_lang() -> Lang {
    let Some(path) = lang_pref_path() else {
        return Lang::En;
    };
    match std::fs::read_to_string(path) {
        Ok(s) => Lang::from_code(&s),
        _ => Lang::En,
    }
}

pub fn save_lang(lang: Lang) {
    let Some(path) = lang_pref_path() else {
        return;
    };
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_ok()
    {
        let _ = std::fs::write(path, lang.code());
    }
}

pub fn target_display_name(
    lang: Lang,
    id: &str,
    fallback_prefix: &'static str,
    fallback_suffix: &'static str,
) -> (&'static str, &'static str) {
    if lang == Lang::En {
        return (fallback_prefix, fallback_suffix);
    }
    if matches!(lang, Lang::Uk | Lang::De) {
        return catalog::target(lang, id)
            .map(|(name, _)| (name, ""))
            .unwrap_or((fallback_prefix, fallback_suffix));
    }
    match id {
        "fs_user_temp" => ("Временные файлы", "пользователя"),
        "fs_win_temp" => ("Системные", "временные файлы"),
        "fs_recycle" => ("Корзина", ""),
        "gfx_thumbnails" => ("Эскизы", "Проводника"),
        "fs_crash_dumps" => ("Дампы", "сбоев"),
        "fs_wer" => ("Отчёты", "об ошибках"),
        "fs_logs" => ("Системные", "логи"),
        "fs_delivery_opt" => ("Оптимизация", "доставки"),
        "gfx_directx_shaders" => ("Шейдеры", "DirectX"),
        "priv_recent_docs" => ("Недавние", "документы"),
        "fs_event_traces" => ("Трассировка", "событий"),
        "priv_notifications" => ("Кэш", "уведомлений"),
        "fs_client_cbs_temp" => ("Временные файлы", "Client CBS"),
        "gfx_gpu_shaders" => ("Шейдеры", "драйвера GPU"),
        "fs_wu_download" => ("Загрузки", "Windows Update"),
        "fs_setup_clr_logs" => ("Логи", "установки и CLR"),
        "fs_inet_cache" => ("Кэш", "Windows INetCache"),
        "fs_cryptnet_cache" => ("URL-кэш", "Cryptnet"),
        "br_chrome_cache" => ("Кэш", "Chrome"),
        "br_edge_cache" => ("Кэш", "Edge"),
        "br_firefox_cache" => ("Кэш", "Firefox"),
        "br_opera_cache" => ("Кэш", "Opera"),
        "br_brave_cache" => ("Кэш", "Brave"),
        "br_vivaldi_cache" => ("Кэш", "Vivaldi"),
        "priv_activity_history" => ("История", "активности"),
        "priv_rdp_cache" => ("Кэш", "Удалённого рабочего стола"),
        "priv_explorer_history" => ("История", "Проводника"),
        "gfx_intel_vulkan_shaders" => ("Шейдеры", "Intel и Vulkan"),
        "gfx_windows_photos_cache" => ("Медиакэш", "Фотографии Windows"),
        "app_steam_cache" => ("Кэш", "Steam"),
        "app_epic_games_cache" => ("Веб-кэш", "Epic Games"),
        "app_zoom_cache" => ("Логи и WebView", "Zoom"),
        "app_onedrive_office_logs" => ("Диагностика", "OneDrive и Office"),
        "app_discord_cache" => ("Кэш", "Discord"),
        "app_teams_slack_cache" => ("Кэш", "Teams и Slack"),
        "app_spotify_cache" => ("Медиакэш", "Spotify"),
        "app_windows_widgets_store" => ("Кэш", "Виджеты и MS Store"),
        "dev_node_cache" => ("Кэш пакетов", "Node.js"),
        "dev_python_cache" => ("Кэш", "Python (pip и uv)"),
        "dev_gradle_maven_cache" => ("Кэш сборок", "Gradle"),
        "dev_jetbrains_cache" => ("Кэш IDE", "JetBrains"),
        "dev_nuget_dotnet_cache" => ("HTTP-кэш", ".NET NuGet"),
        "dev_vscode_cursor_cache" => ("Кэш IDE", "VS Code и Cursor"),
        "dev_cargo_rust_cache" => ("Кэш крейтов", "Rust Cargo"),
        "dev_ai_models_cache" => ("Кэш моделей", "AI и Headless"),
        "reg_app_paths" => ("Пути приложений", "(App Paths)"),
        "reg_mui_cache" => ("Кэш оболочки", "MuiCache"),
        "reg_startup" => ("Автозагрузка", "(Startup Run)"),
        "reg_appcompat_store" => ("Совместимость", "AppCompat Store"),
        "reg_run_mru" => ("История", "Run и TypedMRU"),
        "reg_opensave_mru" => ("История диалогов", "ComDlg32 MRU"),
        "reg_context_menu" => ("Контекстное", "меню"),
        _ => (fallback_prefix, fallback_suffix),
    }
}

pub fn target_full_name(
    lang: Lang,
    id: &str,
    fallback_prefix: &'static str,
    fallback_suffix: &'static str,
) -> String {
    let (p, s) = target_display_name(lang, id, fallback_prefix, fallback_suffix);
    let p = p.trim();
    let s = s.trim();
    if s.is_empty() {
        p.to_string()
    } else if p.is_empty() {
        s.to_string()
    } else {
        format!("{p} {s}")
    }
}

pub fn target_tagline(lang: Lang, id: &str, fallback: &'static str) -> &'static str {
    if lang == Lang::En {
        return fallback;
    }
    if matches!(lang, Lang::Uk | Lang::De) {
        return catalog::target(lang, id)
            .map(|(_, description)| description)
            .unwrap_or(fallback);
    }
    match id {
        "fs_user_temp" => "Временные файлы текущего пользователя",
        "fs_win_temp" => "Временный кэш операционной системы",
        "fs_recycle" => "Хранилище удалённых файлов",
        "gfx_thumbnails" => "Кэш иконок и миниатюр Проводника",
        "fs_crash_dumps" => "Дампы памяти и минидампы ошибок",
        "fs_wer" => "Служба отчётов об ошибках Windows (WER)",
        "fs_logs" => "Диагностические журналы (*.log, *.etl)",
        "fs_delivery_opt" => "Кэш распространения обновлений Windows",
        "gfx_directx_shaders" => "Скомпилированный кэш шейдеров Direct3D",
        "priv_recent_docs" => "Ярлыки недавних файлов и списки переходов",
        "fs_event_traces" => "Бинарные логи сессий трассировки (*.etl)",
        "priv_notifications" => "Картинки уведомлений и кэш Центра действий",
        "fs_client_cbs_temp" => "Временный кэш оболочки и меню Пуск",
        "gfx_gpu_shaders" => "Кэш шейдеров DX/GL/Vulkan от NVIDIA и AMD",
        "fs_wu_download" => "Кэш пакетов обновлений и логи DataStore",
        "fs_setup_clr_logs" => "Логи SetupAPI, Panther и .NET CLR",
        "fs_inet_cache" => "Временный интернет- и HTTP-кэш WinINet",
        "fs_cryptnet_cache" => "Кэш списков отзыва сертификатов и OCSP",
        "br_chrome_cache" => "Медиа-, код- и шейдерный кэш Chromium",
        "br_edge_cache" => "Интернет- и шейдерный кэш Microsoft Edge",
        "br_firefox_cache" => "Кэш Mozilla Gecko Cache2 и кэш запуска",
        "br_opera_cache" => "Дисковый, GPU- и шейдерный кэш Opera и Opera GX",
        "br_brave_cache" => "Дисковый, код- и шейдерный кэш Brave",
        "br_vivaldi_cache" => "Медиа-, код- и GPU-кэш Vivaldi",
        "priv_activity_history" => "База данных временной шкалы Windows",
        "priv_rdp_cache" => "Кэш фрагментов экрана клиента RDP",
        "priv_explorer_history" => "История оболочки, поиска и логи WebCache",
        "gfx_intel_vulkan_shaders" => "Кэш шейдеров Intel GPU и конвейера Vulkan",
        "gfx_windows_photos_cache" => "Плитки, TempState и кэш WebView приложения Фотографии",
        "app_steam_cache" => "HTML/GPU-кэш, HTTP appcache, логи и дампы Steam",
        "app_epic_games_cache" => "Веб-кэш Chromium, логи и отчёты о сбоях Epic Games",
        "app_zoom_cache" => "Диагностические логи, дампы и кэш WebView2 Zoom",
        "app_onedrive_office_logs" => "Логи синхронизации OneDrive и кэш Office Wef",
        "app_discord_cache" => "Медиакэш, Code Cache, GPUCache и кэш шейдеров Discord",
        "app_teams_slack_cache" => "Кэш Microsoft Teams (EBWebView) и Slack",
        "app_spotify_cache" => "Зашифрованный аудиокэш и кэш браузера Spotify",
        "app_windows_widgets_store" => "Кэш WebView виджетов Windows и Microsoft Store",
        "dev_node_cache" => "Кэш npm, pnpm, Yarn и Bun",
        "dev_python_cache" => "HTTP/wheel-кэш pip, uv и Poetry",
        "dev_gradle_maven_cache" => "Кэш сборок Java/Android Gradle и логи демона",
        "dev_jetbrains_cache" => "Системный кэш, JCEF и логи IntelliJ, WebStorm, GoLand",
        "dev_nuget_dotnet_cache" => "Кэш метаданных NuGet v3, плагинов и временных файлов",
        "dev_vscode_cursor_cache" => "CachedData, Code Cache, GPUCache и логи VS Code и Cursor",
        "dev_cargo_rust_cache" => "Скачанные архивы .crate из реестра Cargo",
        "dev_ai_models_cache" => "Кэш HuggingFace Hub и браузеры Playwright/Puppeteer",
        "reg_app_paths" => "Битые записи путей к приложениям в реестре",
        "reg_mui_cache" => "Устаревшие ссылки MuiCache на удалённые программы",
        "reg_startup" => "Устаревшие команды автозагрузки в реестре",
        "reg_appcompat_store" => "Устаревшие записи помощника совместимости программ",
        "reg_run_mru" => "История команд Win+R и адресной строки Проводника",
        "reg_opensave_mru" => "История диалогов Открыть/Сохранить и последних папок",
        "reg_context_menu" => "Битые команды и обработчики контекстного меню",
        _ => fallback,
    }
}

fn slavic_plural(n: u64, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    let mod100 = n % 100;
    if (11..=14).contains(&mod100) {
        return many;
    }
    match n % 10 {
        1 => one,
        2..=4 => few,
        _ => many,
    }
}

pub fn localize_metric(lang: Lang, text: &str) -> String {
    if lang == Lang::En {
        return text.to_string();
    }
    let (metric, in_use) = text
        .trim()
        .split_once(" (")
        .and_then(|(metric, suffix)| {
            suffix
                .strip_suffix(" in use)")
                .map(|count| (metric, Some(count)))
        })
        .unwrap_or((text.trim(), None));
    if let Some((num_part, unit)) = metric.rsplit_once(' ') {
        let digits: String = num_part.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<u64>() {
            let word = match (lang, unit.to_ascii_lowercase().as_str()) {
                (Lang::Ru, "key" | "keys") => slavic_plural(n, "ключ", "ключа", "ключей"),
                (Lang::Ru, "file" | "files") => slavic_plural(n, "файл", "файла", "файлов"),
                (Lang::Uk, "key" | "keys") => slavic_plural(n, "ключ", "ключі", "ключів"),
                (Lang::Uk, "file" | "files") => slavic_plural(n, "файл", "файли", "файлів"),
                (Lang::De, "key" | "keys") => "Schlüssel",
                (Lang::De, "file" | "files") => {
                    if n == 1 {
                        "Datei"
                    } else {
                        "Dateien"
                    }
                }
                _ => return text.to_string(),
            };
            let mut result = format!("{num_part} {word}");
            if let Some(count) = in_use {
                result.push_str(&format!(" ({count} {})", tr(lang, "in use", "занято")));
            }
            return result;
        }
    }
    text.to_string()
}
