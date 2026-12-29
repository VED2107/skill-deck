//! New versions. Asks GitHub for the latest release at most once a day, and installs it only when the user presses Update.
//! The request carries nothing but the program's name. Settings can turn it off.
use crate::core::{data, load, save};
use serde::{Deserialize, Serialize};
use std::{env, fs, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, time::{SystemTime, UNIX_EPOCH}};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/VED2107/skill-deck/releases/latest";
const FILES: &str = "https://github.com/VED2107/skill-deck/releases/download/";
const SETUP: &str = "SkillDeckSetup.exe";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Release { checked: u64, pub version: String, url: String, sha256: String }

fn number(v: &str) -> Option<[u32; 3]> {
    let mut n = v.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let out = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(out)
}
fn newer(v: &str) -> bool { number(v).zip(number(VERSION)).is_some_and(|(a, b)| a > b) }

/// Reads GitHub's answer. Anything that is not our installer, on our release page, with a checksum, is refused.
fn parse(json: &[u8], now: u64) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    let a = v["assets"].as_array()?.iter().find(|a| a["name"] == SETUP)?;
    let (tag, url) = (v["tag_name"].as_str()?, a["browser_download_url"].as_str()?);
    let sha256 = a["digest"].as_str()?.strip_prefix("sha256:")?;
    let version = tag.trim_start_matches('v');
    number(version)?;
    (url == format!("{FILES}{tag}/{SETUP}") && sha256.len() == 64 && sha256.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| Release { checked: now, version: version.into(), url: url.into(), sha256: sha256.to_lowercase() })
}

fn run(program: PathBuf, args: &[&str]) -> Result<Vec<u8>, String> {
    let o = Command::new(program).args(args).creation_flags(0x0800_0000).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(o.stdout) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}
/// Windows' own programs, by full path, so nothing on the PATH can stand in for them.
fn system(file: &str) -> PathBuf { PathBuf::from(env::var_os("SystemRoot").unwrap_or("C:/Windows".into())).join("System32").join(file) }
fn fetch(url: &str, more: &[&str]) -> Result<Vec<u8>, String> {
    run(system("curl.exe"), &[&["-fsSL", "--proto", "=https", "--proto-redir", "=https", "-A", "skill-deck", "--connect-timeout", "10"], more, &[url]].concat())
}

/// The release to offer, if there is a newer one. Looks online when `force` is set or a day has passed.
pub fn check(force: bool) -> Result<Option<Release>, String> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut r: Release = load("update.json");
    if force || now.saturating_sub(r.checked) > 86_400 {
        r = parse(&fetch(LATEST, &["--max-time", "20"])?, now).ok_or("GitHub's answer could not be read.")?;
        let _ = save("update.json", &r);
    }
    Ok(newer(&r.version).then_some(r))
}

/// Downloads the installer, compares its checksum with the release's, and starts it. The installer closes this program and opens the new one.
pub fn install(r: &Release) -> Result<(), String> {
    let dir = data().join("update");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(SETUP);
    fetch(&r.url, &["--max-time", "600", "-o", &file.to_string_lossy()])?;
    let sum = checksum(&file)?;
    if sum != r.sha256 { let _ = fs::remove_file(&file); return Err("The download does not match its checksum, so it was deleted.".into()); }
    Command::new(&file).arg("--update").spawn().map(|_| ()).map_err(|e| e.to_string())
}
fn checksum(file: &Path) -> Result<String, String> {
    let out = run(system("certutil.exe"), &["-hashfile", &file.to_string_lossy(), "SHA256"])?;
    // The other lines are in the language of Windows.
    String::from_utf8_lossy(&out).lines().map(|l| l.replace(' ', "")).find(|l| l.len() == 64 && l.chars().all(|c| c.is_ascii_hexdigit())).map(|l| l.to_lowercase()).ok_or("No checksum".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn answer(tag: &str, url: &str, digest: &str) -> Vec<u8> {
        serde_json::json!({ "tag_name": tag, "assets": [{ "name": "other.zip" }, { "name": SETUP, "browser_download_url": url, "digest": digest }] }).to_string().into_bytes()
    }
    #[test] fn versions() {
        assert!(newer("v99.0.0") && newer("99.0.0") && !newer(VERSION) && !newer("0.0.9") && !newer("99.0") && !newer("99.0.0-beta") && !newer(""));
        assert!(number("0.10.0") > number("0.9.9"));
    }
    #[test] fn only_our_installer_is_accepted() {
        let (url, sum) = (format!("{FILES}v1.2.3/{SETUP}"), format!("sha256:{}", "a".repeat(64)));
        assert_eq!(parse(&answer("v1.2.3", &url, &sum), 5).unwrap().version, "1.2.3");
        assert!(parse(&answer("v1.2.3", "https://example.com/SkillDeckSetup.exe", &sum), 5).is_none());
        assert!(parse(&answer("v1.2.4", &url, &sum), 5).is_none());
        assert!(parse(&answer("v1.2.3", &url, "sha256:abc"), 5).is_none());
        assert!(parse(b"{}", 5).is_none() && parse(b"<html>", 5).is_none());
    }
    #[test] fn checksums() {
        let f = env::temp_dir().join(format!("skill-deck-sum-{}", std::process::id()));
        fs::write(&f, "abc").unwrap();
        let s = checksum(&f);
        fs::remove_file(&f).unwrap();
        assert_eq!(s.unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
