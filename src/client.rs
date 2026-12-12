//! The MCP side asks the running browsers: each helper has a run entry named by its process id.
use crate::frame;
use crate::paths::{pipe_name, run_dir, Os};
use interprocess::local_socket::{prelude::*, GenericFilePath, Stream};
use serde_json::{json, Value};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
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
    let mut req = req.clone();
    req["id"] = json!(1);
    frame::write(&mut conn, &req).ok()?;
    // Windows' pipes have no read timeout (interprocess refuses set_recv_timeout), so wait on a thread instead.
    // shortcut: after a timeout that thread stays blocked until the helper answers or exits; fine for one MCP session.
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || { let _ = tx.send(frame::read(&mut conn).ok().flatten()); });
    rx.recv_timeout(timeout).ok().flatten()
}

/// Asks every open browser at once; empty when none is reachable. One that never answers is dropped after `timeout`.
pub fn ask_all(req: &Value, endpoints: &[(PathBuf, String)], timeout: Duration) -> Vec<Value> {
    thread::scope(|s| {
        let asks: Vec<_> = endpoints.iter().map(|(e, a)| s.spawn(move || ask(e, a, req, timeout))).collect();
        asks.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::endpoint;
    use interprocess::local_socket::{Listener, ListenerOptions};
    use std::time::Instant;

    fn listen(home: &Path, pid: u32) -> ((PathBuf, String), Listener) {
        let (entry, addr) = endpoint(home, crate::paths::TEST_OS, pid);
        fs::create_dir_all(entry.parent().unwrap()).unwrap();
        let l = ListenerOptions::new().name(addr.as_str().to_fs_name::<GenericFilePath>().unwrap()).create_sync().unwrap();
        if cfg!(windows) { fs::write(&entry, "").unwrap() }
        ((entry, addr), l)
    }

    #[test]
    fn a_browser_that_never_answers_doesnt_lose_the_others_answer() {
        let home = tempfile::tempdir().unwrap();
        let pid = std::process::id() + 1_000_000; // a pipe name no other test uses
        let (good, good_l) = listen(home.path(), pid);
        let (hung, hung_l) = listen(home.path(), pid + 1);
        thread::spawn(move || {
            let mut c = good_l.accept().unwrap();
            let req = frame::read(&mut c).unwrap().unwrap();
            frame::write(&mut c, &json!({"id": req["id"], "ok": true, "data": "from the good one"})).unwrap();
            thread::sleep(Duration::from_secs(5)); // keep the connection while the other times out
        });
        let held = thread::spawn(move || { let c = hung_l.accept().unwrap(); thread::sleep(Duration::from_secs(5)); drop(c) });
        let start = Instant::now();
        let got = ask_all(&json!({"type": "ai.listSpaces"}), &[hung.clone(), good], Duration::from_millis(500));
        assert!(start.elapsed() < Duration::from_secs(3), "waited {:?}", start.elapsed());
        assert_eq!(got, vec![json!({"id": 1, "ok": true, "data": "from the good one"})]);
        assert!(hung.0.exists()); // alive, only slow: its entry stays
        drop(held);
    }
}
