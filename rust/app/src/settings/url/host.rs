const MAX_PORT: u32 = 65_535;
const IPV6_WORDS: u32 = 8;

pub(super) fn port_ok(port: Option<&str>) -> bool {
    let Some(digits) = port else {
        return true;
    };
    if digits.is_empty() {
        return true;
    }
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let mut value: u64 = 0;
    for byte in digits.bytes() {
        value = value
            .saturating_mul(10)
            .saturating_add(u64::from(byte - b'0'));
    }
    value <= u64::from(MAX_PORT)
}

pub(super) fn bracket_ipv6_ok(host: &str) -> bool {
    let Some(bracketed) = host.strip_prefix('[') else {
        return false;
    };
    let Some((inner, tail)) = bracketed.split_once(']') else {
        return false;
    };
    let tail_ok = tail.is_empty() || (tail.starts_with(':') && port_ok(Some(&tail[1..])));
    tail_ok && ipv6_ok(inner)
}

pub(super) fn domain_host_ok(host: &str) -> bool {
    if host_has_forbidden_host_code_points(host) {
        return false;
    }
    let Some(decoded) = percent_decode(host) else {
        return false;
    };
    if host_has_forbidden_host_code_points(&decoded) {
        return false;
    }
    if ends_in_number(&decoded) {
        return ipv4_ok(&decoded);
    }
    true
}

pub(super) fn file_host_ok(host: &str) -> bool {
    if host.is_empty() {
        return true;
    }
    if host_has_forbidden_host_code_points(host) {
        return false;
    }
    let Some(decoded) = percent_decode(host) else {
        return false;
    };
    !host_has_forbidden_host_code_points(&decoded)
}

pub(super) fn host_ok(host: &str, empty_allowed: bool) -> bool {
    if host.is_empty() {
        return empty_allowed;
    }
    if host.starts_with('[') {
        return bracket_ipv6_ok(host);
    }
    !host_has_forbidden_host_code_points(host)
}

fn ipv6_ok(input: &str) -> bool {
    let bytes = input.as_bytes();
    if bytes.contains(&b'%') {
        return false;
    }
    let mut word = 0usize;
    let mut words: u32 = 0;
    let mut compress = false;
    if bytes.first() == Some(&b':') {
        if bytes.get(1) != Some(&b':') {
            return false;
        }
        word = 2;
        compress = true;
    }
    while word < bytes.len() {
        if words == IPV6_WORDS {
            return false;
        }
        if bytes[word] == b':' {
            if compress {
                return false;
            }
            word += 1;
            compress = true;
            continue;
        }
        let mut length: usize = 0;
        while length < 4 && word < bytes.len() && bytes[word].is_ascii_hexdigit() {
            word += 1;
            length += 1;
        }
        if word >= bytes.len() {
            if length == 0 {
                return false;
            }
            words += 1;
            break;
        }
        if bytes[word] == b'.' {
            if length == 0 {
                return false;
            }
            let room_ok = if compress { words <= 5 } else { words == 6 };
            return room_ok && ipv4_in_ipv6_ok(&bytes[word - length..]);
        }
        if length == 0 || bytes[word] != b':' {
            return false;
        }
        word += 1;
        if word >= bytes.len() {
            return false;
        }
        words += 1;
    }
    if compress {
        words <= 7
    } else {
        words == IPV6_WORDS
    }
}

fn ipv4_in_ipv6_ok(input: &[u8]) -> bool {
    let mut word = 0usize;
    for group in 0..4 {
        if word >= input.len() || !input[word].is_ascii_digit() {
            return false;
        }
        let start = word;
        let mut value: u32 = 0;
        let mut length = 0;
        while length < 3 && word < input.len() && input[word].is_ascii_digit() {
            value = value * 10 + u32::from(input[word] - b'0');
            word += 1;
            length += 1;
        }
        if length > 1 && input[start] == b'0' {
            return false;
        }
        if value > 255 {
            return false;
        }
        if group < 3 {
            if word >= input.len() || input[word] != b'.' {
                return false;
            }
            word += 1;
            if word >= input.len() {
                return false;
            }
        }
    }
    word == input.len()
}

fn host_has_forbidden_host_code_points(host: &str) -> bool {
    host.chars().any(|ch| {
        (ch as u32) <= 0x1f
            || ch == '\u{7f}'
            || matches!(
                ch,
                ' ' | '#' | '/' | ':' | '<' | '>' | '?' | '@' | '[' | '\\' | ']' | '^' | '|'
            )
    })
}

fn percent_decode(host: &str) -> Option<String> {
    let bytes = host.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            let hi = char::from(bytes[index + 1]).to_digit(16)?;
            let lo = char::from(bytes[index + 2]).to_digit(16)?;
            out.push(u8::try_from((hi << 4) + lo).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn ends_in_number(host: &str) -> bool {
    let stripped = host.strip_suffix('.').unwrap_or(host);
    let last = stripped.rsplit('.').next().unwrap_or("");
    !last.is_empty() && last.bytes().all(|byte| byte.is_ascii_digit())
}

fn ipv4_ok(host: &str) -> bool {
    let stripped = host
        .strip_suffix('.')
        .filter(|part| !part.is_empty())
        .unwrap_or(host);
    let parts: Vec<&str> = stripped.split('.').collect();
    if parts.len() > 4 || parts.iter().any(|part| part.is_empty()) {
        return false;
    }
    let Some(values) = parts.iter().map(ipv4_part).collect::<Option<Vec<u64>>>() else {
        return false;
    };
    let last_index = values.len() - 1;
    let last_bound = 256_u64.pow(u32::try_from(5 - values.len()).unwrap_or(1));
    values.iter().enumerate().all(|(index, value)| {
        if index == last_index {
            *value < last_bound
        } else {
            *value <= 255
        }
    })
}

fn ipv4_part(part: &&str) -> Option<u64> {
    if let Some(hex) = part.strip_prefix("0x").or(part.strip_prefix("0X")) {
        if hex.is_empty() {
            return None;
        }
        return u64::from_str_radix(hex, 16).ok();
    }
    if part.len() > 1 && part.starts_with('0') {
        return u64::from_str_radix(&part[1..], 8).ok();
    }
    part.parse::<u64>().ok()
}
