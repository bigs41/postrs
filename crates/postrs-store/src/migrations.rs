use rusqlite::Connection;

use crate::StoreError;

pub fn run(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS workspaces (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            data_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS request_history (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL,
            request_id TEXT NOT NULL,
            method TEXT NOT NULL,
            url TEXT NOT NULL,
            status INTEGER NOT NULL,
            duration_ms INTEGER NOT NULL,
            response_snippet TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS load_runs (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL,
            case_name TEXT NOT NULL,
            report_json TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS api_versions (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL,
            request_id TEXT NOT NULL,
            label TEXT NOT NULL,
            snapshot_json TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS traffic_log (
            id TEXT PRIMARY KEY,
            workspace_id TEXT NOT NULL,
            method TEXT NOT NULL,
            url TEXT NOT NULL,
            status INTEGER,
            duration_ms INTEGER,
            error TEXT,
            created_at TEXT NOT NULL
        );
        ",
    )?;
    let has_snapshot = conn
        .prepare("SELECT 1 FROM pragma_table_info('request_history') WHERE name = 'snapshot_json'")?
        .exists([])?;
    if !has_snapshot {
        conn.execute(
            "ALTER TABLE request_history ADD COLUMN snapshot_json TEXT NOT NULL DEFAULT ''",
            [],
        )?;
    }
    Ok(())
}