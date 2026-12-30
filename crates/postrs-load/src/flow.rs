use serde::{Deserialize, Serialize};
use uuid::Uuid;

use postrs_core::ApiRequest;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LoadCase {
    pub id: Uuid,
    pub name: String,
    pub folder: String,
    pub steps: Vec<FlowStep>,
    pub data_sets: Vec<super::data::DataSet>,
    pub profile: super::profile::LoadProfile,
    pub environment_id: Option<Uuid>,
    pub status_label: String,
}

impl Default for LoadCase {
    fn default() -> Self {
        Self::new("Untitled")
    }
}

impl LoadCase {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            folder: String::new(),
            steps: Vec::new(),
            data_sets: Vec::new(),
            profile: super::profile::LoadProfile::default(),
            environment_id: None,
            status_label: "IDLE".into(),
        }
    }

    /// Returns a copy of this case with `CaseRef` steps inlined for execution.
    pub fn resolved(&self, cases: &[LoadCase]) -> LoadCase {
        let mut out = self.clone();
        out.steps = resolve_steps(&self.steps, cases, &mut vec![self.id]);
        out
    }
}

fn resolve_steps(steps: &[FlowStep], cases: &[LoadCase], seen: &mut Vec<Uuid>) -> Vec<FlowStep> {
    steps
        .iter()
        .map(|step| {
            let mut step = step.clone();
            match &mut step.kind {
                StepKind::CaseRef { case_id } => {
                    let id = *case_id;
                    let inner = match cases.iter().find(|c| c.id == id) {
                        Some(c) if !seen.contains(&id) => {
                            seen.push(id);
                            let inner = resolve_steps(&c.steps, cases, seen);
                            seen.pop();
                            inner
                        }
                        _ => Vec::new(),
                    };
                    step.kind = StepKind::Group { steps: inner };
                }
                StepKind::Loop { child_steps, .. } | StepKind::ForEach { child_steps, .. } => {
                    *child_steps = resolve_steps(child_steps, cases, seen);
                }
                StepKind::Group { steps } => *steps = resolve_steps(steps, cases, seen),
                StepKind::Condition {
                    then_steps,
                    else_steps,
                    ..
                } => {
                    *then_steps = resolve_steps(then_steps, cases, seen);
                    *else_steps = resolve_steps(else_steps, cases, seen);
                }
                _ => {}
            }
            step
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowStep {
    pub id: Uuid,
    pub enabled: bool,
    pub kind: StepKind,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StepKind {
    ApiCall {
        request: ApiRequest,
    },
    CaseRef {
        case_id: Uuid,
    },
    Delay {
        millis: u64,
    },
    Loop {
        count: u32,
        child_steps: Vec<FlowStep>,
    },
    ForEach {
        data_set_name: String,
        child_steps: Vec<FlowStep>,
    },
    Condition {
        expr: String,
        then_steps: Vec<FlowStep>,
        else_steps: Vec<FlowStep>,
    },
    Assert {
        expr: String,
    },
    Script {
        source: String,
    },
    Group {
        steps: Vec<FlowStep>,
    },
    Wait {
        millis: u64,
    },
    Extract {
        var_name: String,
        json_path: String,
    },
}
