//! Start-at-login via a per-user LaunchAgent.
//!
//! Enabling writes `~/Library/LaunchAgents/com.functiondesk.schl8.plist`
//! with `RunAtLoad`, pointing at the installed app binary (preferring
//! `/Applications/Schl8.app`, falling back to the current executable).
//! Disabling removes the plist. No sudo, no system domains — this is the
//! plain, user-serviceable mechanism, and deleting the file by hand is
//! always enough to undo it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const LABEL: &str = "com.functiondesk.schl8";

fn plist_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join("Library/LaunchAgents")
            .join(format!("{LABEL}.plist")),
    )
}

/// The binary the agent should launch: the installed app bundle if
/// present, else whatever is currently running.
fn launch_binary() -> Result<PathBuf> {
    let bundled = PathBuf::from("/Applications/Schl8.app/Contents/MacOS/schl8");
    if bundled.exists() {
        return Ok(bundled);
    }
    std::env::current_exe().context("could not determine the running executable")
}

/// Whether the login item is currently installed.
pub fn is_enabled() -> bool {
    plist_path().map(|p| p.exists()).unwrap_or(false)
}

/// The flag the login item launches with. At login the user wants the
/// hotkeys armed and the menu-bar item present — not an empty window in
/// the middle of whatever they were about to do.
const BACKGROUND_FLAG: &str = "--background";

/// The plist text for launching `bin` at login.
fn plist_contents(bin: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>{BACKGROUND_FLAG}</string>
    </array>
    <key>RunAtLoad</key><true/>
    <key>LimitLoadToSessionType</key><string>Aqua</string>
</dict>
</plist>
"#,
        bin.display()
    )
}

/// Install or remove the login item. Takes effect at the next login.
///
/// Deliberately *not* loaded into launchd right away. The plist says
/// `RunAtLoad`, so loading it while Schl8 is running — which is the only
/// time this setting gets toggled — launched a second copy of the app on
/// the spot. With a background start that second copy would have been an
/// invisible duplicate with its own menu-bar item.
pub fn set_enabled(enable: bool) -> Result<()> {
    let path = plist_path().context("could not determine ~/Library/LaunchAgents")?;
    if enable {
        let bin = launch_binary()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("failed to create {}", dir.display()))?;
        }
        std::fs::write(&path, plist_contents(&bin))
            .with_context(|| format!("failed to write {}", path.display()))?;
    } else if path.exists() {
        let _ = std::process::Command::new("launchctl")
            .args(["unload"])
            .arg(&path)
            .output();
        std::fs::remove_file(&path)
            .with_context(|| format!("failed to remove {}", path.display()))?;
    }
    Ok(())
}

/// Bring a login item written by an older Schl8 up to date.
///
/// Before `--background` existed the plist launched the bare binary, so
/// every boot opened a window. It is our own file under our own label;
/// rewriting it silently is better than asking the user to find and
/// re-toggle a setting they already set. Best-effort: a failure here
/// costs nothing that was not already the case.
pub fn refresh_if_stale() {
    let Some(path) = plist_path() else {
        return;
    };
    let Ok(current) = std::fs::read_to_string(&path) else {
        return;
    };
    if !current.contains(BACKGROUND_FLAG) {
        let _ = set_enabled(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The point of the login item is to come back *quietly*.
    #[test]
    fn the_login_item_starts_in_the_background() {
        let plist = plist_contents(Path::new("/Applications/Schl8.app/Contents/MacOS/schl8"));
        assert!(plist.contains("<string>--background</string>"));
        assert!(plist.contains("<key>RunAtLoad</key><true/>"));
        assert!(plist.contains(LABEL));
        // The binary comes first: launchd takes argv[0] from the array.
        let bin_at = plist.find("MacOS/schl8").unwrap();
        let flag_at = plist.find("--background").unwrap();
        assert!(bin_at < flag_at, "flag must follow the executable");
    }
}
