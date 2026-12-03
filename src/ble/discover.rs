// SPDX-License-Identifier: MIT

use super::{
    BleError, BleEvent, Candidate, SERVICE, Target, contains_ascii_ci,
    error::{Result, Stage, wait},
    format_address, model_name, parse_address,
    worker::Output,
};
use std::time::Duration;
use tokio::{sync::mpsc, time};
use windows::{
    Devices::{
        Bluetooth::{
            Advertisement::{
                BluetoothLEAdvertisementReceivedEventArgs,
                BluetoothLEAdvertisementWatcher, BluetoothLEScanningMode,
            },
            BluetoothLEDevice,
        },
        Enumeration::DeviceInformation,
    },
    Foundation::TypedEventHandler,
    core::HSTRING,
};

fn id_matches_patterns(id: &str, compact: &[u8], colon: &[u8]) -> bool {
    contains_ascii_ci(id, compact) || contains_ascii_ci(id, colon)
}

#[cfg(test)]
pub fn id_matches_mac(id: &str, mac: u64) -> bool {
    let compact = format!("{mac:012x}");
    let colon = format_address(mac);
    id_matches_patterns(id, compact.as_bytes(), colon.as_bytes())
}

pub async fn find_paired_id(mac: u64) -> Option<HSTRING> {
    let selector = BluetoothLEDevice::GetDeviceSelector().ok()?;
    let devices = wait(
        DeviceInformation::FindAllAsyncAqsFilter(&selector).ok()?,
        5,
        Stage::DeviceList,
    )
    .await
    .ok()?;
    let compact = format!("{mac:012x}");
    let colon = format_address(mac);
    for i in 0..devices.Size().ok()? {
        let entry = devices.GetAt(i).ok()?;
        let id = entry.Id().ok()?;
        if id_matches_patterns(
            &id.to_string_lossy(),
            compact.as_bytes(),
            colon.as_bytes(),
        ) {
            return Some(id);
        }
    }
    None
}

async fn registered() -> Result<Vec<Candidate>> {
    let selector = BluetoothLEDevice::GetDeviceSelector()?;
    let devices = wait(
        DeviceInformation::FindAllAsyncAqsFilter(&selector)?,
        7,
        Stage::DeviceList,
    )
    .await?;
    let mut found = Vec::new();
    for i in 0..devices.Size()? {
        let entry = devices.GetAt(i)?;
        let Some(name) = model_name(&entry.Name()?.to_string_lossy()) else {
            continue;
        };
        let id = entry.Id()?;
        let address = id
            .to_string_lossy()
            .rsplit(['_', '-'])
            .next()
            .and_then(parse_address);
        // GetDeviceSelector() filters to paired devices; entry.Pairing().IsPaired()
        // stays false on FindAllAsync without AEP kind.
        found.push(Candidate {
            name: name.into(),
            target: address
                .map_or(Target::Device(id), |mac| Target::Address(mac, None)),
            paired: true,
        });
    }
    Ok(found)
}

async fn nearby() -> Result<Vec<Candidate>> {
    let watcher = BluetoothLEAdvertisementWatcher::new()?;
    watcher.SetScanningMode(BluetoothLEScanningMode::Active)?;
    let (tx, mut rx) = mpsc::channel(128);
    let token = watcher.Received(&TypedEventHandler::<
        _,
        BluetoothLEAdvertisementReceivedEventArgs,
    >::new(move |_, arg| {
        if let Some(arg) = arg.as_ref() {
            let ad = arg.Advertisement()?;
            let name = ad.LocalName()?.to_string_lossy();
            let matched = model_name(&name);
            let service = ad.ServiceUuids()?;
            let advertises = matched.is_some()
                || (0..service.Size()?).any(|i| service.GetAt(i).ok() == Some(SERVICE));
            if advertises {
                let address = arg.BluetoothAddress()?;
                let display = matched.map(str::to_owned).unwrap_or_else(|| {
                    if name.is_empty() {
                        "Sennheiser BLE".into()
                    } else {
                        name
                    }
                });
                let _ = tx.try_send(Candidate {
                    name: display,
                    paired: false,
                    target: Target::Address(address, arg.BluetoothAddressType().ok()),
                });
            }
        }
        Ok(())
    }))?;
    if let Err(e) = watcher.Start() {
        let _ = watcher.RemoveReceived(token);
        return Err(e.into());
    }
    let deadline = time::Instant::now() + Duration::from_secs(4);
    let mut found: Vec<Candidate> = Vec::new();
    while let Ok(Some(value)) = time::timeout_at(deadline, rx.recv()).await {
        if let Some(previous) = found
            .iter_mut()
            .find(|x| x.target.address() == value.target.address())
        {
            if value.name != "Sennheiser BLE" {
                *previous = value;
            }
        } else if found.len() < 64 {
            found.push(value);
        }
    }
    let stop = watcher.Stop();
    let remove = watcher.RemoveReceived(token);
    stop?;
    remove?;
    Ok(found)
}

pub async fn discover(output: &Output) {
    let (registered, nearby) = tokio::join!(registered(), nearby());
    let mut devices = match registered {
        Ok(v) => v,
        Err(err) => {
            output.send(BleEvent::Error(BleError::ScanWindows(Box::new(err))));
            Vec::new()
        }
    };
    match nearby {
        Ok(found) => {
            for value in found {
                if !devices
                    .iter()
                    .any(|d| d.target.address() == value.target.address())
                {
                    devices.push(value);
                }
            }
        }
        Err(err) => output.send(BleEvent::Error(BleError::ScanNearby(Box::new(err)))),
    }
    devices.sort_by(|a, b| {
        (
            !a.paired,
            a.name != "HD 458BT",
            a.name.as_str(),
            a.target.address(),
        )
            .cmp(&(
                !b.paired,
                b.name != "HD 458BT",
                b.name.as_str(),
                b.target.address(),
            ))
    });
    let paired_count = devices.iter().filter(|d| d.paired).count();
    output.send(BleEvent::Wire(format!(
        "SCAN  found={} paired={paired_count}",
        devices.len()
    )));
    output.send(BleEvent::Devices(devices));
}
