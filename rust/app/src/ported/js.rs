//! JS values that JSON cannot express, and the JSON transport of the bindings.

#![forbid(unsafe_code)]

pub use super::js_wire::{from_json, from_plain_json, to_json, to_plain_json};

/// JS `undefined` inside a structured value: `{ a: undefined }` is not `{ a: null }`.
#[must_use]
pub fn undefined() -> serde_json::Value {
    serde_json::json!({ "$undefined": true })
}

/// Whether a structured value received from JS was `undefined`.
#[must_use]
pub fn is_undefined(value: &serde_json::Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.len() == 1 && object.get("$undefined") == Some(&serde_json::Value::Bool(true))
    })
}

/// A JS string from UTF-16 code units: a plain string when well-formed, else a marker that
/// `index.cjs` turns into the exact JS string, lone surrogates included.
#[must_use]
pub fn utf16_string(units: &[u16]) -> serde_json::Value {
    match String::from_utf16(units) {
        Ok(text) => serde_json::Value::String(text),
        Err(_) => serde_json::json!({ "$utf16": units }),
    }
}

/// The UTF-16 code units of a string received from JS, plain or marked.
#[must_use]
pub fn string_units(value: &serde_json::Value) -> Option<Vec<u16>> {
    match value {
        serde_json::Value::String(text) => Some(text.encode_utf16().collect()),
        serde_json::Value::Object(object) if object.len() == 1 => object
            .get("$utf16")?
            .as_array()?
            .iter()
            .map(|unit| unit.as_u64().and_then(|scalar| u16::try_from(scalar).ok()))
            .collect(),
        _ => None,
    }
}

/// JS `String.prototype.trim()`: removes edge `WhiteSpace` and `LineTerminator` code points.
#[must_use]
pub(crate) fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// The ECMAScript `WhiteSpace` and `LineTerminator` code points that `trim` removes.
#[must_use]
pub(crate) fn is_js_whitespace(character: char) -> bool {
    matches!(
        u32::from(character),
        0x9..=0xD | 0x20 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028..=0x2029 | 0x202F | 0x205F
            | 0x3000
            | 0xFEFF
    )
}

/// A JS number inside a structured value. JSON has no NaN, Infinity or -0: those cross as
/// `{"$num": "NaN"}` and friends, which `index.cjs` turns back into numbers.
#[must_use]
pub fn number(value: f64) -> serde_json::Value {
    if value.is_nan() {
        serde_json::json!({ "$num": "NaN" })
    } else if value.is_infinite() {
        serde_json::json!({ "$num": if value > 0.0 { "Infinity" } else { "-Infinity" } })
    } else if value == 0.0 && value.is_sign_negative() {
        serde_json::json!({ "$num": "-0" })
    } else if value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "whole doubles below 2^53 cast exactly"
        )]
        let integral = value as i64;
        serde_json::Value::from(integral)
    } else {
        serde_json::Value::from(value)
    }
}

/// JS `Array.prototype.sort(compare)`, as V8 runs it.
///
/// With a consistent comparator any stable sort agrees with JS. With one that returns NaN or
/// contradicts itself, the order depends on the algorithm: under 64 elements this reproduces
/// V8's `TimSort` exactly (one run, then binary insertion); longer arrays use Rust's stable sort.
pub fn sort<T>(items: &mut [T], mut compare: impl FnMut(&T, &T) -> f64) {
    let count = items.len();
    if count < 2 {
        return;
    }
    if count >= 64 {
        items.sort_by(|left, right| {
            compare(left, right)
                .partial_cmp(&0.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        return;
    }
    let mut run = 2;
    let descending = compare(&items[1], &items[0]) < 0.0;
    while run < count {
        let order = compare(&items[run], &items[run - 1]);
        if (descending && order >= 0.0) || (!descending && order < 0.0) {
            break;
        }
        run += 1;
    }
    if descending {
        items[..run].reverse();
    }
    for start in run..count {
        let (mut left, mut right) = (0, start);
        while left < right {
            let mid = left + ((right - left) >> 1);
            if compare(&items[start], &items[mid]) < 0.0 {
                right = mid;
            } else {
                left = mid + 1;
            }
        }
        items[left..=start].rotate_right(1);
    }
}

/// A number received from JS inside a structured value, plain or marked.
#[must_use]
pub fn as_number(value: &serde_json::Value) -> Option<f64> {
    match value {
        serde_json::Value::Number(numeric) => numeric.as_f64(),
        serde_json::Value::Object(object) if object.len() == 1 => {
            match object.get("$num")?.as_str()? {
                "NaN" => Some(f64::NAN),
                "Infinity" => Some(f64::INFINITY),
                "-Infinity" => Some(f64::NEG_INFINITY),
                "-0" => Some(-0.0),
                _ => None,
            }
        }
        _ => None,
    }
}

/// JS `Number.prototype.toString()` (what `${n}` and `String(n)` print): `1e+21`, `5e-324`,
/// `0` for `-0`, `NaN`, `Infinity`, and the shortest digits that read back as the same number
/// (the closest of them on a tie, as V8 picks). The digits come from `serde_json`'s printer,
/// several times faster than `format!`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "JS Number.toString casts stay inside the i64 and usize bounds their guards prove"
)]
#[must_use]
pub fn number_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if value == 0.0 {
        return "0".into();
    }
    if value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        let integral = value as i64;
        return integral.to_string();
    }
    let printed = serde_json::to_string(&value).unwrap_or_default();
    let (sign, body) = match printed.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", printed.as_str()),
    };
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(index) => (
            &body[..index],
            body[index + 1..].parse::<i64>().unwrap_or(0),
        ),
        None => (body, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all = format!("{int}{frac}");
    let lead = all.len() - all.trim_start_matches('0').len();
    let digits = all[lead..].trim_end_matches('0');
    let digit_count = digits.len() as i64;
    let point_position = int.len() as i64 - lead as i64 + exponent;
    let mut out = String::with_capacity(digits.len() + 8);
    out.push_str(sign);
    if digit_count <= point_position && point_position <= 21 {
        out.push_str(digits);
        let padding = (point_position - digit_count) as usize;
        out.extend(std::iter::repeat_n('0', padding));
    } else if 0 < point_position && point_position <= 21 {
        let cut = point_position as usize;
        out.push_str(&digits[..cut]);
        out.push('.');
        out.push_str(&digits[cut..]);
    } else if -6 < point_position && point_position <= 0 {
        out.push_str("0.");
        let padding = (-point_position) as usize;
        out.extend(std::iter::repeat_n('0', padding));
        out.push_str(digits);
    } else {
        let scientific = point_position - 1;
        out.push_str(&digits[..1]);
        if digit_count > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if scientific < 0 { '-' } else { '+' });
        out.push_str(&scientific.abs().to_string());
    }
    out
}

/// JS `Math.round`: the nearest integer, halves toward positive infinity (`-2.5` gives `-2`,
/// where Rust's `round` gives `-3`), and `-0` for negatives that round to zero.
#[must_use]
pub fn math_round(value: f64) -> f64 {
    #[expect(
        clippy::float_cmp,
        reason = "JS Math.round tests whole-ness by exact comparison"
    )]
    let is_whole = value == value.trunc();
    if !value.is_finite() || is_whole {
        return value;
    }
    let floor = value.floor();
    let rounded = if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    };
    if rounded == 0.0 && value < 0.0 {
        -0.0
    } else {
        rounded
    }
}

#[cfg(test)]
mod js_number_tests {
    use super::*;

    #[test]
    fn prints_numbers_as_js_does() {
        for (value, expected) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-7.5, "-7.5"),
            (0.1, "0.1"),
            (0.300_000_000_000_000_04, "0.30000000000000004"),
            (1e21, "1e+21"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (0.000_001, "0.000001"),
            (5e-324, "5e-324"),
            (1.797_693_134_862_315_7e308, "1.7976931348623157e+308"),
            (2.5e-7, "2.5e-7"),
            (9_007_199_254_740_993.0, "9007199254740992"),
            (-123_456_789.0, "-123456789"),
            (1e300, "1e+300"),
            (153_596_401_214_599.62, "153596401214599.62"),
            (-25.728_225_708_007_812, "-25.728225708007812"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            assert_eq!(number_to_string(value), expected, "{value:?}");
        }
    }

    #[test]
    fn rounds_as_math_round() {
        for (value, expected) in [
            (2.5, 3.0),
            (-2.5, -2.0),
            (-2.6, -3.0),
            (0.499_999_999_999_999_94, 0.0),
            (1.5, 2.0),
            (-0.4, -0.0),
            (4_503_599_627_370_495.5, 4_503_599_627_370_496.0),
            (-7.0, -7.0),
        ] {
            let rounded = math_round(value);
            assert_eq!(
                rounded.to_bits(),
                f64::to_bits(expected),
                "{value}: {rounded}"
            );
        }
    }
}
