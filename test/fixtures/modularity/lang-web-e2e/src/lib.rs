//! External AutoLang / AutoWeb HTTP consumer (PLAN-906, PLAN-1336).
//!
//! Cargo discovers each family as an integration test under tests/. The
//! generated service uses the production API and templates. The AV cases
//! execute the service owner. Private transport cases live with AutoWeb
//! (http_transport::lifecycle_tests and http_server::server_dispatch).
//! See scripts/web-four-repository.py for the cross-repository gate.
