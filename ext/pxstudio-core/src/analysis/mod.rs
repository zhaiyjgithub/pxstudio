//! Reading captured data for the MCP data and analysis tools (design §6.4, §6.7,
//! §8): plain structures the bridge fills, and the pure computation on them.
//! Nothing here needs a device; see `README.md`.
pub mod baud;
pub mod common;
pub mod data;
pub mod dso;
pub mod signal;
pub mod timing;
