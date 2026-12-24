use std::{
    env,
    net::{IpAddr, SocketAddr},
};

use axum::{extract::ConnectInfo, http::Request};
use tower_governor::{key_extractor::KeyExtractor, GovernorError};

#[derive(Clone, Debug, Default)]
pub struct TrustedProxyConfig {
    networks: Vec<IpNetwork>,
}

#[derive(Clone, Copy, Debug)]
struct IpNetwork {
    address: IpAddr,
    prefix: u8,
}

impl TrustedProxyConfig {
    pub fn from_env() -> Result<Self, String> {
        match env::var("TRUSTED_PROXY_CIDRS") {
            Ok(value) => Self::parse(&value),
            Err(env::VarError::NotPresent) => Ok(Self::default()),
            Err(error) => Err(format!("could not read TRUSTED_PROXY_CIDRS: {error}")),
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        let networks = value
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(IpNetwork::parse)
            .collect::<Result<_, _>>()?;
        Ok(Self { networks })
    }

    fn trusts(&self, address: IpAddr) -> bool {
        self.networks
            .iter()
            .any(|network| network.contains(address))
    }

    pub fn network_count(&self) -> usize {
        self.networks.len()
    }

    pub fn client_ip(&self, headers: &axum::http::HeaderMap, peer: IpAddr) -> IpAddr {
        if self.trusts(peer) {
            forwarded_ip(headers).unwrap_or(peer)
        } else {
            peer
        }
    }
}

impl IpNetwork {
    fn parse(value: &str) -> Result<Self, String> {
        let (address, prefix) = match value.split_once('/') {
            Some((address, prefix)) => {
                let address = address
                    .parse::<IpAddr>()
                    .map_err(|_| format!("invalid trusted proxy address: {address}"))?;
                let prefix = prefix
                    .parse::<u8>()
                    .map_err(|_| format!("invalid trusted proxy prefix: {prefix}"))?;
                (address, prefix)
            }
            None => {
                let address = value
                    .parse::<IpAddr>()
                    .map_err(|_| format!("invalid trusted proxy address: {value}"))?;
                let prefix = if address.is_ipv4() { 32 } else { 128 };
                (address, prefix)
            }
        };
        let max_prefix = if address.is_ipv4() { 32 } else { 128 };
        if prefix > max_prefix {
            return Err(format!(
                "trusted proxy prefix exceeds {max_prefix}: {prefix}"
            ));
        }
        Ok(Self { address, prefix })
    }

    fn contains(self, address: IpAddr) -> bool {
        match (self.address, address) {
            (IpAddr::V4(network), IpAddr::V4(address)) => {
                let mask = v4_mask(self.prefix);
                u32::from(network) & mask == u32::from(address) & mask
            }
            (IpAddr::V6(network), IpAddr::V6(address)) => {
                let mask = v6_mask(self.prefix);
                u128::from(network) & mask == u128::from(address) & mask
            }
            _ => false,
        }
    }
}

fn v4_mask(prefix: u8) -> u32 {
    if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    }
}

fn v6_mask(prefix: u8) -> u128 {
    if prefix == 0 {
        0
    } else {
        u128::MAX << (128 - prefix)
    }
}

fn forwarded_ip(headers: &axum::http::HeaderMap) -> Option<IpAddr> {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            value
                .split(',')
                .find_map(|address| address.trim().parse().ok())
        })
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse().ok())
        })
}

#[derive(Clone, Debug)]
pub struct TrustedProxyKeyExtractor(pub TrustedProxyConfig);

impl KeyExtractor for TrustedProxyKeyExtractor {
    type Key = IpAddr;

    fn extract<T>(&self, request: &Request<T>) -> Result<Self::Key, GovernorError> {
        let peer = request
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .ok_or(GovernorError::UnableToExtractKey)?
            .0
            .ip();
        Ok(self.0.client_ip(request.headers(), peer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap, HeaderValue};

    fn headers(forwarded: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_str(forwarded).unwrap());
        headers
    }

    #[test]
    fn ignores_forwarded_ip_from_untrusted_peer() {
        let config = TrustedProxyConfig::parse("192.0.2.0/24").unwrap();
        let peer = "198.51.100.9".parse().unwrap();

        assert_eq!(config.client_ip(&headers("203.0.113.4"), peer), peer);
    }

    #[test]
    fn accepts_forwarded_ip_from_trusted_ipv4_and_ipv6_networks() {
        let config = TrustedProxyConfig::parse("192.0.2.0/24,2001:db8::/32").unwrap();

        let expected = "203.0.113.4".parse::<IpAddr>().unwrap();
        assert_eq!(
            config.client_ip(
                &headers("203.0.113.4, 192.0.2.8"),
                "192.0.2.8".parse().unwrap()
            ),
            expected
        );
        assert!(config.trusts("2001:db8:1::1".parse().unwrap()));
    }

    #[test]
    fn rejects_invalid_networks_and_prefixes() {
        assert!(TrustedProxyConfig::parse("not-an-ip").is_err());
        assert!(TrustedProxyConfig::parse("192.0.2.1/33").is_err());
        assert!(TrustedProxyConfig::parse("2001:db8::/129").is_err());
    }

    #[test]
    fn exact_addresses_default_to_host_prefixes() {
        let config = TrustedProxyConfig::parse("192.0.2.8,2001:db8::1").unwrap();
        assert!(config.trusts("192.0.2.8".parse().unwrap()));
        assert!(!config.trusts("2001:db8::2".parse().unwrap()));
        assert!(config.trusts("2001:db8::1".parse().unwrap()));
    }
}
