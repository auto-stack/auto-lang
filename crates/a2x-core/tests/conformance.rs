//! a2x-core conformance runner (PLAN-902): the semantic-fingerprint
//! invalidation matrix (V-07) — dependency/signature/nominal changes a
//! cache key MUST react to, and the reorderings it MUST be stable under.

#[path = "cases/plan1348_array_identity.rs"]
mod plan1348_array_identity;
#[path = "cases/sem_fingerprint_902.rs"]
mod sem_fingerprint_902;
#[path = "cases/plan1362_entry_role.rs"]
mod plan1362_entry_role;
