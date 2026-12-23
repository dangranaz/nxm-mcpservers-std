use nxm_config::{Config, workspace_dir};
use tempfile::tempdir;

#[test]
fn expands_tilde_and_keeps_absolute() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();
    let mut config = Config::default();

    config.workspace.dir = "~".to_owned();
    assert_eq!(workspace_dir(home, &config), home);

    config.workspace.dir = "~/a/b".to_owned();
    assert_eq!(workspace_dir(home, &config), home.join("a/b"));

    let absolute = home.join("absolute/workspace");
    config.workspace.dir = absolute.to_string_lossy().into_owned();
    assert_eq!(workspace_dir(home, &config), absolute);

    Ok(())
}
