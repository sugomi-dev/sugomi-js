//! sugomi conventions: the rules of a project that are not about imports. Which folders and
//! files may exist, which must, the spec each unit needs, the name each file exports, the call
//! each file makes, the files that only forward another, and the capabilities only some files
//! may use.

pub mod check;
pub mod claims;
pub mod cli;
pub mod config;
pub mod facts;
