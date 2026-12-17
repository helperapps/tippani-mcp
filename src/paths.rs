//! Where things live on this computer.
use std::path::{Path, PathBuf};

pub const HOST: &str = "dev.helperapps.tippani";

/// The extension ids allowed to start the helper.
pub const EXTENSION_IDS: &[&str] = &[
    "fpndickjmlmgidkfloncmimlohajjkic", // development build (wxt.config.ts key)
    "nnjcaobkglmbdofnokhpeclcicblbofo", // Chrome Web Store
    "jhmhknmekdcdeplmklmjhbnegblmhlii", // Edge Add-ons
];

/// The origin as an allowed extension has it, in the manifest and as the browser passes it.
pub fn origin(id: &str) -> String {
    format!("chrome-extension://{id}/")
}

/// Is this origin, as the browser passes it, one of Tippani's builds?
pub fn is_tippani(from: &str) -> bool {
    EXTENSION_IDS.iter().any(|id| from == origin(id))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os { Mac, Linux, Windows }

impl Os {
    pub const fn this() -> Os {
        if cfg!(windows) { Os::Windows } else if cfg!(target_os = "macos") { Os::Mac } else { Os::Linux }
    }
}

/// For tests: the Unix layout with short socket paths (macOS's folder in a temp dir passes its 104-byte limit), or Windows' pipes.
#[cfg(test)]
pub const TEST_OS: Os = if cfg!(windows) { Os::Windows } else { Os::Linux };

pub fn home() -> PathBuf {
    std::env::home_dir().expect("no home folder")
}

pub fn install_dir(home: &Path) -> PathBuf {
    home.join(".tippani-mcp")
}

pub fn program(home: &Path, os: Os) -> PathBuf {
    install_dir(home).join(if os == Os::Windows { "tippani-mcp.exe" } else { "tippani-mcp" })
}

/// ponytail: a socket's path must fit in 104 bytes on macOS (~65 with a usual home); a very long user name fails
/// with the error in Chrome's log. A shorter folder (/tmp/tippani-mcp-<uid>) if anyone hits it.
/// One entry per running browser helper, named by its process id; only this user can open the folder.
/// macOS and Linux: the sockets themselves. Windows: empty marker files naming the pipes.
pub fn run_dir(home: &Path, os: Os) -> PathBuf {
    match os {
        Os::Mac => home.join("Library/Application Support/tippani-mcp"),
        _ => install_dir(home).join("run"),
    }
}

pub fn pipe_name(pid: &str) -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    format!(r"\\.\pipe\tippani-mcp-{user}-{pid}")
}

/// The helper's run entry (socket or marker) and the address it listens on.
pub fn endpoint(home: &Path, os: Os, pid: u32) -> (PathBuf, String) {
    let dir = run_dir(home, os);
    match os {
        Os::Windows => (dir.join(format!("{pid}.pipe")), pipe_name(&pid.to_string())),
        _ => {
            let p = dir.join(format!("{pid}.sock"));
            let s = p.to_string_lossy().into_owned();
            (p, s)
        }
    }
}

pub struct Browser { pub name: &'static str, pub profile: PathBuf, pub hosts: PathBuf }

/// Native messaging host manifests' folders (macOS, Linux); Windows uses the registry.
pub fn browsers(home: &Path, os: Os) -> Vec<Browser> {
    let (chrome, edge) = match os {
        Os::Mac => (home.join("Library/Application Support/Google/Chrome"), home.join("Library/Application Support/Microsoft Edge")),
        _ => (home.join(".config/google-chrome"), home.join(".config/microsoft-edge")),
    };
    [("Chrome", chrome), ("Edge", edge)]
        .into_iter()
        .map(|(name, profile)| Browser { name, hosts: profile.join("NativeMessagingHosts"), profile })
        .collect()
}

pub fn registry_keys() -> [(&'static str, String); 2] {
    [
        ("Chrome", format!(r"HKCU\Software\Google\Chrome\NativeMessagingHosts\{HOST}")),
        ("Edge", format!(r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\{HOST}")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tippanis_origins() {
        assert!(EXTENSION_IDS.iter().all(|id| is_tippani(&format!("chrome-extension://{id}/"))));
        for other in ["chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/", "chrome-extension://", "chrome-extension://nnjcaobkglmbdofnokhpeclcicblbofo.evil/"] {
            assert!(!is_tippani(other), "{other}");
        }
    }
}
