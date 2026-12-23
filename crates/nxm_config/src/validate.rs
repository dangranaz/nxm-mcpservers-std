use std::net::SocketAddr;
use url::Url;

use crate::Config;
use crate::model::MAX_REQUIRED_SCOPES;
/// Valid levels accepted by `[logging] level`.
const LOGGING_LEVELS: &[&str] = &["error", "warn", "info", "debug", "trace"];

impl Config {
    /// Validates the whole configuration after parsing.
    ///
    /// ```
    /// use nxm_config::Config;
    ///
    /// let config = Config::default();
    /// assert!(config.validate().is_ok());
    /// ```
    pub fn validate(&self) -> Result<(), crate::ConfigError> {
        tracing::debug!(target: "nxm_config::validate", "validating configuration");
        self.validate_logging_level()?;
        self.validate_http_bind()?;
        self.validate_server_name()?;
        self.validate_workspace_dir()?;
        self.validate_auth()?;
        self.validate_nxm_sec()?;
        tracing::debug!(target: "nxm_config::validate", "configuration is valid");
        Ok(())
    }

    fn validate_logging_level(&self) -> Result<(), crate::ConfigError> {
        if !LOGGING_LEVELS.contains(&self.logging.level.as_str()) {
            return Err(crate::ConfigError::validation("logging.level"));
        }
        Ok(())
    }

    fn validate_http_bind(&self) -> Result<(), crate::ConfigError> {
        if self.http.bind.parse::<SocketAddr>().is_err() {
            return Err(crate::ConfigError::validation("http.bind"));
        }
        Ok(())
    }

    fn validate_server_name(&self) -> Result<(), crate::ConfigError> {
        if self.server.name.is_empty() {
            return Err(crate::ConfigError::validation("server.name"));
        }
        Ok(())
    }

    fn validate_workspace_dir(&self) -> Result<(), crate::ConfigError> {
        if self.workspace.dir.is_empty() {
            return Err(crate::ConfigError::validation("workspace.dir"));
        }
        if self
            .workspace
            .dir
            .split('/')
            .any(|component| component == "..")
        {
            return Err(crate::ConfigError::validation("workspace.dir"));
        }
        let dir = self.workspace.dir.as_str();
        if dir != "~" && !dir.starts_with("~/") && !dir.starts_with('/') {
            return Err(crate::ConfigError::validation("workspace.dir"));
        }
        Ok(())
    }

    fn validate_nxm_sec(&self) -> Result<(), crate::ConfigError> {
        // nxm_sec = false is only allowed in debug builds with loopback bind
        if !self.nxm_sec {
            // Check debug build
            if !cfg!(debug_assertions) {
                return Err(crate::ConfigError::validation("nxm_sec"));
            }
            // Check loopback bind
            match self.http.bind.parse::<SocketAddr>() {
                Ok(addr) if addr.ip().is_loopback() => Ok(()),
                _ => Err(crate::ConfigError::validation("nxm_sec")),
            }
        } else {
            // nxm_sec = true: non-loopback bind requires OAuth to be configured
            match self.http.bind.parse::<SocketAddr>() {
                Ok(addr) if addr.ip().is_loopback() => Ok(()),
                _ if self.auth.is_configured() => Ok(()),
                _ => Err(crate::ConfigError::validation("http.bind")),
            }
        }
    }

    fn validate_auth(&self) -> Result<(), crate::ConfigError> {
        // Validate auth URLs if auth is configured
        if let (Some(issuer), Some(audience), Some(jwks_url)) =
            (&self.auth.issuer, &self.auth.audience, &self.auth.jwks_url)
        {
            self.validate_auth_url("auth.issuer", issuer, true)?;
            self.validate_auth_url("auth.audience", audience, false)?;
            self.validate_auth_url("auth.jwks_url", jwks_url, false)?;
        }

        // Check completeness: if any of issuer/audience/jwks_url is present, all three must be present
        let has_issuer = self.auth.issuer.is_some();
        let has_audience = self.auth.audience.is_some();
        let has_jwks_url = self.auth.jwks_url.is_some();
        if has_issuer || has_audience || has_jwks_url {
            if !has_issuer {
                return Err(crate::ConfigError::validation("auth.issuer"));
            }
            if !has_audience {
                return Err(crate::ConfigError::validation("auth.audience"));
            }
            if !has_jwks_url {
                return Err(crate::ConfigError::validation("auth.jwks_url"));
            }
        }

        // Validate required_scopes
        if !self.auth.required_scopes.is_empty() {
            if !self.auth.is_configured() {
                return Err(crate::ConfigError::validation("auth.required_scopes"));
            }
            if self.auth.required_scopes.len() > MAX_REQUIRED_SCOPES {
                return Err(crate::ConfigError::validation("auth.required_scopes"));
            }
            let mut seen = std::collections::HashSet::new();
            for scope in &self.auth.required_scopes {
                if scope.is_empty() {
                    return Err(crate::ConfigError::validation("auth.required_scopes"));
                }
                if !scope
                    .chars()
                    .all(|c| matches!(c, '!' | '#'..='[' | ']'..='~'))
                {
                    return Err(crate::ConfigError::validation("auth.required_scopes"));
                }
                if !seen.insert(scope) {
                    return Err(crate::ConfigError::validation("auth.required_scopes"));
                }
            }
        }

        Ok(())
    }

    fn validate_auth_url(
        &self,
        field: &str,
        url_str: &str,
        is_issuer: bool,
    ) -> Result<(), crate::ConfigError> {
        let url = Url::parse(url_str).map_err(|_| crate::ConfigError::validation(field))?;

        // Check scheme
        let scheme = url.scheme();
        if scheme != "https" && scheme != "http" {
            return Err(crate::ConfigError::validation(field));
        }

        // For http, check loopback host
        if scheme == "http" {
            let is_loopback = match url.host() {
                Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
                Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
                Some(url::Host::Domain(domain)) => domain == "localhost",
                None => false,
            };
            if !is_loopback {
                return Err(crate::ConfigError::validation(field));
            }
        }

        // Check username/password
        if url.username() != "" || url.password().is_some() {
            return Err(crate::ConfigError::validation(field));
        }

        // Check fragment
        if url.fragment().is_some() {
            return Err(crate::ConfigError::validation(field));
        }

        // For issuer, also check query (RFC 8414)
        if is_issuer && url.query().is_some() {
            return Err(crate::ConfigError::validation(field));
        }

        Ok(())
    }
}
