//! Worker loop conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn execute_worker_request<W: Write>(
    req: &WorkerRequest,
    mut writer: W,
    stop: &AtomicBool,
) {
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
/// Internal conversion stage helper.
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
