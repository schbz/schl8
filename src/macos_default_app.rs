//! Register Schl8 as the default handler for the file types it opens.
//!
//! Finder's Get Info → "Open with:" → "Change All…" does this manually,
//! per type; this is the same thing through LaunchServices, so Help →
//! "Install & Default Editor…" can offer one click for all of them.
//!
//! Only file *associations* are touched — no system settings, no
//! privileged operations. Any of it is undone in Finder the same way it
//! would be for any other app.

use std::ffi::c_void;

use anyhow::{anyhow, Result};
use objc2_foundation::NSString;

/// Bundle identifier declared by `scripts/bundle.sh`.
const BUNDLE_ID: &str = "com.functiondesk.schl8";

/// `kLSRolesAll` — Schl8 is registered as an Editor for these types.
const LS_ROLES_ALL: u32 = 0xFFFF_FFFF;

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn LSSetDefaultRoleHandlerForContentType(
        in_content_type: *const c_void,
        in_role: u32,
        in_handler_bundle_id: *const c_void,
    ) -> i32;
}

/// The two families a user might want Schl8 to own separately.
///
/// Encrypted files are Schl8's reason to exist and almost nobody has
/// another editor for them. Plain `.txt` and `.md` are a different
/// decision: taking them over replaces whatever editor the user already
/// uses for ordinary text, and is the choice people actually hesitate
/// over. So the two are offered independently rather than as one
/// all-or-nothing button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeGroup {
    /// `.gpg`, `.pgp`, `.asc` — including encrypted folder archives.
    Encrypted,
    /// `.md` and `.txt`.
    Plain,
}

/// The types Schl8 can be made default for: (UTI, human label, group).
/// The `com.functiondesk.schl8.*` UTIs are the ones the bundle
/// exports for OpenPGP files (macOS ships none).
pub const HANDLED_TYPES: &[(&str, &str, TypeGroup)] = &[
    (
        "com.functiondesk.schl8.gpg",
        "Encrypted files (.gpg, .pgp)",
        TypeGroup::Encrypted,
    ),
    (
        "com.functiondesk.schl8.asc",
        "Armored files (.asc)",
        TypeGroup::Encrypted,
    ),
    (
        "net.daringfireball.markdown",
        "Markdown (.md)",
        TypeGroup::Plain,
    ),
    // `public.plain-text` is a *parent* type: `.txt` is exactly it, but
    // text-like files with no more specific handler of their own (.log,
    // .text, …) fall through to whoever owns it. The dialog says so.
    ("public.plain-text", "Plain text (.txt)", TypeGroup::Plain),
];

/// Make Schl8 the default application for `uti`.
///
/// Requires the app bundle to be installed (LaunchServices resolves the
/// bundle id); running from `cargo run` will fail with an OS error.
pub fn set_default_for(uti: &str) -> Result<()> {
    // NSString is toll-free bridged to CFStringRef.
    let uti_ns = NSString::from_str(uti);
    let bundle_ns = NSString::from_str(BUNDLE_ID);
    let status = unsafe {
        LSSetDefaultRoleHandlerForContentType(
            (&*uti_ns as *const NSString).cast(),
            LS_ROLES_ALL,
            (&*bundle_ns as *const NSString).cast(),
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(anyhow!(
            "LaunchServices refused {uti} (status {status}) — is Schl8.app \
             installed in /Applications?"
        ))
    }
}

/// Make Schl8 the default for every type in `group`. Returns the list
/// of failures (empty on full success) so the caller can report exactly
/// which types didn't take.
pub fn set_default_for_group(group: TypeGroup) -> Vec<String> {
    HANDLED_TYPES
        .iter()
        .filter(|(_, _, g)| *g == group)
        .filter_map(|(uti, label, _)| set_default_for(uti).err().map(|e| format!("{label}: {e}")))
        .collect()
}

/// The extensions a group covers, for messages.
pub fn group_extensions(group: TypeGroup) -> &'static str {
    match group {
        TypeGroup::Encrypted => ".gpg, .pgp, and .asc",
        TypeGroup::Plain => ".md and .txt",
    }
}
