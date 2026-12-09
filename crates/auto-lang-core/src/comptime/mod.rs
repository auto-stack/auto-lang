//! Compile-Time Execution Engine (CTEE) - Plan 095
//!
//! This module implements the compile-time execution system for AutoLang.
//! It provides AST transformation for:
//! - `#if` - Conditional compilation
//! - `#for` - Loop unrolling at compile time
//! - `#is` - Type pattern matching at compile time
//! - `#{}` - Compile-time code block execution
//!
//! # Architecture
//!
//! The CTEE evaluates static literals, builtins, and arithmetic/logical
//! expressions directly over AST, delegating non-static expressions to ACE.
//!
//! # Example
//!
//! ```auto
//! #if OS == "windows" {
//!     fn init() { init_win32() }
//! } else {
//!     fn init() { init_linux() }
//! }
//! ```

pub mod transformer;

pub use transformer::*;
