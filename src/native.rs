//! The browser side, started by Chrome or Edge while Tippani's AI access is on: relays requests from MCP processes
//! (which connect to this helper's socket) to Tippani over stdin/stdout, and the answers back. Ids are renumbered
//! here, so several Claude sessions can ask at once.
use crate::frame;
use interprocess::local_socket::{prelude::*, GenericFilePath, ListenerOptions, Stream};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

/// Relay id → (the asking connection, its own id). Only the stdin loop writes answers, so no lock per connection.
type Pending = Arc<Mutex<HashMap<u64, (Arc<Stream>, Value)>>>;

/// Runs until the browser closes stdin, then removes this helper's run entry.
/// `entry`: the socket file (macOS, Linux) or marker file (Windows); `addr`: what to listen on.
pub fn run(mut input: impl Read, output: impl Write + Send + 'static, entry: &Path, addr: &str) -> io::Result<()> {
    let dir = entry.parent().expect("run entry has a folder");
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    let _ = fs::remove_file(entry); // a crashed helper's, with our pid reused
    let listener = ListenerOptions::new().name(addr.to_fs_name::<GenericFilePath>()?).create_sync()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(entry, fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(windows)]
    fs::write(entry, "")?; // the pipe's default ACL already limits it to this user

    let out = Arc::new(Mutex::new(output));
    let pending: Pending = Arc::default();
    {
        let (out, pending) = (out.clone(), pending.clone());
        thread::spawn(move || {
            let next = Arc::new(AtomicU64::new(1));
            for conn in listener.incoming().filter_map(Result::ok) {
                let (out, pending, next) = (out.clone(), pending.clone(), next.clone());
                thread::spawn(move || {
                    let conn = Arc::new(conn);
                    while let Ok(Some(mut msg)) = frame::read(&mut &*conn) {
                        let Some(obj) = msg.as_object_mut() else { break };
                        let nid = next.fetch_add(1, Ordering::Relaxed);
                        let orig = obj.insert("id".into(), json!(nid)).unwrap_or(Value::Null);
                        pending.lock().unwrap().insert(nid, (conn.clone(), orig));
                        if frame::write(&mut *out.lock().unwrap(), &msg).is_err() { break }
                    }
                    pending.lock().unwrap().retain(|_, (c, _)| !Arc::ptr_eq(c, &conn));
                });
            }
        });
    }
    let hello = frame::write(&mut *out.lock().unwrap(), &json!({"type": "hello"})); // Tippani shows "Connected" from here
    if hello.is_ok() {
        while let Ok(Some(mut msg)) = frame::read(&mut input) {
            let Some(id) = msg.get("id").and_then(Value::as_u64) else { continue }; // Tippani's hello, or junk
            let Some((conn, orig)) = pending.lock().unwrap().remove(&id) else { continue };
            msg["id"] = orig;
            let _ = frame::write(&mut &*conn, &msg); // that caller may be gone
        }
    }
    let _ = fs::remove_file(entry);
    hello
}

#[cfg(test)] // runs on Windows' named pipes too (CI); the end-to-end test is macOS
mod tests {
    use super::*;
    use crate::client;
    use std::time::Duration;

    #[test]
    fn relays_with_its_own_ids_answers_the_right_caller_and_cleans_up() {
        let home = tempfile::tempdir().unwrap();
        let os = crate::paths::TEST_OS;
        let (entry, addr) = crate::paths::endpoint(home.path(), os, std::process::id() + 2_000_000);
        let (browser_in, mut to_helper) = io::pipe().unwrap(); // what "Chrome" sends
        let (mut from_helper, helper_out) = io::pipe().unwrap(); // what the helper sends "Chrome"
        let (e, a) = (entry.clone(), addr.clone());
        let helper = thread::spawn(move || run(browser_in, helper_out, &e, &a));
        assert_eq!(frame::read(&mut from_helper).unwrap(), Some(json!({"type": "hello"})));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&entry).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(fs::metadata(entry.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        }
        assert_eq!(client::endpoints(home.path(), os), vec![(entry.clone(), addr.clone())]);
        // "Tippani": answers each request by the id the helper gave it.
        let tippani = thread::spawn(move || {
            let mut seen = vec![];
            for _ in 0..2 {
                let req = frame::read(&mut from_helper).unwrap().unwrap();
                seen.push(req["id"].as_u64().unwrap());
                frame::write(&mut to_helper, &json!({"id": req["id"], "ok": true, "data": req["type"]})).unwrap();
            }
            (seen, to_helper)
        });
        let (x, y) = thread::scope(|s| {
            let x = s.spawn(|| client::ask(&entry, &addr, &json!({"type": "ai.listSpaces"}), Duration::from_secs(5)));
            let y = s.spawn(|| client::ask(&entry, &addr, &json!({"type": "ai.search", "query": "x"}), Duration::from_secs(5)));
            (x.join().unwrap(), y.join().unwrap())
        });
        assert_eq!(x, Some(json!({"id": 1, "ok": true, "data": "ai.listSpaces"})));
        assert_eq!(y, Some(json!({"id": 1, "ok": true, "data": "ai.search"})));
        let (mut seen, to_helper) = tippani.join().unwrap();
        seen.sort();
        assert_eq!(seen, vec![1, 2]); // renumbered: both callers used id 1
        drop(to_helper); // Chrome disconnects
        helper.join().unwrap().unwrap();
        assert!(!entry.exists());
    }

    #[test]
    fn a_dead_helpers_socket_is_removed() {
        let home = tempfile::tempdir().unwrap();
        let (entry, addr) = crate::paths::endpoint(home.path(), crate::paths::TEST_OS, std::process::id() + 3_000_000);
        fs::create_dir_all(entry.parent().unwrap()).unwrap();
        #[cfg(unix)]
        drop(std::os::unix::net::UnixListener::bind(&entry).unwrap()); // a socket file nobody listens on
        #[cfg(windows)]
        fs::write(&entry, "").unwrap(); // a marker whose pipe is gone
        assert_eq!(client::ask_all(&json!({"type": "ai.listSpaces"}), &[(entry.clone(), addr)], Duration::from_secs(5)), Vec::<Value>::new());
        assert!(!entry.exists());
    }
}
