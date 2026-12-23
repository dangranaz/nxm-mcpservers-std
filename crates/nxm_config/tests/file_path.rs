use nxm_config::{PRODUCT_NAME, config_path};
use std::path::PathBuf;

#[test]
fn config_path_is_under_dot_nxm_config() {
    let home = PathBuf::from("/home/user");
    let path = config_path(&home);
    let expected = home
        .join(".nxm")
        .join("config")
        .join(format!("{PRODUCT_NAME}.toml"));
    assert_eq!(path, expected);
}
