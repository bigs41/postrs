use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use csv::ReaderBuilder;
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DataError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Csv(#[from] csv::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Message(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub enum LoopMode {
    #[default]
    Sequential,
    UniquePerVu,
    Random,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum DataSource {
    Inline {
        rows: Vec<HashMap<String, String>>,
    },
    CsvFile {
        path: String,
    },
    JsonFile {
        path: String,
    },
    XmlFile {
        path: String,
    },
    Generated {
        count: usize,
        seed: u64,
        schema: HashMap<String, String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSet {
    pub name: String,
    pub source: DataSource,
    pub loop_mode: LoopMode,
}

impl DataSet {
    pub fn load_rows(&self) -> Result<Vec<HashMap<String, String>>, DataError> {
        match &self.source {
            DataSource::Inline { rows } => Ok(rows.clone()),
            DataSource::CsvFile { path } => load_csv(path),
            DataSource::JsonFile { path } => load_json(path),
            DataSource::XmlFile { path } => load_xml(path),
            DataSource::Generated {
                count,
                seed,
                schema,
            } => Ok(generate_rows(*count, *seed, schema)),
        }
    }
}

fn load_xml(path: &str) -> Result<Vec<HashMap<String, String>>, DataError> {
    let text = std::fs::read_to_string(path)?;
    let value: Value =
        quick_xml::de::from_str(&text).map_err(|e| DataError::Message(e.to_string()))?;
    load_json_value_rows(&value)
}

fn load_json_value_rows(value: &Value) -> Result<Vec<HashMap<String, String>>, DataError> {
    let arr = value
        .as_array()
        .ok_or_else(|| DataError::Message("expected array root".into()))?;
    let mut rows = Vec::new();
    for item in arr {
        if let Some(obj) = item.as_object() {
            let mut map = HashMap::new();
            for (k, v) in obj {
                map.insert(k.clone(), json_scalar_string(v));
            }
            rows.push(map);
        }
    }
    Ok(rows)
}

fn load_csv(path: &str) -> Result<Vec<HashMap<String, String>>, DataError> {
    let mut rdr = ReaderBuilder::new().from_path(Path::new(path))?;
    let headers = rdr.headers()?.clone();
    let mut rows = Vec::new();
    for result in rdr.records() {
        let record = result?;
        let mut map = HashMap::new();
        for (i, h) in headers.iter().enumerate() {
            map.insert(h.to_string(), record.get(i).unwrap_or("").to_string());
        }
        rows.push(map);
    }
    Ok(rows)
}

fn load_json(path: &str) -> Result<Vec<HashMap<String, String>>, DataError> {
    let text = std::fs::read_to_string(path)?;
    let value: Value = serde_json::from_str(&text)?;
    load_json_value_rows(&value)
}

fn json_scalar_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => v.to_string(),
    }
}

fn generate_rows(
    count: usize,
    seed: u64,
    schema: &HashMap<String, String>,
) -> Vec<HashMap<String, String>> {
    let mut rows = Vec::with_capacity(count);
    for i in 0..count {
        let mut map = HashMap::new();
        for (col, kind) in schema {
            let val = match kind.as_str() {
                "email" => format!("user{i}@example.com"),
                "user_id" => format!("usr_{}{}", seed, i),
                "sku" => format!("SKU-{:04}", i + 1),
                _ => format!("{col}_{i}"),
            };
            map.insert(col.clone(), val);
        }
        rows.push(map);
    }
    rows
}

pub struct RowPicker {
    rows: Vec<HashMap<String, String>>,
    mode: LoopMode,
    index: usize,
}

impl RowPicker {
    pub fn new(rows: Vec<HashMap<String, String>>, mode: LoopMode) -> Self {
        Self {
            rows,
            mode,
            index: 0,
        }
    }

    pub fn next(&mut self, vu_id: usize) -> Option<HashMap<String, String>> {
        if self.rows.is_empty() {
            return None;
        }
        match self.mode {
            LoopMode::Sequential => {
                let row = self.rows[self.index % self.rows.len()].clone();
                self.index += 1;
                Some(row)
            }
            LoopMode::UniquePerVu => self.rows.get(vu_id % self.rows.len()).cloned(),
            LoopMode::Random => {
                let idx = rand::random::<usize>() % self.rows.len();
                Some(self.rows[idx].clone())
            }
        }
    }
}
