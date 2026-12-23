use nxm_config::user_home;
use std::env;

#[test]
fn user_home_matches_home_env() -> Result<(), Box<dyn std::error::Error>> {
    let home_env = env::var_os("HOME").ok_or("HOME environment variable not set")?;
    let home_path = user_home()?;
    assert_eq!(home_path, std::path::PathBuf::from(home_env));
    Ok(())
}
