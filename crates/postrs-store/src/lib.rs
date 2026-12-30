mod error;
mod migrations;

pub use error::StoreError;

use chrono::{DateTime, Utc};
use postrs_core::Workspace;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct HistoryRecord {
    pub id: Uuid,
    pub request_id: Uuid,
    pub method: String,
    pub url: String,
    pub status: u16,
    pub duration_ms: u64,
    pub response_snippet: String,
    pub snapshot_json: String,
    pub created_at: DateTime<Utc>,
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    pub fn default_path() -> PathBuf {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("pulsebench").join("pulsebench.db")
    }

    pub fn open_default() -> Result<Self, StoreError> {
        Self::open(Self::default_path())
    }

    fn migrate(&self) -> Result<(), StoreError> {
        migrations::run(&self.conn)
    }

    pub fn save_workspace(&self, workspace: &Workspace) -> Result<(), StoreError> {
        let json = serde_json::to_string(workspace)?;
        self.conn.execute(
            "INSERT INTO workspaces (id, name, data_json, updated_at)
             VALUES (?1, ?2, ?3, datetime('now'))
             ON CONFLICT(id) DO UPDATE SET name=?2, data_json=?3, updated_at=datetime('now')",
            params![
                workspace.id.to_string(),
                workspace.settings.name,
                json
            ],
        )?;
        Ok(())
    }

    pub fn load_workspace(&self, id: Uuid) -> Result<Workspace, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT data_json FROM workspaces WHERE id = ?1",
        )?;
        let json: String = stmt.query_row(params![id.to_string()], |row| row.get(0))?;
        let mut ws: Workspace = serde_json::from_str(&json)?;
        ws.migrate_servers();
        Ok(ws)
    }

    pub fn list_workspaces(&self) -> Result<Vec<(Uuid, String)>, StoreError> {
        let mut stmt = self.conn.prepare("SELECT id, name FROM workspaces ORDER BY updated_at DESC, rowid DESC")?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let name: String = row.get(1)?;
            Ok((Uuid::parse_str(&id).unwrap_or_else(|_| Uuid::new_v4()), name))
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn append_history(
        &self,
        workspace_id: Uuid,
        request_id: Uuid,
        method: &str,
        url: &str,
        status: u16,
        duration_ms: u64,
        response_snippet: &str,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO request_history
            (id, workspace_id, request_id, method, url, status, duration_ms, response_snippet, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, datetime('now'))",
            params![
                Uuid::new_v4().to_string(),
                workspace_id.to_string(),
                request_id.to_string(),
                method,
                url,
                status,
                duration_ms,
                response_snippet
            ],
        )?;
        Ok(())
    }

    pub fn insert_history(
        &self,
        workspace_id: Uuid,
        record: &HistoryRecord,
        keep: usize,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO request_history
            (id, workspace_id, request_id, method, url, status, duration_ms, response_snippet, snapshot_json, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                record.id.to_string(),
                workspace_id.to_string(),
                record.request_id.to_string(),
                record.method,
                record.url,
                record.status,
                record.duration_ms,
                record.response_snippet,
                record.snapshot_json,
                record.created_at.format("%Y-%m-%d %H:%M:%S").to_string(),
            ],
        )?;
        self.conn.execute(
            "DELETE FROM request_history WHERE workspace_id = ?1 AND rowid NOT IN (
                SELECT rowid FROM request_history WHERE workspace_id = ?1
                ORDER BY created_at DESC, rowid DESC LIMIT ?2)",
            params![workspace_id.to_string(), keep as i64],
        )?;
        Ok(())
    }

    pub fn list_history(
        &self,
        workspace_id: Uuid,
        limit: usize,
    ) -> Result<Vec<HistoryRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, request_id, method, url, status, duration_ms, response_snippet, snapshot_json, created_at
             FROM request_history WHERE workspace_id = ?1
             ORDER BY created_at DESC, rowid DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![workspace_id.to_string(), limit as i64], |row| {
            let id: String = row.get(0)?;
            let request_id: String = row.get(1)?;
            let created: String = row.get(8)?;
            let created_at = chrono::NaiveDateTime::parse_from_str(&created, "%Y-%m-%d %H:%M:%S")
                .map(|t| t.and_utc())
                .unwrap_or_else(|_| Utc::now());
            Ok(HistoryRecord {
                id: Uuid::parse_str(&id).unwrap_or_else(|_| Uuid::new_v4()),
                request_id: Uuid::parse_str(&request_id).unwrap_or_else(|_| Uuid::nil()),
                method: row.get(2)?,
                url: row.get(3)?,
                status: row.get(4)?,
                duration_ms: row.get(5)?,
                response_snippet: row.get(6)?,
                snapshot_json: row.get(7)?,
                created_at,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn delete_history(&self, id: Uuid) -> Result<(), StoreError> {
        self.conn.execute(
            "DELETE FROM request_history WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(())
    }

    pub fn save_load_run(
        &self,
        workspace_id: Uuid,
        case_name: &str,
        report_json: &str,
    ) -> Result<Uuid, StoreError> {
        let id = Uuid::new_v4();
        self.conn.execute(
            "INSERT INTO load_runs (id, workspace_id, case_name, report_json, created_at)
             VALUES (?1, ?2, ?3, ?4, datetime('now'))",
            params![id.to_string(), workspace_id.to_string(), case_name, report_json],
        )?;
        Ok(id)
    }

    pub fn list_load_runs(
        &self,
        workspace_id: Uuid,
        limit: usize,
    ) -> Result<Vec<(Uuid, String, DateTime<Utc>)>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, case_name, created_at FROM load_runs
             WHERE workspace_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![workspace_id.to_string(), limit as i64], |row| {
            let id: String = row.get(0)?;
            let case_name: String = row.get(1)?;
            let created: String = row.get(2)?;
            let ts = created.parse::<DateTime<Utc>>().unwrap_or_else(|_| Utc::now());
            Ok((Uuid::parse_str(&id).unwrap_or_else(|_| Uuid::new_v4()), case_name, ts))
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn latest_load_report(
        &self,
        workspace_id: Uuid,
    ) -> Result<Option<String>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT report_json FROM load_runs
             WHERE workspace_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![workspace_id.to_string()], |row| row.get(0))?;
        Ok(rows.next().transpose()?)
    }

    pub fn clear_history(&self, workspace_id: Uuid) -> Result<(), StoreError> {
        self.conn.execute(
            "DELETE FROM request_history WHERE workspace_id = ?1",
            params![workspace_id.to_string()],
        )?;
        Ok(())
    }

    pub fn save_api_version(
        &self,
        workspace_id: Uuid,
        request_id: Uuid,
        label: &str,
        snapshot_json: &str,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO api_versions (id, workspace_id, request_id, label, snapshot_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'))",
            params![
                Uuid::new_v4().to_string(),
                workspace_id.to_string(),
                request_id.to_string(),
                label,
                snapshot_json
            ],
        )?;
        Ok(())
    }
}