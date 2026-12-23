//! Typed configuration for `nxm-mcpservers-std`.

mod error;
mod file;
mod model;
mod parse;
mod store;
mod validate;
mod watch;
mod workspace;

pub use error::ConfigError;
pub use file::{MAX_CONFIG_BYTES, PRODUCT_NAME, config_path, load, load_or_create, user_home};
pub use model::{
    AuthConfig, Config, HttpConfig, LoggingConfig, MAX_REQUIRED_SCOPES, ServerConfig,
    WorkspaceConfig,
};
pub use store::{ConfigStore, FileConfigStore, ReloadOutcome};
pub use watch::{ConfigWatcher, RELOAD_DEBOUNCE, watch};
pub use workspace::{NXMIGNORE_FILE, NXMIGNORE_HEADER, ensure_workspace, workspace_dir};
