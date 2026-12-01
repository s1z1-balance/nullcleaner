use super::sandbox::{EnvSandbox, assert_target_purge_cycle};

#[test]
fn apps_category_targets_scan_and_purge_correctly() {
    let sb = EnvSandbox::new("apps");

    sb.write_mock("AppData/Local/Steam/htmlcache/Cache/Cache_Data/f_01", 512);
    sb.write_mock(
        "Program Files (x86)/Steam/appcache/httpcache/00/http.bin",
        512,
    );
    sb.write_mock("Program Files (x86)/Steam/logs/content_log.txt", 512);
    sb.write_mock("Program Files (x86)/Steam/dumps/crash.dmp", 512);
    sb.write_mock(
        "AppData/Local/EpicGamesLauncher/Saved/webcache_4430/Cache/Cache_Data/f_01",
        512,
    );
    sb.write_mock(
        "AppData/Local/EpicGamesLauncher/Saved/Logs/EpicGamesLauncher.log",
        512,
    );
    sb.write_mock("AppData/Roaming/Zoom/logs/zoom_crash.log", 512);
    sb.write_mock(
        "AppData/Roaming/Zoom/data/WebviewCacheX64/user1/EBWebView/Default/Cache/Cache_Data/f_01",
        512,
    );
    sb.write_mock(
        "AppData/Local/Microsoft/OneDrive/logs/Common/DeviceHealthSummaryConfiguration.ini.log",
        512,
    );
    sb.write_mock("AppData/Local/Microsoft/Office/16.0/Wef/wef_cache.bin", 512);
    sb.write_mock("AppData/Roaming/discord/Cache/Cache_Data/f_001", 1024);
    sb.write_mock("AppData/Roaming/discord/GPUCache/data_0", 512);
    sb.write_mock(
        "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView/WV2Profile_tfw/Cache/Cache_Data/f_01",
        1024,
    );
    sb.write_mock("AppData/Roaming/Slack/Cache/Cache_Data/f_01", 512);
    sb.write_mock("AppData/Roaming/Slack/logs/default.log", 512);
    sb.write_mock("AppData/Local/Spotify/Data/audio_chunk.bnk", 1024);
    sb.write_mock("AppData/Local/Spotify/Browser/Cache/Cache_Data/f_01", 512);
    sb.write_mock(
        "AppData/Local/Packages/MicrosoftWindows.Client.WebExperience_cw5n1h2txyewy/LocalState/EBWebView/Default/Cache/Cache_Data/f_01",
        512,
    );
    sb.write_mock(
        "AppData/Local/Packages/Microsoft.WindowsStore_8wekyb3d8bbwe/LocalCache/store_tile.bin",
        512,
    );

    for target_id in [
        "app_steam_cache",
        "app_epic_games_cache",
        "app_zoom_cache",
        "app_onedrive_office_logs",
        "app_discord_cache",
        "app_teams_slack_cache",
        "app_spotify_cache",
        "app_windows_widgets_store",
    ] {
        assert_target_purge_cycle(target_id);
    }
}

#[test]
fn apps_parallel_shards_and_summary_mode_preserve_exact_counts() {
    use crate::core::CleanMode;
    use crate::modules::CleanerModule;
    use crate::modules::apps::AppCacheCleaner;
    use crate::modules::execute_target_summary;

    let sb = EnvSandbox::new("apps_parallel");

    // Multi-shard Spotify Data (triggers parallel subdir fan-out) + multiple Chromium cache trees
    for shard in ["00", "01", "02", "03", "ff"] {
        sb.write_mock(format!("AppData/Local/Spotify/Data/{shard}/chunk.bnk"), 256);
    }
    sb.write_mock("AppData/Roaming/discord/Cache/Cache_Data/f_01", 256);
    sb.write_mock("AppData/Roaming/discord/Code Cache/js/f_02", 256);
    sb.write_mock("AppData/Roaming/discord/GPUCache/data_0", 256);

    let summary = execute_target_summary("app_spotify_cache", CleanMode::DryRun);
    assert_eq!(summary.items_scanned, 5);
    assert_eq!(summary.bytes_reclaimed, 5 * 256);
    assert!(
        summary.details.is_empty(),
        "summary_only must not allocate details"
    );

    let cleaner = AppCacheCleaner::new();
    let dry = cleaner.execute(CleanMode::DryRun);
    assert_eq!(dry.items_scanned, 8);
    assert_eq!(dry.bytes_reclaimed, 8 * 256);

    let clean = cleaner.execute(CleanMode::Standard);
    assert_eq!(clean.items_cleaned, 8);
    assert_eq!(clean.items_failed, 0);

    let post = cleaner.execute(CleanMode::DryRun);
    assert_eq!(post.items_scanned, 0);
}
