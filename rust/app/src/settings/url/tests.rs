use super::{endpoint_url_value, url_can_parse};

fn can(text: &str) -> bool {
    url_can_parse(text)
}

#[test]
fn accepts_probed_valid_urls() {
    let accepted: &[&str] = &[
        "http:x",
        "https://user:pass@host:9999/p?q#f",
        "https://[::1]",
        " https://x ",
        "file://",
        "file:///tmp",
        "mailto:",
        "mailto:a@b",
        "mailto:x:abc",
        "data:text/html,x",
        "javascript:alert(1)",
        "HTTP://X",
        "http:example.com",
        "https:/path",
        "http://a_b",
        "http://a~b",
        "http://a:b@c",
        "http://a b@c",
        "http://exämple.com",
        "http://0x7f.1",
        "http://.a",
        "http://a.",
        "http://a..b",
        "http:///x",
        "http:////x",
        "http://foo://bar",
        "https://x.example/pa th",
        "tel:123",
        "blob:null/xyz",
        "view-source:https://x",
        "http://[1::2]:8080",
        "http://1.2",
        "http://999",
        "http://1",
        "http://255.255.255.255",
        "http://0.0.0.0",
        "http://1.2.3.04",
        "http://0x1f",
        "http://1.2.3.%34",
        "http://1.%32.3.4",
        "http://a%41b",
        "https://x.example.",
        "https://x.example..",
        "http://a:0",
        "http://a:00080",
        "http://a:65535",
        "https://[::1]:",
        "http://[1:2:3:4:5:6:7:8]",
        "http://[00:0:0:0:0:0:0:0]",
        "http://[::]",
        "http://[1::]",
        "http://[fe80::]",
        "http://[1:2:3:4:5:6:7::]",
        "http://[1::2:3:4:5:6:7]",
        "http://[::1:2:3:4:5:6:7]",
        "http://[::ffff:0:0]",
        "http://[0:0:0:0:0:0:1.2.3.4]",
        "http://[1:2:3:4:5:6:1.2.3.4]",
        "http://[::0.0.0.0]",
        "http://[::1.2.3.4]",
        "http://[1::1.2.3.4]",
        "http://[1:2::1.2.3.4]",
        "http://[1:2:3:4:5::1.2.3.4]",
        "http://[1::ffff:1.2.3.4]",
        "http://[::ffff:255.255.255.255]",
        "http://[::ffff:0.0.0.0]",
        "http://[::ffff:1.2.3.4]",
        "http://[1:2:3:4:5:6:1.2.3.4]:80",
        "foo://",
    ];
    for text in accepted {
        assert!(can(text), "expected accept: {text}");
    }
}

#[test]
fn rejects_probed_invalid_urls() {
    let rejected: &[&str] = &[
        "https://exa mple",
        "https://[bad",
        "http://a%20b",
        "ftp://",
        "not a url",
        "",
        "   ",
        "https://:8080/",
        "//x",
        "x",
        "http://a|b",
        "http://a^b",
        "http://a>b",
        "http://a<b",
        "http://a[b",
        "http://a]b",
        "http://a b",
        "http://999.999.999.999",
        "http://999.999.999.999.999",
        "http://1.2.3.4.5",
        "http://256.1.1.1",
        "https://x.example:0x",
        "https://x.example:abc",
        "http://a:70000",
        "http://x:99999999999999999999",
        "foo://x:70000",
        "file://a%20b",
        "file://a%zzb",
        "http://a%zzb",
        "http://%.",
        "http://999.%31",
        "http://%.%31",
        "http://[::1]x",
        "http://[1.2.3.4]",
        "http://[1.2.3]",
        "http://[:0.0.0.0]",
        "http://[:1.2.3.4]",
        "http://[::1.2.3]",
        "http://[::1.2.3.4.]",
        "http://[::1.2.3..4]",
        "http://[::ffff:1.2.3.4.5]",
        "http://[::ffff:300.1.1.1]",
        "http://[::ffff:01.2.3.4]",
        "http://[::ffff:0x1.2.3.4]",
        "http://[fe80::1%25eth0]",
        "http://[::1%]",
        "http://[12345::]",
        "http://[00000::]",
        "http://[0x1::2]",
        "http://[g::1]",
        "http://[1::2::3]",
        "http://[:::]",
        "http://[:]",
        "http://[]",
        "http://[1:]",
        "http://[1:2:]",
        "http://[1::2:]",
        "http://[1:2:3:4:5:6:7:]",
        "http://[1:2:3:4:5:6:7:8:9]",
        "http://[::1:2:3:4:5:6:7:8]",
        "http://[1::2:3:4:5:6:7:8]",
        "http://[1:2:3:4:5:6:7:1.2.3.4]",
        "http://[1:2:3:4:5:6::1.2.3.4]",
        "http://[::1:2:3:4:5:6:1.2.3.4]",
        "http://[0:0:0:0:0:1.2.3.4]",
        "http://[::1]:65536",
        "http://[::1]:99999999999999",
    ];
    for text in rejected {
        assert!(!can(text), "expected reject: {text}");
    }
}

#[test]
fn endpoint_value_is_trimmed_and_tab_stripped_like_zod_url() {
    assert_eq!(
        endpoint_url_value(" https://x.example\n"),
        Some("https://x.example".to_owned())
    );
    assert_eq!(
        endpoint_url_value("https://x.example"),
        Some("https://x.example".to_owned())
    );
    assert_eq!(endpoint_url_value("not a url"), None);
}
