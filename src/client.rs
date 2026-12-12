//! The MCP side asks the running browsers: each helper has a run entry named by its process id.
use crate::frame;
use crate::paths::{pipe_name, run_dir, Os};
use interprocess::local_socket::{prelude::*, GenericFilePath, Stream};
use serde_json::{json, Value};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

pub const NOT_REACHABLE: &str = "Tippani isn't reachable. Open Chrome or Edge with Tippani, and check that Settings › AI access is on.";
pub const TIMEOUT: Duration = Duration::from_secs(15);

/// Every running helper: (its run entry, its address).
pub fn endpoints(home: &Path, os: Os) -> Vec<(PathBuf, String)> {
    let Ok(dir) = fs::read_dir(run_dir(home, os)) else { return vec![] };
    dir.filter_map(Result::ok)
        .map(|e| e.path())
        .filter_map(|p| match (p.extension()?.to_str()?, p.file_stem()?.to_str()?) {
            ("sock", _) => Some((p.clone(), p.to_string_lossy().into_owned())),
            ("pipe", pid) => Some((p.clone(), pipe_name(pid))),
            _ => None,
        })
        .collect()
}

/// One request to one helper. A run entry nobody answers at (a crashed helper's) is removed.
pub fn ask(entry: &Path, addr: &str, req: &Value, timeout: Duration) -> Option<Value> {
    let mut conn = match addr.to_fs_name::<GenericFilePath>().and_then(Stream::connect) {
        Ok(c) => c,
        Err(e) => {
            if matches!(e.kind(), io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound) {
                let _ = fs::remove_file(entry);
            }
            return None;
        }
    };
    conn.set_recv_timeout(Some(timeout)).ok()?;
    let mut req = req.clone();
    req["id"] = json!(1);
    frame::write(&mut conn, &req).ok()?;
    frame::read(&mut conn).ok().flatten()
}

/// Asks every open browser at once; empty when none is reachable.
pub fn ask_all(req: &Value, endpoints: &[(PathBuf, String)]) -> Vec<Value> {
    thread::scope(|s| {
        let asks: Vec<_> = endpoints.iter().map(|(e, a)| s.spawn(move || ask(e, a, req, TIMEOUT))).collect();
        asks.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
    })
}
