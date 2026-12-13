//! Is a newer tippani-mcp out? GitHub's latest release, fetched with the computer's own `curl` (macOS, Linux and
//! Windows 10+ have it), so the binary carries no HTTP or TLS code. Asked by the `check_for_update` tool, and once in
//! the background when the MCP server starts (off with TIPPANI_MCP_NO_UPDATE_CHECK=1): then the first tool answer
//! carries a note telling the assistant to let the person know.
use crate::paths::Os;
use serde_json::{json, Value};
use std::process::Command;

const LATEST: &str = "https://api.github.com/repos/helperapps/tippani-mcp/releases/latest";
const DOWNLOAD: &str = "https://github.com/helperapps/tippani-mcp/releases/latest/download";
/// Release notes past this are cut: the assistant only needs the gist.
const NOTES_MAX: usize = 3000;
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub struct Release { pub version: String, pub notes: String, pub url: String }

/// GitHub's answer for the latest release.
pub fn parse(v: &Value) -> Option<Release> {
    let version = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
    version_of(&version)?;
    let mut notes = v["body"].as_str().unwrap_or("").trim().to_string();
    if notes.chars().count() > NOTES_MAX { notes = format!("{}…", notes.chars().take(NOTES_MAX).collect::<String>()) }
    Some(Release { version, notes, url: v["html_url"].as_str().unwrap_or("").to_string() })
}

fn version_of(s: &str) -> Option<(u64, u64, u64)> {
    let mut parts = s.split('.').map(|p| p.parse::<u64>().ok());
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
}

/// `latest` is a higher version than `current` (anything unreadable is not).
pub fn newer(current: &str, latest: &str) -> bool {
    matches!((version_of(current), version_of(latest)), (Some(c), Some(l)) if l > c)
}

/// The latest release, from GitHub.
pub fn latest() -> Result<Release, String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "8", "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: tippani-mcp", LATEST])
        .output().map_err(|e| format!("couldn't run curl: {e}"))?;
    if !out.status.success() { return Err(format!("GitHub didn't answer ({})", String::from_utf8_lossy(&out.stderr).trim())) }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| "GitHub's answer wasn't JSON".to_string())?;
    parse(&v).ok_or_else(|| "GitHub's answer had no release version".into())
}

/// The install line for this computer: it replaces the installed copy, a running one included.
pub fn command(os: Os) -> String {
    if os == Os::Windows { format!("irm {DOWNLOAD}/install.ps1 | iex") } else { format!("curl -fsSL {DOWNLOAD}/install.sh | sh") }
}
const AFTER: &str = "Then restart the tippani MCP server (Claude Code: /mcp › tippani › Reconnect; other apps: restart them) and, in Tippani, turn Settings › AI access off and on.";

/// The `check_for_update` tool's answer.
pub fn report(found: Result<Release, String>, os: Os) -> Value {
    match found {
        Err(e) => json!({"current": CURRENT, "error": e}),
        Ok(r) if newer(CURRENT, &r.version) => json!({
            "current": CURRENT, "latest": r.version, "updateAvailable": true, "releaseNotes": r.notes, "releaseUrl": r.url,
            "howToUpdate": {"run": command(os), "then": AFTER}
        }),
        Ok(r) => json!({"current": CURRENT, "latest": r.version, "updateAvailable": false}),
    }
}

/// Said once, after the first tool answer, when the background check found a newer version.
pub fn notice(r: &Release, os: Os) -> String {
    format!(
        "Note for the assistant: tippani-mcp {} is available (this is {CURRENT}). Tell the person once, briefly: what's new, from the release notes below, and how to update: run `{}` in a terminal. {AFTER}\nRelease notes (from GitHub, {}):\n{}",
        r.version, command(os), r.url, if r.notes.is_empty() { "none" } else { &r.notes }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.1.2", "0.1.10"));
        assert!(newer("0.1.9", "0.2.0"));
        assert!(!newer("0.1.3", "0.1.3"));
        assert!(!newer("0.2.0", "0.1.9"));
        assert!(!newer("0.1.3", "0.1.4-beta"));
        assert!(!newer("0.1.3", "garbage"));
    }

    #[test]
    fn githubs_answer_read_and_notes_cut() {
        let r = parse(&json!({"tag_name": "v1.2.3", "body": "Fixed get_item", "html_url": "https://x/r"})).unwrap();
        assert_eq!(r, Release { version: "1.2.3".into(), notes: "Fixed get_item".into(), url: "https://x/r".into() });
        assert!(parse(&json!({"tag_name": "nightly"})).is_none());
        assert!(parse(&json!({"message": "Not Found"})).is_none());
        let long = parse(&json!({"tag_name": "v9.0.0", "body": "é".repeat(5000)})).unwrap();
        assert_eq!(long.notes.chars().count(), NOTES_MAX + 1);
    }

    #[test]
    fn report_says_how_to_update_on_this_os() {
        let r = report(Ok(Release { version: "99.0.0".into(), notes: "n".into(), url: "u".into() }), Os::Windows);
        assert_eq!(r["updateAvailable"], true);
        assert!(r["howToUpdate"]["run"].as_str().unwrap().starts_with("irm "));
        assert!(command(Os::Mac).ends_with("install.sh | sh"));
        assert_eq!(report(Ok(Release { version: CURRENT.into(), notes: "".into(), url: "".into() }), Os::Mac)["updateAvailable"], false);
        assert_eq!(report(Err("offline".into()), Os::Mac)["error"], "offline");
    }
}
