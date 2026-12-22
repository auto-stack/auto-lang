//! PLAN-1422: M4 AACE shared test submodules under `ace-aac-frontend`.
//! Downstream plans (1423-1426) add sibling modules here without modifying
//! `portable_frontend.rs`.

pub mod corpus;
pub mod domain;
pub mod domain_rows;
pub mod frontend;
pub mod incremental;
pub mod source_map;
pub mod generated_profiles;
pub mod generated_project;
