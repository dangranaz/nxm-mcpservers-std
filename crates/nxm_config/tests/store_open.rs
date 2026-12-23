mod common;

use nxm_config::{Config, ConfigStore, FileConfigStore};

#[test]
fn open_creates_defaults() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let store = FileConfigStore::open(tmp.path())?;

    assert_eq!(*store.current(), Config::default());
    assert!(common::config_file(tmp.path()).is_file());

    Ok(())
}
