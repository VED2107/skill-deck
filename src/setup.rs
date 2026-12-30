//! Install and uninstall for the current user. No administrator rights; the bridge plugin travels inside the program.
use crate::core::{data, home};
use std::{env, fs, io, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};

const BRIDGE: [(&str, &str); 4] = [
    (".claude-plugin/plugin.json", include_str!("../bridge/.claude-plugin/plugin.json")),
    (".claude-plugin/marketplace.json", include_str!("../bridge/.claude-plugin/marketplace.json")),
    ("hooks/hooks.json", include_str!("../bridge/hooks/hooks.json")),
    ("hooks/register.ts", include_str!("../bridge/hooks/register.ts")),
];
const APPS: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\SkillDeck";

const DESKTOP: &str = "(Join-Path ([Environment]::GetFolderPath('Desktop')) 'Skill Deck.lnk')";

fn run(program: &Path, args: &[&str]) -> Result<(), String> {
    let o = Command::new(program).args(args).creation_flags(0x0800_0000).output().map_err(|e| format!("{}: {e}", program.display()))?;
    if o.status.success() { return Ok(()); }
    Err(format!("{} {}\n{}{}", program.display(), args.join(" "), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}
/// Claude Code's program: on the PATH, in an npm folder on the PATH, or where its own installer puts it.
pub fn claude() -> Result<PathBuf, String> {
    let npm = |d: PathBuf| d.join("node_modules/@anthropic-ai/claude-code/bin/claude.exe");
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path).flat_map(|d| [d.join("claude.exe"), npm(d)]).chain([home().join(".local/bin/claude.exe"), npm(home().join("AppData/Roaming/npm"))])
        .find(|p| p.is_file()).ok_or("Claude Code was not found. Install it from https://claude.com/claude-code, then run this setup again.".into())
}
fn powershell(script: &str) -> Result<(), String> { run(Path::new("powershell"), &["-NoProfile", "-Command", script]) }
/// Close a running copy, except this process, so an update does not leave the old version behind the shortcut.
fn stop(exe: &Path) { let _ = powershell(&format!("Get-Process skill-deck -ErrorAction SilentlyContinue | Where-Object {{ $_.Path -eq {} -and $_.Id -ne {} }} | Stop-Process -Force", quote(exe), std::process::id())); }
fn quote(p: &Path) -> String { format!("'{}'", p.display().to_string().replace('\'', "''")) }
fn start_menu() -> PathBuf { home().join("AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Skill Deck.lnk") }

pub fn install() -> Result<PathBuf, String> {
    let io = |e: io::Error| e.to_string();
    let claude = claude()?; // before anything is written
    let (dir, exe) = (data(), data().join("skill-deck.exe"));
    fs::create_dir_all(&dir).map_err(io)?;
    let me = env::current_exe().map_err(io)?;
    if me != exe {
        stop(&exe);
        // A running copy cannot be overwritten, but Windows lets it be renamed.
        let old = dir.join("skill-deck.old.exe");
        let _ = fs::remove_file(&old);
        if exe.exists() { fs::rename(&exe, &old).map_err(io)?; }
        fs::copy(&me, &exe).map_err(io)?;
    }
    for (name, text) in BRIDGE {
        let p = dir.join("bridge").join(name);
        fs::create_dir_all(p.parent().unwrap()).map_err(io)?;
        fs::write(p, text).map_err(io)?;
    }
    // Windows knows where the desktop is; OneDrive often moves it.
    powershell(&format!("foreach ($l in {}, {DESKTOP}) {{ $s=(New-Object -ComObject WScript.Shell).CreateShortcut($l); $s.TargetPath={}; $s.Description='Pick Claude Code skills'; $s.Save() }}", quote(&start_menu()), quote(&exe)))?;
    let reg = Path::new("reg");
    for (k, v) in [("DisplayName", "Skill Deck".to_string()), ("DisplayVersion", env!("CARGO_PKG_VERSION").into()), ("Publisher", "Snowbros".into()), ("DisplayIcon", exe.display().to_string()), ("UninstallString", format!("\"{}\" --uninstall", exe.display()))] {
        run(reg, &["add", APPS, "/v", k, "/d", &v, "/f"])?;
    }
    let bridge = dir.join("bridge").display().to_string().replace('\\', "/");
    let _ = run(&claude, &["plugin", "marketplace", "remove", "skill-deck"]);
    run(&claude, &["plugin", "marketplace", "add", &bridge])?;
    run(&claude, &["plugin", "install", "skill-deck@skill-deck"])?;
    Ok(exe)
}

/// Removes the program, its shortcuts and the bridge. Favorites, presets and defaults stay unless `everything` is set.
pub fn uninstall(everything: bool) -> Result<(), String> {
    if let Ok(claude) = claude() {
        let _ = run(&claude, &["plugin", "uninstall", "skill-deck@skill-deck"]);
        let _ = run(&claude, &["plugin", "marketplace", "remove", "skill-deck"]);
    }
    let _ = fs::remove_file(start_menu());
    let _ = powershell(&format!("Remove-Item -LiteralPath {DESKTOP}"));
    crate::win::set_start_at_sign_in(false);
    let _ = run(Path::new("reg"), &["delete", APPS, "/f"]);
    let dir = data();
    stop(&dir.join("skill-deck.exe"));
    for d in ["bridge", "sessions", "queue", "state", "model", "effort", "touched", "graphs", "say", "activity", "listing", "context", "update"] { let _ = fs::remove_dir_all(dir.join(d)); }
    for f in ["index.json", "open.txt", "update.json", "setup-error.txt", "skill-deck.old.exe"] { let _ = fs::remove_file(dir.join(f)); }
    if everything { for f in ["config.json", "defaults.json"] { let _ = fs::remove_file(dir.join(f)); } }
    // A program cannot delete its own file, so a short-lived shell does it after this process ends.
    let exe = dir.join("skill-deck.exe");
    let script = format!("Wait-Process -Id {} -ErrorAction SilentlyContinue; Remove-Item -LiteralPath {}; if (-not (Get-ChildItem -LiteralPath {} -Force)) {{ Remove-Item -LiteralPath {} }}", std::process::id(), quote(&exe), quote(&dir), quote(&dir));
    Command::new("powershell").args(["-NoProfile", "-Command", &script]).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
    Ok(())
}
