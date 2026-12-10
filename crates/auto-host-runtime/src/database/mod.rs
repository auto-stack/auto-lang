//! Neutral UI cache / artifact persistence models (`UICache`, `UIArtifact`, `UIBackend`),
//! extracted from `auto-lang-core::database` (PLAN-1319).

pub mod ui_artifact;
pub mod ui_cache;

pub use ui_artifact::{UIArtifact, UIBackend};
pub use ui_cache::{set_generator_fingerprint, UICache};
