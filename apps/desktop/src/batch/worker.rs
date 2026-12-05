//! Worker conversion stages.

use super::*;

/// Entry point for `eqntide-desktop --batch-worker`: processes one file at a time
/// (multi-threaded inside each file) and exits so the OS reclaims 100% of memory.
pub(crate) fn run_worker_stdio() -> Result<(), Box<dyn std::error::Error>> {
    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let mut first_line = String::new();
    let bytes_read = reader.read_line(&mut first_line)?;
    if bytes_read == 0 || first_line.trim().is_empty() {
        return Ok(());
    }
    let req: WorkerRequest = serde_json::from_str(&first_line)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_reader = Arc::clone(&stop);

    // Watch stdin for explicit "stop" or EOF (parent closed pipe / clicked Stop)
    drop(reader);
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut reader = BufReader::new(stdin.lock());
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => {
                    stop_reader.store(true, Ordering::Relaxed);
                    break;
                }
                Ok(_) if line.trim().eq_ignore_ascii_case("stop") => {
                    stop_reader.store(true, Ordering::Relaxed);
                    break;
                }
                Ok(_) => {}
            }
        }
    });

    let stdout = std::io::stdout();
    let writer = std::io::BufWriter::new(stdout.lock());
    execute_worker_request(&req, writer, &stop);
    Ok(())
}
