use std::{
    collections::{BTreeMap, BTreeSet},
    net::{IpAddr, Ipv4Addr},
    time::Duration,
};

use if_addrs::{IfAddr, Ifv4Addr};
use mdns_sd::{ResolvedService, ServiceDaemon, ServiceEvent};
use tokio::{
    sync::mpsc,
    task::JoinSet,
    time::{Instant, timeout_at},
};

use crate::{
    network::{DEFAULT_COMMUNITY, Device, Timeouts, connect, device_connection},
    protocol::Status,
    snmp_status,
};

const MDNS_WINDOW: Duration = Duration::from_secs(3);
const CONNECT_LIMIT: Duration = Duration::from_millis(850);
const SNMP_PROBE_LIMIT: Duration = Duration::from_millis(250);
const MAX_MDNS_ADDRESSES: usize = 32;
const MAX_LOCAL_NETWORKS: usize = 4;
const MAX_SNMP_PROBES: usize = 64;

#[derive(Clone, Debug)]
pub struct FoundPrinter {
    pub address: IpAddr,
    pub name: String,
    pub identity: Option<String>,
    pub status: Option<Status>,
}

#[derive(Debug)]
struct Advertisement {
    address: Ipv4Addr,
    name: String,
    identity: Option<String>,
}

pub async fn discover(limits: Timeouts) -> anyhow::Result<Vec<FoundPrinter>> {
    let limits = Timeouts {
        connect: limits.connect.min(CONNECT_LIMIT),
        status: limits.status.min(CONNECT_LIMIT),
        ..limits
    };
    let (bonjour, snmp) = tokio::join!(discover_bonjour(limits), discover_snmp(limits));
    let printers = match (bonjour, snmp) {
        (Ok(bonjour), Ok(snmp)) => combine(bonjour, snmp),
        (Ok(found), Err(_)) | (Err(_), Ok(found)) => combine(found, Vec::new()),
        (Err(bonjour), Err(snmp)) => anyhow::bail!("Bonjour: {bonjour}. SNMP: {snmp}."),
    };
    Ok(printers)
}

async fn discover_bonjour(limits: Timeouts) -> anyhow::Result<Vec<FoundPrinter>> {
    let daemon = ServiceDaemon::new()?;
    let (send, mut receive) = mpsc::channel(64);
    let mut listeners = JoinSet::new();
    for service in [
        "_pdl-datastream._tcp.local.",
        "_printer._tcp.local.",
        "_ipp._tcp.local.",
        "_ipps._tcp.local.",
    ] {
        let receiver = match daemon.browse(service) {
            Ok(receiver) => receiver,
            Err(error) => {
                let _ = daemon.shutdown();
                return Err(error.into());
            }
        };
        let send = send.clone();
        listeners.spawn(async move {
            while let Ok(event) = receiver.recv_async().await {
                let ServiceEvent::ServiceResolved(service) = event else {
                    continue;
                };
                for advertisement in advertisements(&service) {
                    if send.send(advertisement).await.is_err() {
                        return;
                    }
                }
            }
        });
    }
    drop(send);
    let deadline = Instant::now() + MDNS_WINDOW;
    let mut addresses = BTreeSet::new();
    let mut probes = JoinSet::new();
    while let Ok(Some(advertisement)) = timeout_at(deadline, receive.recv()).await {
        if addresses.len() >= MAX_MDNS_ADDRESSES {
            break;
        }
        if addresses.insert(advertisement.address) {
            probes.spawn(probe_advertisement(advertisement, limits));
        }
    }
    listeners.abort_all();
    let _ = daemon.shutdown();
    let mut found = Vec::new();
    while let Some(Ok(printer)) = probes.join_next().await {
        found.extend(printer);
    }
    Ok(found)
}

fn advertisements(service: &ResolvedService) -> Vec<Advertisement> {
    let names = service.get_fullname();
    let instance = names.split("._").next().unwrap_or(names);
    let model = [instance, service.get_hostname()]
        .into_iter()
        .chain(
            ["ty", "usb_MDL", "product", "model"]
                .into_iter()
                .filter_map(|key| service.get_property_val_str(key)),
        )
        .filter_map(model_name)
        .max_by_key(|name| name.len());
    let Some(model) = model else {
        return Vec::new();
    };
    let hostname = service
        .get_hostname()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let node = hostname.split('.').next().unwrap_or(&hostname);
    let identity = brother_node_identity(node);
    let display = if model_name(instance).is_some() && instance.len() <= 100 {
        instance.to_string()
    } else {
        model.to_string()
    };
    service
        .get_addresses_v4()
        .into_iter()
        .filter(|ip| {
            !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast() && !ip.is_broadcast()
        })
        .map(|address| Advertisement {
            address,
            name: display.clone(),
            identity: identity.clone(),
        })
        .collect()
}

fn model_name(value: &str) -> Option<&'static str> {
    value
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|part| {
            if matches!(part.to_ascii_lowercase().as_str(), "p900wc" | "ptp900wc") {
                Some("Brother PT-P900Wc")
            } else if matches!(part.to_ascii_lowercase().as_str(), "p900w" | "ptp900w") {
                Some("Brother PT-P900W")
            } else {
                None
            }
        })
}

fn brother_node_identity(node: &str) -> Option<String> {
    let lower = node.to_ascii_lowercase();
    let mac = lower
        .strip_prefix("brw")
        .or_else(|| lower.strip_prefix("brn"))?;
    snmp_status::mac_identity(mac)
}

async fn probe_advertisement(
    advertisement: Advertisement,
    limits: Timeouts,
) -> Option<FoundPrinter> {
    let address = IpAddr::V4(advertisement.address);
    let device = Device::new(address, DEFAULT_COMMUNITY.into());
    let status = device_connection(&device, limits).await.ok()?;
    Some(FoundPrinter {
        address,
        name: advertisement.name,
        identity: advertisement.identity,
        status,
    })
}

async fn discover_snmp(limits: Timeouts) -> anyhow::Result<Vec<FoundPrinter>> {
    let interfaces = if_addrs::get_if_addrs()?;
    let on_link: Vec<_> = interfaces
        .into_iter()
        .filter(|interface| interface.is_oper_up() && !interface.is_p2p())
        .filter_map(|interface| match interface.addr {
            IfAddr::V4(address) => Some(address),
            IfAddr::V6(_) => None,
        })
        .collect();
    let mut found = Vec::new();
    let mut probes = JoinSet::new();
    for address in local_hosts(&on_link) {
        if probes.len() >= MAX_SNMP_PROBES
            && let Some(Ok(printer)) = probes.join_next().await
        {
            found.extend(printer);
        }
        probes.spawn(probe_snmp(
            Device::new(IpAddr::V4(address), DEFAULT_COMMUNITY.into()),
            limits,
        ));
    }
    while let Some(Ok(printer)) = probes.join_next().await {
        found.extend(printer);
    }
    Ok(found)
}

fn local_hosts(interfaces: &[Ifv4Addr]) -> BTreeSet<Ipv4Addr> {
    let mut networks = BTreeSet::new();
    let local: BTreeSet<_> = interfaces.iter().map(|interface| interface.ip).collect();
    let mut hosts = BTreeSet::new();
    for interface in interfaces {
        if !(interface.ip.is_private() || interface.ip.is_link_local())
            || !(1..=30).contains(&interface.prefixlen)
        {
            continue;
        }
        let ip = u32::from(interface.ip);
        let mask = u32::MAX << (32 - interface.prefixlen);
        let subnet = ip & mask;
        let broadcast = subnet | !mask;
        // Examine at most the host's on-link /24 on larger private networks.
        let start = (ip & 0xffffff00).max(subnet + 1);
        let end = (ip | 255).min(broadcast - 1);
        if !networks.insert((start, end)) {
            continue;
        }
        hosts.extend(
            (start..=end)
                .map(Ipv4Addr::from)
                .filter(|ip| !local.contains(ip)),
        );
        if networks.len() == MAX_LOCAL_NETWORKS {
            break;
        }
    }
    hosts
}

async fn probe_snmp(device: Device, limits: Timeouts) -> Option<FoundPrinter> {
    let (status, v2) = snmp_status::query(device.snmp, &device.community, SNMP_PROBE_LIMIT)
        .await
        .ok()?;
    // Verify port 9100 only after the Brother-specific reply identifies the device.
    connect(device.raw, limits).await.ok()?;
    let identity =
        snmp_status::query_mac(device.snmp, &device.community, v2, SNMP_PROBE_LIMIT).await;
    Some(FoundPrinter {
        address: device.raw.ip(),
        name: "Brother PT-P900W".into(),
        identity,
        status: Some(status),
    })
}

fn combine(bonjour: Vec<FoundPrinter>, snmp: Vec<FoundPrinter>) -> Vec<FoundPrinter> {
    let mut by_ip = BTreeMap::<IpAddr, FoundPrinter>::new();
    for printer in bonjour.into_iter().chain(snmp) {
        by_ip
            .entry(printer.address)
            .and_modify(|existing| {
                if existing.status.is_none() {
                    existing.status = printer.status;
                }
                if printer
                    .identity
                    .as_ref()
                    .is_some_and(|id| id.starts_with("mac:"))
                {
                    existing.identity.clone_from(&printer.identity);
                }
            })
            .or_insert(printer);
    }
    let mut seen = BTreeSet::new();
    by_ip
        .into_values()
        .filter(|printer| {
            printer
                .identity
                .as_ref()
                .is_none_or(|id| seen.insert(id.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interface(ip: &str, prefixlen: u8) -> Ifv4Addr {
        Ifv4Addr {
            ip: ip.parse().unwrap(),
            prefixlen,
            netmask: Ipv4Addr::from(u32::MAX << (32 - prefixlen)),
            broadcast: None,
        }
    }

    #[test]
    fn fallback_stays_on_private_on_link_addresses() {
        let hosts = local_hosts(&[
            interface("192.168.4.67", 26),
            interface("192.168.4.68", 26),
            interface("10.2.3.4", 16),
            interface("192.0.2.15", 24),
        ]);
        assert_eq!(hosts.len(), 60 + 255);
        for excluded in [
            "192.168.4.64",
            "192.168.4.127",
            "192.168.4.67",
            "10.2.4.1",
            "192.0.2.2",
        ] {
            assert!(!hosts.contains(&excluded.parse().unwrap()));
        }
        assert!(hosts.contains(&"192.168.4.65".parse().unwrap()));
        assert!(hosts.contains(&"10.2.3.11".parse().unwrap()));
    }

    #[test]
    fn model_and_node_names_are_exact() {
        assert_eq!(model_name("(Brother PT-P900Wc)"), Some("Brother PT-P900Wc"));
        assert_eq!(model_name("Brother PT-P900W (4)"), Some("Brother PT-P900W"));
        assert_eq!(model_name("Brother PT-P950NW"), None);
        assert_eq!(model_name("MyP900WProxy"), None);
        assert_eq!(
            brother_node_identity("BRW008077112233").as_deref(),
            Some("mac:008077112233")
        );
    }
    #[tokio::test]
    async fn snmp_candidate_can_be_discovered_without_a_bonjour_advertisement() {
        use snmp2::{MessageType, Pdu, Varbinds};
        use tokio::{
            io::AsyncReadExt,
            net::{TcpListener, UdpSocket},
        };

        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let device = Device {
            raw: tcp.local_addr().unwrap(),
            snmp: udp.local_addr().unwrap(),
            community: DEFAULT_COMMUNITY.into(),
        };
        let raw_peer = tokio::spawn(async move {
            let (mut client, _) = tcp.accept().await.unwrap();
            let mut payload = Vec::new();
            client.read_to_end(&mut payload).await.unwrap();
            assert!(payload.is_empty(), "Discovery must not send raster data");
        });
        let snmp_peer = tokio::spawn(async move {
            let status_oid = [0x2b, 6, 1, 4, 1, 0x93, 3, 3, 3, 9, 1, 6, 1, 0];
            let mac_oid = [0x2b, 6, 1, 4, 1, 0x89, 0x58, 2, 3, 4, 5, 2, 12, 0];
            let mut status = [0; 32];
            status[..5].copy_from_slice(&[0x80, 0x20, b'B', b'0', 0x6f]);
            status[10] = 24;
            status[11] = 1;
            for (oid, reply) in [
                (status_oid.as_slice(), status.as_slice()),
                (mac_oid.as_slice(), &[0x00, 0x80, 0x77, 0x11, 0x22, 0x33]),
            ] {
                let mut packet = [0; 512];
                let (len, origin) = udp.recv_from(&mut packet).await.unwrap();
                let mut response = Pdu::from_bytes(&packet[..len]).unwrap();
                assert_eq!(response.message_type, MessageType::GetRequest);
                assert_eq!(response.community, b"public");
                let mut varbind = vec![
                    0x30,
                    (oid.len() + reply.len() + 4) as u8,
                    0x06,
                    oid.len() as u8,
                ];
                varbind.extend_from_slice(oid);
                varbind.extend([0x04, reply.len() as u8]);
                varbind.extend_from_slice(reply);
                response.message_type = MessageType::Response;
                response.varbinds = Varbinds::from_bytes(&varbind);
                udp.send_to(&response.to_bytes().unwrap(), origin)
                    .await
                    .unwrap();
            }
        });

        let found = probe_snmp(device, Timeouts::default()).await.unwrap();
        assert_eq!(found.status.unwrap().width, 24);
        assert_eq!(found.identity.as_deref(), Some("mac:008077112233"));
        snmp_peer.await.unwrap();
        raw_peer.await.unwrap();
    }
}
