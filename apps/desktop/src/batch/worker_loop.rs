//! Batch worker stdio entry point and per-document result delivery.

use super::*;

/// Entry point for `eqntide-desktop --batch-worker`: processes one file at a time
/// (multi-threaded inside each file) and exits so the OS reclaims 100% of memory.
pub(crate) fn run_worker_stdio() -> Result<(), Box<dyn std::error::Error>> {
    let stdin = std::io::stdin();
    let mut first_line = String::new();
    let bytes_read = stdin.read_line(&mut first_line)?;
    if bytes_read == 0 || first_line.trim().is_empty() {
        return Ok(());
    }
    let req: WorkerRequest = serde_json::from_str(&first_line)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_reader = Arc::clone(&stop);

    // `std::io::Stdin` already owns its internal BufReader, so sharing it directly
    // preserves any bytes already buffered after the request line (such as "stop\n").
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut line = String::new();
        loop {
            line.clear();
            match stdin.read_line(&mut line) {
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

/// Writes one result line per completed document.
fn execute_worker_request<W: Write>(req: &WorkerRequest, mut writer: W, stop: &AtomicBool) {
    process_items_sequential(
        &req.items,
        &req.target,
        req.font_pt,
        req.symbol_notation,
        req.overwrite,
        &req.timestamp,
        stop,
        |orig_idx, result, diagnostics| {
            if let Ok(line) = serde_json::to_string(&WorkerEvent::Item {
                orig_idx,
                result,
                diagnostics,
            }) {
                let _ = writeln!(writer, "{line}");
                let _ = writer.flush();
            }
        },
    );
}

#[cfg(test)]
/// Runs the worker protocol with injected streams.
pub(super) fn run_worker_lines<R: BufRead, W: Write>(
    mut reader: R,
    writer: W,
    stop: &AtomicBool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut first_line = String::new();
    let bytes_read = reader.read_line(&mut first_line)?;
    if bytes_read == 0 || first_line.trim().is_empty() {
        return Ok(());
    }
    let req: WorkerRequest = serde_json::from_str(&first_line)?;
    execute_worker_request(&req, writer, stop);
    Ok(())
}
