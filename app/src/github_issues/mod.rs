//! GitHub access for the GitHub issues component (spec GHI): GitHub's issues
//! for the issues display and the worker thread that reads them, with the
//! accounts, queries and HTTP client of `crate::github` (design D1, D6).

pub mod issues;
pub mod worker;
