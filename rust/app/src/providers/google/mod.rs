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
pub(crate) mod test_support;

pub(crate) use auth::{PROVIDER_ID, Sleeper};
pub(crate) use descriptor::provider_descriptor;

pub(crate) const SECRET_FIELD: &str = "apiKey";
pub(crate) const PRODUCTION_BASE_URL: &str =
    "https://translation.googleapis.com/language/translate/v2";
