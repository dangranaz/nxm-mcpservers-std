use nxm_config::{Config, ConfigStore, FileConfigStore};
use std::sync::Arc;

#[test]
fn usable_as_trait_object() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let store = FileConfigStore::open(tmp.path())?;

    let as_ref: &dyn ConfigStore = &store;
    assert_eq!(*as_ref.current(), Config::default());

    let as_arc: Arc<dyn ConfigStore> = Arc::new(FileConfigStore::open(tmp.path())?);
    assert_eq!(*as_arc.current(), Config::default());
    let _rx = as_arc.subscribe();
    let _ = as_arc.reload()?;

    Ok(())
}
