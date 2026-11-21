//! Windows onboarding response model.

use serde::{Deserialize, Serialize};

const CURRENT_STATE_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Install {
    #[serde(default = "current_state_version_value")]
    pub state_version: u32,
    pub instance: String,
    pub account_id: String,
    pub zone_id: String,
    pub zone_name: String,
    pub slug: String,
    pub lease_owner: String,
    pub public_origin: String,
    pub worker_script: String,
    pub runner_origin: String,
    pub tunnel_name: String,
    pub tunnel_id: String,
    pub listen: String,
    pub release: String,
}

pub const fn current_state_version_value() -> u32 {
    CURRENT_STATE_VERSION
}
