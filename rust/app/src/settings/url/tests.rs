use super::{EndpointUrlError, endpoint_url_value};

#[test]
fn stores_the_url_without_a_slash_only_root_path() {
    assert_eq!(
        endpoint_url_value("https://x.example"),
        Ok("https://x.example".to_owned())
    );
    assert_eq!(
        endpoint_url_value("https://x.example/"),
        Ok("https://x.example".to_owned())
    );
    assert_eq!(
        endpoint_url_value("http://localhost:5000"),
        Ok("http://localhost:5000".to_owned())
    );
    assert_eq!(
        endpoint_url_value("https://x.example/translate"),
        Ok("https://x.example/translate".to_owned())
    );
    assert_eq!(
        endpoint_url_value("https://x.example/translate/"),
        Ok("https://x.example/translate/".to_owned())
    );
}

#[test]
fn stores_surrounding_whitespace_stripped_by_the_url_parser() {
    assert_eq!(
        endpoint_url_value("  https://x.example\n "),
        Ok("https://x.example".to_owned())
    );
    assert_eq!(endpoint_url_value("HTTPS://X"), Ok("https://x".to_owned()));
    assert_eq!(endpoint_url_value("http:x"), Ok("http://x".to_owned()));
    assert_eq!(
        endpoint_url_value("https://x.example\t/path"),
        Ok("https://x.example/path".to_owned())
    );
}

#[test]
fn accepts_http_and_https_urls_with_a_host() {
    let accepted: &[&str] = &[
        "http://x.example",
        "https://x.example",
        "http://localhost",
        "http://localhost:5000",
        "https://localhost:8443/translate",
        "http://127.0.0.1:5000",
        "https://192.168.0.1/v2",
        "http://[::1]",
        "http://[::1]:8080",
        "http://exämple.com",
        "https://x.example/pa th",
    ];
    for text in accepted {
        assert!(endpoint_url_value(text).is_ok(), "expected accept: {text}");
    }
}

#[test]
fn rejects_any_scheme_that_is_not_http_or_https() {
    let rejected: &[&str] = &[
        "ftp://x.example",
        "ws://x.example",
        "wss://x.example",
        "file://x.example",
        "file:///tmp",
        "mailto:a@b",
        "data:text/html,x",
        "javascript:alert(1)",
        "tel:123",
    ];
    for text in rejected {
        assert_eq!(
            endpoint_url_value(text),
            Err(EndpointUrlError::NotHttp),
            "expected scheme rejection: {text}"
        );
    }
}

#[test]
fn rejects_text_that_does_not_parse_or_has_no_host() {
    let rejected: &[&str] = &[
        "",
        "   ",
        "not a url",
        "x",
        "//x",
        "http://",
        "https://",
        "https://:8080/",
        "https://exa mple",
        "http://a|b",
        "https://[bad",
        "http://999.999.999.999",
        "http://a:70000",
        "https://x.example:abc",
    ];
    for text in rejected {
        assert_eq!(
            endpoint_url_value(text),
            Err(EndpointUrlError::Unparsable),
            "expected parse rejection: {text}"
        );
    }
}

#[test]
fn rejects_urls_with_user_info_query_or_fragment() {
    let rejected: &[&str] = &[
        "https://user:pass@host.example:9999/p",
        "https://user@host.example",
        "https://:pass@host.example",
        "https://x.example/api?timeout=5",
        "https://x.example/api#frag",
        "https://x.example?",
        "https://x.example#frag",
        "https://x.example/?q=1#f",
    ];
    for text in rejected {
        assert_eq!(
            endpoint_url_value(text),
            Err(EndpointUrlError::ForbiddenPart),
            "expected part rejection: {text}"
        );
    }
}
