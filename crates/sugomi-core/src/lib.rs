//! The core the sugomi-js tools share: the files of a Node.js project, where its `require()`s and
//! `import`s point, and how to edit its sources. Nothing here knows about any one tool.

pub mod allow;
pub mod baseline;
pub mod changes;
pub mod complexity;
pub mod config;
pub mod cycles;
pub mod decisions;
pub mod edit;
pub mod findings;
pub mod github;
pub mod graph;
pub mod imports;
pub mod parse;
pub mod resolve;
pub mod source;
pub mod walk;
pub mod workspaces;
