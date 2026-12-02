use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::coreconfig::app_data_dir;
use crate::rundir::create_private_dir;

const SCRATCH_ATTEMPTS: u32 = 16;

const HISTORY_DB_FILE: &str = "history.db";
const WAL_SUFFIX: &str = "-wal";
const SHM_SUFFIX: &str = "-shm";
const SUMMARY_SQL: &str = "SELECT created_at, source_lang, target_lang, provider FROM history ORDER BY created_at DESC LIMIT 1000";

pub fn history_summary(xdg_config_home: &Path) -> Result<Value, String> {
    let db_path = app_data_dir(xdg_config_home).join(HISTORY_DB_FILE);
    read_history_summary(&db_path)
}

fn read_history_summary(db_path: &Path) -> Result<Value, String> {
    if !db_path.is_file() {
        return Err(format!(
            "inspect history: no history database at {}; refusing to report an empty store",
            db_path.display()
        ));
    }
    let db_name = db_path
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    for suffix in [WAL_SUFFIX, SHM_SUFFIX] {
        let aux = db_path.with_file_name(format!("{db_name}{suffix}"));
        if aux.exists() {
            return Err(format!(
                "inspect history: write-ahead file {} is present; a writer may be running or the last close was unclean; refusing to read",
                aux.display()
            ));
        }
    }
    let scratch = ScratchDb::new()?;
    let copy = copy_private(db_path, &scratch.dir)?;
    let connection =
        Connection::open(copy).map_err(|error| format!("inspect history: open failed: {error}"))?;
    let mut statement = connection
        .prepare(SUMMARY_SQL)
        .map_err(|error| format!("inspect history: query failed: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(json!({
                "created_at": row.get::<_, String>(0)?,
                "source_language_code": row.get::<_, String>(1)?,
                "target_language_code": row.get::<_, String>(2)?,
                "provider": row.get::<_, String>(3)?,
            }))
        })
        .map_err(|error| format!("inspect history: read failed: {error}"))?
        .collect::<Result<Vec<Value>, rusqlite::Error>>()
        .map_err(|error| format!("inspect history: row failed: {error}"))?;
    Ok(json!({ "count": rows.len(), "entries": rows }))
}

fn copy_private(source: &Path, dir: &Path) -> Result<PathBuf, String> {
    let dest = dir.join(HISTORY_DB_FILE);
    std::fs::copy(source, &dest)
        .map_err(|error| format!("inspect history: copy failed: {error}"))?;
    std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("inspect history: tighten copy: {error}"))?;
    Ok(dest)
}

struct ScratchDb {
    dir: PathBuf,
}

impl ScratchDb {
    fn new() -> Result<Self, String> {
        for attempt in 0..SCRATCH_ATTEMPTS {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "translator-rn-scenlinux4-inspect-{}-{nanos}-{attempt}",
                std::process::id()
            ));
            match create_private_dir(&dir) {
                Ok(()) => return Ok(Self { dir }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(format!("inspect history: scratch dir: {error}"));
                }
            }
        }
        Err(format!(
            "inspect history: scratch name taken {SCRATCH_ATTEMPTS} times; refusing"
        ))
    }
}

impl Drop for ScratchDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::{ScratchDb, copy_private, read_history_summary};
    use crate::rundir::create_private_dir;
    use rusqlite::Connection;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    const SCHEMA: &str = "CREATE TABLE history (
        id TEXT PRIMARY KEY,
        source_text TEXT NOT NULL,
        translated_text TEXT NOT NULL,
        source_lang TEXT NOT NULL,
        target_lang TEXT NOT NULL,
        provider TEXT NOT NULL,
        created_at TEXT NOT NULL
    );";

    fn scratch_dir(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "translator-rn-scenlinux4-inspect-{name}-{}-{nanos}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        create_private_dir(&dir).expect("scratch dir");
        dir
    }

    fn mode_of(path: &Path) -> u32 {
        std::fs::metadata(path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777
    }

    fn write_wal_database(dir: &Path) -> PathBuf {
        let db = dir.join("history.db");
        let connection = Connection::open(&db).expect("create db");
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .expect("wal mode");
        connection.execute_batch(SCHEMA).expect("schema");
        connection
            .execute(
                "INSERT INTO history VALUES ('i1', 'Bonjour', 'Guten Tag', 'fr', 'de', 'libretranslate', '2026-12-02T00:00:00Z')",
                [],
            )
            .expect("insert");
        drop(connection);
        db
    }

    fn dir_names(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .expect("dir")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn missing_database_errors_and_creates_nothing() {
        let dir = scratch_dir("missing");
        let db = dir.join("history.db");
        let error = read_history_summary(&db).expect_err("missing db must error");
        assert!(error.contains("no history database"), "{error}");
        assert!(!db.exists());
        assert!(dir_names(&dir).is_empty(), "{:?}", dir_names(&dir));
        std::fs::remove_dir_all(&dir).expect("clean scratch");
    }

    #[test]
    fn existing_database_is_read_without_modification() {
        let dir = scratch_dir("readonly");
        let db = write_wal_database(&dir);
        let before = std::fs::read(&db).expect("db bytes");
        let summary = read_history_summary(&db).expect("summary");
        let after = std::fs::read(&db).expect("db bytes again");
        assert_eq!(before, after);
        assert_eq!(dir_names(&dir), vec!["history.db".to_owned()]);
        assert_eq!(summary["count"], json!(1));
        assert_eq!(summary["entries"][0]["source_language_code"], json!("fr"));
        assert_eq!(summary["entries"][0]["target_language_code"], json!("de"));
        assert_eq!(summary["entries"][0]["provider"], json!("libretranslate"));
        assert_eq!(
            summary["entries"][0]["created_at"],
            json!("2026-12-02T00:00:00Z")
        );
        let serialized = summary.to_string();
        assert!(!serialized.contains("Bonjour"), "{serialized}");
        assert!(!serialized.contains("Guten Tag"), "{serialized}");
        std::fs::remove_dir_all(&dir).expect("clean scratch");
    }

    #[test]
    fn leftover_write_ahead_files_are_refused() {
        let dir = scratch_dir("leftover");
        let db = write_wal_database(&dir);
        std::fs::write(dir.join("history.db-wal"), b"pending").expect("aux wal");
        let error = read_history_summary(&db).expect_err("active wal must error");
        assert!(error.contains("write-ahead file"), "{error}");
        std::fs::remove_dir_all(&dir).expect("clean scratch");
    }

    #[test]
    fn scratch_dir_is_private_and_removed_on_drop() {
        let scratch = ScratchDb::new().expect("scratch");
        assert_eq!(mode_of(&scratch.dir), 0o700);
        let dir = scratch.dir.clone();
        drop(scratch);
        assert!(!dir.exists());
    }

    #[test]
    fn copied_database_is_owner_only() {
        let base = scratch_dir("copysrc");
        let source = base.join("history.db");
        std::fs::write(&source, b"db-bytes").expect("source file");
        let scratch = ScratchDb::new().expect("scratch");
        let copy = copy_private(&source, &scratch.dir).expect("copy");
        assert_eq!(mode_of(&copy), 0o600);
        assert_eq!(std::fs::read(&copy).expect("copy bytes"), b"db-bytes");
        drop(scratch);
        std::fs::remove_dir_all(&base).expect("clean scratch");
    }

    #[test]
    fn pre_existing_scratch_path_is_refused_not_reused() {
        let base = scratch_dir("refuse");
        let candidate = base.join("attempt");
        create_private_dir(&candidate).expect("first create");
        let error = create_private_dir(&candidate).expect_err("existing path refused");
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        std::fs::remove_dir_all(&base).expect("clean scratch");
    }
}
