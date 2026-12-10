pub use auto_test_cases as test_cases;
#[cfg(feature = "test-case-batch")]
mod batch;
mod console;
mod console_p947;
#[path = "host/mod.rs"]
mod tests;

mod governance;
mod native_lifecycle;
