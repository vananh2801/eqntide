use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;

fn serve_pages(
    listener: TcpListener,
    pages: Vec<(u16, String, String)>,
) -> std::thread::JoinHandle<Vec<String>> {
    std::thread::spawn(move || {
        let mut requests = Vec::new();
        for (status, headers, body) in pages {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut buffer = [0_u8; 4096];
            let count = stream.read(&mut buffer).unwrap();
            requests.push(String::from_utf8_lossy(&buffer[..count]).into_owned());
            write!(stream, "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n{headers}\r\n{body}", body.len()).unwrap();
        }
        requests
    })
}

fn release(tag: &str) -> serde_json::Value {
    serde_json::json!({
        "tag_name": tag,
        "prerelease": tag.contains('-'),
        "draft": false,
        "html_url": format!("https://github.com/vananh2801/eqntide/releases/tag/{tag}"),
        "assets": []
    })
}

fn check(url: &str) -> Result<UpdateCheckOutcome, String> {
    check_latest_release(url, "1.13.2", InstallMode::ManualFallback, false, true)
        .map_err(|err| err.to_string())
}

#[test]
fn paginated_listing_selects_highest_semver_and_preserves_request_policy() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/releases", listener.local_addr().unwrap());
    let mut draft = release("v99.0.0");
    draft["draft"] = true.into();
    let first = serde_json::json!([release("v1.14.0-beta.2"), draft, {"tag_name":"invalid"}, release("v1.13.3")]);
    let last = serde_json::json!([
        release("v1.14.0-beta.10"),
        release("v1.14.0-rc.1"),
        release("v1.13.2")
    ]);
    let server = serve_pages(
        listener,
        vec![
            (
                200,
                format!("Link: <{base}?page=2>; rel=\"next\", <{base}?page=2>; rel=\"last\"\r\n"),
                first.to_string(),
            ),
            (200, String::new(), last.to_string()),
        ],
    );
    let UpdateCheckOutcome::Available(selected) = check(&base).unwrap() else {
        panic!("expected available")
    };
    assert_eq!(selected.version, "1.14.0-rc.1");
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("GET /releases "));
    assert!(requests[1].starts_with("GET /releases?page=2 "));
    assert!(requests.iter().all(|request| request
        .to_ascii_lowercase()
        .contains("user-agent: eqntide-desktop/1.13.2")));
}

#[test]
fn listing_empty_older_equal_and_invalid_entries_are_up_to_date() {
    for body in [
        "[]".to_owned(),
        serde_json::json!([release("v1.13.2"), release("v1.13.1"), {"tag_name":"broken"}])
            .to_string(),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/releases", listener.local_addr().unwrap());
        let server = serve_pages(listener, vec![(200, String::new(), body)]);
        assert_eq!(check(&url).unwrap(), UpdateCheckOutcome::UpToDate);
        server.join().unwrap();
    }
}

#[test]
fn listing_transport_and_json_errors_remain_retryable_errors() {
    for (status, body, expected) in [
        (403, "{}", "rate limit"),
        (429, "{}", "rate limit"),
        (500, "{}", "HTTP 500"),
        (200, "broken", "Invalid GitHub release response"),
        (200, "{}", "expected a release list"),
        (302, "{}", "HTTP 302"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/releases", listener.local_addr().unwrap());
        let headers = "Location: https://evil.example/releases\r\n".to_owned();
        let server = serve_pages(listener, vec![(status, headers, body.into())]);
        assert!(check(&url).unwrap_err().contains(expected));
        server.join().unwrap();
    }
}

#[test]
fn later_page_failure_never_returns_a_partial_result() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/releases", listener.local_addr().unwrap());
    let server = serve_pages(
        listener,
        vec![
            (
                200,
                format!("Link: <{url}?page=2>; rel=\"next\"\r\n"),
                serde_json::json!([release("v1.14.0")]).to_string(),
            ),
            (429, String::new(), "{}".into()),
        ],
    );
    assert!(check(&url).unwrap_err().contains("rate limit"));
    assert_eq!(server.join().unwrap().len(), 2);
}

#[test]
fn pagination_rejects_foreign_destinations_and_repeated_pages() {
    for destination in [
        "https://evil.example/releases",
        "http://127.0.0.1:1/releases",
        "https://api.github.com/repos/another/project/releases",
        "SELF",
        "OTHER_PATH",
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/releases", listener.local_addr().unwrap());
        let target = match destination {
            "SELF" => url.clone(),
            "OTHER_PATH" => format!("{url}/latest"),
            _ => destination.to_owned(),
        };
        let server = serve_pages(
            listener,
            vec![(
                200,
                format!("Link: <{target}>; rel=\"next\"\r\n"),
                "[]".into(),
            )],
        );
        let error = check(&url).unwrap_err();
        assert!(
            error.contains("validation") || error.contains("repeated"),
            "{error}"
        );
        assert_eq!(server.join().unwrap().len(), 1);
    }
    for target in [
        "http://api.github.com/repos/vananh2801/eqntide/releases?page=2",
        "https://api.github.com.evil.example/repos/vananh2801/eqntide/releases?page=2",
        "https://api.github.com/repos/vananh2801/eqntide/releases/../other?page=2",
    ] {
        let mut headers = ureq::http::HeaderMap::new();
        headers.insert("link", format!("<{target}>; rel=\"next\"").parse().unwrap());
        assert!(parse_next_page(&headers, GITHUB_RELEASES_URL).is_err());
    }
}

#[test]
fn listing_timeout_is_reported_without_waiting_for_another_page() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/releases", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (_stream, _) = listener.accept().unwrap();
        std::thread::sleep(Duration::from_millis(150));
    });
    let result = check_with_timeout(
        &url,
        "1.13.2",
        InstallMode::ManualFallback,
        false,
        true,
        Duration::from_millis(30),
    );
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Could not reach GitHub"));
    server.join().unwrap();
}
