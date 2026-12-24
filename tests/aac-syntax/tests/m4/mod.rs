//! PLAN-1422: M4 AACE shared test submodules under `ace-aac-frontend`.
//! Downstream plans (1423-1426) add sibling modules here without modifying
//! `portable_frontend.rs`.

pub mod checked_events;
pub mod consumer_replay;
pub mod corpus;
pub mod domain;
pub mod domain_rows;
pub mod editor_diagnostics;
pub mod frontend;
pub mod generated_profiles;
pub mod generated_project;
pub mod generator_relock;
pub mod incremental;
pub mod source_map;
pub mod spec_param_hir;
