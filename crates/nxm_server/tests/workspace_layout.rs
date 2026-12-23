//! Structural checks for the workspace scaffold.
//!
//! These tests read the root `Cargo.toml`, the per-crate manifests and the
//! filesystem layout. They fail if a standard profile goes missing or changes,
//! if the workspace lints are not declared or not inherited, or if the layout
//! drifts away from the agreed design.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use toml::Value;

const CRATES: [&str; 4] = ["config", "logs", "auth", "server"];

fn workspace_root() -> Result<PathBuf, Box<dyn Error>> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .ok_or("workspace root not found above the crate manifest directory")?;
    Ok(root.to_path_buf())
}

fn read_toml(path: &Path) -> Result<Value, Box<dyn Error>> {
    let content = fs::read_to_string(path)?;
    let table: toml::Table = content.parse()?;
    Ok(Value::Table(table))
}

fn get<'a>(value: &'a Value, key: &str) -> Result<&'a Value, Box<dyn Error>> {
    value
        .get(key)
        .ok_or_else(|| format!("missing key `{key}`").into())
}

#[test]
fn standard_profiles_match_workspace_standard() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let manifest = read_toml(&root.join("Cargo.toml"))?;
    let profile = get(&manifest, "profile")?;

    let dev = get(profile, "dev")?;
    assert_eq!(get(dev, "opt-level")?, &Value::Integer(0));
    assert_eq!(
        get(dev, "debug")?,
        &Value::String("line-tables-only".to_owned())
    );
    assert_eq!(get(dev, "incremental")?, &Value::Boolean(true));

    let dev_dependencies = get(get(dev, "package")?, "*")?;
    assert_eq!(get(dev_dependencies, "opt-level")?, &Value::Integer(2));

    let release = get(profile, "release")?;
    assert_eq!(get(release, "opt-level")?, &Value::Integer(3));
    assert_eq!(get(release, "lto")?, &Value::String("thin".to_owned()));
    assert_eq!(get(release, "codegen-units")?, &Value::Integer(1));
    assert_eq!(get(release, "strip")?, &Value::String("symbols".to_owned()));

    let profiling = get(profile, "profiling")?;
    assert_eq!(
        get(profiling, "inherits")?,
        &Value::String("release".to_owned())
    );
    assert_eq!(get(profiling, "debug")?, &Value::Boolean(true));
    assert_eq!(get(profiling, "strip")?, &Value::Boolean(false));

    let bench = get(profile, "bench")?;
    assert_eq!(get(bench, "debug")?, &Value::Integer(1));

    Ok(())
}

#[test]
fn workspace_lints_are_declared_and_inherited() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let manifest = read_toml(&root.join("Cargo.toml"))?;
    let lints = get(get(&manifest, "workspace")?, "lints")?;

    assert_eq!(
        get(get(lints, "rust")?, "unsafe_code")?.as_str(),
        Some("forbid")
    );
    for lint in [
        "unwrap_used",
        "expect_used",
        "panic",
        "todo",
        "unimplemented",
        "dbg_macro",
        "print_stdout",
        "print_stderr",
    ] {
        assert_eq!(
            get(get(lints, "clippy")?, lint)?.as_str(),
            Some("deny"),
            "clippy::{lint} must be denied at workspace level"
        );
    }

    for member in CRATES {
        let crate_manifest = read_toml(
            &root
                .join("crates")
                .join(format!("nxm_{member}"))
                .join("Cargo.toml"),
        )?;
        assert_eq!(
            get(get(&crate_manifest, "lints")?, "workspace")?.as_bool(),
            Some(true),
            "crate `{member}` must inherit the workspace lints"
        );
    }

    Ok(())
}

#[test]
fn workspace_layout_matches_design() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let root_manifest = read_toml(&root.join("Cargo.toml"))?;
    let members = get(get(&root_manifest, "workspace")?, "members")?
        .as_array()
        .ok_or("workspace.members must be an array")?;
    assert!(
        members
            .iter()
            .any(|member| member.as_str() == Some("crates/*")),
        "workspace.members must include `crates/*`"
    );

    for member in CRATES {
        let crate_name = format!("nxm_{member}");
        let dir = root.join("crates").join(&crate_name);
        assert!(dir.is_dir(), "missing crate directory {}", dir.display());
        assert!(
            dir.join("src/lib.rs").is_file(),
            "missing src/lib.rs in {crate_name}"
        );

        let manifest = read_toml(&dir.join("Cargo.toml"))?;
        assert_eq!(
            get(get(&manifest, "package")?, "name")?.as_str(),
            Some(crate_name.as_str())
        );

        let has_main = dir.join("src/main.rs").is_file();
        assert_eq!(
            has_main,
            member == "server",
            "src/main.rs only in the server crate"
        );

        assert!(
            dir.join("CHANGELOG.md").is_file(),
            "missing CHANGELOG.md in {crate_name}"
        );
        assert!(
            get(get(&manifest, "package")?, "version")?
                .as_str()
                .is_some(),
            "{crate_name} must declare its own version (not inherited)"
        );
    }

    Ok(())
}

#[test]
fn server_main_is_thin() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let main_rs = fs::read_to_string(root.join("crates/nxm_server/src/main.rs"))?;
    assert!(
        main_rs.lines().count() <= 20,
        "src/main.rs must stay at or below 20 lines"
    );
    assert!(
        main_rs.contains("nxm_server::"),
        "src/main.rs must only delegate to the library crate"
    );

    Ok(())
}
