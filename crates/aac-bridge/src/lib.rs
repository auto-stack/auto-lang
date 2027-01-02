//! The AAC bridge admits IR data again on the consumer side.
//!
//! This crate does not perform source compilation. The process protocol carries
//! a closure's ABC bytes and the typed closure facts absent from standalone ABC.

mod execution;
pub mod experiment;
pub mod fn_cache;
mod foreign;
pub mod parallel;
mod protocol;
mod worker;

pub use execution::linux_amd64_objects;
pub use experiment::{
    blake3_file_hex, verify_experiment_response, AdmittedExperiment, ExperimentConfig,
    ExperimentWitness, FaultInject, FaultKind, NonApplicableObjectWitness, ObjectWitness,
};
pub use fn_cache::{FnCacheConfig, FnCacheWitness, DEFAULT_FN_CACHE_MAX_BYTES};
pub use foreign::{ForeignConfig, ForeignPermit};
pub use parallel::{
    ParallelConfig, ParallelWitness, DEFAULT_MAX_IN_FLIGHT_BYTES, DEFAULT_MAX_IN_FLIGHT_UNITS,
};
pub use protocol::{
    CtFacts, Domains, Failure, FailureKind, InputIdentity, Mode, NativeRuntime, Object, Options,
    Outcome, Request, RequestId, Response, SourceSpan, Value, WireGlobal, BUILD_BUDGET, CT_BUDGET,
    HOSTED_BUILD_BUDGET, REQUEST_CAP, RESPONSE_CAP, TARGET,
};
pub use worker::{
    accept_response_bytes, serve, serve_with_experiment, serve_with_foreign, serve_with_session,
    Client, SESSION_FLAG_FORBID_EMIT, SESSION_FLAG_NO_CACHE, SESSION_MAGIC,
};

pub const FOREIGN_CONFIG_ENV: &str = "ACE_AAC_FOREIGN_CONFIG";
pub const FOREIGN_CONFIG_HASH_ENV: &str = "ACE_AAC_FOREIGN_CONFIG_BLAKE3";
