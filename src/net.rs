//! DNS with a home-network workaround.
//!
//! Plenty of consumer routers (and some VPNs) silently drop AAAA queries.
//! glibc's `getaddrinfo` waits for both families, so every request stalls for
//! the resolver's full timeout even though the A record arrived instantly.
//! We resolve with hickory using the system nameservers but an IPv4-only
//! strategy, plus a small cache and a hard timeout.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use hickory_resolver::TokioResolver;
use hickory_resolver::config::LookupIpStrategy;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};

#[derive(Clone)]
pub struct Ipv4Resolver {
    inner: TokioResolver,
}

impl Ipv4Resolver {
    pub fn new() -> Option<Self> {
        let mut builder = TokioResolver::builder_tokio().ok()?;
        let opts = builder.options_mut();
        opts.ip_strategy = LookupIpStrategy::Ipv4Only;
        opts.timeout = Duration::from_secs(3);
        opts.attempts = 2;
        opts.cache_size = 128;
        Some(Self {
            inner: builder.build(),
        })
    }
}

impl Resolve for Ipv4Resolver {
    fn resolve(&self, name: Name) -> Resolving {
        let resolver = self.inner.clone();
        let host = name.as_str().to_string();
        Box::pin(async move {
            let lookup = resolver
                .lookup_ip(host)
                .await
                .map_err(|e| -> crate::api::BoxError { Box::new(e) })?;
            let addrs: Vec<SocketAddr> = lookup.iter().map(|ip| SocketAddr::new(ip, 0)).collect();
            if addrs.is_empty() {
                return Err("dns: no A records".into());
            }
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

/// Install the IPv4 resolver on a client builder, falling back to the platform
/// resolver if the system configuration cannot be read.
pub fn configure(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    match Ipv4Resolver::new() {
        Some(r) => builder.dns_resolver(Arc::new(r)),
        None => builder,
    }
}
