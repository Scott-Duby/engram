use std::env;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::{rules, vault};

const MARKETPLACE: &str = "Scott-Duby/engram";
const PLUGIN: &str = "engram@engram";

/// Adds the Engram marketplace to Claude Code and installs the plugin; safe to rerun
pub fn claude_code() -> Result<()> {
    run_claude(&["plugin", "marketplace", "add", MARKETPLACE])?;
    run_claude(&["plugin", "install", PLUGIN, "--scope", "user"])
}

// The core rules with the owner's vault path filled in
pub fn fill_core(vault: &Path) -> String {
    rules::CORE.replace("{{VAULT_PATH}}", &vault.display().to_string())
}

// What to append so claude_md imports `import`; None when it already does
fn import_addition(claude_md: &str, import: &str) -> Option<String> {
    if claude_md.lines().any(|line| line.trim() == import) {
        return None;
    }

    // File with no ending newline would attach import to the last line
    let sep = if claude_md.is_empty() || claude_md.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    Some(format!("{sep}{import}\n"))
}

// Write the generated core to ~/.config/engram/core.md and imports it with CLAUDE.md; safe to rerun
pub fn core_rules(vault: &Path) -> Result<()> {
    let core = vault::config_file()?.with_file_name("core.md");
    make_parent(&core)?;
    fs::write(&core, fill_core(vault))
        .with_context(|| format!("couldn't write {}", core.display()))?;

    let claude_md = claude_dir()?.join("CLAUDE.md");
    let existing = match fs::read_to_string(&claude_md) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(e).with_context(|| format!("couldn't read {}", claude_md.display()));
        }
    };

    // shortcut: an import path with spaces (a Windows home like C:\Users\John Smith) is untested; check it in the Windows check
    let import = format!("@{}", core.display());
    if let Some(text) = import_addition(&existing, &import) {
        make_parent(&claude_md)?;

        // No rewrites, append only
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&claude_md)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .with_context(|| {
                format!("couldn't add the Engram import to {}", claude_md.display())
            })?;
    }

    Ok(())
}

fn claude_dir() -> Result<PathBuf> {
    match env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty()) {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => Ok(dirs::home_dir()
            .context("couldn't find the home folder")?
            .join(".claude")),
    }
}

fn make_parent(file: &Path) -> Result<()> {
    let dir = file.parent().context("path has no parent folder")?;
    fs::create_dir_all(dir).with_context(|| format!("couldn't create {}", dir.display()))
}

// shortcut: finds `claude` by plain name, which misses an npm `claude.cmd` on Windows; upgrade when the Windows check runs
fn run_claude(args: &[&str]) -> Result<()> {
    let out = Command::new("claude")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .context("couldn't run `claude`; install Claude Code first")?;
    if !out.status.success() {
        bail!(
            "`claude {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

/// True when a file named `name` (plus `.exe` on Windows) sits in a PATH folder
pub fn on_path(name: &str, path: Option<&OsStr>) -> bool {
    let file = format!("{name}{}", env::consts::EXE_SUFFIX);
    path.is_some_and(|p| env::split_paths(p).any(|dir| dir.join(&file).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn on_path_finds_files_only() {
        let has = tempfile::tempdir().unwrap();
        let empty = tempfile::tempdir().unwrap();
        let exe = format!("brain{}", env::consts::EXE_SUFFIX);
        fs::write(has.path().join(&exe), "").unwrap();
        fs::create_dir(empty.path().join(&exe)).unwrap();

        let both = env::join_paths([empty.path(), has.path()]).unwrap();
        let only_empty = env::join_paths([empty.path()]).unwrap();

        assert!(on_path("brain", Some(&both)));
        assert!(
            !on_path("brain", Some(&only_empty)),
            "a folder named brain is not the program"
        );
        assert!(!on_path("brain", None));
    }

    #[test]
    fn core_gets_the_vault_path() {
        assert!(
            rules::CORE.contains("{{VAULT_PATH}}"),
            "core.md lost its placeholder"
        );
        let core = fill_core(Path::new("/vaults/Brain"));
        assert!(!core.contains("{{VAULT_PATH}}"));
        assert!(core.contains("`/vaults/Brain`"));
    }

    #[test]
    fn import_is_added_once() {
        let line = "@/home/x/.config/engram/core.md";
        let added = format!("{line}\n");
        assert_eq!(import_addition("", line), Some(added.clone()));
        assert_eq!(import_addition("# Mine\n{line}\n", line), Some(added));
        assert_eq!(
            import_addition(&format!("{line}  \n"), line),
            None,
            "stray spaces still count as imported",
        );
    }

    #[test]
    fn import_starts_on_its_own_line() {
        assert_eq!(
            import_addition("# Mine", "@/c.md"),
            Some("\n@/c.md\n".to_string())
        );
    }
}
