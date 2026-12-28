#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::server::{start_bridge_server, BridgeServerConfig};
#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
#[test]
fn dispatcher_passes_json_replaces_and_reaps_children_and_stops_at_shutdown() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("eqntide-desktop");
    std::fs::write(
        &script,
        "#!/bin/sh\n[ \"$1\" = --dialog ] || exit 1\ncat > \"$0.payload\"\nexec sleep 60\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
    let dispatcher = Arc::new(DialogDispatcher::default());
    let notice = DialogNotifyRequest {
        message: "hello\nworld".into(),
        ..Default::default()
    };
    dispatcher.launch(&notice, vec![script.clone()]);
    let first_pid = dispatcher.child.lock().unwrap().as_ref().unwrap().id();
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        let payload = std::fs::read(script.with_extension("payload")).unwrap_or_default();
        if serde_json::from_slice::<DialogNotifyRequest>(&payload)
            .ok()
            .as_ref()
            == Some(&notice)
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "child must receive JSON and stdin EOF"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    dispatcher.launch(&notice, vec![script.clone()]);
    let second_pid = dispatcher.child.lock().unwrap().as_ref().unwrap().id();
    assert_ne!(first_pid, second_pid);
    #[cfg(target_os = "linux")]
    assert!(!std::path::Path::new(&format!("/proc/{first_pid}")).exists());
    dispatcher.shutdown();
    assert!(dispatcher.child.lock().unwrap().is_none());
    #[cfg(target_os = "linux")]
    assert!(!std::path::Path::new(&format!("/proc/{second_pid}")).exists());
    dispatcher.launch(&notice, vec![script]);
    assert!(dispatcher.child.lock().unwrap().is_none());
}

#[cfg(unix)]
#[test]
fn dispatcher_reaps_already_exited_children() {
    let dispatcher = DialogDispatcher::default();
    let mut child = Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .spawn()
        .unwrap();
    // Waiting here makes the exited-child branch deterministic.
    child.wait().unwrap();
    *dispatcher.child.lock().unwrap() = Some(child);
    dispatcher.launch(&DialogNotifyRequest::default(), Vec::new());
    assert!(dispatcher.child.lock().unwrap().is_none());
}

#[cfg(unix)]
#[test]
fn shutdown_does_not_wait_for_a_stalled_stdin_reader() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("eqntide-desktop");
    std::fs::write(&script, "#!/bin/sh\nexec sleep 60\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
    let dispatcher = Arc::new(DialogDispatcher::default());
    let notice = DialogNotifyRequest {
        message: "\u{10ffff}".repeat(4096),
        detail: Some("\u{10ffff}".repeat(16384)),
        ..Default::default()
    };
    dispatcher.launch(&notice, vec![script]);
    let (sender, receiver) = std::sync::mpsc::channel();
    let dispatcher_for_worker = Arc::clone(&dispatcher);
    let worker = std::thread::spawn(move || {
        dispatcher_for_worker.shutdown();
        sender.send(()).unwrap();
    });
    receiver
        .recv_timeout(Duration::from_secs(3))
        .expect("shutdown must not block on stdin");
    worker.join().unwrap();
    assert!(dispatcher.child.lock().unwrap().is_none());
}

#[cfg(unix)]
#[test]
fn server_shutdown_reaps_active_dialog() {
    let server = start_bridge_server(BridgeServerConfig::new("127.0.0.1:0")).unwrap();
    let dispatcher = Arc::clone(&server.dialog_dispatcher);
    let child = Command::new("/bin/sh")
        .args(["-c", "exec sleep 60"])
        .spawn()
        .unwrap();
    let process_id = child.id();
    *dispatcher.child.lock().unwrap() = Some(child);
    server.stop();
    assert!(dispatcher.child.lock().unwrap().is_none());
    #[cfg(target_os = "linux")]
    assert!(!std::path::Path::new(&format!("/proc/{process_id}")).exists());
    #[cfg(not(target_os = "linux"))]
    let _ = process_id;
}
