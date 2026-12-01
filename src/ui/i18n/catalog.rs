use super::Lang;

pub(super) fn text(lang: Lang, key: &str) -> &str {
    let (uk, de) = match key {
        "CHECKED JUST NOW" => ("Щойно перевірено", "Gerade geprüft"),
        "Reclaimable storage" => ("Можна звільнити", "Freigebbarer Speicher"),
        "Scanned objects" => ("Перевірено об’єктів", "Geprüfte Objekte"),
        "Locked / skipped" => ("Зайнято / пропущено", "Gesperrt / übersprungen"),
        "Audit time" => ("Час перевірки", "Prüfdauer"),
        "s" => ("с", "s"),
        "Zero overwrite (best effort)" => (
            "Перезапис нулями (за можливості)",
            "Mit Nullen überschreiben (soweit möglich)",
        ),
        "Attempt to overwrite file contents with zeros before deletion" => (
            "Спробувати перезаписати вміст файлів нулями перед видаленням",
            "Dateiinhalte vor dem Löschen nach Möglichkeit mit Nullen überschreiben",
        ),
        "SYSTEM DEBLOAT & PRIVACY POLICY" => (
            "Зайве ПЗ і політики приватності",
            "Bloatware und Datenschutzrichtlinien",
        ),
        "ITEMS" => ("елементів", "Einträge"),
        "RISK TIER" => ("Рівень ризику", "Risikostufe"),
        "SAFE" => ("Безпечно", "Sicher"),
        "CAREFUL" => ("Обережно", "Vorsicht"),
        "EXPERT" => ("Експерт", "Experte"),
        "Removing system components can break Windows Update or features and may not be reversible. Create a restore point before continuing. Use at your own risk." => {
            (
                "Видалення системних компонентів може порушити роботу Windows Update або функцій ОС і бути незворотним. Перш ніж продовжити, створіть точку відновлення. Ви дієте на власний ризик.",
                "Das Entfernen von Systemkomponenten kann Windows Update oder Funktionen beeinträchtigen und lässt sich möglicherweise nicht rückgängig machen. Erstellen Sie vorher einen Wiederherstellungspunkt. Die Nutzung erfolgt auf eigenes Risiko.",
            )
        }
        "PRIVILEGE: ELEVATED — FULL REMOVAL ENABLED" => (
            "Права адміністратора — повне видалення доступне",
            "Administratorrechte — vollständiges Entfernen verfügbar",
        ),
        "PRIVILEGE: STANDARD — RUN AS ADMINISTRATOR FOR FULL REMOVAL & RESTORE POINT" => (
            "Звичайні права — запустіть від імені адміністратора для повного видалення й точки відновлення",
            "Standardrechte — für vollständiges Entfernen und Wiederherstellungspunkt als Administrator starten",
        ),
        "SELECTED" => ("Вибрано", "Ausgewählt"),
        "SELECT SAFE" => ("Вибрати безпечні", "Sichere auswählen"),
        "CLEAR" => ("Скинути", "Zurücksetzen"),
        "RESCAN" => ("Оновити", "Neu prüfen"),
        "EXECUTE SELECTED" => ("Видалити вибрані", "Auswahl entfernen"),
        "ENUMERATING BLOATWARE..." => ("Пошук зайвого ПЗ…", "Bloatware wird gesucht…"),
        "TARGET RULE SPECIFICATION" => ("Опис правила", "Regeldetails"),
        "CLOSE ×" => ("Закрити ×", "Schließen ×"),
        "RULE ID" => ("ID правила", "Regel-ID"),
        "CATEGORY" => ("Категорія", "Kategorie"),
        "SYSTEM" => ("Система", "System"),
        "BROWSERS" => ("Браузери", "Browser"),
        "APPS" => ("Програми", "Apps"),
        "DEV & AI" => ("Dev і ШІ", "Dev & KI"),
        "GRAPHICS" => ("Графіка", "Grafik"),
        "PRIVACY" => ("Приватність", "Datenschutz"),
        "REGISTRY" => ("Реєстр", "Registry"),
        "CONFIGURED SCOPE" => ("Область", "Geltungsbereich"),
        "DETECTED FOOTPRINT" => ("Знайдено", "Ermittelter Speicherbedarf"),
        "GUARDED: Registry entries are strictly verified against disk paths before removal." => (
            "Захищено: перед видаленням записи реєстру перевіряються за шляхами на диску.",
            "Geschützt: Registry-Einträge werden vor dem Entfernen anhand der Dateipfade geprüft.",
        ),
        "OPT-IN RULE: Loaded from the embedded safe-rule catalog. Root folders are preserved." => (
            "Правило каталогу: завантажено з вбудованого каталогу безпечних правил. Кореневі папки зберігаються.",
            "Optionale Regel aus dem integrierten Katalog sicherer Regeln. Stammordner bleiben erhalten.",
        ),
        "VERIFIED TARGET: Active OS and application handles are automatically bypassed." => (
            "Перевірена ціль: файли, зайняті системою та програмами, автоматично пропускаються.",
            "Geprüftes Ziel: Von System oder Apps verwendete Dateien werden automatisch übersprungen.",
        ),
        "CLOSE SPECIFICATION" => ("Закрити опис", "Details schließen"),
        "CONFIRM PURGE EXECUTION" => ("Підтвердження очищення", "Bereinigung bestätigen"),
        "ESC · CANCEL ×" => ("ESC · Скасувати ×", "ESC · Abbrechen ×"),
        "Purge" => ("Очистити", "Bereinigen"),
        "Permanent removal of verified cache, log, and privacy artifacts." => (
            "Безповоротне видалення перевірених кешів, журналів і слідів активності.",
            "Geprüfte Caches, Protokolle und Aktivitätsspuren werden dauerhaft entfernt.",
        ),
        "TARGET SCOPE" => ("Область очищення", "Bereinigungsumfang"),
        "ESTIMATED RECLAIM" => ("Можна звільнити", "Freigebbarer Speicher"),
        "SANITIZATION MODE" => ("Режим видалення", "Löschverfahren"),
        "ZERO OVERWRITE" => ("Перезапис нулями", "Mit Nullen überschreiben"),
        "STANDARD + POSIX UNLINK" => ("Стандартний + POSIX unlink", "Standard + POSIX unlink"),
        "Open application handles are safely skipped. Unlinked files cannot be recovered." => (
            "Відкриті файли безпечно пропускаються. Видалені файли не можна відновити.",
            "Geöffnete Dateien werden sicher übersprungen. Gelöschte Dateien lassen sich nicht wiederherstellen.",
        ),
        "NOTE: Zero-fill overwrite is best-effort on wear-leveled SSDs and cloud storage." => (
            "Примітка: на SSD із вирівнюванням зносу та в хмарних сховищах перезапис нулями виконується за можливості.",
            "Hinweis: Auf SSDs mit Wear-Leveling und in Cloud-Speichern ist das Überschreiben mit Nullen nur eingeschränkt möglich.",
        ),
        "CANCEL" => ("Скасувати", "Abbrechen"),
        "EXECUTE PURGE" => ("Почати очищення", "Bereinigung starten"),
        "UPDATE ERROR" => ("Помилка оновлення", "Updatefehler"),
        "UPDATE FAILED" => ("Не вдалося оновити", "Update fehlgeschlagen"),
        "DISMISS" => ("Закрити", "Schließen"),
        "RELEASES PAGE ↗" => ("Сторінка випусків ↗", "Versionsübersicht ↗"),
        "UPDATE" => ("Оновлення", "Update"),
        "NEW VERSION AVAILABLE" => ("Доступна нова версія", "Neue Version verfügbar"),
        "DOWNLOADING & INSTALLING UPDATE..." => (
            "Завантаження й установлення оновлення…",
            "Update wird heruntergeladen und installiert…",
        ),
        "UPDATE NOW" => ("Оновити", "Jetzt aktualisieren"),
        "RULES ↗" => ("Правила ↗", "Regeln ↗"),
        "Available" => ("Доступно", "Verfügbar"),
        "Guarded audit" => ("Захищено", "Geschützt"),
        "Cleaned" => ("Очищено", "Bereinigt"),
        "space" => ("обсягу", "Speicherplatz"),
        "PURGE TARGET" => ("Очистити", "Bereinigen"),
        "GRID" => ("Сітка", "Raster"),
        "TABLE" => ("Таблиця", "Tabelle"),
        "SECURITY & AUDIT EVENT LOGS" => (
            "Журнал безпеки й перевірок",
            "Sicherheits- und Prüfprotokoll",
        ),
        "SESSION" => ("Сеанс", "Sitzung"),
        "CURRENT STATUS" => ("Поточний стан", "Aktueller Status"),
        "Cleaner" => ("Очищення", "Bereinigung"),
        "Files and privacy" => ("Файли та приватність", "Dateien und Datenschutz"),
        "Registry" => ("Реєстр", "Registry"),
        "Integrity checks" => ("Перевірка цілісності", "Integritätsprüfung"),
        "Uninstaller" => ("Деінсталятор", "Deinstallation"),
        "Installed apps" => ("Установлені програми", "Installierte Apps"),
        "Bloatware" => ("Зайве ПЗ", "Bloatware"),
        "Apps and policies" => ("Програми й політики", "Apps und Richtlinien"),
        "Audit logs" => ("Журнал перевірок", "Prüfprotokoll"),
        "Session activity" => ("Активність сеансу", "Sitzungsaktivität"),
        "TARGET COMPONENT" => ("Компонент", "Komponente"),
        "SCOPE & PATH" => ("Область і шлях", "Bereich und Pfad"),
        "STATUS" => ("Стан", "Status"),
        "SPACE" => ("Розмір", "Größe"),
        "ACTION" => ("Дія", "Aktion"),
        "PURGE" => ("Очистити", "Bereinigen"),
        "RUN PURGE" => ("Очистити", "Bereinigen"),
        "ANALYZE" => ("Аналіз", "Prüfen"),
        "Search targets" => ("Пошук цілей", "Ziele suchen"),
        "ALL APPS" => ("Усі", "Alle"),
        "DESKTOP (WIN32)" => ("Програми (Win32)", "Desktop (Win32)"),
        "MS STORE (UWP)" => ("MS Store (UWP)", "MS Store (UWP)"),
        "LARGE (>100 MB)" => ("Великі (>100 МБ)", "Groß (>100 MB)"),
        "RESCAN APPS" => ("Оновити", "Neu prüfen"),
        "Search applications" => ("Пошук програм", "Apps suchen"),
        "ALL" => ("Усі", "Alle"),
        "WINDOWS OPERATING SYSTEM CACHES & LOGS" => (
            "Системні кеші й журнали Windows",
            "Systemcaches und Protokolle von Windows",
        ),
        "BROWSER CACHES & SHADER STORAGE" => {
            ("Кеші браузерів і шейдери", "Browser- und Shader-Caches")
        }
        "DESKTOP & UWP APPLICATION CACHES" => (
            "Кеші настільних і UWP-програм",
            "Caches von Desktop- und UWP-Apps",
        ),
        "DEVELOPER TOOLS, COMPILERS & AI FRAMEWORKS" => (
            "Засоби розробки, компілятори та ШІ",
            "Entwicklungswerkzeuge, Compiler und KI",
        ),
        "GPU DRIVER SHADERS, 3D & THUMBNAIL CACHES" => (
            "Шейдери GPU, 3D і кеші ескізів",
            "GPU-Shader, 3D- und Miniaturansicht-Caches",
        ),
        "USER ACTIVITY, RECENT DOCS & SHELL TRACES" => (
            "Активність користувача, недавні файли та сліди оболонки",
            "Nutzeraktivität, zuletzt verwendete Dateien und Shell-Spuren",
        ),
        "GUARDED REGISTRY INTEGRITY VERIFICATION" => (
            "Захищена перевірка цілісності реєстру",
            "Geschützte Integritätsprüfung der Registry",
        ),
        "VERIFIED FILE & PRIVACY PURGE TARGETS" => (
            "Перевірені цілі очищення файлів і приватності",
            "Geprüfte Ziele für Datei- und Datenschutzbereinigung",
        ),
        "TARGETS" => ("цілей", "Ziele"),
        "REGISTRY INTEGRITY" => ("Цілісність реєстру", "Registry-Integrität"),
        "KEYS AUDITED" => ("розділів перевірено", "Schlüssel geprüft"),
        "in use" => ("зайнято", "in Verwendung"),
        "SORT: SIZE ↓" => ("Розмір ↓", "Größe ↓"),
        "SORT: NAME A-Z" => ("Назва A–Z", "Name A–Z"),
        "SORT: DATE ↓" => ("Дата ↓", "Datum ↓"),
        "INSTALLED APPLICATIONS & COMPLETE REMNANT UNINSTALLER" => (
            "Установлені програми й видалення залишків",
            "Installierte Apps und Entfernung von Restdateien",
        ),
        "APPLICATIONS" => ("програм", "Apps"),
        "INSTALLED FOOTPRINT" => ("Зайняте місце", "Belegter Speicher"),
        "DETECTED PACKAGES" => ("Знайдені пакети", "Erkannte Pakete"),
        "TOTAL" => ("усього", "gesamt"),
        "15%  ·  EXECUTING COMPLETE UNINSTALLATION..." => (
            "15% · Повне видалення…",
            "15% · Vollständige Deinstallation…",
        ),
        "SCANNING  ·  ENUMERATING HKLM / WOW6432NODE / HKCU / APPX REPOSITORIES..." => (
            "Пошук у сховищах HKLM / WOW6432Node / HKCU / AppX…",
            "HKLM / WOW6432Node / HKCU / AppX werden durchsucht…",
        ),
        "SUBSYSTEM TELEMETRY" => ("Стан підсистеми", "Subsystemstatus"),
        "READY FOR COMPLETE UNINSTALL (NATIVE UNINSTALLER + DEEP REMNANT SCAN)" => (
            "Готово до видалення: деінсталятор і пошук залишків",
            "Bereit: Deinstallation und gründliche Suche nach Restdateien",
        ),
        "APPLICATION & PUBLISHER" => ("Програма й видавець", "App und Herausgeber"),
        "SOURCE & INSTALLER" => ("Джерело й інсталятор", "Quelle und Installer"),
        "INSTALLED" => ("Установлено", "Installiert"),
        "FOOTPRINT" => ("Розмір", "Speicherbedarf"),
        "COMPLETE REMOVAL" => ("Повне видалення", "Vollständig entfernen"),
        "UNINSTALL" => ("Видалити", "Deinstallieren"),
        "COMPLETE UNINSTALL" => ("Повністю видалити", "Vollständig entfernen"),
        "UNINSTALLING" => ("Видалення", "Deinstallation"),
        "COMPLETE UNINSTALLATION" => ("Повне видалення", "Vollständige Deinstallation"),
        "NATIVE UNINSTALLER + DEEP REMNANT EXPUNGER" => (
            "Деінсталятор і ретельне видалення залишків",
            "Deinstallation und gründliche Entfernung von Restdateien",
        ),
        "STEP 1/4 · INITIALIZING UNINSTALLER" => (
            "Крок 1/4 · Підготовка деінсталятора",
            "Schritt 1/4 · Deinstallation vorbereiten",
        ),
        "STEP 2/4 · EXECUTING NATIVE UNINSTALLER" => (
            "Крок 2/4 · Запуск деінсталятора",
            "Schritt 2/4 · Deinstallation ausführen",
        ),
        "STEP 3/4 · DEEP-SCANNING POST-UNINSTALL REMNANTS" => (
            "Крок 3/4 · Пошук залишків",
            "Schritt 3/4 · Restdateien suchen",
        ),
        "STEP 4/4 · VERIFYING & REFRESHING CATALOG" => (
            "Крок 4/4 · Перевірка й оновлення списку",
            "Schritt 4/4 · App-Liste prüfen und aktualisieren",
        ),
        "Launching uninstallation worker..." => (
            "Запуск процесу видалення…",
            "Deinstallation wird gestartet…",
        ),
        "COMPLETE · APPLICATION & REMNANTS EXPUNGED" => (
            "Завершено · Програму й залишки видалено",
            "Abgeschlossen · App und Restdateien entfernt",
        ),
        "COMPLETE" => ("Завершено", "Abgeschlossen"),
        "Uninstallation finished." => ("Видалення завершено.", "Deinstallation abgeschlossen."),
        "LIVE UNINSTALLATION TELEMETRY LOG" => (
            "Журнал процесу видалення",
            "Live-Protokoll der Deinstallation",
        ),
        "PLEASE WAIT — UNINSTALLER & REMNANT SCANNER IN PROGRESS..." => (
            "Зачекайте — триває видалення й пошук залишків…",
            "Bitte warten — Deinstallation und Suche nach Restdateien laufen…",
        ),
        "DONE / CLOSE" => ("Готово / закрити", "Fertig / schließen"),
        "UNINSTALL COMMAND STRING" => ("Команда видалення", "Deinstallationsbefehl"),
        "REMOVAL PIPELINE OPTIONS" => ("Параметри видалення", "Deinstallationsoptionen"),
        "1. Execute official application uninstaller first" => (
            "1. Спершу запустити офіційний деінсталятор програми",
            "1. Zuerst die offizielle Deinstallation der App ausführen",
        ),
        "   Prefer silent/unattended flags (/qn, /VERYSILENT, /S) when supported" => (
            "   Використовувати тихий режим (/qn, /VERYSILENT, /S), якщо підтримується",
            "   Stillen Modus (/qn, /VERYSILENT, /S) verwenden, falls unterstützt",
        ),
        "2. Deep-scan & purge leftover AppData folders, shortcuts, and registry keys" => (
            "2. Знайти й видалити залишки AppData, ярлики та ключі реєстру",
            "2. Verbliebene AppData-Ordner, Verknüpfungen und Registry-Schlüssel suchen und entfernen",
        ),
        "No pre-existing remnant paths detected outside native uninstaller." => (
            "Додаткових залишкових шляхів поза деінсталятором не знайдено.",
            "Keine zusätzlichen Restdateipfade außerhalb der regulären Deinstallation gefunden.",
        ),
        "USER APP" => ("Програма користувача", "Nutzer-App"),
        "MSI PACKAGE" => ("Пакет MSI", "MSI-Paket"),
        "NSIS INSTALLER" => ("Інсталятор NSIS", "NSIS-Installer"),
        "WIN32 UNINSTALLER" => ("Деінсталятор Win32", "Win32-Deinstallation"),
        "INSTALL DIR" => ("Папка встановлення", "Installationsordner"),
        "LOCAL APPDATA" => ("Локальна AppData", "Lokale AppData"),
        "ROAMING APPDATA" => ("Переміщувана AppData", "Roaming-AppData"),
        "SHORTCUT (.LNK)" => ("Ярлик (.lnk)", "Verknüpfung (.lnk)"),
        "REGISTRY UNINSTALL" => ("Запис видалення в реєстрі", "Deinstallationseintrag"),
        "REGISTRY CONFIG" => ("Налаштування реєстру", "Registry-Konfiguration"),
        "WINDOWS SERVICE" => ("Служба Windows", "Windows-Dienst"),
        "SCHEDULED TASK" => ("Заплановане завдання", "Geplante Aufgabe"),
        "WORKING" => ("Виконується", "In Bearbeitung"),
        "Starting..." => ("Початок…", "Wird gestartet…"),
        "DEBLOAT COMPLETE" => (
            "Видалення зайвого ПЗ завершено",
            "Bloatware-Bereinigung abgeschlossen",
        ),
        "EXECUTION LOG" => ("Журнал виконання", "Ausführungsprotokoll"),
        "No removable bloatware or unapplied privacy policies detected on this system." => (
            "Не знайдено зайвого ПЗ для видалення або незастосованих політик приватності.",
            "Keine entfernbare Bloatware oder noch anzuwendenden Datenschutzrichtlinien gefunden.",
        ),
        "INCLUDED" => ("Включено", "Ausgewählt"),
        "INCLUDE IN PASS" => ("Включити", "Auswählen"),
        "[ INCLUDED ]" => ("[ Включено ]", "[ Ausgewählt ]"),
        "[ NOT INCLUDED ]" => ("[ Не включено ]", "[ Nicht ausgewählt ]"),
        "BLOAT COMPONENT" => ("Компонент", "Komponente"),
        "SCOPE & IMPACT" => ("Область і вплив", "Bereich und Auswirkung"),
        "OPT-IN" => ("Вибір", "Auswahl"),
        "SYSTEM DEBLOAT" => ("Видалення зайвого ПЗ", "Bloatware entfernen"),
        "HIGH-RISK OPERATION CONFIRMATION" => (
            "Підтвердження ризикованої дії",
            "Risikoreichen Vorgang bestätigen",
        ),
        "Remove Windows bloatware & policies?" => (
            "Видалити зайве ПЗ і змінити політики Windows?",
            "Bloatware entfernen und Windows-Richtlinien ändern?",
        ),
        "NOT ELEVATED — restore point creation, app de-provisioning, optional features, and machine-wide policies require administrator privileges. Run nullcleaner as administrator to enable them." => {
            (
                "Немає прав адміністратора. Для точки відновлення, видалення підготовлених пакетів, додаткових функцій і загальносистемних політик запустіть nullcleaner від імені адміністратора.",
                "Keine Administratorrechte. Wiederherstellungspunkte, das Entfernen bereitgestellter Apps, optionale Funktionen und systemweite Richtlinien erfordern Administratorrechte. Starten Sie nullcleaner als Administrator.",
            )
        }
        "Create a Windows restore point before removing (recommended)" => (
            "Створити точку відновлення Windows перед видаленням (рекомендовано)",
            "Vor dem Entfernen einen Windows-Wiederherstellungspunkt erstellen (empfohlen)",
        ),
        "I understand EXPERT items can affect Windows servicing and may not be reversible." => (
            "Я розумію, що елементи рівня «Експерт» можуть вплинути на обслуговування Windows і бути незворотними.",
            "Ich verstehe, dass Einträge der Stufe Experte die Windows-Wartung beeinträchtigen können und möglicherweise nicht rückgängig zu machen sind.",
        ),
        "I understand this action modifies system components and I accept the risk." => (
            "Я розумію, що ця дія змінює системні компоненти, і приймаю ризик.",
            "Ich verstehe, dass dieser Vorgang Systemkomponenten verändert, und akzeptiere das Risiko.",
        ),
        "CONTINUE — I UNDERSTAND" => ("Продовжити — я розумію", "Fortfahren — verstanden"),
        "Removable & re-installable; no system function is affected." => (
            "Можна видалити й установити знову; системні функції не зачіпаються.",
            "Kann entfernt und erneut installiert werden; keine Systemfunktion ist betroffen.",
        ),
        "Removes a first-party feature; reversible from the Microsoft Store." => (
            "Видаляє функцію Microsoft; можна відновити з Microsoft Store.",
            "Entfernt eine Microsoft-Funktion; über den Microsoft Store wiederherstellbar.",
        ),
        "Modifies system servicing or policy; may affect Windows Update and is not guaranteed reversible." => {
            (
                "Змінює обслуговування системи або політику; може вплинути на Windows Update, відновлення не гарантовано.",
                "Verändert die Systemwartung oder Richtlinien; kann Windows Update beeinträchtigen und ist möglicherweise nicht rückgängig zu machen.",
            )
        }
        "PREINSTALLED APP" => ("Попередньо встановлена програма", "Vorinstallierte App"),
        "PRIVACY POLICY" => ("Політика приватності", "Datenschutzrichtlinie"),
        "OPTIONAL FEATURE" => ("Додаткова функція", "Optionales Feature"),
        "AUDIT COMPLETE" => ("Перевірку завершено", "Prüfung abgeschlossen"),
        "AUDITING TARGET REPOSITORIES..." => {
            ("Перевірка цільових сховищ…", "Zielspeicher werden geprüft…")
        }
        "created" => ("створено", "erstellt"),
        "skipped" => ("пропущено", "übersprungen"),
        "Weather" => ("Погода", "Wetter"),
        "News" => ("Новини", "Nachrichten"),
        "Get Help" => ("Допомога", "Hilfe anfordern"),
        "Tips" => ("Поради", "Tipps"),
        "Solitaire Collection" => ("Колекція пасьянсів", "Solitaire-Sammlung"),
        "Sticky Notes" => ("Нотатки", "Kurznotizen"),
        "Mixed Reality Portal" => ("Портал змішаної реальності", "Mixed-Reality-Portal"),
        "People" => ("Контакти", "Kontakte"),
        "Snipping Tool" => ("Засіб захоплення фрагментів", "Ausschneidewerkzeug"),
        "Alarms & Clock" => ("Будильники й годинник", "Alarm und Uhr"),
        "Camera" => ("Камера", "Kamera"),
        "Mail & Calendar" => ("Пошта й календар", "Mail und Kalender"),
        "Feedback Hub" => ("Центр відгуків", "Feedback-Hub"),
        "Maps" => ("Карти", "Karten"),
        "Voice Recorder" => ("Диктофон", "Sprachrekorder"),
        "Photos" => ("Фотографії", "Fotos"),
        "Music (Groove)" => ("Музика (Groove)", "Musik (Groove)"),
        "Movies & TV" => ("Фільми й ТБ", "Filme und TV"),
        "Phone Link" => ("Зв’язок із телефоном", "Smartphone-Link"),
        "Preinstalled promotional game." => (
            "Попередньо встановлена рекламна гра.",
            "Vorinstalliertes Werbespiel.",
        ),
        "Preinstalled music streaming promotion." => (
            "Попередньо встановлена програма для прослуховування музики.",
            "Vorinstallierte Werbung für Musikstreaming.",
        ),
        "Preinstalled social media promotion." => (
            "Попередньо встановлена програма соціальної мережі.",
            "Vorinstallierte Werbung für soziale Medien.",
        ),
        "Preinstalled news aggregation promotion." => (
            "Попередньо встановлена програма новин.",
            "Vorinstallierte Werbung für einen Nachrichtendienst.",
        ),
        "Consumer communication app." => (
            "Програма для спілкування.",
            "Kommunikations-App für Privatnutzer.",
        ),
        "Family safety companion app." => (
            "Програма сімейної безпеки.",
            "Begleit-App für Familiensicherheit.",
        ),
        "Built-in weather app." => ("Вбудована програма погоди.", "Integrierte Wetter-App."),
        "Built-in news reader." => (
            "Вбудована програма читання новин.",
            "Integrierte Nachrichten-App.",
        ),
        "Windows support assistant." => {
            ("Помічник підтримки Windows.", "Windows-Supportassistent.")
        }
        "Onboarding tips app." => ("Програма початкових порад.", "App mit Einführungstipps."),
        "Microsoft 365 entry point." => (
            "Програма доступу до Microsoft 365.",
            "Einstieg in Microsoft 365.",
        ),
        "Preinstalled game collection." => (
            "Попередньо встановлена збірка ігор.",
            "Vorinstallierte Spielesammlung.",
        ),
        "Desktop note-taking app." => (
            "Програма нотаток на робочому столі.",
            "Notiz-App für den Desktop.",
        ),
        "Windows Mixed Reality companion." => (
            "Допоміжна програма Windows Mixed Reality.",
            "Begleit-App für Windows Mixed Reality.",
        ),
        "Note-taking app for Windows 10/11." => (
            "Програма нотаток для Windows 10/11.",
            "Notiz-App für Windows 10/11.",
        ),
        "Contacts app." => ("Програма контактів.", "Kontakte-App."),
        "Screenshot capture utility." => (
            "Засіб створення знімків екрана.",
            "Werkzeug für Bildschirmaufnahmen.",
        ),
        "Task management app." => ("Програма керування завданнями.", "Aufgabenverwaltungs-App."),
        "Alarm, timer and clock app." => (
            "Будильник, таймер і годинник.",
            "App für Alarm, Timer und Uhr.",
        ),
        "Webcam capture app." => ("Програма знімання вебкамерою.", "App für Webcam-Aufnahmen."),
        "Built-in email and calendar client." => (
            "Вбудований клієнт пошти й календаря.",
            "Integrierter Mail- und Kalenderclient.",
        ),
        "Windows feedback submission app." => (
            "Програма надсилання відгуків про Windows.",
            "App für Feedback zu Windows.",
        ),
        "Built-in mapping app." => ("Вбудована програма карт.", "Integrierte Karten-App."),
        "Audio recording app." => ("Програма запису звуку.", "Audioaufnahme-App."),
        "Photo gallery and editor." => (
            "Галерея й редактор фотографій.",
            "Fotogalerie und Bildbearbeitung.",
        ),
        "Built-in music player." => (
            "Вбудований музичний програвач.",
            "Integrierter Musikplayer.",
        ),
        "Built-in video player." => ("Вбудований відеопрогравач.", "Integrierter Videoplayer."),
        "Classic paint application." => (
            "Класичний графічний редактор.",
            "Klassisches Zeichenprogramm.",
        ),
        "Preinstalled video editor." => (
            "Попередньо встановлений відеоредактор.",
            "Vorinstallierter Videoeditor.",
        ),
        "Desktop automation runtime." => (
            "Середовище автоматизації робочого стола.",
            "Laufzeitumgebung für Desktopautomatisierung.",
        ),
        "Collaborative whiteboard app." => (
            "Програма спільної дошки.",
            "App für eine gemeinsame digitale Tafel.",
        ),
        "Xbox system integration component." => (
            "Компонент інтеграції Xbox із системою.",
            "Komponente zur Systemintegration von Xbox.",
        ),
        "Xbox console companion." => (
            "Допоміжна програма консолі Xbox.",
            "Begleit-App für Xbox-Konsolen.",
        ),
        "In-game overlay and recording." => {
            ("Ігрова панель і запис.", "Spiele-Overlay und Aufnahme.")
        }
        "Gaming overlay runtime." => (
            "Середовище ігрової панелі.",
            "Laufzeitumgebung für Spiele-Overlays.",
        ),
        "Xbox sign-in component." => ("Компонент входу в Xbox.", "Anmeldekomponente für Xbox."),
        "Xbox voice transcription overlay." => (
            "Панель транскрибування голосу Xbox.",
            "Xbox-Overlay für Sprachtranskription.",
        ),
        "Phone-to-PC integration app." => (
            "Програма інтеграції телефона з ПК.",
            "App zur Integration von Smartphone und PC.",
        ),
        "Digital assistant (system-integrated)." => (
            "Цифровий помічник, інтегрований у систему.",
            "Ins System integrierter digitaler Assistent.",
        ),
        "Windows Diagnostic Telemetry" => (
            "Діагностична телеметрія Windows",
            "Windows-Diagnosetelemetrie",
        ),
        "Reduces diagnostic data collection to the minimum 'Security' level." => (
            "Зменшує збір діагностичних даних до мінімального рівня «Безпека».",
            "Reduziert die Erfassung von Diagnosedaten auf die Mindeststufe Sicherheit.",
        ),
        "Suggested Apps (Consumer Features)" => ("Рекомендовані програми", "App-Empfehlungen"),
        "Stops Windows from automatically installing suggested promotional apps." => (
            "Зупиняє автоматичне встановлення рекомендованих рекламних програм.",
            "Verhindert, dass Windows empfohlene Werbe-Apps automatisch installiert.",
        ),
        "Windows Spotlight" => ("Windows Spotlight", "Windows-Blickpunkt"),
        "Disables lock-screen promotions and Spotlight content." => (
            "Вимикає рекламу й вміст Spotlight на екрані блокування.",
            "Deaktiviert Werbung auf dem Sperrbildschirm und Blickpunkt-Inhalte.",
        ),
        "Soft Landing Promos" => ("Рекламні екрани після оновлень", "Werbung nach Updates"),
        "Disables post-update onboarding and promotional screens." => (
            "Вимикає ознайомчі й рекламні екрани після оновлень.",
            "Deaktiviert Einführungs- und Werbeseiten nach Updates.",
        ),
        "Advertising ID" => ("Рекламний ідентифікатор", "Werbe-ID"),
        "Disables the per-user advertising ID used for targeted ads." => (
            "Вимикає рекламний ідентифікатор користувача для персоналізованої реклами.",
            "Deaktiviert die nutzerspezifische Werbe-ID für personalisierte Werbung.",
        ),
        "Search Box Web Suggestions" => ("Вебпропозиції в пошуку", "Webvorschläge im Suchfeld"),
        "Disables web suggestions in Windows Search." => (
            "Вимикає вебпропозиції в пошуку Windows.",
            "Deaktiviert Webvorschläge in der Windows-Suche.",
        ),
        "Internet Explorer Mode" => ("Режим Internet Explorer", "Internet-Explorer-Modus"),
        "Math Recognizer" => ("Розпізнавання формул", "Mathematikerkennung"),
        "XPS Viewer" => ("Засіб перегляду XPS", "XPS-Viewer"),
        "Legacy media player optional feature." => (
            "Додаткова функція застарілого медіапрогравача.",
            "Optionales Feature des älteren Medienplayers.",
        ),
        "Legacy rendering engine for IE mode in Edge." => (
            "Застарілий рушій відображення для режиму IE в Edge.",
            "Ältere Rendering-Engine für den IE-Modus in Edge.",
        ),
        "Legacy math input recognition feature." => (
            "Застаріла функція розпізнавання введених формул.",
            "Älteres Feature zur Erkennung mathematischer Eingaben.",
        ),
        "Legacy XPS document viewer." => (
            "Застарілий засіб перегляду документів XPS.",
            "Älterer Betrachter für XPS-Dokumente.",
        ),
        _ => return key,
    };
    match lang {
        Lang::Uk => uk,
        Lang::De => de,
        _ => key,
    }
}

pub(super) fn target(lang: Lang, id: &str) -> Option<(&'static str, &'static str)> {
    let (uk_name, de_name, uk_description, de_description) = match id {
        "fs_user_temp" => (
            "Тимчасові файли користувача",
            "Temporäre Nutzerdateien",
            "Тимчасові файли поточного користувача",
            "Temporäre Dateien des aktuellen Nutzers",
        ),
        "fs_win_temp" => (
            "Системні тимчасові файли",
            "Temporäre Systemdateien",
            "Тимчасовий кеш операційної системи",
            "Temporärer Cache des Betriebssystems",
        ),
        "fs_recycle" => (
            "Кошик",
            "Papierkorb",
            "Сховище видалених файлів",
            "Speicher für gelöschte Dateien",
        ),
        "gfx_thumbnails" => (
            "Ескізи Провідника",
            "Explorer-Miniaturansichten",
            "Кеш піктограм і ескізів Провідника",
            "Symbol- und Miniaturansicht-Cache des Explorers",
        ),
        "fs_crash_dumps" => (
            "Дампи збоїв",
            "Absturzabbilder",
            "Дампи пам’яті та мінідампи помилок",
            "Speicherabbilder und Minidumps von Abstürzen",
        ),
        "fs_wer" => (
            "Звіти про помилки",
            "Fehlerberichte",
            "Служба звітів про помилки Windows (WER)",
            "Windows-Fehlerberichterstattung (WER)",
        ),
        "fs_logs" => (
            "Системні журнали",
            "Systemprotokolle",
            "Діагностичні журнали (*.log, *.etl)",
            "Diagnoseprotokolle (*.log, *.etl)",
        ),
        "fs_delivery_opt" => (
            "Оптимізація доставки",
            "Übermittlungsoptimierung",
            "Кеш розповсюдження оновлень Windows",
            "Cache für die Verteilung von Windows-Updates",
        ),
        "gfx_directx_shaders" => (
            "Шейдери DirectX",
            "DirectX-Shader",
            "Кеш скомпільованих шейдерів Direct3D",
            "Cache kompilierter Direct3D-Shader",
        ),
        "priv_recent_docs" => (
            "Недавні документи",
            "Zuletzt verwendete Dokumente",
            "Ярлики недавніх файлів і списки переходів",
            "Verknüpfungen zu zuletzt verwendeten Dateien und Sprunglisten",
        ),
        "fs_event_traces" => (
            "Трасування подій",
            "Ereignisablaufverfolgung",
            "Двійкові журнали сеансів трасування (*.etl)",
            "Binäre Protokolle von Ablaufverfolgungssitzungen (*.etl)",
        ),
        "priv_notifications" => (
            "Кеш сповіщень",
            "Benachrichtigungs-Cache",
            "Зображення сповіщень і кеш Центру дій",
            "Bilder von Benachrichtigungen und Cache des Info-Centers",
        ),
        "fs_client_cbs_temp" => (
            "Тимчасові файли Client CBS",
            "Temporäre Client-CBS-Dateien",
            "Тимчасовий кеш оболонки й меню «Пуск»",
            "Temporärer Cache der Shell und des Startmenüs",
        ),
        "gfx_gpu_shaders" => (
            "Шейдери драйвера GPU",
            "GPU-Treiber-Shader",
            "Кеш шейдерів DX/GL/Vulkan від NVIDIA та AMD",
            "DX-/GL-/Vulkan-Shader-Cache von NVIDIA und AMD",
        ),
        "fs_wu_download" => (
            "Завантаження Windows Update",
            "Windows-Update-Downloads",
            "Кеш пакетів оновлень і журнали DataStore",
            "Cache für Updatepakete und DataStore-Protokolle",
        ),
        "fs_setup_clr_logs" => (
            "Журнали встановлення та CLR",
            "Installations- und CLR-Protokolle",
            "Журнали SetupAPI, Panther і .NET CLR",
            "Protokolle von SetupAPI, Panther und .NET CLR",
        ),
        "fs_inet_cache" => (
            "Кеш Windows INetCache",
            "Windows-INetCache",
            "Тимчасовий інтернет- і HTTP-кеш WinINet",
            "Temporärer Internet- und HTTP-Cache von WinINet",
        ),
        "fs_cryptnet_cache" => (
            "URL-кеш Cryptnet",
            "Cryptnet-URL-Cache",
            "Кеш списків відкликання сертифікатів і OCSP",
            "Cache für Zertifikatssperrlisten und OCSP",
        ),
        "br_chrome_cache" => (
            "Кеш Chrome",
            "Chrome-Cache",
            "Медіа-, кодовий і шейдерний кеш Chromium",
            "Medien-, Code- und Shader-Cache von Chromium",
        ),
        "br_edge_cache" => (
            "Кеш Edge",
            "Edge-Cache",
            "Інтернет- і шейдерний кеш Microsoft Edge",
            "Internet- und Shader-Cache von Microsoft Edge",
        ),
        "br_firefox_cache" => (
            "Кеш Firefox",
            "Firefox-Cache",
            "Кеш Mozilla Gecko Cache2 і кеш запуску",
            "Mozilla-Gecko-Cache2 und Startcache",
        ),
        "br_opera_cache" => (
            "Кеш Opera",
            "Opera-Cache",
            "Дисковий, GPU- і шейдерний кеш Opera та Opera GX",
            "Datenträger-, GPU- und Shader-Cache von Opera und Opera GX",
        ),
        "br_brave_cache" => (
            "Кеш Brave",
            "Brave-Cache",
            "Дисковий, кодовий і шейдерний кеш Brave",
            "Datenträger-, Code- und Shader-Cache von Brave",
        ),
        "br_vivaldi_cache" => (
            "Кеш Vivaldi",
            "Vivaldi-Cache",
            "Медіа-, кодовий і GPU-кеш Vivaldi",
            "Medien-, Code- und GPU-Cache von Vivaldi",
        ),
        "priv_activity_history" => (
            "Історія активності",
            "Aktivitätsverlauf",
            "База даних часової шкали Windows",
            "Datenbank der Windows-Zeitachse",
        ),
        "priv_rdp_cache" => (
            "Кеш віддаленого робочого стола",
            "Remotedesktop-Cache",
            "Кеш фрагментів екрана клієнта RDP",
            "Cache für Bildschirmausschnitte des RDP-Clients",
        ),
        "priv_explorer_history" => (
            "Історія Провідника",
            "Explorer-Verlauf",
            "Історія оболонки, пошуку та журнали WebCache",
            "Shell- und Suchverlauf sowie WebCache-Protokolle",
        ),
        "gfx_intel_vulkan_shaders" => (
            "Шейдери Intel і Vulkan",
            "Intel- und Vulkan-Shader",
            "Кеш шейдерів Intel GPU та конвеєра Vulkan",
            "Intel-GPU-Shader-Cache und Vulkan-Pipeline-Cache",
        ),
        "gfx_windows_photos_cache" => (
            "Медіакеш Windows Photos",
            "Mediencache von Windows Fotos",
            "Плитки, TempState і кеш WebView програми «Фотографії»",
            "Kacheln, TempState und WebView-Cache der Fotos-App",
        ),
        "app_steam_cache" => (
            "Кеш Steam",
            "Steam-Cache",
            "HTML/GPU-кеш, HTTP appcache, журнали й дампи Steam",
            "HTML-/GPU-Cache, HTTP-Appcache, Protokolle und Abbilder von Steam",
        ),
        "app_epic_games_cache" => (
            "Вебкеш Epic Games",
            "Epic-Games-Webcache",
            "Вебкеш Chromium, журнали та звіти про збої Epic Games",
            "Chromium-Webcache, Protokolle und Absturzberichte von Epic Games",
        ),
        "app_zoom_cache" => (
            "Журнали й WebView Zoom",
            "Zoom-Protokolle und WebView",
            "Діагностичні журнали, дампи та кеш WebView2 Zoom",
            "Diagnoseprotokolle, Abbilder und WebView2-Cache von Zoom",
        ),
        "app_onedrive_office_logs" => (
            "Діагностика OneDrive й Office",
            "OneDrive- und Office-Diagnose",
            "Журнали синхронізації OneDrive й кеш Office Wef",
            "OneDrive-Synchronisierungsprotokolle und Office-Wef-Cache",
        ),
        "app_discord_cache" => (
            "Кеш Discord",
            "Discord-Cache",
            "Медіакеш, Code Cache, GPUCache і кеш шейдерів Discord",
            "Mediencache, Code Cache, GPUCache und Shader-Cache von Discord",
        ),
        "app_teams_slack_cache" => (
            "Кеш Teams і Slack",
            "Teams- und Slack-Cache",
            "Кеш Microsoft Teams (EBWebView) і Slack",
            "Cache von Microsoft Teams (EBWebView) und Slack",
        ),
        "app_spotify_cache" => (
            "Медіакеш Spotify",
            "Spotify-Mediencache",
            "Зашифрований аудіокеш і кеш браузера Spotify",
            "Verschlüsselter Audiocache und Browsercache von Spotify",
        ),
        "app_windows_widgets_store" => (
            "Кеш віджетів і MS Store",
            "Widgets- und MS-Store-Cache",
            "Кеш WebView віджетів Windows і Microsoft Store",
            "WebView-Cache der Windows-Widgets und des Microsoft Store",
        ),
        "dev_node_cache" => (
            "Кеш пакетів Node.js",
            "Node.js-Paketcache",
            "Кеш npm, pnpm, Yarn і Bun",
            "Caches von npm, pnpm, Yarn und Bun",
        ),
        "dev_python_cache" => (
            "Кеш Python",
            "Python-Cache",
            "HTTP- і wheel-кеш pip, uv і Poetry",
            "HTTP- und Wheel-Caches von pip, uv und Poetry",
        ),
        "dev_gradle_maven_cache" => (
            "Кеш збірок Gradle",
            "Gradle-Buildcache",
            "Кеш збірок Java/Android Gradle й журнали демона",
            "Java-/Android-Gradle-Buildcache und Daemon-Protokolle",
        ),
        "dev_jetbrains_cache" => (
            "Кеш IDE JetBrains",
            "JetBrains-IDE-Cache",
            "Системний кеш, JCEF і журнали IntelliJ, WebStorm, GoLand",
            "Systemcache, JCEF und Protokolle von IntelliJ, WebStorm und GoLand",
        ),
        "dev_nuget_dotnet_cache" => (
            "HTTP-кеш .NET NuGet",
            ".NET-NuGet-HTTP-Cache",
            "HTTP-кеш метаданих NuGet v3, плагінів і тимчасових файлів",
            "NuGet-v3-HTTP-Metadaten-Cache, Plugins und temporäre Dateien",
        ),
        "dev_vscode_cursor_cache" => (
            "Кеш IDE VS Code й Cursor",
            "VS-Code- und Cursor-Cache",
            "CachedData, Code Cache, GPUCache і журнали VS Code й Cursor",
            "CachedData, Code Cache, GPUCache und Protokolle von VS Code und Cursor",
        ),
        "dev_cargo_rust_cache" => (
            "Кеш крейтів Rust Cargo",
            "Rust-Cargo-Crate-Cache",
            "Завантажені архіви .crate з реєстру Cargo",
            "Heruntergeladene .crate-Archive aus der Cargo-Registry",
        ),
        "dev_ai_models_cache" => (
            "Кеш моделей ШІ й Headless",
            "KI-Modell- und Headless-Cache",
            "Кеш HuggingFace Hub і браузери Playwright/Puppeteer",
            "HuggingFace-Hub-Cache und Browser von Playwright/Puppeteer",
        ),
        "reg_app_paths" => (
            "Шляхи програм (App Paths)",
            "Programmpfade (App Paths)",
            "Непрацюючі записи шляхів програм у реєстрі",
            "Ungültige Programmpfade in der Registry",
        ),
        "reg_mui_cache" => (
            "Кеш оболонки MuiCache",
            "MuiCache der Shell",
            "Застарілі посилання MuiCache на видалені програми",
            "Veraltete MuiCache-Verweise auf entfernte Programme",
        ),
        "reg_startup" => (
            "Автозапуск (Startup Run)",
            "Autostart (Startup Run)",
            "Застарілі команди автозапуску в реєстрі",
            "Veraltete Autostartbefehle in der Registry",
        ),
        "reg_appcompat_store" => (
            "Сумісність AppCompat Store",
            "AppCompat Store",
            "Застарілі записи помічника сумісності програм",
            "Veraltete Einträge des Programmkompatibilitäts-Assistenten",
        ),
        "reg_run_mru" => (
            "Історія Run і TypedMRU",
            "Run- und TypedMRU-Verlauf",
            "Історія команд Win+R та адресного рядка Провідника",
            "Verlauf von Win+R-Befehlen und Explorer-Adressleiste",
        ),
        "reg_opensave_mru" => (
            "Історія діалогів ComDlg32 MRU",
            "ComDlg32-MRU-Dialogverlauf",
            "Історія діалогів відкриття й збереження та недавніх папок",
            "Verlauf von Öffnen-/Speichern-Dialogen und zuletzt verwendeten Ordnern",
        ),
        "reg_context_menu" => (
            "Контекстне меню",
            "Kontextmenü",
            "Непрацюючі команди й обробники контекстного меню",
            "Ungültige Befehle und Handler im Kontextmenü",
        ),
        _ => return None,
    };
    match lang {
        Lang::Uk => Some((uk_name, uk_description)),
        Lang::De => Some((de_name, de_description)),
        _ => None,
    }
}
