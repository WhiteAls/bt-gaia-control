// SPDX-License-Identifier: MIT

use super::{
    BleError, BleEvent, Target,
    error::{Result, Stage, wait},
    target_tag,
    worker::Output,
};
use std::{mem::ManuallyDrop, time::Duration};
use tokio::time;
use windows::{
    Devices::{
        Bluetooth::{BluetoothLEDevice, GenericAttributeProfile::GattDeviceService},
        Enumeration::{
            DeviceInformationPairing, DevicePairingKinds, DevicePairingProtectionLevel,
            DevicePairingRequestedEventArgs, DevicePairingResultStatus,
            DeviceUnpairingResultStatus,
        },
    },
    Foundation::TypedEventHandler,
};

pub trait Closeable {
    fn close(&self);
}

impl Closeable for BluetoothLEDevice {
    fn close(&self) {
        let _ = self.Close();
    }
}

impl Closeable for GattDeviceService {
    fn close(&self) {
        let _ = self.Close();
    }
}

/// RAII guard that always calls WinRT `Close()` on early return or error.
pub struct Owned<T: Closeable>(ManuallyDrop<T>);

impl<T: Closeable> Owned<T> {
    pub fn new(inner: T) -> Self {
        Self(ManuallyDrop::new(inner))
    }

    pub fn get(&self) -> &T {
        &self.0
    }

    pub fn into_inner(self) -> T {
        let mut this = ManuallyDrop::new(self);
        // SAFETY: `this` is wrapped in ManuallyDrop so Drop will not run after take.
        unsafe { ManuallyDrop::take(&mut this.0) }
    }
}

impl<T: Closeable> Drop for Owned<T> {
    fn drop(&mut self) {
        self.0.close();
        // SAFETY: Drop runs once and self.0 is never accessed afterwards.
        unsafe { ManuallyDrop::drop(&mut self.0) };
    }
}

pub async fn open_device(target: Target) -> Result<Owned<BluetoothLEDevice>> {
    let op = match target {
        Target::Device(id) => BluetoothLEDevice::FromIdAsync(&id),
        Target::Address(a, Some(kind)) => {
            BluetoothLEDevice::FromBluetoothAddressWithBluetoothAddressTypeAsync(
                a, kind,
            )
        }
        Target::Address(a, None) => BluetoothLEDevice::FromBluetoothAddressAsync(a),
    }?;
    Ok(Owned::new(wait(op, 7, Stage::OpenDevice).await?))
}

async fn custom_pair(
    pairing: &DeviceInformationPairing,
) -> Result<DevicePairingResultStatus> {
    // Unpackaged Win32 apps need Custom().PairAsync with Accept() (no UWP dialog).
    let custom = pairing.Custom()?;
    let token = custom.PairingRequested(&TypedEventHandler::<
        _,
        DevicePairingRequestedEventArgs,
    >::new(|_, args| {
        if let Some(args) = args.as_ref() {
            args.Accept()?;
        }
        Ok(())
    }))?;
    let op = custom.PairWithProtectionLevelAsync(
        DevicePairingKinds::ConfirmOnly,
        DevicePairingProtectionLevel::Encryption,
    );
    let res = match op {
        Ok(op) => wait(op, 15, Stage::Pair).await,
        Err(err) => Err(BleError::from(err)),
    };
    let _ = custom.RemovePairingRequested(token);
    Ok(res?.Status()?)
}

pub async fn pair_encrypted(
    target: Target,
    out: &Output,
) -> Result<(Owned<BluetoothLEDevice>, bool)> {
    out.send(BleEvent::Wire(format!(
        "PAIR  start {}",
        target_tag(&target)
    )));
    let mut device = open_device(target.clone()).await?;
    let mut pairing = device.get().DeviceInformation()?.Pairing()?;
    let mut is_paired = pairing.IsPaired()?;
    let prot = pairing.ProtectionLevel()?;
    let can_pair = pairing.CanPair()?;
    out.send(BleEvent::Wire(format!(
        "PAIR  is_paired={is_paired} prot={} can_pair={can_pair}",
        prot.0
    )));
    if is_paired && prot.0 >= DevicePairingProtectionLevel::Encryption.0 {
        return Ok((device, false));
    }
    if is_paired {
        let unpair = wait(pairing.UnpairAsync()?, 10, Stage::Unpair).await?;
        let st = unpair.Status()?;
        out.send(BleEvent::Wire(format!("UNPAIR  status={}", st.0)));
        if st != DeviceUnpairingResultStatus::Unpaired
            && st != DeviceUnpairingResultStatus::AlreadyUnpaired
        {
            return Err(BleError::EncryptionRequired);
        }
        // Re-open after unpair: the prior snapshot keeps CanPair=false.
        drop(device);
        time::sleep(Duration::from_millis(600)).await;
        device = open_device(target).await?;
        pairing = device.get().DeviceInformation()?.Pairing()?;
        is_paired = pairing.IsPaired()?;
        let can = pairing.CanPair()?;
        let new_prot = pairing.ProtectionLevel()?.0;
        out.send(BleEvent::Wire(format!(
            "PAIR  reopen is_paired={is_paired} prot={new_prot} can_pair={can}"
        )));
    }
    if is_paired || !pairing.CanPair()? {
        return Err(BleError::EncryptionRequired);
    }
    let st = custom_pair(&pairing).await?;
    out.send(BleEvent::Wire(format!("PAIR  result={}", st.0)));
    if st == DevicePairingResultStatus::Paired
        || st == DevicePairingResultStatus::AlreadyPaired
    {
        Ok((device, true))
    } else {
        Err(BleError::EncryptionRequired)
    }
}
