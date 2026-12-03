use std::fs;
use std::path::{Path, PathBuf};
use xtask::{docs, oracles};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn header(name: &str) -> docs::Source {
    let text = fs::read_to_string(root().join("docs").join(name)).unwrap();
    docs::source(&text).unwrap()
}

#[test]
fn songlengths_copy_names_its_hvsc_source_release_and_fetch_date() {
    let src = header("Songlengths_format.txt");

    assert_eq!(
        src.url,
        "https://www.hvsc.c64.org/download/C64Music/DOCUMENTS/Songlengths.faq"
    );
    assert!(src.version.contains("HVSC #85"), "{}", src.version);
    assert_eq!(src.fetched, "2026-12-02");
}

#[test]
fn vice_dump_copy_matches_the_pinned_vice_version() {
    let pins = oracles::load(&root().join("verification/oracles.toml")).unwrap();

    let src = header("VICE_sound_dump_format.txt");

    assert_eq!(src.url, "https://vice-emu.sourceforge.io/vice_6.html");
    assert!(
        src.version.contains(&format!("VICE {}", pins.vice.version)),
        "{}",
        src.version
    );
    assert_eq!(src.fetched, "2026-12-02");
}

#[test]
fn source_header_rejects_a_missing_fetch_date() {
    let text = "Source: https://example.org/x.txt (v1). Normative for sidra.\n";

    assert!(docs::source(text).is_err());
}

#[test]
fn agents_md_domain_docs_list_both_copies() {
    let agents = fs::read_to_string(root().join("AGENTS.md")).unwrap();
    let line = agents
        .lines()
        .find(|l| l.starts_with("Single context:"))
        .unwrap();

    assert!(line.contains("`docs/Songlengths_format.txt`"), "{line}");
    assert!(line.contains("`docs/VICE_sound_dump_format.txt`"), "{line}");
}
