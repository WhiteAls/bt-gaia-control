// SPDX-License-Identifier: MIT

use super::{
    BleError, BleEvent, FLAGS, READ, SERVICE, TELEMETRY, Target, WRITE,
    error::{MissingKind, Result, Stage, check_gatt, wait},
    pair::{Owned, open_device},
    target_tag,
    worker::{Output, wire_rx},
};
use crate::gaia::{self, DSP, EqKnobs, Request, SENN};
use std::time::Duration;
use tokio::{sync::mpsc, time};
use windows::{
    Devices::Bluetooth::{
        BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice,
        GenericAttributeProfile::{
            GattCharacteristic, GattClientCharacteristicConfigurationDescriptorValue,
            GattCommunicationStatus, GattDeviceService, GattSession,
            GattValueChangedEventArgs, GattWriteOption,
        },
    },
    Foundation::TypedEventHandler,
    Storage::Streams::{DataReader, DataWriter},
};

pub struct Connection {
    pub device: BluetoothLEDevice,
    session: GattSession,
    service: GattDeviceService,
    tx: GattCharacteristic,
    rx: GattCharacteristic,
    notify_token: Option<i64>,
    status_token: Option<i64>,
    pub incoming: mpsc::Receiver<Vec<u8>>,
    pub lost: mpsc::Receiver<()>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(token) = self.notify_token {
            let _ = self.rx.RemoveValueChanged(token);
        }
        if let Some(token) = self.status_token {
            let _ = self.device.RemoveConnectionStatusChanged(token);
        }
        let _ = self.session.Close();
        let _ = self.service.Close();
        let _ = self.device.Close();
    }
}

fn cache_name(mode: BluetoothCacheMode) -> &'static str {
    if mode == BluetoothCacheMode::Cached {
        "Cached"
    } else {
        "Uncached"
    }
}

async fn find_gaia_service(
    device: &BluetoothLEDevice,
    out: &Output,
) -> Result<Owned<GattDeviceService>> {
    // Prefer Cached first (Windows populates the GATT cache during pairing).
    for mode in [BluetoothCacheMode::Cached, BluetoothCacheMode::Uncached] {
        let result = wait(
            device.GetGattServicesForUuidWithCacheModeAsync(SERVICE, mode)?,
            15,
            Stage::FindService,
        )
        .await?;
        let status = result.Status()?;
        let count = result
            .Services()
            .ok()
            .and_then(|s| s.Size().ok())
            .unwrap_or(0);
        out.send(BleEvent::Wire(format!(
            "OPEN  service mode={} status={} count={count}",
            cache_name(mode),
            status.0
        )));
        check_gatt(status)?;
        if let Ok(service) = result.Services()?.GetAt(0) {
            return Ok(Owned::new(service));
        }
    }
    Err(BleError::Missing(MissingKind::GaiaService))
}

async fn find_gaia_chars(
    service: &GattDeviceService,
    out: &Output,
) -> Result<(GattCharacteristic, GattCharacteristic)> {
    for mode in [BluetoothCacheMode::Cached, BluetoothCacheMode::Uncached] {
        let result = wait(
            service.GetCharacteristicsWithCacheModeAsync(mode)?,
            10,
            Stage::FindChars,
        )
        .await?;
        let status = result.Status()?;
        let count = result
            .Characteristics()
            .ok()
            .and_then(|c| c.Size().ok())
            .unwrap_or(0);
        out.send(BleEvent::Wire(format!(
            "OPEN  chars mode={} status={} count={count}",
            cache_name(mode),
            status.0
        )));
        check_gatt(status)?;
        let list = result.Characteristics()?;
        let (mut tx, mut rx) = (None, None);
        for i in 0..list.Size()? {
            let item = list.GetAt(i)?;
            match item.Uuid()? {
                WRITE => tx = Some(item),
                READ => rx = Some(item),
                _ => {}
            }
        }
        if let (Some(tx), Some(rx)) = (tx, rx) {
            return Ok((tx, rx));
        }
    }
    Err(BleError::Missing(MissingKind::GaiaChars))
}

impl Connection {
    pub async fn open(target: Target, out: &Output) -> Result<Self> {
        out.send(BleEvent::Wire(format!("OPEN  {}", target_tag(&target))));
        let device = open_device(target).await?;
        Self::open_device(device, out).await
    }

    pub async fn open_device(
        device: Owned<BluetoothLEDevice>,
        out: &Output,
    ) -> Result<Self> {
        let service = find_gaia_service(device.get(), out).await?;
        let (tx, rx) = find_gaia_chars(service.get(), out).await?;
        let session = service.get().Session()?;
        let (packets, incoming) = mpsc::channel(128);
        let (status, lost) = mpsc::channel(1);
        let mut connection = Self {
            device: device.into_inner(),
            session,
            service: service.into_inner(),
            tx,
            rx,
            notify_token: None,
            status_token: None,
            incoming,
            lost,
        };
        connection.notify_token =
            Some(connection.rx.ValueChanged(&TypedEventHandler::<
                _,
                GattValueChangedEventArgs,
            >::new(move |_, arg| {
                if let Some(arg) = arg.as_ref() {
                    let reader = DataReader::FromBuffer(&arg.CharacteristicValue()?)?;
                    let len = reader.UnconsumedBufferLength()? as usize;
                    if len <= 512 {
                        let mut data = vec![0; len];
                        reader.ReadBytes(&mut data)?;
                        let _ = packets.try_send(data);
                    }
                }
                Ok(())
            }))?);
        let notify = GattClientCharacteristicConfigurationDescriptorValue::Notify;
        let cccd = wait(
            connection
                .rx
                .WriteClientCharacteristicConfigurationDescriptorAsync(notify)?,
            8,
            Stage::Subscribe,
        )
        .await?;
        out.send(BleEvent::Wire(format!("OPEN  cccd status={}", cccd.0)));
        check_gatt(cccd)?;
        connection.status_token = Some(connection.device.ConnectionStatusChanged(
            &TypedEventHandler::<BluetoothLEDevice, _>::new(move |sender, _| {
                if let Some(sender) = sender.as_ref()
                    && sender.ConnectionStatus()?
                        == BluetoothConnectionStatus::Disconnected
                {
                    let _ = status.try_send(());
                }
                Ok(())
            }),
        )?);
        if connection.device.ConnectionStatus()?
            == BluetoothConnectionStatus::Disconnected
        {
            return Err(BleError::Link);
        }
        Ok(connection)
    }

    pub async fn send(&mut self, req: Request, output: &Output) -> Result<u8> {
        let bytes = req.bytes();
        // GATT WriteWithResponse supports long writes up to the 512-byte limit.
        if bytes.len() > 512 {
            return Err(BleError::TooLong);
        }
        while let Ok(bytes) = self.incoming.try_recv() {
            wire_rx(output, &bytes);
        }
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bytes)?;
        let packet = writer.DetachBuffer()?;
        output.send(BleEvent::Wire(format!("TX  {}", gaia::hex(&bytes))));
        let write = self.tx.WriteValueWithResultAndOptionAsync(
            &packet,
            GattWriteOption::WriteWithResponse,
        )?;
        let res = wait(write, 4, Stage::WriteCommand).await?;
        let status = res.Status()?;
        if status == GattCommunicationStatus::ProtocolError
            && res.ProtocolError().ok().and_then(|e| e.Value().ok()) == Some(15)
        {
            return Err(BleError::EncryptionRequired);
        }
        check_gatt(status)?;
        let deadline = time::Instant::now() + Duration::from_secs(3);
        loop {
            let bytes = tokio::select! {
                _ = self.lost.recv() => return Err(BleError::Link),
                result = time::timeout_at(deadline, self.incoming.recv()) => {
                    result
                        .map_err(|_| BleError::Timeout(Stage::GaiaReply))?
                        .ok_or(BleError::Link)?
                }
            };
            wire_rx(output, &bytes);
            if let Some(ack) = gaia::decode(&bytes)
                && req.matches(&ack)
            {
                let status = ack.status;
                output.send(BleEvent::Reply(req, bytes));
                return Ok(status);
            }
        }
    }

    pub async fn get(&mut self, pairs: &[(u16, u16)], out: &Output) -> Result<()> {
        for &(vendor, cmd) in pairs {
            self.send(Request::new(vendor, cmd, []), out).await?;
        }
        Ok(())
    }

    pub async fn flags(&mut self, out: &Output) -> Result<()> {
        for &(get, _, _) in &FLAGS {
            self.send(Request::new(DSP, get, []), out).await?;
        }
        Ok(())
    }

    pub async fn refresh(&mut self, out: &Output) -> Result<()> {
        self.get(&TELEMETRY, out).await?;
        self.get(
            &[
                (SENN, 0x0280),
                (SENN, 0x018b),
                (SENN, 0x0787),
                (SENN, 0x0786),
            ],
            out,
        )
        .await?;
        for idx in [0_u16, 1] {
            self.send(Request::from_words(SENN, 0x0685, &[idx]), out)
                .await?;
        }
        self.flags(out).await
    }

    pub async fn apply(
        &mut self,
        eq: EqKnobs,
        enable: bool,
        out: &Output,
    ) -> Result<()> {
        if enable {
            let status = self.send(Request::new(DSP, 0x0220, [1]), out).await?;
            if status != 0 {
                return Err(BleError::Rejected(0x0220, status));
            }
            self.send(Request::new(DSP, 0x02a0, []), out).await?;
        }
        for req in eq.writes() {
            let cmd = req.command;
            let status = self.send(req, out).await?;
            if status != 0 {
                return Err(BleError::Rejected(cmd, status));
            }
        }
        for idx in [0_u16, 1] {
            self.send(Request::from_words(SENN, 0x0685, &[idx]), out)
                .await?;
        }
        out.send(BleEvent::EqApplied);
        Ok(())
    }
}
