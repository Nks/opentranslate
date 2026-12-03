use super::{EndpointUrlError, endpoint_url_value};

fn accepts(text: &str) -> bool {
    endpoint_url_value(text).is_ok()
}

#[test]
fn accepts_http_and_https_endpoints() {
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
        "http://255.255.255.255",
        "http://0.0.0.0",
        "https://x.example:8443/api?timeout=5#frag",
        "https://user:pass@host.example:9999/p",
        "http://exämple.com",
        "https://x.example/pa th",
    ];
    for text in accepted {
        assert!(accepts(text), "expected accept: {text}");
    }
}

#[test]
fn accepts_uppercase_schemes_and_short_form_special_urls() {
    let accepted: &[&str] = &[
        "http:x",
        "http:example.com",
        "https:/path",
        "HTTP://X",
        "HTTPS://x.example",
    ];
    for text in accepted {
        assert!(accepts(text), "expected accept: {text}");
    }
}

#[test]
fn rejects_other_schemes() {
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
fn rejects_empty_and_text_that_does_not_parse() {
    let rejected: &[&str] = &[
        "",
        "   ",
        "not a url",
        "x",
        "//x",
        "https://exa mple",
        "http://a b",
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
fn rejects_urls_without_a_host() {
    let rejected: &[&str] = &["http://", "https://", "https://:8080/", "ftp://"];
    for text in rejected {
        assert_eq!(
            endpoint_url_value(text),
            Err(EndpointUrlError::Unparsable),
            "expected missing-host rejection: {text}"
        );
    }
}

#[test]
fn endpoint_value_is_trimmed_and_tab_stripped() {
    assert_eq!(
        endpoint_url_value(" https://x.example\n"),
        Ok("https://x.example".to_owned())
    );
    assert_eq!(
        endpoint_url_value("https://x.example\t/path"),
        Ok("https://x.example/path".to_owned())
    );
    assert_eq!(
        endpoint_url_value("ftp://nope.example"),
        Err(EndpointUrlError::NotHttp)
    );
}
