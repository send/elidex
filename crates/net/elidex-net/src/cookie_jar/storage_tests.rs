use super::*;

#[test]
fn storage_limits_max_age_and_expires() {
    let before = SystemTime::now();
    let limit = Duration::from_hours(400 * 24);
    for header in [
        "k=v; Max-Age=9223372036854775807",
        "k=v; Max-Age=34560001",
        "k=v; Expires=Fri, 31 Dec 9999 23:59:59 GMT",
    ] {
        let expiry = parse_set_cookie(header, "example.com", "/")
            .unwrap()
            .expires
            .unwrap();
        assert!((before + limit..=SystemTime::now() + limit).contains(&expiry));
    }
}

#[test]
fn storage_requires_domain_match() {
    assert!(parse_set_cookie("k=v; Domain=b.example.com", "a.example.com", "/").is_none());
    assert!(parse_set_cookie("k=v; Domain=.EXAMPLE.com", "a.example.com", "/").is_some());
    assert!(!domain_matches("127.0.0.1", "0.0.1"));
    assert!(domain_matches("127.0.0.1", "127.0.0.1"));
}
