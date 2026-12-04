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
