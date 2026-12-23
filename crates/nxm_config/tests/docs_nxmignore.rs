//! R13: the documentation quotes the `.nxmignore` header exactly as the code writes it.

use nxm_config::NXMIGNORE_HEADER;

#[test]
fn docs_quote_nxmignore_header() -> Result<(), Box<dyn std::error::Error>> {
    let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    for lang in ["ENG", "ITA"] {
        let content = std::fs::read_to_string(repo_root.join(format!("docs/README_{lang}.md")))?;
        assert!(
            content.contains(NXMIGNORE_HEADER),
            "docs/README_{lang}.md must quote NXMIGNORE_HEADER verbatim"
        );
    }
    Ok(())
}
