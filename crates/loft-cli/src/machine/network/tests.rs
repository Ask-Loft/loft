use super::{allowed, origin, origin_and_path, origin_path_and_query, same_origin};

#[test]
fn https_is_allowed_anywhere_and_http_only_on_the_loopback_interface() {
    for url in [
        "https://askloft.ai/api/telemetry",
        "https://api.github.com",
        "http://127.0.0.1:9/api/telemetry",
        "http://127.0.0.2:8080",
        "http://localhost:3000/x",
        "http://[::1]:8080/",
    ] {
        assert!(allowed(url).is_some(), "{url}");
    }
    for url in [
        "http://askloft.ai/api/telemetry",
        "http://10.0.0.5:8080",
        "http://localhost.example.com/",
        "http://[2001:db8::1]:80/",
        "ftp://127.0.0.1/",
        "127.0.0.1:9",
        "http://127.0.0.1:9@askloft.ai/api/telemetry",
        "http://localhost@10.0.0.5/",
    ] {
        assert!(allowed(url).is_none(), "{url}");
    }
}

#[test]
fn addresses_with_one_scheme_host_and_effective_port_lie_on_one_origin() {
    let address = "https://remote.example/documents/one";
    for other in [
        "https://remote.example/.well-known/oauth-protected-resource/documents",
        "https://REMOTE.Example/x",
        "HTTPS://remote.example/x",
        "https://remote.example:443/x",
        "https://someone@remote.example/x?y=z",
    ] {
        assert!(same_origin(address, other), "{other}");
        assert!(same_origin(other, address), "{other}");
    }
    assert!(same_origin("http://127.0.0.1/a", "http://127.0.0.1:80/b"));
    assert!(same_origin("http://[::1]:8080/a", "http://[::1]:8080/b"));
}

#[test]
fn an_address_of_another_scheme_host_or_port_lies_on_another_origin() {
    let address = "https://remote.example/documents/one";
    for other in [
        "http://remote.example/x",
        "https://elsewhere.example/x",
        "https://notes.remote.example/x",
        "https://remote.example@elsewhere.example/x",
        "https://remote.example:8443/x",
        "https://remote.example./x",
        // An address that is not an absolute `https` or `http` one lies on no origin.
        "/.well-known/oauth-protected-resource/documents",
        "ftp://remote.example/x",
        "not an address",
    ] {
        assert!(!same_origin(address, other), "{other}");
        assert!(!same_origin(other, address), "{other}");
    }
    for (one, other) in [
        ("http://127.0.0.1:8080/a", "http://127.0.0.1:8081/b"),
        ("http://127.0.0.1:8080/a", "http://localhost:8080/b"),
        // Two spellings of one IPv6 address are two hosts, as RFC 6454 compares them.
        ("http://[::1]:8080/a", "http://[0:0:0:0:0:0:0:1]:8080/b"),
    ] {
        assert!(!same_origin(one, other), "{one} {other}");
    }
    assert!(!same_origin("not an address", "not an address"));
}

#[test]
fn an_address_is_read_as_its_origin_written_whole_and_its_path() {
    for (url, written, path) in [
        (
            "HTTPS://Remote.Example:443/Documents/one?a=b#c",
            "https://remote.example",
            "/Documents/one",
        ),
        (
            "https://someone@remote.example:8443",
            "https://remote.example:8443",
            "/",
        ),
        ("http://[::1]:80/a/", "http://[::1]", "/a/"),
        // An address of another scheme is read too, so that a caller can name its origin.
        ("ftp://Files.Example/a", "ftp://files.example", "/a"),
    ] {
        let (origin, read) = origin_and_path(url).unwrap_or_else(|| panic!("{url}"));
        assert_eq!(
            (origin.to_string().as_str(), read.as_str()),
            (written, path)
        );
    }
    for url in [
        "remote.example/a",
        "/documents",
        "https://",
        "not an address",
        "https://exa mple.org",
        // A scheme begins with a letter (RFC 3986, section 3.1), and a host is not empty.
        "://remote.example/a",
        "1https://remote.example/a",
        "https://:443/a",
    ] {
        assert!(origin_and_path(url).is_none(), "{url}");
    }
    // Only an `https` or `http` address lies on an origin that is compared.
    assert!(origin("ftp://files.example/a").is_none());
}

#[test]
fn an_address_is_read_as_its_origin_its_path_and_its_query() {
    for (url, written, path, query) in [
        (
            "HTTPS://Remote.Example:443/mail/inbox?view=all#top",
            "https://remote.example",
            "/mail/inbox",
            "?view=all",
        ),
        (
            "https://remote.example/notes/",
            "https://remote.example",
            "/notes/",
            "",
        ),
        (
            "http://127.0.0.1:4000?view=all",
            "http://127.0.0.1:4000",
            "/",
            "?view=all",
        ),
    ] {
        let (origin, read, asked) = origin_path_and_query(url).unwrap_or_else(|| panic!("{url}"));
        assert_eq!(
            (origin.to_string().as_str(), read.as_str(), asked.as_str()),
            (written, path, query),
            "{url}"
        );
    }
    for url in [
        "/notes?view=all",
        "not an address",
        "://remote.example/a?b=c",
    ] {
        assert!(origin_path_and_query(url).is_none(), "{url}");
    }
}

#[test]
fn an_address_with_user_information_lies_on_the_origin_of_its_host_and_port() {
    // The user information names one loopback port, and the host and port another.
    let resource = "http://127.0.0.1:4000@127.0.0.1:5000/documents";
    assert!(origin(resource).is_some(), "{resource}");
    assert_eq!(origin(resource), origin("http://127.0.0.1:5000/"));
    assert_ne!(origin(resource), origin("http://127.0.0.1:4000/"));
    assert!(!same_origin(resource, "http://127.0.0.1:4000/documents/a"));
    assert!(same_origin(resource, "http://127.0.0.1:5000/documents/a"));
}
