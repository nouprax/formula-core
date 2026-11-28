//! The packages there are (MathJax's `ConfigurationHandler` registry).

use super::configuration::Configuration;

/// Every package, by name.
pub(crate) static ALL: &[&Configuration] = &[
    &super::base::configuration::BASE,
    &super::ams::configuration::AMS,
    &super::newcommand::configuration::NEWCOMMAND,
    &super::upgreek::configuration::CONFIGURATION,
    &super::gensymb::configuration::CONFIGURATION,
    &super::centernot::configuration::CONFIGURATION,
    &super::cancel::configuration::CONFIGURATION,
    &super::enclose::configuration::CONFIGURATION,
    &super::bbox::configuration::CONFIGURATION,
    &super::boldsymbol::configuration::CONFIGURATION,
    &super::extpfeil::configuration::CONFIGURATION,
    &super::color::configuration::CONFIGURATION,
    &super::colortbl::configuration::CONFIGURATION,
    &super::require::configuration::CONFIGURATION,
    &super::physics::configuration::CONFIGURATION,
    &super::textmacros::configuration::CONFIGURATION,
    &super::textmacros::configuration::TEXT_BASE,
    &super::textcomp::configuration::CONFIGURATION,
    &super::textcomp::configuration::TEXT,
    &super::noundefined::configuration::CONFIGURATION,
    &super::configmacros::configuration::CONFIGURATION,
    &super::autoload::configuration::CONFIGURATION,
    &super::verb::configuration::CONFIGURATION,
    &super::colorv2::configuration::CONFIGURATION,
    &super::unicode::configuration::CONFIGURATION,
    &super::mathtools::configuration::CONFIGURATION,
    &super::braket::configuration::CONFIGURATION,
];
