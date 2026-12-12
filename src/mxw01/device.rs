use std::time::Duration;

use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::{Manager, Peripheral};
use tokio::time::sleep;

use crate::mxw01::protocol::{SERVICE_UUID, SERVICE_UUID_ALT};
use crate::{Error, Result};

/// A printer seen during a BLE scan.
#[derive(Clone, Debug)]
pub struct Device {
    pub name: String,
    pub address: String,
    pub rssi: i16,
    pub services: Vec<String>,
}

impl Device {
    /// Whether the device looks like an MXW01-family printer.
    pub fn is_printer(&self) -> bool {
        let name = self.name.to_ascii_uppercase();
        const KNOWN: &[&str] = &[
            "MXW01",
            "MXW01-1",
            "C9",
            "C17",
            "X1",
            "X2",
            "MXW-W5",
            "AC695X_PRINT",
            "JK01",
            "PORTABLEPRINTER",
            "INSTANTPRINTPLUS",
            "REKA",
            "HDMDT-00",
            "KERUI",
            "BH03",
        ];
        KNOWN.contains(&name.as_str())
            || name.starts_with("MXW")
            || self.services.iter().any(|s| {
                s.eq_ignore_ascii_case(SERVICE_UUID) || s.eq_ignore_ascii_case(SERVICE_UUID_ALT)
            })
    }

    /// Whether the device has the given name or address.
    pub fn matches(&self, target: &str) -> bool {
        !target.is_empty()
            && (self.name.eq_ignore_ascii_case(target) || self.address.eq_ignore_ascii_case(target))
    }
}

/// Scans for BLE devices until the timeout.
pub async fn scan(timeout: Duration) -> Result<Vec<Device>> {
    Ok(scan_inner(timeout, Filter::All, false)
        .await?
        .into_iter()
        .map(|(d, _)| d)
        .collect())
}

/// Finds one printer by name or address. An empty target selects the first
/// MXW01-family printer.
pub async fn find(target: Option<&str>, timeout: Duration) -> Result<Device> {
    Ok(find_peripheral(target, timeout).await?.0)
}

pub(crate) async fn find_peripheral(
    target: Option<&str>,
    timeout: Duration,
) -> Result<(Device, Peripheral)> {
    let filter = match target {
        Some(t) => Filter::Target(t),
        None => Filter::Printers,
    };
    let mut found = scan_inner(timeout, filter, true).await?;
    if found.is_empty() {
        return Err(Error::NotFound);
    }
    Ok(found.remove(0))
}

enum Filter<'a> {
    All,
    Printers,
    Target(&'a str),
}

async fn scan_inner(
    timeout: Duration,
    filter: Filter<'_>,
    stop_on_first: bool,
) -> Result<Vec<(Device, Peripheral)>> {
    let manager = Manager::new().await?;
    let adapter = manager
        .adapters()
        .await?
        .into_iter()
        .next()
        .ok_or(Error::NoAdapter)?;
    adapter.start_scan(ScanFilter::default()).await?;

    let deadline = tokio::time::Instant::now() + timeout;
    let mut out: Vec<(Device, Peripheral)> = Vec::new();
    loop {
        for p in adapter.peripherals().await? {
            let Some(props) = p.properties().await? else {
                continue;
            };
            let d = Device {
                name: props.local_name.unwrap_or_default(),
                address: props.address.to_string(),
                rssi: props.rssi.unwrap_or(0),
                services: props.services.iter().map(ToString::to_string).collect(),
            };
            let wanted = match filter {
                Filter::All => true,
                Filter::Printers => d.is_printer(),
                Filter::Target(t) => d.matches(t),
            };
            if !wanted || out.iter().any(|(seen, _)| seen.address == d.address) {
                continue;
            }
            out.push((d, p));
        }
        if (stop_on_first && !out.is_empty()) || tokio::time::Instant::now() >= deadline {
            break;
        }
        sleep(Duration::from_millis(200)).await;
    }
    let _ = adapter.stop_scan().await;
    Ok(out)
}
