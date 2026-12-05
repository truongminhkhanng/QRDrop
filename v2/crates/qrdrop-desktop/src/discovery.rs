use std::{collections::BTreeMap, net::{IpAddr, SocketAddr}};

use mdns_sd::{IfKind, Receiver, ServiceDaemon, ServiceEvent, ServiceInfo};

const SERVICE: &str = "_qrdrop._tcp.local.";
const MAX_VISIBLE_DEVICES: usize = 64;

pub struct Discovery {
    daemon: ServiceDaemon,
    subscription: Option<Receiver<ServiceEvent>>,
    registration: Option<String>,
    devices: BTreeMap<String, SocketAddr>,
}

impl Discovery {
    pub fn new() -> Result<Self, mdns_sd::Error> {
        Ok(Self {
            daemon: ServiceDaemon::new()?,
            subscription: None,
            registration: None,
            devices: BTreeMap::new(),
        })
    }

    pub fn browse(&mut self) -> Result<(), mdns_sd::Error> {
        if self.subscription.is_none() {
            self.subscription = Some(self.daemon.browse(SERVICE)?);
        }
        Ok(())
    }

    pub fn announce(&mut self, address: SocketAddr) -> Result<(), mdns_sd::Error> {
        self.withdraw();
        let suffix = address.to_string().replace(['.', ':'], "-");
        let instance = format!("QRDrop-{suffix}");
        let host = format!("qrdrop-{suffix}.local.");
        let mut service = ServiceInfo::new(
            SERVICE, &instance, &host, address.ip(), address.port(), &[("version", "2")][..],
        )?;
        service.set_interfaces(vec![IfKind::Addr(address.ip())]);
        let _ = service.set_other_ttl(120);
        let fullname = service.get_fullname().to_owned();
        self.daemon.register(service)?;
        self.registration = Some(fullname);
        Ok(())
    }

    pub fn withdraw(&mut self) {
        if let Some(name) = self.registration.take() {
            let _ = self.daemon.unregister(&name);
        }
    }

    pub fn poll(&mut self) -> Option<Vec<SocketAddr>> {
        let subscription = self.subscription.as_ref()?;
        let mut changed = false;
        for _ in 0..128 {
            let Ok(event) = subscription.try_recv() else { break };
            match event {
                ServiceEvent::ServiceResolved(service) => {
                    let name = service.get_fullname();
                    if self.registration.as_deref() == Some(name)
                        || service.get_property_val_str("version") != Some("2")
                        || service.get_port() == 0
                    {
                        continue;
                    }
                    let candidate = service.get_addresses_v4().into_iter().filter(|ip| ip.is_private()).min();
                    if let Some(ip) = candidate {
                        let address = SocketAddr::new(IpAddr::V4(ip), service.get_port());
                        if self.devices.contains_key(name) || self.devices.len() < MAX_VISIBLE_DEVICES {
                            changed |= self.devices.insert(name.to_owned(), address) != Some(address);
                        }
                    }
                }
                ServiceEvent::ServiceRemoved(_, name) => changed |= self.devices.remove(&name).is_some(),
                _ => {}
            }
        }
        changed.then(|| self.devices.values().copied().collect())
    }
}

impl Drop for Discovery {
    fn drop(&mut self) {
        self.withdraw();
        let _ = self.daemon.shutdown();
    }
}
