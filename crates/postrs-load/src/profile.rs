use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub enum LoadMode {
    #[default]
    ConcurrentUsers,
    SequentialUsers,
    ThreadPool,
    ConnectionLimited,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub enum ProfilePreset {
    Smoke,
    RampUp,
    Spike,
    Soak,
    #[default]
    Custom,
}

impl ProfilePreset {
    pub fn defaults(self) -> LoadProfile {
        match self {
            Self::Smoke => LoadProfile {
                preset: self,
                virtual_users: 25,
                duration_secs: 30,
                ramp_up_secs: 5,
                mode: LoadMode::ConcurrentUsers,
                sla_p95_ms: 100,
                max_error_rate: 0.01,
            },
            Self::RampUp => LoadProfile {
                preset: self,
                virtual_users: 150,
                duration_secs: 60,
                ramp_up_secs: 10,
                mode: LoadMode::ConcurrentUsers,
                sla_p95_ms: 100,
                max_error_rate: 0.01,
            },
            Self::Spike => LoadProfile {
                preset: self,
                virtual_users: 500,
                duration_secs: 45,
                ramp_up_secs: 5,
                mode: LoadMode::ConcurrentUsers,
                sla_p95_ms: 150,
                max_error_rate: 0.02,
            },
            Self::Soak => LoadProfile {
                preset: self,
                virtual_users: 100,
                duration_secs: 15 * 60,
                ramp_up_secs: 30,
                mode: LoadMode::ConcurrentUsers,
                sla_p95_ms: 120,
                max_error_rate: 0.01,
            },
            Self::Custom => LoadProfile::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadProfile {
    pub preset: ProfilePreset,
    pub virtual_users: u32,
    pub duration_secs: u64,
    pub ramp_up_secs: u64,
    pub mode: LoadMode,
    pub sla_p95_ms: u64,
    pub max_error_rate: f64,
}

impl Default for LoadProfile {
    fn default() -> Self {
        ProfilePreset::RampUp.defaults()
    }
}
