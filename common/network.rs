// Copyright © 2026 9hao.maker. See LICENSE.txt.
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    net::Ipv4Addr,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkAddress {
    pub ip: Ipv4Addr,
    pub name: String,
    pub description: String,
    pub index: u32,
    pub is_virtual: bool,
    pub metric: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub struct SavedChoice {
    pub name: String,
    pub ip: Option<Ipv4Addr>,
}

#[allow(dead_code)]
impl SavedChoice {
    pub fn parse(text: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(text).ok()?;
        let name = value.get("name")?.as_str()?.trim().to_owned();
        if name.is_empty() {
            return None;
        }
        let ip = value
            .get("ip")
            .and_then(Value::as_str)
            .and_then(|value| value.parse().ok());
        Some(Self { name, ip })
    }

    pub fn encode(&self) -> String {
        match self.ip {
            Some(ip) => json!({"name": self.name, "ip": ip.to_string()}).to_string(),
            None => json!({"name": self.name}).to_string(),
        }
    }
}

#[allow(dead_code)]
fn priority(network: &NetworkAddress) -> u8 {
    let subnet = if network.ip.octets()[0] == 192 && network.ip.octets()[1] == 168 {
        0
    } else if network.ip.octets()[0] == 10 {
        1
    } else {
        2
    };
    (if network.is_virtual { 3 } else { 0 }) + subnet
}

#[allow(dead_code)]
pub fn sort_networks(networks: &mut [NetworkAddress]) {
    networks.sort_by_cached_key(|network| {
        (
            priority(network),
            network.metric,
            network.name.to_lowercase(),
            network.index,
            network.ip,
        )
    });
}

#[allow(dead_code)]
pub fn choose<'a>(
    networks: &'a [NetworkAddress],
    current: Option<&NetworkAddress>,
    saved: Option<&SavedChoice>,
) -> Option<&'a NetworkAddress> {
    if let Some(current) = current
        && let Some(network) = networks
            .iter()
            .find(|network| network.name == current.name && network.ip == current.ip)
    {
        return Some(network);
    }
    if let Some(saved) = saved {
        if let Some(ip) = saved.ip
            && let Some(network) = networks
                .iter()
                .find(|network| network.name == saved.name && network.ip == ip)
        {
            return Some(network);
        }
        if let Some(network) = networks.iter().find(|network| network.name == saved.name) {
            return Some(network);
        }
        if let Some(ip) = saved.ip
            && let Some(network) = networks.iter().find(|network| network.ip == ip)
        {
            return Some(network);
        }
    }
    networks.first()
}

pub fn list() -> Vec<NetworkAddress> {
    let mut networks = platform_list();
    let mut seen = HashSet::new();
    networks.retain(|network| is_supported(network.ip) && seen.insert(network.ip));
    sort_networks(&mut networks);
    networks
}

pub fn is_supported(ip: Ipv4Addr) -> bool {
    ip.is_private()
        || ip.octets()[0] == 169 && ip.octets()[1] == 254
        || ip.octets()[0] == 100 && (64..=127).contains(&ip.octets()[1])
}

#[cfg(windows)]
fn platform_list() -> Vec<NetworkAddress> {
    use std::{
        mem::size_of,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR},
        NetworkManagement::{
            IpHelper::{
                GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
                GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
            },
            Ndis::IfOperStatusUp,
        },
        Networking::WinSock::{
            AF_INET, IpDadStatePreferred, SOCKADDR_IN,
        },
    };

    let flags =
        GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 0u32;
    let mut buffer = Vec::<usize>::new();
    let mut success = false;
    for _ in 0..4 {
        let pointer = if buffer.is_empty() {
            null_mut()
        } else {
            buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>()
        };
        let result = unsafe {
            GetAdaptersAddresses(
                AF_INET as u32,
                flags,
                null(),
                pointer,
                &mut size,
            )
        };
        if result == NO_ERROR {
            success = true;
            break;
        }
        if result != ERROR_BUFFER_OVERFLOW || size == 0 {
            return Vec::new();
        }
        let units = (size as usize).div_ceil(size_of::<usize>());
        buffer = vec![0usize; units];
    }
    if !success || buffer.is_empty() {
        return Vec::new();
    }

    let mut networks = Vec::new();
    let mut adapter = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    while !adapter.is_null() {
        let (next, index, if_type, status, metric, name, description) = unsafe {
            let item = &*adapter;
            (
                item.Next,
                item.Anonymous1.Anonymous.IfIndex,
                item.IfType,
                item.OperStatus,
                item.Ipv4Metric,
                wide_string(item.FriendlyName),
                wide_string(item.Description),
            )
        };
        if status == IfOperStatusUp {
            let name = if name.trim().is_empty() {
                if description.trim().is_empty() {
                    format!("网卡 {index}")
                } else {
                    description.clone()
                }
            } else {
                name
            };
            let is_virtual = is_virtual_adapter(if_type, &name, &description);
            let mut unicast = unsafe { (*adapter).FirstUnicastAddress };
            while !unicast.is_null() {
                let (next_unicast, address) = unsafe {
                    let item = &*unicast;
                    let next = item.Next;
                    if item.DadState != IpDadStatePreferred
                        || item.Address.lpSockaddr.is_null()
                        || (item.Address.iSockaddrLength as usize) < size_of::<SOCKADDR_IN>()
                    {
                        (next, None)
                    } else {
                        let socket = &*item.Address.lpSockaddr.cast::<SOCKADDR_IN>();
                        (
                            next,
                            (socket.sin_family == AF_INET).then(|| {
                                let octets = socket.sin_addr.S_un.S_un_b;
                                Ipv4Addr::new(
                                    octets.s_b1,
                                    octets.s_b2,
                                    octets.s_b3,
                                    octets.s_b4,
                                )
                            }),
                        )
                    }
                };
                if let Some(ip) = address {
                    networks.push(NetworkAddress {
                        ip,
                        name: name.clone(),
                        description: description.clone(),
                        index,
                        is_virtual,
                        metric,
                    });
                }
                unicast = next_unicast;
            }
        }
        adapter = next;
    }
    networks
}

#[cfg(windows)]
fn wide_string(pointer: *const u16) -> String {
    if pointer.is_null() {
        return String::new();
    }
    let mut length = 0usize;
    while unsafe { *pointer.add(length) } != 0 {
        length += 1;
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(pointer, length) })
}

#[cfg(windows)]
fn is_virtual_adapter(if_type: u32, name: &str, description: &str) -> bool {
    const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
    const IF_TYPE_IEEE80211: u32 = 71;
    const IF_TYPE_PPP: u32 = 23;
    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const IF_TYPE_PROP_VIRTUAL: u32 = 53;
    const IF_TYPE_VIRTUALIPADDRESS: u32 = 112;
    const IF_TYPE_TUNNEL: u32 = 131;
    const IF_TYPE_ATM_VIRTUAL: u32 = 149;
    const IF_TYPE_MPLS_TUNNEL: u32 = 150;

    if matches!(
        if_type,
        IF_TYPE_PPP
            | IF_TYPE_SOFTWARE_LOOPBACK
            | IF_TYPE_PROP_VIRTUAL
            | IF_TYPE_TUNNEL
            | IF_TYPE_ATM_VIRTUAL
            | IF_TYPE_MPLS_TUNNEL
            | IF_TYPE_VIRTUALIPADDRESS
    ) {
        return true;
    }
    if !matches!(if_type, IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211) {
        return false;
    }
    let text = format!("{name}\n{description}").to_lowercase();
    [
        "easytier",
        "wintun",
        "hyper-v",
        "vethernet",
        "wireguard",
        "tailscale",
        "zerotier",
        "tap-windows",
        "tap adapter",
        "tun adapter",
        "tunnel",
        "openvpn",
        "loopback",
        "km-test",
        "virtual",
        "vmware",
        "virtualbox",
        "vpn",
        "clash",
        "mihomo",
        "sing-box",
        "radmin",
        "hamachi",
        "docker",
        "wi-fi direct",
        "虚拟",
        "隧道",
    ]
    .iter()
    .any(|keyword| text.contains(keyword))
}

#[cfg(not(windows))]
fn platform_list() -> Vec<NetworkAddress> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|adapter| match adapter.ip() {
            std::net::IpAddr::V4(ip) => {
                let name = adapter.name;
                let is_virtual = is_virtual_adapter(&name);
                Some(NetworkAddress {
                    ip,
                    name,
                    description: String::new(),
                    index: adapter.index.unwrap_or_default(),
                    is_virtual,
                    metric: 0,
                })
            }
            std::net::IpAddr::V6(_) => None,
        })
        .collect()
}

#[cfg(not(windows))]
fn is_virtual_adapter(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "utun", "tun", "tap", "ppp", "ipsec", "gif", "stf", "bridge", "awdl", "llw", "anpi",
        "vmenet", "feth", "vmnet", "vboxnet", "docker", "tailscale", "zerotier", "wg", "zt",
        "lo", "ap",
    ]
    .iter()
    .any(|prefix| name == *prefix || name.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(name: &str, ip: &str, is_virtual: bool, metric: u32) -> NetworkAddress {
        NetworkAddress {
            ip: ip.parse().unwrap(),
            name: name.into(),
            description: String::new(),
            index: metric,
            is_virtual,
            metric,
        }
    }

    #[test]
    fn prefers_real_lan_adapters_before_virtual_adapters() {
        let mut networks = vec![
            adapter("虚拟 10", "10.8.0.2", true, 1),
            adapter("真实 10", "10.20.0.2", false, 20),
            adapter("虚拟 192", "192.168.56.1", true, 1),
            adapter("真实 192", "192.168.15.150", false, 50),
            adapter("真实其他", "172.16.0.2", false, 1),
        ];
        sort_networks(&mut networks);
        assert_eq!(
            networks.iter().map(|network| network.name.as_str()).collect::<Vec<_>>(),
            ["真实 192", "真实 10", "真实其他", "虚拟 192", "虚拟 10"]
        );
    }

    #[test]
    fn restores_the_saved_adapter_and_handles_network_changes() {
        let ethernet_a = adapter("以太网 A", "192.168.15.150", false, 10);
        let ethernet_b = adapter("以太网 B", "192.168.20.150", false, 20);
        let networks = vec![ethernet_a.clone(), ethernet_b.clone()];
        let saved = SavedChoice {
            name: "以太网 A".into(),
            ip: Some(ethernet_a.ip),
        };
        assert_eq!(choose(&networks, None, Some(&saved)), Some(&ethernet_a));
        assert_eq!(
            choose(&networks, Some(&ethernet_b), Some(&saved)),
            Some(&ethernet_b)
        );
        assert_eq!(
            choose(&networks[1..], None, Some(&saved)),
            Some(&ethernet_b)
        );
    }

    #[test]
    fn saved_adapter_name_survives_an_ip_change() {
        let old = adapter("以太网", "192.168.15.150", false, 10);
        let updated = adapter("以太网", "192.168.20.150", false, 20);
        let other = adapter("Wi-Fi", "192.168.30.150", false, 1);
        let saved = SavedChoice {
            name: old.name.clone(),
            ip: Some(old.ip),
        };
        assert_eq!(choose(&[other, updated.clone()], None, Some(&saved)), Some(&updated));
    }

    #[test]
    fn saved_choice_round_trips_utf8_json() {
        let saved = SavedChoice {
            name: "以太网 9".into(),
            ip: Some("192.168.15.150".parse().unwrap()),
        };
        assert_eq!(SavedChoice::parse(&saved.encode()), Some(saved));
    }

    #[test]
    fn enumerated_networks_are_unique_and_prioritized() {
        let networks = list();
        eprintln!("{networks:#?}");
        let mut ips = HashSet::new();
        let mut previous = 0;
        for network in &networks {
            assert!(is_supported(network.ip));
            assert!(ips.insert(network.ip));
            let current = priority(network);
            assert!(current >= previous);
            previous = current;
        }
        if let Some(first_physical_192) = networks
            .iter()
            .find(|network| !network.is_virtual && network.ip.octets()[..2] == [192, 168])
        {
            assert_eq!(networks.first(), Some(first_physical_192));
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn virtual_adapter_names_are_flagged() {
        assert!(is_virtual_adapter("utun3"));
        assert!(is_virtual_adapter("awdl0"));
        assert!(!is_virtual_adapter("en0"));
    }
}
