//! The packages there are (MathJax's `ConfigurationHandler` registry).

use super::configuration::Configuration;

/// Every package, by name.
pub static ALL: &[&Configuration] = &[&super::base::configuration::BASE, &super::ams::configuration::AMS, &super::newcommand::configuration::NEWCOMMAND];
