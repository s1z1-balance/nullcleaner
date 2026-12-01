# nullcleaner

A Windows cleanup utility built with Rust and egui. Scan temporary files and privacy traces, inspect registry entries, uninstall applications, and manage preinstalled software from a single interface.

[Download the latest release](https://github.com/s1z1-balance/nullcleaner/releases/latest) · [All releases](https://github.com/s1z1-balance/nullcleaner/releases)

## Features

- Scan and clean Windows, browser, application, developer-tool, graphics, and privacy caches.
- Browser cleanup preserves cookies, bookmarks, history, sessions, and service worker storage.
- Inspect registry entries and optionally back up keys before removing them.
- Uninstall Win32 and AppX applications and inspect leftover files and registry entries.
- Review preinstalled apps and policies by risk level before selecting them for removal.
- View audit logs and switch between table and grid views.
- switch between english, russian, ukrainian, and german.
- Use the command line to scan, clean, manage startup entries, and produce JSON output.

## Build and run

Requires Windows and a stable Rust toolchain with edition 2024 support.

```powershell
cargo build --release
.\target\release\nullcleaner.exe
```

For a console-enabled build, use the `cli` feature:

```powershell
cargo run --release --features cli -- --help
cargo run --release --features cli -- --scan
cargo run --release --features cli -- --module browser --clean
cargo run --release --features cli -- --scan --json
```

Run `--help` for the full list of options, including exclusions, file age, registry backups, and startup management.

## Before cleaning

Review scan results and selected items before removal. Some system-wide operations, including certain bloatware changes and restore-point creation, require administrator privileges. Create a restore point before changing Windows features or policies.

Zero overwrite is best effort; it does not guarantee secure erasure on SSDs, copy-on-write filesystems, or cloud-synced storage.
