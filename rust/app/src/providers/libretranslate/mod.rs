mod adapter;
mod descriptor;
mod http_client;
mod mapper;
mod settings;

#[cfg(test)]
mod client_tests;
#[cfg(test)]
mod documents_tests;
#[cfg(test)]
mod endpoint_tests;
#[cfg(test)]
mod http_error_tests;
#[cfg(test)]
mod mapper_tests;
#[cfg(test)]
mod probe_error_tests;
#[cfg(test)]
mod test_support;

pub(crate) use descriptor::provider_descriptor;

pub(crate) const PROVIDER_ID: &str = "libretranslate";
pub(crate) const SECRET_FIELD: &str = "apiKey";
const MAX_DOCUMENT_DOWNLOAD_BYTES: usize = 100 * 1024 * 1024;
