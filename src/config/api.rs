use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct ApiConfig {
    pub enabled: bool,
    pub host: IpAddr,
    pub port: u16,
    pub unit_id_override: bool,
    pub raw_function: bool,
    pub mcp: bool,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            port: 0,
            unit_id_override: false,
            raw_function: false,
            mcp: false,
        }
    }
}

impl ApiConfig {
    pub fn desired_addr(&self) -> Option<SocketAddr> {
        self.enabled.then(|| SocketAddr::new(self.host, self.port))
    }
}

#[cfg(test)]
mod tests {
    use super::ApiConfig;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn the_api_host_defaults_to_every_interface_and_accepts_any_ip() {
        let missing: ApiConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.host, IpAddr::V4(Ipv4Addr::UNSPECIFIED));

        let local: ApiConfig = serde_json::from_str(r#"{"host":"127.0.0.1"}"#).unwrap();
        assert_eq!(local.host, IpAddr::V4(Ipv4Addr::LOCALHOST));

        let v6: ApiConfig = serde_json::from_str(r#"{"host":"::1"}"#).unwrap();
        assert!(v6.host.is_ipv6());

        assert!(serde_json::from_str::<ApiConfig>(r#"{"host":"localhost"}"#).is_err());
    }
}
