use postrs_core::ApiRequest;
use std::time::Duration;

use similar::{ChangeTag, DiffOp, TextDiff};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Same,
    Removed,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub number: usize,
    pub kind: LineKind,
    pub text: String,
}

/// One row of a side-by-side comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffRow {
    pub old: Option<DiffLine>,
    pub new: Option<DiffLine>,
}

#[derive(Debug, Clone, Default)]
pub struct LineDiff {
    pub rows: Vec<DiffRow>,
    pub unified: Vec<DiffLine>,
    pub added: usize,
    pub removed: usize,
}

pub fn line_diff(old: &str, new: &str) -> LineDiff {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let diff = TextDiff::configure()
        .timeout(Duration::from_millis(400))
        .diff_slices(&a, &b);
    let line = |src: &[&str], i: usize, kind| DiffLine {
        number: i + 1,
        kind,
        text: src[i].to_string(),
    };
    let mut out = LineDiff::default();
    for op in diff.ops() {
        match *op {
            DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                for k in 0..len {
                    let l = line(&a, old_index + k, LineKind::Same);
                    let r = line(&b, new_index + k, LineKind::Same);
                    out.unified.push(r.clone());
                    out.rows.push(DiffRow {
                        old: Some(l),
                        new: Some(r),
                    });
                }
            }
            _ => {
                let o = op.old_range();
                let n = op.new_range();
                out.removed += o.len();
                out.added += n.len();
                let left: Vec<_> = o.map(|i| line(&a, i, LineKind::Removed)).collect();
                let right: Vec<_> = n.map(|i| line(&b, i, LineKind::Added)).collect();
                out.unified.extend(left.iter().cloned());
                out.unified.extend(right.iter().cloned());
                for k in 0..left.len().max(right.len()) {
                    out.rows.push(DiffRow {
                        old: left.get(k).cloned(),
                        new: right.get(k).cloned(),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_changed_lines() {
        let d = line_diff("{\n  a\n}", "{\n  b\n  c\n}");
        assert_eq!((d.removed, d.added), (1, 2));
        assert_eq!(d.rows.len(), 4);
        assert_eq!(d.rows[1].old.as_ref().unwrap().kind, LineKind::Removed);
        assert_eq!(d.rows[1].new.as_ref().unwrap().kind, LineKind::Added);
        assert!(d.rows[2].old.is_none());
    }
}

pub fn snapshot_request(request: &ApiRequest) -> String {
    serde_json::to_string_pretty(request).unwrap_or_default()
}

pub fn diff_snapshots(left: &str, right: &str) -> String {
    let diff = TextDiff::from_lines(left, right);
    let mut out = String::new();
    for change in diff.iter_all_changes() {
        let sign = match change.tag() {
            ChangeTag::Delete => "- ",
            ChangeTag::Insert => "+ ",
            ChangeTag::Equal => "  ",
        };
        out.push_str(sign);
        out.push_str(change.value());
        if !change.value().ends_with('\n') {
            out.push('\n');
        }
    }
    out
}