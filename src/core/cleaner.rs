use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::{CleanMode, ModuleReport};

const CHUNK_SIZE: usize = 64 * 1024;

/// Policy options controlling age filtering, path exclusions, and reboot-deferred deletion.
#[derive(Debug, Clone, Default)]
pub struct CleanOptions {
    /// Only process files whose last-modified timestamp is at least this many days old.
    pub min_age_days: Option<u64>,
    /// Case-insensitive path substrings/prefixes to skip during scanning and deletion.
    pub exclusions: Vec<String>,
    /// Queue locked files for deletion on next Windows reboot via `MoveFileExW`.
    pub schedule_locked_on_reboot: bool,
}

struct PreparedCleanOptions {
    cutoff_time: Option<SystemTime>,
    exclusions_lower: Vec<String>,
    schedule_locked_on_reboot: bool,
}

impl PreparedCleanOptions {
    fn from_options(opts: &CleanOptions) -> Self {
        let cutoff_time = opts
            .min_age_days
            .and_then(|days| SystemTime::now().checked_sub(Duration::from_secs(days * 86_400)));
        let exclusions_lower = opts
            .exclusions
            .iter()
            .map(|e| e.trim().to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        Self {
            cutoff_time,
            exclusions_lower,
            schedule_locked_on_reboot: opts.schedule_locked_on_reboot,
        }
    }

    #[inline]
    fn is_excluded(&self, path: &Path) -> bool {
        if self.exclusions_lower.is_empty() {
            return false;
        }
        let lower = path.to_string_lossy().to_ascii_lowercase();
        self.exclusions_lower
            .iter()
            .any(|pattern| lower.contains(pattern))
    }

    #[inline]
    fn is_old_enough(&self, metadata: &fs::Metadata) -> bool {
        let Some(cutoff) = self.cutoff_time else {
            return true;
        };
        metadata
            .modified()
            .map(|mtime| mtime <= cutoff)
            .unwrap_or(false)
    }
}

#[cfg(windows)]
fn schedule_delete_on_reboot(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(
            lpExistingFileName: *const u16,
            lpNewFileName: *const u16,
            dwFlags: u32,
        ) -> i32;
    }

    const MOVEFILE_DELAY_UNTIL_REBOOT: u32 = 0x0000_0004;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe { MoveFileExW(wide.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) != 0 }
}

#[cfg(windows)]
fn probe_delete_access(path: &Path, is_readonly: bool) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            lpFileName: *const u16,
            dwDesiredAccess: u32,
            dwShareMode: u32,
            lpSecurityAttributes: *const std::ffi::c_void,
            dwCreationDisposition: u32,
            dwFlagsAndAttributes: u32,
            hTemplateFile: isize,
        ) -> isize;
        fn CloseHandle(hObject: isize) -> i32;
    }

    const DELETE: u32 = 0x0001_0000;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x0000_0100;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const FILE_SHARE_DELETE: u32 = 0x0000_0004;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const INVALID_HANDLE_VALUE: isize = -1;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let desired_access = if is_readonly {
        FILE_WRITE_ATTRIBUTES
    } else {
        DELETE
    };

    unsafe {
        let handle = CreateFileW(
            wide.as_ptr(),
            desired_access,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            0,
        );
        if handle == INVALID_HANDLE_VALUE {
            Err(io::Error::last_os_error())
        } else {
            let _ = CloseHandle(handle);
            Ok(())
        }
    }
}

#[cfg(windows)]
fn try_posix_unlink(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    struct FileDispositionInfoEx {
        flags: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            lpFileName: *const u16,
            dwDesiredAccess: u32,
            dwShareMode: u32,
            lpSecurityAttributes: *const std::ffi::c_void,
            dwCreationDisposition: u32,
            dwFlagsAndAttributes: u32,
            hTemplateFile: isize,
        ) -> isize;
        fn SetFileInformationByHandle(
            hFile: isize,
            FileInformationClass: u32,
            lpFileInformation: *const std::ffi::c_void,
            dwBufferSize: u32,
        ) -> i32;
        fn CloseHandle(hObject: isize) -> i32;
    }

    const DELETE: u32 = 0x0001_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const FILE_SHARE_DELETE: u32 = 0x0000_0004;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const INVALID_HANDLE_VALUE: isize = -1;
    const FILE_DISPOSITION_INFO_EX_CLASS: u32 = 21;
    const FILE_DISPOSITION_DELETE: u32 = 0x0000_0001;
    const FILE_DISPOSITION_POSIX_SEMANTICS: u32 = 0x0000_0002;
    const FILE_DISPOSITION_IGNORE_READONLY_ATTRIBUTE: u32 = 0x0000_0010;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let handle = CreateFileW(
            wide.as_ptr(),
            DELETE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            0,
        );
        if handle == INVALID_HANDLE_VALUE {
            return false;
        }
        let info = FileDispositionInfoEx {
            flags: FILE_DISPOSITION_DELETE
                | FILE_DISPOSITION_POSIX_SEMANTICS
                | FILE_DISPOSITION_IGNORE_READONLY_ATTRIBUTE,
        };
        let ok = SetFileInformationByHandle(
            handle,
            FILE_DISPOSITION_INFO_EX_CLASS,
            (&info as *const FileDispositionInfoEx).cast(),
            std::mem::size_of::<FileDispositionInfoEx>() as u32,
        );
        let _ = CloseHandle(handle);
        ok != 0
    }
}

/// Result of attempting to clean a single file
pub enum CleanResult {
    Cleaned(u64),
    DryRunFound(u64),
    ScheduledReboot(u64),
    SkippedLocked(u64),
    SkippedPermission(u64),
    Failed(u64, String),
}

/// Securely deletes a single file with native permission recovery and optional zero-fill
pub fn secure_delete_file(path: &Path, mode: CleanMode) -> CleanResult {
    secure_delete_file_with_options(path, mode, false)
}

/// Securely deletes a single file, optionally queuing locked files for deletion on reboot.
pub fn secure_delete_file_with_options(
    path: &Path,
    mode: CleanMode,
    schedule_reboot: bool,
) -> CleanResult {
    let metadata = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return CleanResult::Cleaned(0),
        Err(e) => return CleanResult::Failed(0, format!("Metadata error: {e}")),
    };

    // Do not follow symlinks/junctions for file deletion to avoid escaping the target tree
    if metadata.file_type().is_symlink() {
        if mode.is_dry_run() {
            return CleanResult::DryRunFound(0);
        }
        return match fs::remove_file(path) {
            Ok(_) => CleanResult::Cleaned(0),
            Err(e) => map_io_error(e, 0),
        };
    }

    let file_size = metadata.len();
    let is_readonly = metadata.permissions().readonly();

    if mode.is_dry_run() {
        #[cfg(windows)]
        if let Err(err) = probe_delete_access(path, is_readonly) {
            return map_io_error(err, file_size);
        }
        return CleanResult::DryRunFound(file_size);
    }

    if is_readonly {
        let mut permissions = metadata.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }

    if mode == CleanMode::SecureZero
        && file_size > 0
        && let Err(e) = sanitize_file_data(path, file_size)
    {
        let mapped = map_io_error(e, file_size);
        #[cfg(windows)]
        if schedule_reboot
            && matches!(mapped, CleanResult::SkippedLocked(_))
            && schedule_delete_on_reboot(path)
        {
            return CleanResult::ScheduledReboot(file_size);
        }
        return mapped;
    }

    // Native file removal with Windows NTFS POSIX unlink fallback for shared-open files
    match fs::remove_file(path) {
        Ok(_) => CleanResult::Cleaned(file_size),
        Err(e) => {
            #[cfg(windows)]
            if try_posix_unlink(path) {
                return CleanResult::Cleaned(file_size);
            }
            let mapped = map_io_error(e, file_size);
            #[cfg(windows)]
            if schedule_reboot
                && matches!(mapped, CleanResult::SkippedLocked(_))
                && schedule_delete_on_reboot(path)
            {
                return CleanResult::ScheduledReboot(file_size);
            }
            mapped
        }
    }
}

/// Overwrites file content with zeros and syncs to disk before deletion
fn sanitize_file_data(path: &Path, total_bytes: u64) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).open(path)?;
    let zero_buffer = [0u8; CHUNK_SIZE];
    let mut remaining = total_bytes;

    while remaining > 0 {
        let write_len = std::cmp::min(remaining, CHUNK_SIZE as u64) as usize;
        file.write_all(&zero_buffer[..write_len])?;
        remaining -= write_len as u64;
    }

    file.sync_all()?;
    file.set_len(0)?;
    Ok(())
}

fn map_io_error(err: io::Error, file_size: u64) -> CleanResult {
    let raw_os_err = err.raw_os_error().unwrap_or(0);

    // Windows Error 32: ERROR_SHARING_VIOLATION (file is opened/locked by an active process)
    // Windows Error 33: ERROR_LOCK_VIOLATION
    if raw_os_err == 32 || raw_os_err == 33 {
        return CleanResult::SkippedLocked(file_size);
    }

    // Windows Error 5: ERROR_ACCESS_DENIED
    if err.kind() == ErrorKind::PermissionDenied || raw_os_err == 5 {
        return CleanResult::SkippedPermission(file_size);
    }

    CleanResult::Failed(file_size, err.to_string())
}

static GLOBAL_CLEAN_OPTIONS: std::sync::OnceLock<std::sync::RwLock<CleanOptions>> =
    std::sync::OnceLock::new();

pub fn set_global_clean_options(opts: CleanOptions) {
    let lock = GLOBAL_CLEAN_OPTIONS.get_or_init(|| std::sync::RwLock::new(CleanOptions::default()));
    if let Ok(mut guard) = lock.write() {
        *guard = opts;
    }
}

pub fn global_clean_options() -> CleanOptions {
    GLOBAL_CLEAN_OPTIONS
        .get()
        .and_then(|lock| lock.read().ok().map(|g| g.clone()))
        .unwrap_or_default()
}

fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn process_file_entry(
    path: PathBuf,
    metadata: &fs::Metadata,
    mode: CleanMode,
    schedule_reboot: bool,
    report: &mut ModuleReport,
    category_desc: &str,
) {
    if mode.is_dry_run() {
        report.record_scanned(path, metadata.len(), category_desc);
        return;
    }
    match secure_delete_file_with_options(&path, mode, schedule_reboot) {
        CleanResult::Cleaned(size) => report.record_cleaned(path, size, category_desc),
        CleanResult::DryRunFound(size) => report.record_scanned(path, size, category_desc),
        CleanResult::ScheduledReboot(size) => {
            report.record_scheduled_reboot(path, size, category_desc)
        }
        CleanResult::SkippedLocked(size) => report.record_skipped_locked(path, size, category_desc),
        CleanResult::SkippedPermission(size) => {
            report.record_skipped_permission(path, size, category_desc)
        }
        CleanResult::Failed(size, err) => report.record_failed(path, size, err, category_desc),
    }
}

fn process_secure_batch(
    files: &mut Vec<(PathBuf, fs::Metadata)>,
    schedule_reboot: bool,
    report: &mut ModuleReport,
    category_desc: &str,
) {
    if files.len() < 4 {
        for (path, metadata) in files.drain(..) {
            process_file_entry(
                path,
                &metadata,
                CleanMode::SecureZero,
                schedule_reboot,
                report,
                category_desc,
            );
        }
        return;
    }
    let workers = files.len().min(4);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let skip_details = report.skip_details;
    let module_name = &report.module_name;
    let results = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let files = &*files;
                let next = &next;
                scope.spawn(move || {
                    let mut local = if skip_details {
                        ModuleReport::summary_only(module_name)
                    } else {
                        ModuleReport::new(module_name)
                    };
                    loop {
                        let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some((path, metadata)) = files.get(index) else {
                            break;
                        };
                        process_file_entry(
                            path.clone(),
                            metadata,
                            CleanMode::SecureZero,
                            schedule_reboot,
                            &mut local,
                            category_desc,
                        );
                    }
                    local
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect::<Vec<_>>()
    });
    for local in results {
        report.merge(local);
    }
    files.clear();
}

/// Recursively cleans directory contents based on an optional filename predicate.
pub fn clean_directory_contents<F>(
    dir_path: &Path,
    recursive: bool,
    preserve_root: bool,
    filter: &F,
    mode: CleanMode,
    report: &mut ModuleReport,
    category_desc: &str,
) where
    F: Fn(&Path) -> bool,
{
    let opts = global_clean_options();
    clean_directory_contents_with_options(
        dir_path,
        recursive,
        preserve_root,
        filter,
        mode,
        &opts,
        report,
        category_desc,
    );
}

/// Recursively cleans directory contents with explicit TTL, exclusion, and reboot-queue options.
#[allow(clippy::too_many_arguments)]
pub fn clean_directory_contents_with_options<F>(
    dir_path: &Path,
    recursive: bool,
    preserve_root: bool,
    filter: &F,
    mode: CleanMode,
    options: &CleanOptions,
    report: &mut ModuleReport,
    category_desc: &str,
) where
    F: Fn(&Path) -> bool,
{
    let prepared = PreparedCleanOptions::from_options(options);
    clean_directory_prepared(
        dir_path,
        recursive,
        preserve_root,
        filter,
        mode,
        &prepared,
        report,
        category_desc,
    );
}

#[allow(clippy::too_many_arguments)]
fn clean_directory_prepared<F>(
    dir_path: &Path,
    recursive: bool,
    preserve_root: bool,
    filter: &F,
    mode: CleanMode,
    prepared: &PreparedCleanOptions,
    report: &mut ModuleReport,
    category_desc: &str,
) where
    F: Fn(&Path) -> bool,
{
    if prepared.is_excluded(dir_path) {
        return;
    }

    let entries = match fs::read_dir(dir_path) {
        Ok(e) => e,
        Err(e) => {
            if e.kind() != ErrorKind::NotFound && dir_path.is_dir() {
                report.record_skipped_permission(
                    dir_path.to_path_buf(),
                    0,
                    format!("{category_desc} (Dir read error: {e})"),
                );
            }
            return;
        }
    };

    let mut secure_files = Vec::new();
    for entry_res in entries {
        let entry = match entry_res {
            Ok(entry) => entry,
            Err(_) => continue,
        };

        // On Windows, entry.metadata() uses the WIN32_FIND_DATA already fetched by ReadDir
        // with zero additional kernel syscalls.
        let metadata = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };

        if is_reparse_point(&metadata) {
            continue;
        }

        let path = entry.path();
        if prepared.is_excluded(&path) {
            continue;
        }

        let file_type = metadata.file_type();
        if file_type.is_dir() {
            if recursive {
                clean_directory_prepared(
                    &path,
                    true,
                    false,
                    filter,
                    mode,
                    prepared,
                    report,
                    category_desc,
                );
                if !mode.is_dry_run() {
                    let _ = fs::remove_dir(&path);
                }
            }
        } else if (file_type.is_file() || file_type.is_symlink())
            && prepared.is_old_enough(&metadata)
            && filter(&path)
        {
            if mode == CleanMode::SecureZero {
                secure_files.push((path, metadata));
                if secure_files.len() >= 64 {
                    process_secure_batch(
                        &mut secure_files,
                        prepared.schedule_locked_on_reboot,
                        report,
                        category_desc,
                    );
                }
                continue;
            }
            process_file_entry(
                path,
                &metadata,
                mode,
                prepared.schedule_locked_on_reboot,
                report,
                category_desc,
            );
        }
    }

    process_secure_batch(
        &mut secure_files,
        prepared.schedule_locked_on_reboot,
        report,
        category_desc,
    );
    if !preserve_root && !mode.is_dry_run() {
        let _ = fs::remove_dir(dir_path);
    }
}

/// Parallelized top-level directory cleaner for deep/wide cache trees (e.g. `00..ff` shards).
/// Falls back to sequential traversal when the directory has fewer than 2 subdirectories.
pub fn clean_directory_contents_parallel<F>(
    dir_path: &Path,
    recursive: bool,
    preserve_root: bool,
    filter: &F,
    mode: CleanMode,
    report: &mut ModuleReport,
    category_desc: &str,
) where
    F: Fn(&Path) -> bool + Sync,
{
    let opts = global_clean_options();
    clean_directory_contents_parallel_with_options(
        dir_path,
        recursive,
        preserve_root,
        filter,
        mode,
        &opts,
        report,
        category_desc,
    );
}

/// Parallelized top-level directory cleaner with explicit policy options.
#[allow(clippy::too_many_arguments)]
pub fn clean_directory_contents_parallel_with_options<F>(
    dir_path: &Path,
    recursive: bool,
    preserve_root: bool,
    filter: &F,
    mode: CleanMode,
    options: &CleanOptions,
    report: &mut ModuleReport,
    category_desc: &str,
) where
    F: Fn(&Path) -> bool + Sync,
{
    let prepared = PreparedCleanOptions::from_options(options);
    if prepared.is_excluded(dir_path) {
        return;
    }

    if !recursive {
        clean_directory_prepared(
            dir_path,
            false,
            preserve_root,
            filter,
            mode,
            &prepared,
            report,
            category_desc,
        );
        return;
    }

    let entries = match fs::read_dir(dir_path) {
        Ok(e) => e,
        Err(e) => {
            if e.kind() != ErrorKind::NotFound && dir_path.is_dir() {
                report.record_skipped_permission(
                    dir_path.to_path_buf(),
                    0,
                    format!("{category_desc} (Dir read error: {e})"),
                );
            }
            return;
        }
    };

    let mut subdirs = Vec::new();
    let mut secure_files = Vec::new();
    for entry_res in entries {
        let entry = match entry_res {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let metadata = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };

        if is_reparse_point(&metadata) {
            continue;
        }

        let path = entry.path();
        if prepared.is_excluded(&path) {
            continue;
        }

        let file_type = metadata.file_type();
        if file_type.is_dir() {
            subdirs.push(path);
        } else if (file_type.is_file() || file_type.is_symlink())
            && prepared.is_old_enough(&metadata)
            && filter(&path)
        {
            if mode == CleanMode::SecureZero {
                secure_files.push((path, metadata));
                if secure_files.len() >= 64 {
                    process_secure_batch(
                        &mut secure_files,
                        prepared.schedule_locked_on_reboot,
                        report,
                        category_desc,
                    );
                }
                continue;
            }
            process_file_entry(
                path,
                &metadata,
                mode,
                prepared.schedule_locked_on_reboot,
                report,
                category_desc,
            );
        }
    }

    process_secure_batch(
        &mut secure_files,
        prepared.schedule_locked_on_reboot,
        report,
        category_desc,
    );
    if subdirs.len() >= 2 {
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let next_idx = AtomicUsize::new(0);
        let worker_count = subdirs.len().min(4);
        let skip_details = report.skip_details;
        let mod_name = report.module_name.clone();
        let merged_reports = Mutex::new(Vec::with_capacity(worker_count));

        std::thread::scope(|s| {
            for _ in 0..worker_count {
                s.spawn(|| {
                    let mut local = if skip_details {
                        ModuleReport::summary_only(&mod_name)
                    } else {
                        ModuleReport::new(&mod_name)
                    };
                    loop {
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        if idx >= subdirs.len() {
                            break;
                        }
                        let sub = &subdirs[idx];
                        clean_directory_prepared(
                            sub,
                            true,
                            false,
                            filter,
                            mode,
                            &prepared,
                            &mut local,
                            category_desc,
                        );
                        if !mode.is_dry_run() {
                            let _ = fs::remove_dir(sub);
                        }
                    }
                    if let Ok(mut guard) = merged_reports.lock() {
                        guard.push(local);
                    }
                });
            }
        });

        if let Ok(locals) = merged_reports.into_inner() {
            for local in locals {
                report.merge(local);
            }
        }
    } else if let Some(sub) = subdirs.first() {
        clean_directory_prepared(
            sub,
            true,
            false,
            filter,
            mode,
            &prepared,
            report,
            category_desc,
        );
        if !mode.is_dry_run() {
            let _ = fs::remove_dir(sub);
        }
    }

    if !preserve_root && !mode.is_dry_run() {
        let _ = fs::remove_dir(dir_path);
    }
}
