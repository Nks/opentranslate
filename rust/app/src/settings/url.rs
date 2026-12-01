use crate::settings::zod::{js_trim, strip_tabs_and_newlines};

mod host;

use host::{domain_host_ok, file_host_ok, host_ok, port_ok};

const SPECIAL_WITH_HOST: [&str; 5] = ["http", "https", "ws", "wss", "ftp"];

#[must_use]
pub(crate) fn endpoint_url_value(text: &str) -> Option<String> {
    let trimmed = js_trim(text);
    if url_can_parse(trimmed) {
        return Some(strip_tabs_and_newlines(trimmed));
    }
    None
}

#[must_use]
pub(crate) fn url_can_parse(input: &str) -> bool {
    let stripped = strip_tabs_and_newlines(input);
    let cleaned = whatwg_trim(&stripped);
    let Some((scheme, rest)) = split_scheme(cleaned) else {
        return false;
    };
    if SPECIAL_WITH_HOST.contains(&scheme.as_str()) {
        return special_authority_ok(rest);
    }
    if scheme == "file" {
        let body = rest.trim_start_matches('/');
        let authority = split_authority(body);
        return port_ok(authority.port) && file_host_ok(authority.host);
    }
    non_special_ok(rest)
}

fn whatwg_trim(text: &str) -> &str {
    let is_edge = |ch: char| (ch as u32) <= 0x20;
    text.trim_matches(is_edge)
}

fn split_scheme(input: &str) -> Option<(String, &str)> {
    let mut bytes = input.bytes();
    let first = bytes.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let colon = input
        .find(':')
        .filter(|index| input[1..*index].bytes().all(is_scheme_byte))?;
    Some((input[..colon].to_ascii_lowercase(), &input[colon + 1..]))
}

const fn is_scheme_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.')
}

fn non_special_ok(rest: &str) -> bool {
    if !rest.starts_with("//") {
        return true;
    }
    let body = rest.trim_start_matches('/');
    let authority = split_authority(body);
    port_ok(authority.port) && host_ok(authority.host, true)
}

struct Authority<'a> {
    host: &'a str,
    port: Option<&'a str>,
}

fn split_authority(body: &str) -> Authority<'_> {
    let end = body.find(['/', '\\', '?', '#']).unwrap_or(body.len());
    let authority = &body[..end];
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let (host, port) = match host.rsplit_once(':') {
        Some((left, right)) if !host.starts_with('[') => (left, Some(right)),
        _ => (host, None),
    };
    Authority { host, port }
}

fn special_authority_ok(rest: &str) -> bool {
    let body = rest.trim_start_matches('/');
    let authority = split_authority(body);
    if authority.host.is_empty() {
        return false;
    }
    if !port_ok(authority.port) {
        return false;
    }
    if authority.host.starts_with('[') {
        return host_ok(authority.host, false);
    }
    domain_host_ok(authority.host)
}

#[cfg(test)]
mod tests;
