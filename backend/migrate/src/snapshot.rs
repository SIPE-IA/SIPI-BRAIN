use libsqlite3_sys as ffi;
use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::ffi::CString;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::ptr;
use std::time::{Duration, Instant};
use tempfile::TempDir;

#[derive(Debug)]
pub struct SnapshotError {
    pub code: &'static str,
    pub message: String,
}

impl SnapshotError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SnapshotError {}

pub struct ConsistentSnapshot {
    _tempdir: TempDir,
    snapshot_path: PathBuf,
    source_sha256: String,
    snapshot_ms: u64,
    pool: SqlitePool,
}

impl ConsistentSnapshot {
    /// Captures a consistent standalone snapshot via the SQLite Online Backup API
    /// without opening the source file for writing, then opens the snapshot strictly read-only.
    pub async fn capture(source_path: &Path) -> Result<Self, SnapshotError> {
        let started = Instant::now();
        if !source_path.is_file() {
            return Err(SnapshotError::new(
                "source_missing",
                "Source SQLite file does not exist or is not a regular file",
            ));
        }

        let source_sha256_before = hash_file_sha256(source_path)?;

        let tempdir = TempDir::new().map_err(|e| {
            SnapshotError::new(
                "snapshot_tempdir_failed",
                format!("Failed to create temporary snapshot directory: {e}"),
            )
        })?;
        let snapshot_path = tempdir.path().join("snapshot.sqlite3");

        backup_sqlite_readonly(source_path, &snapshot_path)?;

        let source_sha256_after = hash_file_sha256(source_path)?;
        if source_sha256_before != source_sha256_after {
            return Err(SnapshotError::new(
                "source_mutated_during_snapshot",
                "Source file fingerprint changed during snapshot capture; ensure SQLite writers are blocked",
            ));
        }

        let options = SqliteConnectOptions::new()
            .filename(&snapshot_path)
            .read_only(true)
            .create_if_missing(false);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(options)
            .await
            .map_err(|_| {
                SnapshotError::new(
                    "snapshot_open_failed",
                    "Failed to open captured SQLite snapshot in read-only mode",
                )
            })?;

        let snapshot_ms = started.elapsed().as_millis() as u64;
        Ok(Self {
            _tempdir: tempdir,
            snapshot_path,
            source_sha256: source_sha256_before,
            snapshot_ms,
            pool,
        })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub fn source_fingerprint(&self) -> &str {
        &self.source_sha256
    }

    pub fn snapshot_ms(&self) -> u64 {
        self.snapshot_ms
    }

    pub fn snapshot_path(&self) -> &Path {
        &self.snapshot_path
    }
}

pub fn hash_file_sha256(path: &Path) -> Result<String, SnapshotError> {
    let mut file = File::open(path).map_err(|e| {
        SnapshotError::new("source_read_failed", format!("Could not read source file: {e}"))
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|e| {
            SnapshotError::new("source_read_failed", format!("Could not read source file: {e}"))
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn path_to_cstring(path: &Path) -> Result<CString, SnapshotError> {
    let text = path.to_str().ok_or_else(|| {
        SnapshotError::new("invalid_path", "SQLite path must be valid UTF-8")
    })?;
    CString::new(text)
        .map_err(|_| SnapshotError::new("invalid_path", "SQLite path contains NUL byte"))
}

fn backup_sqlite_readonly(source: &Path, destination: &Path) -> Result<(), SnapshotError> {
    let src_c = path_to_cstring(source)?;
    let dst_c = path_to_cstring(destination)?;
    let main_db = CString::new("main").expect("static string");

    unsafe {
        let mut src_db: *mut ffi::sqlite3 = ptr::null_mut();
        let rc = ffi::sqlite3_open_v2(
            src_c.as_ptr(),
            &mut src_db,
            ffi::SQLITE_OPEN_READONLY,
            ptr::null(),
        );
        if rc != ffi::SQLITE_OK {
            if !src_db.is_null() {
                ffi::sqlite3_close(src_db);
            }
            return Err(SnapshotError::new(
                "source_open_failed",
                format!("SQLite could not open source in read-only mode (code {rc})"),
            ));
        }

        // Probe the SQLite header/schema before starting backup so corrupt files fail cleanly.
        let probe_sql = CString::new("SELECT count(*) FROM sqlite_schema").expect("static string");
        let mut stmt: *mut ffi::sqlite3_stmt = ptr::null_mut();
        let probe_rc = ffi::sqlite3_prepare_v2(
            src_db,
            probe_sql.as_ptr(),
            -1,
            &mut stmt,
            ptr::null_mut(),
        );
        if !stmt.is_null() {
            ffi::sqlite3_finalize(stmt);
        }
        if probe_rc != ffi::SQLITE_OK {
            ffi::sqlite3_close(src_db);
            return Err(SnapshotError::new(
                "source_corrupt",
                format!("Source file is not a valid readable SQLite database (code {probe_rc})"),
            ));
        }

        let mut dst_db: *mut ffi::sqlite3 = ptr::null_mut();
        let dst_rc = ffi::sqlite3_open_v2(
            dst_c.as_ptr(),
            &mut dst_db,
            ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE,
            ptr::null(),
        );
        if dst_rc != ffi::SQLITE_OK {
            if !dst_db.is_null() {
                ffi::sqlite3_close(dst_db);
            }
            ffi::sqlite3_close(src_db);
            return Err(SnapshotError::new(
                "snapshot_create_failed",
                format!("SQLite could not create snapshot destination (code {dst_rc})"),
            ));
        }

        let backup = ffi::sqlite3_backup_init(
            dst_db,
            main_db.as_ptr(),
            src_db,
            main_db.as_ptr(),
        );
        if backup.is_null() {
            let err_code = ffi::sqlite3_errcode(dst_db);
            ffi::sqlite3_close(dst_db);
            ffi::sqlite3_close(src_db);
            return Err(SnapshotError::new(
                "snapshot_backup_init_failed",
                format!("SQLite backup API initialization failed (code {err_code})"),
            ));
        }

        let step_rc = ffi::sqlite3_backup_step(backup, -1);
        let finish_rc = ffi::sqlite3_backup_finish(backup);
        ffi::sqlite3_close(dst_db);
        ffi::sqlite3_close(src_db);

        if step_rc != ffi::SQLITE_DONE || finish_rc != ffi::SQLITE_OK {
            return Err(SnapshotError::new(
                "snapshot_backup_failed",
                format!(
                    "SQLite backup API failed (step={step_rc}, finish={finish_rc})"
                ),
            ));
        }
    }

    Ok(())
}
