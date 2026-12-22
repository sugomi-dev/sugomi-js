//! envdrift: the drift between the environment variables a project's code uses and those its
//! `.env.example` documents.

pub mod cli;
pub mod config;
pub mod detect;
pub mod drift;
pub mod example;
pub mod report;
