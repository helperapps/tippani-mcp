//! `tippani-mcp install`: puts this program in ~/.tippani-mcp and tells Chrome and Edge where it is (their native
//! messaging host manifests). `uninstall` takes both away.
use crate::paths::{browsers, install_dir, program, registry_keys, Os, EXTENSION_IDS, HOST};
use serde_json::json;
use std::fs;
use std::io;
use std::path::Path;

pub type Reg<'a> = &'a mut dyn FnMut(&[&str]) -> io::Result<()>;
pub type Log<'a> = &'a mut dyn FnMut(String);

/// Copies `exe` into place without touching a copy that is running (Chrome may have one open): a new file, then a
/// rename over the old (Windows can't replace a running program, so the old one is moved aside first).
fn put(exe: &Path, to: &Path, os: Os) -> io::Result<()> {
    if fs::canonicalize(exe).ok() == fs::canonicalize(to).ok() { return Ok(()) }
    let tmp = to.with_extension("new");
    fs::copy(exe, &tmp)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))?;
    }
    if os == Os::Windows && to.exists() {
        let old = to.with_extension("old");
        let _ = fs::remove_file(&old);
        fs::rename(to, &old)?;
    }
    fs::rename(&tmp, to)
}

pub fn install(home: &Path, os: Os, exe: &Path, reg: Reg, log: Log) -> io::Result<Vec<&'static str>> {
    fs::create_dir_all(install_dir(home))?;
    let prog = program(home, os);
    put(exe, &prog, os)?;
    let origins: Vec<String> = EXTENSION_IDS.iter().map(|id| format!("chrome-extension://{id}/")).collect();
    let manifest = serde_json::to_string_pretty(&json!({
        "name": HOST, "description": "Tippani AI access", "path": prog, "type": "stdio", "allowed_origins": origins
    }))?;
    let mut done = vec![];
    if os == Os::Windows {
        let file = install_dir(home).join(format!("{HOST}.json"));
        fs::write(&file, &manifest)?;
        for (browser, key) in registry_keys() {
            reg(&["add", &key, "/ve", "/t", "REG_SZ", "/d", &file.to_string_lossy(), "/f"])?;
            done.push(browser);
        }
    } else {
        for b in browsers(home, os) {
            if !b.profile.exists() { continue } // that browser isn't installed
            fs::create_dir_all(&b.hosts)?;
            fs::write(b.hosts.join(format!("{HOST}.json")), &manifest)?;
            done.push(b.name);
        }
    }
    let p = prog.display();
    log(if done.is_empty() { "Neither Chrome nor Edge was found. Install one, then run this again.".into() } else { format!("Tippani can now reach tippani-mcp from {}.", done.join(" and ")) });
    log("Turn on Tippani › Settings › AI access, and choose the spaces AI may read.".into());
    log(String::new());
    log("Then add tippani-mcp to your AI app as an MCP server (stdio, no arguments):".into());
    log(format!("  Claude Code:  claude mcp add tippani -- \"{p}\""));
    log("  Any other app (Claude desktop, Cursor, VS Code, ...): in its MCP settings,".into());
    log(format!("    \"tippani\": {{ \"command\": {} }}", json!(prog)));
    Ok(done)
}

pub fn uninstall(home: &Path, os: Os, reg: Reg, log: Log) -> io::Result<()> {
    if os == Os::Windows {
        for (_, key) in registry_keys() { let _ = reg(&["delete", &key, "/f"]); }
    } else {
        for b in browsers(home, os) { let _ = fs::remove_file(b.hosts.join(format!("{HOST}.json"))); }
    }
    // Windows keeps a running program's file: what's left goes with the next uninstall.
    let _ = fs::remove_dir_all(install_dir(home));
    log("tippani-mcp is removed. Remove it from your AI app too (Claude Code: claude mcp remove tippani).".into());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_exe(dir: &Path) -> std::path::PathBuf {
        let exe = dir.join("downloaded");
        fs::write(&exe, "binary").unwrap();
        exe
    }

    #[test]
    fn mac_copies_itself_writes_a_manifest_per_browser_present_and_uninstalls() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let chrome = home.join("Library/Application Support/Google/Chrome");
        fs::create_dir_all(&chrome).unwrap(); // Chrome is installed; Edge isn't
        let mut lines = vec![];
        let done = install(home, Os::Mac, &fake_exe(home), &mut |_| panic!("no registry on macOS"), &mut |l| lines.push(l)).unwrap();
        assert_eq!(done, ["Chrome"]);
        let prog = program(home, Os::Mac);
        assert_eq!(fs::read_to_string(&prog).unwrap(), "binary");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&prog).unwrap().permissions().mode() & 0o777, 0o755);
        }
        let manifest: serde_json::Value = serde_json::from_str(&fs::read_to_string(chrome.join(format!("NativeMessagingHosts/{HOST}.json"))).unwrap()).unwrap();
        assert_eq!(manifest["name"], HOST);
        assert_eq!(manifest["path"], prog.to_string_lossy().as_ref());
        assert_eq!(manifest["type"], "stdio");
        assert_eq!(manifest["allowed_origins"], json!([
            "chrome-extension://fpndickjmlmgidkfloncmimlohajjkic/",
            "chrome-extension://nnjcaobkglmbdofnokhpeclcicblbofo/",
            "chrome-extension://jhmhknmekdcdeplmklmjhbnegblmhlii/",
        ]));
        assert!(!home.join("Library/Application Support/Microsoft Edge").exists());
        let out = lines.join("\n");
        assert!(out.contains(&format!("claude mcp add tippani -- \"{}\"", prog.display())));
        assert!(out.contains(&format!("\"tippani\": {{ \"command\": {} }}", json!(prog)))); // for every other MCP app
        // Again, from the installed copy itself: still fine.
        install(home, Os::Mac, &prog, &mut |_| Ok(()), &mut |_| {}).unwrap();
        assert_eq!(fs::read_to_string(&prog).unwrap(), "binary");
        uninstall(home, Os::Mac, &mut |_| Ok(()), &mut |_| {}).unwrap();
        assert!(!chrome.join(format!("NativeMessagingHosts/{HOST}.json")).exists());
        assert!(!install_dir(home).exists());
    }

    #[test]
    fn linux_writes_manifests_under_config_for_each_browser_present() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let edge = home.join(".config/microsoft-edge");
        fs::create_dir_all(&edge).unwrap(); // Edge is installed; Chrome isn't
        let done = install(home, Os::Linux, &fake_exe(home), &mut |_| panic!("no registry on Linux"), &mut |_| {}).unwrap();
        assert_eq!(done, ["Edge"]);
        let file = edge.join(format!("NativeMessagingHosts/{HOST}.json"));
        let manifest: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(manifest["path"], program(home, Os::Linux).to_string_lossy().as_ref());
        assert!(!home.join(".config/google-chrome").exists());
        uninstall(home, Os::Linux, &mut |_| Ok(()), &mut |_| {}).unwrap();
        assert!(!file.exists());
        assert!(!install_dir(home).exists());
    }

    #[test]
    fn windows_registers_the_manifest_for_both_browsers_and_moves_a_running_copy_aside() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let mut reg_calls: Vec<Vec<String>> = vec![];
        let mut reg = |a: &[&str]| { reg_calls.push(a.iter().map(|s| s.to_string()).collect()); Ok(()) };
        assert_eq!(install(home, Os::Windows, &fake_exe(home), &mut reg, &mut |_| {}).unwrap(), ["Chrome", "Edge"]);
        install(home, Os::Windows, &fake_exe(home), &mut reg, &mut |_| {}).unwrap(); // an update
        assert!(program(home, Os::Windows).with_extension("old").exists());
        let keys: Vec<&str> = reg_calls.iter().map(|c| c[1].as_str()).collect();
        assert_eq!(keys[..2], [format!(r"HKCU\Software\Google\Chrome\NativeMessagingHosts\{HOST}"), format!(r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\{HOST}")]);
        assert_eq!(reg_calls[0][6], install_dir(home).join(format!("{HOST}.json")).to_string_lossy());
    }
}
