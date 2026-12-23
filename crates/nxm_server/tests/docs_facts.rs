//! Documentation facts: README numbers equal public constants, crate versions
//! match Cargo.toml and CHANGELOG, ITA/ENG structure is aligned.
//!
//! All values are read from the source constants, never hard-coded.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use nxm_auth::JWKS_REFRESH_MIN_INTERVAL;
use nxm_config::Config;
use nxm_server::{HEADER_READ_TIMEOUT, MAX_CONNECTIONS, MAX_HTTP_BODY_BYTES, REQUEST_TIMEOUT};

const WORKSPACE_ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn workspace_root() -> Result<PathBuf, Box<dyn Error>> {
    let manifest_dir = PathBuf::from(WORKSPACE_ROOT);
    let root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .ok_or("workspace root not found above the crate manifest directory")?;
    Ok(root.to_path_buf())
}

fn read_file(path: &Path) -> Result<String, Box<dyn Error>> {
    Ok(fs::read_to_string(path)?)
}

fn count_headings(content: &str) -> usize {
    content.lines().filter(|l| l.starts_with('#')).count()
}

fn find_relative_links(content: &str) -> Vec<String> {
    let mut links = Vec::new();
    for line in content.lines() {
        let mut start = 0;
        while let Some(idx) = line[start..].find("](") {
            let after = &line[start + idx + 2..];
            if let Some(end) = after.find(')') {
                let target = &after[..end];
                if !target.starts_with("http://") && !target.starts_with("https://") {
                    links.push(target.to_string());
                }
            }
            start += idx + 2;
        }
    }
    links
}

/// R1: README numbers equal public constants.
#[test]
fn readme_numbers_match_constants() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let ita = read_file(&root.join("README_ITA.md"))?;
    let eng = read_file(&root.join("README_ENG.md"))?;

    let request_timeout_secs = REQUEST_TIMEOUT.as_secs();
    let header_read_timeout_secs = HEADER_READ_TIMEOUT.as_secs();
    let body_mib = MAX_HTTP_BODY_BYTES / (1024 * 1024);
    let jwks_refresh_secs = JWKS_REFRESH_MIN_INTERVAL.as_secs();
    let default_bind = Config::default().http.bind;

    let mc = MAX_CONNECTIONS;
    let ita_phrases = [
        format!("entro {request_timeout_secs} secondi ricevono `408 Request Timeout`"),
        format!("al massimo {mc} connessioni simultanee (`MAX_CONNECTIONS`)"),
        format!("entro {header_read_timeout_secs} secondi (`HEADER_READ_TIMEOUT`)"),
        format!("limite del corpo della richiesta ({body_mib} MiB)"),
        format!("almeno {jwks_refresh_secs} secondi tra un download e l'altro"),
        format!("(default `{default_bind}`)"),
    ];
    let eng_phrases = [
        format!("within {request_timeout_secs} seconds receive `408 Request Timeout`"),
        format!("at most {mc} simultaneous connections (`MAX_CONNECTIONS`)"),
        format!("within {header_read_timeout_secs} seconds (`HEADER_READ_TIMEOUT`)"),
        format!("request body size limit ({body_mib} MiB)"),
        format!("at least {jwks_refresh_secs} seconds between downloads"),
        format!("(default `{default_bind}`)"),
    ];
    for phrase in &ita_phrases {
        assert!(
            ita.contains(phrase.as_str()),
            "README_ITA.md lacks: {phrase}"
        );
    }
    for phrase in &eng_phrases {
        assert!(
            eng.contains(phrase.as_str()),
            "README_ENG.md lacks: {phrase}"
        );
    }

    Ok(())
}

/// R2: Crate versions match Cargo.toml, first CHANGELOG `## `, and CONTEXT.md.
#[test]
fn crate_versions_match() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let crates_dir = root.join("crates");
    let entries = fs::read_dir(&crates_dir)?;
    let mut crate_names = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir()
            && path.join("Cargo.toml").is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
        {
            crate_names.push(name.to_string());
        }
    }
    crate_names.sort();

    let context_path = root.join("CONTEXT.md");
    let context = if context_path.is_file() {
        Some(read_file(&context_path)?)
    } else {
        None
    };

    for crate_name in &crate_names {
        let crate_dir = crates_dir.join(crate_name);
        let manifest: toml::Value = toml::from_str(&read_file(&crate_dir.join("Cargo.toml"))?)?;
        let version = manifest
            .get("package")
            .and_then(|p| p.get("version"))
            .and_then(|v| v.as_str())
            .ok_or(format!("{crate_name}: no version in Cargo.toml"))?;

        // First `## ` of CHANGELOG.md
        let changelog = read_file(&crate_dir.join("CHANGELOG.md"))?;
        let mut first_version: Option<&str> = None;
        for line in changelog.lines() {
            if line.starts_with("## ") {
                let rest = line.trim_start_matches("## ").trim();
                // Format: "0.11.0 - 2026-12-20" or "0.11.0"
                first_version = rest.split(' ').next();
                break;
            }
        }
        let first_version =
            first_version.ok_or(format!("{crate_name}: no `## ` in CHANGELOG.md"))?;
        assert_eq!(
            version, first_version,
            "{crate_name}: Cargo.toml version {version} != CHANGELOG first `## ` {first_version}"
        );

        // CONTEXT.md: every "`<crate>` (v…)" mention carries the current version.
        if let Some(context) = &context {
            let marker = format!("`{crate_name}` (v");
            let mentions: Vec<&str> = context
                .match_indices(marker.as_str())
                .filter_map(|(at, _)| context[at + marker.len()..].split(')').next())
                .collect();
            assert!(!mentions.is_empty(), "CONTEXT.md never mentions {marker}…)");
            for found in mentions {
                assert_eq!(
                    found, version,
                    "CONTEXT.md says {crate_name} v{found}, Cargo.toml says {version}"
                );
            }
        }
    }

    Ok(())
}

/// R3: ITA/ENG structure equal and links valid in the six doc files.
#[test]
fn docs_structure_and_links() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let doc_files = [
        "README_ITA.md",
        "README_ENG.md",
        "docs/README_ITA.md",
        "docs/README_ENG.md",
        "docs/dev/README_ITA.md",
        "docs/dev/README_ENG.md",
    ];

    let mut heading_counts = Vec::new();
    for name in &doc_files {
        let path = root.join(name);
        if !path.is_file() {
            continue;
        }
        let content = read_file(&path)?;
        heading_counts.push((name.to_string(), count_headings(&content)));

        // Relative links must point to existing files (relative to the doc file's directory)
        let base = path.parent().unwrap_or(&root);
        for link in find_relative_links(&content) {
            let target = base.join(&link);
            assert!(
                target.is_file(),
                "{name}: link {link} does not resolve to an existing file ({:?})",
                target
            );
        }
    }

    // ITA/ENG pairs must have the same number of headings
    let pairs = [
        ("README_ITA.md", "README_ENG.md"),
        ("docs/README_ITA.md", "docs/README_ENG.md"),
        ("docs/dev/README_ITA.md", "docs/dev/README_ENG.md"),
    ];
    for (ita, eng) in &pairs {
        let ita_count = heading_counts
            .iter()
            .find(|(n, _)| n == ita)
            .map(|(_, c)| *c)
            .unwrap_or(0);
        let eng_count = heading_counts
            .iter()
            .find(|(n, _)| n == eng)
            .map(|(_, c)| *c)
            .unwrap_or(0);
        assert_eq!(
            ita_count, eng_count,
            "{ita} ({ita_count} headings) != {eng} ({eng_count} headings)"
        );
    }

    Ok(())
}

/// `README.md` is what GitHub and GitLab show on the project page: it must be
/// exactly the English README, so the two cannot drift apart.
#[test]
fn readme_md_equals_english_readme() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let readme = read_file(&root.join("README.md"))?;
    let english = read_file(&root.join("README_ENG.md"))?;
    assert!(!english.is_empty(), "README_ENG.md is empty");
    assert_eq!(readme, english, "README.md differs from README_ENG.md");
    Ok(())
}

/// Dev-dependency check: nxm_auth and nxm_config are normal deps of nxm_server;
/// toml is already in dev-dependencies.
#[test]
fn nxm_server_dev_dependencies() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let manifest: toml::Value =
        toml::from_str(&read_file(&root.join("crates/nxm_server/Cargo.toml"))?)?;

    let deps = manifest
        .get("dependencies")
        .ok_or("nxm_server: no [dependencies]")?;
    assert!(
        deps.get("nxm_auth").is_some(),
        "nxm_server: nxm_auth missing from [dependencies]"
    );
    assert!(
        deps.get("nxm_config").is_some(),
        "nxm_server: nxm_config missing from [dependencies]"
    );

    let dev_deps = manifest
        .get("dev-dependencies")
        .ok_or("nxm_server: no [dev-dependencies]")?;
    assert!(
        dev_deps.get("toml").is_some(),
        "nxm_server: toml missing from [dev-dependencies]"
    );

    Ok(())
}
