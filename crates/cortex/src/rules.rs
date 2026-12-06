//! Builds AGENTS.md, the one-file rules for agent tools without subagents
use std::fmt::Write;

pub static CORE: &str = include_str!("../../../brain/core.md");

macro_rules! agent {
    ($name: literal) => {
        (
            $name,
            include_str!(concat!("../../../brain/agents/", $name, ".md")),
        )
    };
}

// Specialists in the order AGENTS.md lists them
static AGENTS: [(&str, &str); 4] = [
    agent!("librarian"),
    agent!("reader"),
    agent!("file-reader"),
    agent!("auditor"),
];

pub fn agents_md() -> String {
    let (rules, footer) = CORE.rsplit_once("\n---\n").unwrap_or((CORE, ""));
    let mut out = String::from(rules.trim_end());
    out.push_str(
        "\n\n## Roles\n\nIn tools without subagents, you play every role below yourself.\n",
    );
    for (name, file) in AGENTS {
        let body = strip_frontmatter(file).trim().replace("\n##", "\n###");
        writeln!(out, "\n## Role: {name}\n\n{body}").expect("writing to a String never fails");
    }
    if !footer.is_empty() {
        writeln!(out, "\n---\n{}", footer.trim()).expect("writing to a String never fails");
    }
    out
}

fn strip_frontmatter(file: &str) -> &str {
    file.strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map_or(file, |(_, body)| body)
}

#[cfg(test)]
mod test {
    use crate::rules::{agents_md, strip_frontmatter};

    // ENGRAM_BLESS=1 cargo test -p cortex rewrites brain/AGENTS.md
    #[test]
    fn agents_md_is_current() {
        let built = agents_md();
        if std::env::var_os("ENGRAM_BLESS").is_some() {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../brain/AGENTS.md");
            std::fs::write(path, &built).unwrap();
            return;
        }
        assert!(
            built == include_str!("../../../brain/AGENTS.md"),
            "brain/AGENTS.md is stale: run ENGRAM_BLESS=1 cargo test -p cortex"
        );
    }

    #[test]
    fn files_without_frontmatter_comes_back_whole() {
        assert_eq!(strip_frontmatter("# Title\n"), "# Title\n");
        assert_eq!(strip_frontmatter("---\nname: x\n"), "---\nname: x\n");
    }

    #[test]
    fn footer_stays_last() {
        let built = agents_md();
        assert!(built.trim_end().ends_with("Licensed CC BY-SA 4.0."));
        assert!(built.find("## Role: auditor") < built.find("Adapted from"));
    }
}
