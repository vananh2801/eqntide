use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;

fn sample_release(tag: &str, draft: bool, prerelease: bool) -> serde_json::Value {
    serde_json::json!({
        "tag_name": tag,
        "draft": draft,
        "prerelease": prerelease,
        "html_url": format!("https://github.com/vananh2801/eqntide/releases/tag/{tag}"),
        "assets": [
            {
                "name": "eqntide-0.12.0-windows-x64-setup.exe",
                "browser_download_url": "https://github.com/vananh2801/eqntide/releases/download/v0.12.0/eqntide-0.12.0-windows-x64-setup.exe"
            },
            {
                "name": "eqntide-0.12.0-linux-x64.deb",
                "browser_download_url": "https://github.com/vananh2801/eqntide/releases/download/v0.12.0/eqntide-0.12.0-linux-x64.deb"
            },
            {
                "name": "eqntide-0.12.0-linux-x64.rpm",
                "browser_download_url": "https://github.com/vananh2801/eqntide/releases/download/v0.12.0/eqntide-0.12.0-linux-x64.rpm"
            },
            {
                "name": "eqntide-0.12.0-linux-x64.tar.gz",
                "browser_download_url": "https://github.com/vananh2801/eqntide/releases/download/v0.12.0/eqntide-0.12.0-linux-x64.tar.gz"
            },
            {
                "name": "SHA256SUMS.txt",
                "browser_download_url": "https://github.com/vananh2801/eqntide/releases/download/v0.12.0/SHA256SUMS.txt"
            }
        ]
    })
}

#[test]
fn macos_requires_exact_stable_asset_and_manifest() {
    let mut payload = sample_release("v0.12.0", false, false);
    let eligible = |payload: &serde_json::Value| {
        matches!(evaluate_release_payload(payload, "0.11.0", InstallMode::MacOsPkg, false, false).unwrap(),
            UpdateCheckOutcome::Available(release) if release.can_self_update())
    };
    for (name, expected) in [
        ("eqntide-0.12.0-macos-x64.pkg", false),
        ("eqntide-0.11.0-macos-arm64.pkg", false),
        ("eqntide-0.12.0-macos-arm64.pkg", true),
    ] {
        payload["assets"][0] = serde_json::json!({"name":name, "browser_download_url": format!("https://github.com/vananh2801/eqntide/releases/download/v0.12.0/{name}")});
        assert_eq!(eligible(&payload), expected);
    }
    payload["prerelease"] = true.into();
    assert!(!eligible(&payload));
    payload["prerelease"] = false.into();
    payload["assets"]
        .as_array_mut()
        .unwrap()
        .retain(|item| item["name"] != CHECKSUMS_ASSET_NAME);
    assert!(!eligible(&payload));
}

#[test]
fn newer_stable_release_matches_assets_for_each_install_mode() {
    let payload = sample_release("v0.12.0", false, false);

    let win_mode = InstallMode::WindowsNsis {
        install_dir: PathBuf::from(r"C:\Program Files\EqnTide"),
    };
    let win = evaluate_release_payload(&payload, "0.11.0", win_mode.clone(), true, false).unwrap();
    let UpdateCheckOutcome::Available(win_rel) = win else {
        panic!("expected available release");
    };
    assert!(win_rel.can_self_update());
    assert_eq!(
        win_rel.asset.as_ref().unwrap().name,
        "eqntide-0.12.0-windows-x64-setup.exe"
    );
    assert_eq!(win_rel.download_url, win_rel.asset.as_ref().unwrap().url);

    let deb_mode = InstallMode::LinuxDeb {
        exe_path: PathBuf::from("/usr/bin/eqntide-desktop"),
    };
    let UpdateCheckOutcome::Available(deb_rel) =
        evaluate_release_payload(&payload, "0.11.0", deb_mode, false, false).unwrap()
    else {
        panic!("expected deb release");
    };
    assert!(deb_rel.can_self_update());
    assert_eq!(
        deb_rel.asset.as_ref().unwrap().name,
        "eqntide-0.12.0-linux-x64.deb"
    );
    assert_eq!(deb_rel.download_url, deb_rel.release_url);

    let manual = evaluate_release_payload(
        &payload,
        "0.11.0",
        InstallMode::ManualFallback,
        false,
        false,
    )
    .unwrap();
    let UpdateCheckOutcome::Available(manual_rel) = manual else {
        panic!("expected manual fallback release");
    };
    assert!(!manual_rel.can_self_update());
    assert_eq!(manual_rel.download_url, manual_rel.release_url);
}

#[test]
fn release_without_checksums_cannot_self_update_and_falls_back_to_browser() {
    let payload = serde_json::json!({
        "tag_name": "v0.12.0",
        "draft": false,
        "prerelease": false,
        "html_url": "https://github.com/vananh2801/eqntide/releases/tag/v0.12.0",
        "assets": [{
            "name": "eqntide-0.12.0-windows-x64-setup.exe",
            "browser_download_url": "https://github.com/vananh2801/eqntide/releases/download/v0.12.0/eqntide-0.12.0-windows-x64-setup.exe"
        }]
    });
    let win_mode = InstallMode::WindowsNsis {
        install_dir: PathBuf::from(r"C:\Program Files\EqnTide"),
    };
    let UpdateCheckOutcome::Available(rel) =
        evaluate_release_payload(&payload, "0.11.0", win_mode, true, false).unwrap()
    else {
        panic!("expected available release");
    };
    assert!(!rel.can_self_update());
    assert!(rel.checksums_url.is_none());
}

#[test]
fn equal_and_older_releases_report_up_to_date() {
    let equal = sample_release("v0.12.0", false, false);
    assert_eq!(
        evaluate_release_payload(&equal, "0.12.0", InstallMode::ManualFallback, true, false)
            .unwrap(),
        UpdateCheckOutcome::UpToDate
    );

    let older = sample_release("v0.10.9", false, false);
    assert_eq!(
        evaluate_release_payload(&older, "0.11.0", InstallMode::ManualFallback, false, false)
            .unwrap(),
        UpdateCheckOutcome::UpToDate
    );

    let newer_major = sample_release("v1.0.0", false, false);
    assert!(matches!(
        evaluate_release_payload(
            &newer_major,
            "0.11.0",
            InstallMode::ManualFallback,
            false,
            false
        )
        .unwrap(),
        UpdateCheckOutcome::Available(_)
    ));
}

#[test]
fn running_prerelease_sees_matching_stable_as_available_and_older_stable_as_up_to_date() {
    let matching_stable = sample_release("v0.12.0", false, false);
    let win_mode = InstallMode::WindowsNsis {
        install_dir: PathBuf::from(r"C:\Program Files\EqnTide"),
    };
    let UpdateCheckOutcome::Available(rel) =
        evaluate_release_payload(&matching_stable, "0.12.0-beta.1", win_mode, true, false).unwrap()
    else {
        panic!("expected available");
    };
    assert_eq!(rel.version, "0.12.0");

    let older_stable = sample_release("v0.11.0", false, false);
    assert_eq!(
        evaluate_release_payload(
            &older_stable,
            "0.12.0-beta.1",
            InstallMode::ManualFallback,
            false,
            false
        )
        .unwrap(),
        UpdateCheckOutcome::UpToDate
    );

    let remote_prerelease = sample_release("v0.12.0-rc.1", false, false);
    assert_eq!(
        evaluate_release_payload(
            &remote_prerelease,
            "0.12.0-beta.1",
            InstallMode::ManualFallback,
            true,
            false
        )
        .unwrap(),
        UpdateCheckOutcome::UpToDate
    );
}

#[test]
fn draft_prerelease_and_malformed_tags_are_never_offered() {
    for (draft, pre, tag) in [
        (true, false, "v0.12.0"),
        (false, true, "v0.12.0"),
        (false, false, "v0.12.0-rc.1"),
    ] {
        let payload = sample_release(tag, draft, pre);
        assert_eq!(
            evaluate_release_payload(&payload, "0.11.0", InstallMode::ManualFallback, true, false)
                .unwrap(),
            UpdateCheckOutcome::UpToDate
        );
    }

    let bad_tag = sample_release("release-next", false, false);
    assert!(
        evaluate_release_payload(&bad_tag, "0.11.0", InstallMode::ManualFallback, true, false)
            .is_err()
    );
}

#[test]
fn untrusted_urls_are_rejected_or_ignored() {
    let bad_asset = serde_json::json!({
        "tag_name": "v0.12.0",
        "draft": false,
        "prerelease": false,
        "html_url": "https://github.com/vananh2801/eqntide/releases/tag/v0.12.0",
        "assets": [{
            "name": "eqntide-0.12.0-windows-x64-setup.exe",
            "browser_download_url": "https://evil.example.com/eqntide-0.12.0-windows-x64-setup.exe"
        }]
    });
    let UpdateCheckOutcome::Available(rel) = evaluate_release_payload(
        &bad_asset,
        "0.11.0",
        InstallMode::ManualFallback,
        true,
        false,
    )
    .unwrap() else {
        panic!("expected available");
    };
    assert_eq!(rel.download_url, rel.release_url);
    assert!(rel.asset.is_none());

    let bad_html = serde_json::json!({
        "tag_name": "v0.12.0",
        "draft": false,
        "prerelease": false,
        "html_url": "javascript:alert(1)",
        "assets": []
    });
    assert!(evaluate_release_payload(
        &bad_html,
        "0.11.0",
        InstallMode::ManualFallback,
        false,
        false
    )
    .is_err());
}

#[test]
fn check_latest_release_handles_mock_http_success_and_errors() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let body = sample_release("v0.12.0", false, false).to_string();

    let server = std::thread::spawn(move || {
        for (status_line, resp_body) in [
            ("200 OK", body.as_str()),
            ("403 Forbidden", "{}"),
            ("404 Not Found", "{}"),
        ] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0_u8; 1024];
            let _ = stream.read(&mut buf);
            let reply = format!(
                "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                resp_body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
        }
    });

    let url = format!("http://{addr}/releases/latest");
    let ok = check_latest_release(
        &url,
        "0.12.0-beta.1",
        InstallMode::ManualFallback,
        true,
        false,
    )
    .unwrap();
    assert!(matches!(ok, UpdateCheckOutcome::Available(_)));

    let rate_err =
        check_latest_release(&url, "0.11.0", InstallMode::ManualFallback, true, false).unwrap_err();
    assert!(rate_err.to_string().contains("rate limit"));

    let missing_err =
        check_latest_release(&url, "0.11.0", InstallMode::ManualFallback, true, false).unwrap_err();
    assert!(missing_err
        .to_string()
        .contains("No published stable release"));

    server.join().unwrap();
}

#[test]
fn github_issue_url_is_trusted_percent_encoded_and_bounded() {
    let url = build_github_issue_url("1.5.0-beta.1", "windows", "x86_64");
    assert!(url.starts_with("https://github.com/vananh2801/eqntide/issues/new?title="));
    assert!(is_trusted_release_url(&url));
    assert!(url.len() < MAX_GITHUB_ISSUE_URL_LEN);
    assert!(!url.chars().any(char::is_whitespace));
    assert!(url.contains("1.5.0-beta.1"));
    assert!(url.contains("Error%20Reports"));
}

#[test]
fn prerelease_candidates_follow_full_semver_precedence() {
    for (current, candidate, enabled, expected) in [
        ("1.13.2", "1.14.0-beta.1", true, true),
        ("1.14.0-beta.2", "1.14.0-beta.10", true, true),
        ("1.14.0-beta.10", "1.14.0-rc.1", true, true),
        ("1.14.0-beta.10", "1.14.0", false, true),
        ("1.14.0", "1.14.0-beta.1", true, false),
        ("1.14.0-beta.10", "1.14.0-beta.2", true, false),
        ("1.14.0-beta.2", "1.14.0-beta.2", true, false),
        ("1.13.2", "1.14.0-beta.1", false, false),
    ] {
        let payload = sample_release(&format!("v{candidate}"), false, candidate.contains('-'));
        let outcome = evaluate_release_payload(
            &payload,
            current,
            InstallMode::ManualFallback,
            false,
            enabled,
        )
        .unwrap();
        assert_eq!(
            matches!(outcome, UpdateCheckOutcome::Available(_)),
            expected,
            "{current} -> {candidate}, enabled={enabled}"
        );
        if let UpdateCheckOutcome::Available(release) = outcome {
            assert_eq!(release.version, candidate);
        }
    }
}

#[test]
fn prerelease_mac_package_identity_and_fallback_remain_exact() {
    let version = "1.14.0-beta.10";
    let name = format!("eqntide-{version}-macos-arm64.pkg");
    let url = format!("https://github.com/vananh2801/eqntide/releases/download/v{version}/{name}");
    let mut payload = sample_release(&format!("v{version}"), false, true);
    payload["assets"] = serde_json::json!([
        {"name":"eqntide-1.14.0-macos-arm64.pkg", "browser_download_url":url},
        {"name":name, "browser_download_url":url},
        {"name":"SHA256SUMS.txt", "browser_download_url":format!("https://github.com/vananh2801/eqntide/releases/download/v{version}/SHA256SUMS.txt")}
    ]);
    let evaluate = |payload: &serde_json::Value| {
        let UpdateCheckOutcome::Available(release) =
            evaluate_release_payload(payload, "1.13.2", InstallMode::MacOsPkg, false, true)
                .unwrap()
        else {
            panic!("expected update")
        };
        release
    };
    let release = evaluate(&payload);
    assert_eq!(release.version, version);
    assert_eq!(release.asset.unwrap().name, name);
    assert!(evaluate(&payload).can_self_update());
    payload["assets"][1]["browser_download_url"] = "https://evil.example/update.pkg".into();
    assert!(!evaluate(&payload).can_self_update());
    payload["assets"] = serde_json::json!([]);
    assert!(!evaluate(&payload).can_self_update());
    payload["html_url"] = "https://evil.example/release".into();
    assert!(
        evaluate_release_payload(&payload, "1.13.2", InstallMode::MacOsPkg, false, true).is_err()
    );
}
