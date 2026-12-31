//! Checks GitHub for a newer Darkstar release. Only notifies: nothing is downloaded or installed.
//!
//! Like `owl:imports`, the request goes through the system `curl`, on a background thread.

use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/tsarkr/darkstar/releases/latest";
const RELEASES_URL: &str = "https://github.com/tsarkr/darkstar/releases/";
const FETCH_TIMEOUT_SECS: &str = "15";

/// The newest published release (GitHub's `latest` excludes drafts and pre-releases).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// Version without the leading `v`.
    pub version: String,
    pub notes: String,
    /// Publication date (`YYYY-MM-DD`), empty when unknown.
    pub date: String,
    pub page_url: String,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    published_at: Option<String>,
}

fn parse_version(v: &str) -> Option<[u64; 3]> {
    let v = v.trim();
    let v = v.strip_prefix('v').unwrap_or(v);
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let version = [
        parts.next()?.parse().ok()?,
        parts.next().unwrap_or("0").parse().ok()?,
        parts.next().unwrap_or("0").parse().ok()?,
    ];
    parts.next().is_none().then_some(version)
}

/// Parses the API response; `Ok(None)` means `current` is already up to date.
fn parse_release(json: &str, current: &str) -> Result<Option<Release>, String> {
    let api: ApiRelease = serde_json::from_str(json).map_err(|e| format!("unexpected response: {}", e))?;
    let latest = parse_version(&api.tag_name).ok_or_else(|| format!("unrecognized version '{}'", api.tag_name))?;
    let installed = parse_version(current).ok_or_else(|| format!("unrecognized version '{}'", current))?;
    if latest <= installed {
        return Ok(None);
    }
    // The URL is opened in the browser, so never leave the project's release pages.
    let page_url = if api.html_url.starts_with(RELEASES_URL) { api.html_url } else { format!("{}latest", RELEASES_URL) };
    let tag = api.tag_name.trim();
    Ok(Some(Release {
        version: tag.strip_prefix('v').unwrap_or(tag).to_string(),
        notes: api.body.unwrap_or_default().trim().to_string(),
        date: api.published_at.unwrap_or_default().chars().take(10).collect(),
        page_url,
    }))
}

fn fetch_latest() -> Result<Option<Release>, String> {
    let out = std::process::Command::new("curl")
        .args([
            "-sSL", "--fail",
            "--proto", "=https",
            "--max-time", FETCH_TIMEOUT_SECS,
            "-A", concat!("darkstar/", env!("CARGO_PKG_VERSION")),
            "-H", "Accept: application/vnd.github+json",
            LATEST_RELEASE_API,
        ])
        .output()
        .map_err(|e| format!("curl not available: {}", e))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    parse_release(&String::from_utf8_lossy(&out.stdout), CURRENT_VERSION)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Failed(String),
}

#[derive(Default)]
pub struct Updater {
    pub status: UpdateStatus,
    pub show_window: bool,
    /// The once-per-launch automatic check has been considered.
    pub auto_check_done: bool,
    receiver: Option<Receiver<Result<Option<Release>, String>>>,
    manual: bool,
}

impl Updater {
    /// Starts a background check; `on_done` runs on the worker thread once the result is ready.
    /// Manual checks always show their outcome, automatic ones only an unskipped new version.
    pub fn check(&mut self, manual: bool, on_done: impl FnOnce() + Send + 'static) {
        self.manual |= manual;
        self.show_window |= manual;
        if self.receiver.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.receiver = Some(rx);
        self.status = UpdateStatus::Checking;
        std::thread::spawn(move || {
            let _ = tx.send(fetch_latest());
            on_done();
        });
    }

    /// Picks up a finished check. Call once per frame.
    pub fn poll(&mut self, skipped_version: Option<&str>) {
        let Some(rx) = &self.receiver else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("update check stopped unexpectedly".to_string()),
        };
        self.receiver = None;
        self.finish(result, skipped_version);
    }

    fn finish(&mut self, result: Result<Option<Release>, String>, skipped_version: Option<&str>) {
        let manual = std::mem::take(&mut self.manual);
        self.status = match result {
            Ok(Some(r)) if !manual && skipped_version == Some(r.version.as_str()) => UpdateStatus::Idle,
            Ok(Some(r)) => {
                self.show_window = true;
                UpdateStatus::Available(r)
            }
            Ok(None) => UpdateStatus::UpToDate,
            Err(e) => UpdateStatus::Failed(e),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(tag: &str, url: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","html_url":"{url}","body":" notes\n","published_at":"2026-12-14T18:52:46Z"}}"#)
    }

    fn release(version: &str) -> Release {
        Release { version: version.into(), notes: String::new(), date: String::new(), page_url: String::new() }
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(parse_version("v0.10.0") > parse_version("0.9.9"));
        assert_eq!(parse_version("v1.2"), Some([1, 2, 0]));
        assert_eq!(parse_version("1.2.3-beta.1+x"), Some([1, 2, 3]));
        assert_eq!(parse_version("nightly"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert!(parse_version(CURRENT_VERSION).is_some());
    }

    #[test]
    fn only_newer_releases_are_reported() {
        let url = "https://github.com/tsarkr/darkstar/releases/tag/v0.4.0";
        let r = parse_release(&json("v0.4.0", url), "0.3.1").unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.notes.as_str(), r.date.as_str()), ("0.4.0", "notes", "2026-12-14"));
        assert_eq!(r.page_url, url);
        assert_eq!(parse_release(&json("v0.4.0", url), "0.4.0"), Ok(None));
        assert_eq!(parse_release(&json("v0.4.0", url), "0.5.0"), Ok(None));
        assert!(parse_release("<html>", "0.3.1").is_err());
    }

    #[test]
    fn foreign_urls_are_replaced() {
        let r = parse_release(&json("v9.0.0", "https://evil.example/x"), "0.3.1").unwrap().unwrap();
        assert_eq!(r.page_url, "https://github.com/tsarkr/darkstar/releases/latest");
    }

    #[test]
    fn automatic_checks_stay_quiet_unless_there_is_news() {
        let mut u = Updater::default();
        u.finish(Err("offline".into()), None);
        assert!(!u.show_window);
        u.finish(Ok(None), None);
        assert!(!u.show_window);
        u.finish(Ok(Some(release("0.4.0"))), Some("0.4.0"));
        assert!(!u.show_window);
        assert_eq!(u.status, UpdateStatus::Idle);
        u.finish(Ok(Some(release("0.5.0"))), Some("0.4.0"));
        assert!(u.show_window);
    }

    #[test]
    fn manual_check_shows_a_skipped_version() {
        let mut u = Updater { manual: true, ..Default::default() };
        u.finish(Ok(Some(release("0.4.0"))), Some("0.4.0"));
        assert_eq!(u.status, UpdateStatus::Available(release("0.4.0")));
        assert!(!u.manual);
    }
}
