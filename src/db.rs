use crate::domain::new_id;
use crate::error::{AppError, Result};
use argon2::password_hash::{rand_core::OsRng, SaltString};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::params;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub type SqlitePool = Pool<SqliteConnectionManager>;

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// 设置本次运行使用的数据目录（需在 init_pool 之前调用）。
pub fn set_data_dir(dir: PathBuf) {
    let _ = DATA_DIR.set(dir);
}

/// 数据目录：默认使用软件安装目录，可在设置中自定义（重启后生效）。
pub fn data_dir() -> PathBuf {
    if let Some(dir) = DATA_DIR.get() {
        return dir.clone();
    }
    crate::config::install_dir()
}

pub fn db_path() -> PathBuf {
    data_dir().join("fixstock.db")
}

pub fn now_str() -> String {
    chrono::Local::now().to_rfc3339()
}

pub fn init_pool(path: &Path) -> Result<SqlitePool> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let manager = SqliteConnectionManager::file(path).with_init(|c| {
        c.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;",
        )
    });
    let pool = Pool::builder().max_size(4).build(manager)?;
    run_migrations(&pool)?;
    ensure_admin(&pool)?;
    Ok(pool)
}

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/001_init.sql")),
    (2, include_str!("../migrations/002_indexes.sql")),
    (3, include_str!("../migrations/003_seed.sql")),
    (4, include_str!("../migrations/004_design_extend.sql")),
    (5, include_str!("../migrations/005_design_seed.sql")),
    (6, include_str!("../migrations/006_part_sequence.sql")),
    (7, include_str!("../migrations/007_base_materials.sql")),
    (8, include_str!("../migrations/008_full_models.sql")),
    (9, include_str!("../migrations/009_repair_projects_full.sql")),
    (10, include_str!("../migrations/010_repair_model_brands.sql")),
    (11, include_str!("../migrations/011_recycle_complete.sql")),
    (12, include_str!("../migrations/012_quote_discount_warranty.sql")),
    (13, include_str!("../migrations/013_shift_payable.sql")),
    (14, include_str!("../migrations/014_repair_traceability.sql")),
];

fn run_migrations(pool: &SqlitePool) -> Result<()> {
    let conn = pool.get()?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
    )?;
    for (version, sql) in MIGRATIONS {
        let applied: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=?1)",
            [version],
            |r| r.get(0),
        )?;
        if !applied {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO schema_migrations(version, applied_at) VALUES(?1, ?2)",
                params![version, now_str()],
            )?;
            tx.commit()?;
        }
    }
    Ok(())
}

pub fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::msg(e.to_string()))
}

pub fn verify_password(hash: &str, password: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

fn ensure_admin(pool: &SqlitePool) -> Result<()> {
    let conn = pool.get()?;
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    if count == 0 {
        conn.execute(
            "INSERT INTO users(id, username, display_name, password_hash, role, commission_rate, active, created_at)
             VALUES(?1, 'admin', '系统管理员', ?2, 'admin', 0, 1, ?3)",
            params![new_id(), hash_password("admin123")?, now_str()],
        )?;
    }
    Ok(())
}
