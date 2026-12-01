//! Port of the Google Cloud Translation v2 adapter
//! (`electron/providers/google/`) onto the core provider contract, per
//! `rust/research/ipc-translation.md` 3.1. The bearer flow lives in `auth`;
//! this module covers the v2 client, mapping, descriptor and registration.

mod adapter;
mod auth;
mod client;
mod descriptor;
mod mapper;
mod settings;

#[cfg(test)]
mod capabilities_tests;
#[cfg(test)]
mod client_tests;
#[cfg(test)]
mod descriptor_tests;
#[cfg(test)]
mod http_error_tests;
#[cfg(test)]
mod key_leak_tests;
#[cfg(test)]
mod mapper_tests;
#[cfg(test)]
mod test_support;

pub(crate) use auth::{PROVIDER_ID, Sleeper};
pub(crate) use descriptor::provider_descriptor;

pub(crate) const SECRET_FIELD: &str = "apiKey";
pub(crate) const PRODUCTION_BASE_URL: &str =
    "https://translation.googleapis.com/language/translate/v2";
