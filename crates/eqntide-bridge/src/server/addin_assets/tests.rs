use std::io::Read;

use super::{addin_base_candidates, serve_addin_file};

#[test]
fn installed_assets_override_repository_assets_for_both_hosts() {
    let installed = tempfile::tempdir().unwrap();
    for (folder, source_folder) in [
        ("wps-addin", "addins/wps-docs"),
        ("wps-slides-addin", "addins/wps-slides"),
    ] {
        let host_dir = installed.path().join(folder);
        std::fs::create_dir(&host_dir).unwrap();
        let installed_content = format!("installed {folder} ribbon");
        std::fs::write(host_dir.join("ribbon.xml"), &installed_content).unwrap();
        let candidates = addin_base_candidates(folder, source_folder, Some(installed.path()));
        assert!(candidates.iter().all(|candidate| candidate.is_absolute()));
        let response = serve_addin_file(&candidates, "ribbon.xml", None).unwrap();
        let mut content = String::new();
        response.into_reader().read_to_string(&mut content).unwrap();
        assert_eq!(content, installed_content);

        std::fs::remove_file(host_dir.join("ribbon.xml")).unwrap();
        let fallback = serve_addin_file(&candidates, "ribbon.xml", None).unwrap();
        content.clear();
        fallback.into_reader().read_to_string(&mut content).unwrap();
        assert!(content.contains("TabEqnTide"));
    }
}

#[test]
fn nested_shipped_scripts_are_served_without_escaping_the_host_root() {
    for (folder, source_folder) in [
        ("wps-addin", "addins/wps-docs"),
        ("wps-slides-addin", "addins/wps-slides"),
    ] {
        let candidates = addin_base_candidates(folder, source_folder, None);
        let response = serve_addin_file(&candidates, "scripts/bridge.js", None).unwrap();
        let mut source = String::new();
        response.into_reader().read_to_string(&mut source).unwrap();
        assert!(source.contains("function ajaxGet"));
        assert!(source.contains("EqnTideModules.register"));
        assert!(serve_addin_file(&candidates, "scripts/../../Cargo.toml", None).is_none());
        assert!(serve_addin_file(&candidates, "scripts/../bridge-token.js", None).is_none());
    }
}

#[test]
fn app_bundle_serves_both_hosts_from_resources() {
    let work = tempfile::tempdir().unwrap();
    let contents = work.path().join("EqnTide.app/Contents");
    let executable_dir = contents.join("MacOS");
    for (folder, host) in [
        ("wps-addin", "wps-docs"),
        ("wps-slides-addin", "wps-slides"),
    ] {
        let candidates =
            addin_base_candidates(folder, &format!("addins/{host}"), Some(&executable_dir));
        assert_eq!(candidates[0], contents.join("Resources").join(host));
        assert!(serve_addin_file(&candidates, "bridge-token.js", None).is_none());
    }
}

#[test]
fn language_scripts_are_never_served_even_when_present() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::create_dir(directory.path().join("scripts")).unwrap();
    let candidates = vec![directory.path().to_path_buf()];
    for relative in ["ui-language.js", "UI-LANGUAGE.JS", "scripts/ui-language.js"] {
        std::fs::write(directory.path().join(relative), "private language").unwrap();
        assert!(serve_addin_file(&candidates, relative, None).is_none());
    }
}
