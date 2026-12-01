use crate::ui::i18n::{Lang, localize_metric, target_display_name, target_tagline, tr};
use crate::ui::model::default_targets;

#[test]
fn saved_language_codes_round_trip_without_case_or_whitespace_dependencies() {
    for lang in Lang::ALL {
        assert_eq!(Lang::from_code(lang.code()), lang);
        assert_eq!(
            Lang::from_code(&format!(" {} \n", lang.code().to_lowercase())),
            lang
        );
    }
    assert_eq!(Lang::from_code(""), Lang::En);
    assert_eq!(Lang::from_code("unknown"), Lang::En);
}

#[test]
fn file_counts_use_the_selected_languages_plural_rules() {
    for (count, uk) in [
        (0, "файлів"),
        (1, "файл"),
        (2, "файли"),
        (5, "файлів"),
        (11, "файлів"),
        (21, "файл"),
        (22, "файли"),
        (101, "файл"),
        (111, "файлів"),
    ] {
        let source = format!("{count} files");
        assert_eq!(localize_metric(Lang::Uk, &source), format!("{count} {uk}"));
        let de = if count == 1 { "Datei" } else { "Dateien" };
        assert_eq!(localize_metric(Lang::De, &source), format!("{count} {de}"));
    }
    assert_eq!(localize_metric(Lang::Ru, "22 files"), "22 файла");
    assert_eq!(localize_metric(Lang::En, "2 files"), "2 files");
}

#[test]
fn registry_counts_and_locked_files_preserve_numbers() {
    assert_eq!(localize_metric(Lang::Uk, "1,024 keys"), "1,024 ключі");
    assert_eq!(localize_metric(Lang::De, "1,024 keys"), "1,024 Schlüssel");
    assert_eq!(
        localize_metric(Lang::Uk, "0 files (2 in use)"),
        "0 файлів (2 зайнято)"
    );
    assert_eq!(
        localize_metric(Lang::De, "1 file (3 in use)"),
        "1 Datei (3 in Verwendung)"
    );
    assert_eq!(localize_metric(Lang::De, "12.4 MB"), "12.4 MB");
    assert_eq!(
        localize_metric(Lang::Uk, "5 files (custom)"),
        "5 files (custom)"
    );
}

#[test]
fn every_builtin_cleaning_target_has_ukrainian_and_german_names_and_descriptions() {
    for lang in [Lang::Uk, Lang::De] {
        for target in default_targets() {
            let (name, suffix) = target_display_name(lang, target.id, "missing name", "");
            assert_ne!(name, "missing name", "missing name: {lang:?} {}", target.id);
            assert!(!name.is_empty());
            assert!(suffix.is_empty());
            let description = target_tagline(lang, target.id, "missing description");
            assert_ne!(
                description, "missing description",
                "missing description: {lang:?} {}",
                target.id
            );
            assert!(!description.is_empty());
        }
    }
}

#[test]
fn switching_languages_selects_new_strings_and_preserves_unknown_targets() {
    assert_eq!(tr(Lang::En, "CANCEL", "ОТМЕНА"), "CANCEL");
    assert_eq!(tr(Lang::Ru, "CANCEL", "ОТМЕНА"), "ОТМЕНА");
    assert_eq!(tr(Lang::Uk, "CANCEL", "ОТМЕНА"), "Скасувати");
    assert_eq!(tr(Lang::De, "CANCEL", "ОТМЕНА"), "Abbrechen");
    for lang in Lang::ALL {
        assert_eq!(
            target_display_name(lang, "custom_rule", "Custom", "Cache"),
            ("Custom", "Cache")
        );
        assert_eq!(
            target_tagline(lang, "custom_rule", "custom description"),
            "custom description"
        );
    }
}
