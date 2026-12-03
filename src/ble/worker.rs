// SPDX-License-Identifier: MIT

use super::{
    BleCommand, BleError, BleEvent, TELEMETRY, Target,
    conn::Connection,
    discover::{discover, find_paired_id},
    error::{MissingKind, Result},
    model_name,
    pair::pair_encrypted,
};
use crate::{gaia, presets};
use eframe::egui;
use std::{sync::mpsc as std_mpsc, thread, time::Duration};
use tokio::{sync::mpsc, time};
use windows::{
    Devices::Bluetooth::GenericAttributeProfile::GattCommunicationStatus,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

pub struct Output {
    tx: std_mpsc::Sender<BleEvent>,
    ctx: egui::Context,
}

impl Output {
    pub fn send(&self, event: BleEvent) {
        let _ = self.tx.send(event);
        self.ctx.request_repaint();
    }
}

struct Apartment;

impl Apartment {
    fn new() -> Result<Self> {
        // Current-thread runtime keeps WinRT objects on this MTA thread.
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

pub fn wire_rx(out: &Output, bytes: &[u8]) {
    out.send(BleEvent::Wire(format!("RX  {}", gaia::hex(bytes))));
}

pub fn start(
    ctx: egui::Context,
) -> (
    mpsc::UnboundedSender<BleCommand>,
    std_mpsc::Receiver<BleEvent>,
) {
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
    let (evt_tx, evt_rx) = std_mpsc::channel();
    let out = Output { tx: evt_tx, ctx };
    let _ = thread::Builder::new()
        .name("bt-gaia-ble".into())
        .spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
            else {
                out.send(BleEvent::Error(BleError::Missing(
                    MissingKind::BluetoothSubsystem,
                )));
                out.send(BleEvent::Idle);
                return;
            };
            runtime.block_on(run(cmd_rx, &out));
        });
    (cmd_tx, evt_rx)
}

fn disconnect(link: &mut Option<Connection>, out: &Output) {
    if link.take().is_some() {
        out.send(BleEvent::Disconnected);
    }
}

async fn pair_and_open(target: Target, out: &Output) -> Result<Connection> {
    let (device, fresh) = pair_encrypted(target.clone(), out).await?;
    out.send(BleEvent::Wire("OPEN  live post-pair handle".into()));
    match Connection::open_device(device, out).await {
        Ok(conn) => Ok(conn),
        Err(err) if fresh => {
            out.send(BleEvent::Wire(format!(
                "CONNECT  retry: {}",
                err.log_text()
            )));
            time::sleep(Duration::from_millis(2500)).await;
            let connect_target = match target.address() {
                Some(mac) => find_paired_id(mac)
                    .await
                    .map_or_else(|| target.clone(), Target::Device),
                None => target,
            };
            Connection::open(connect_target, out).await
        }
        Err(err) => Err(err),
    }
}

async fn finish_connect(
    connection: Connection,
    link: &mut Option<Connection>,
    out: &Output,
    poll_at: &mut time::Instant,
    interval: Duration,
) -> Result<()> {
    let name = connection
        .device
        .Name()
        .ok()
        .and_then(|s| model_name(&s.to_string_lossy()));
    out.send(BleEvent::Connected(name.unwrap_or("Sennheiser").into()));
    let conn = link.insert(connection);
    let result = conn.refresh(out).await;
    *poll_at = time::Instant::now() + interval;
    result
}

async fn run(mut commands: mpsc::UnboundedReceiver<BleCommand>, out: &Output) {
    let apartment = Apartment::new();
    let path = presets::path();
    if let Some(path) = path.clone() {
        match tokio::task::spawn_blocking(move || presets::load(&path)).await {
            Ok(Ok(items)) => out.send(BleEvent::PresetsLoaded(items)),
            _ => out.send(BleEvent::Error(BleError::PresetsLoad)),
        }
    } else {
        out.send(BleEvent::Error(BleError::PresetsDirMissing));
    }
    let mut link: Option<Connection> = None;
    let interval = Duration::from_secs(15);
    let mut poll_at = time::Instant::now() + interval;
    loop {
        let message = if let Some(connection) = &mut link {
            tokio::select! {
                _ = connection.lost.recv() => {
                    report(BleError::Link, &mut link, out);
                    continue;
                }
                command = commands.recv() => command,
                _ = time::sleep_until(poll_at) => {
                    let result = connection.get(&TELEMETRY, out).await;
                    poll_at = time::Instant::now() + interval;
                    if let Err(err) = result {
                        report(err, &mut link, out);
                    }
                    continue;
                }
                packet = connection.incoming.recv() => {
                    if let Some(bytes) = packet {
                        wire_rx(out, &bytes);
                    }
                    continue;
                }
            }
        } else {
            commands.recv().await
        };
        let Some(command) = message else { break };
        let result = match command {
            BleCommand::Save(items) => {
                if let Some(path) = path.clone() {
                    match tokio::task::spawn_blocking(move || {
                        presets::save(&path, &items).map(|()| items)
                    })
                    .await
                    {
                        Ok(Ok(items)) => out.send(BleEvent::PresetsSaved(items)),
                        _ => out.send(BleEvent::Error(BleError::PresetsSave)),
                    }
                }
                continue;
            }
            BleCommand::Disconnect => {
                link = None;
                out.send(BleEvent::Wire("LINK  disconnected".into()));
                out.send(BleEvent::Disconnected);
                Ok(())
            }
            _ if apartment.is_err() => {
                Err(BleError::Missing(MissingKind::BluetoothSubsystem))
            }
            BleCommand::Discover => {
                discover(out).await;
                Ok(())
            }
            BleCommand::Pair(target) => {
                disconnect(&mut link, out);
                match pair_and_open(target, out).await {
                    Ok(conn) => {
                        finish_connect(conn, &mut link, out, &mut poll_at, interval)
                            .await
                    }
                    Err(err) => Err(err),
                }
            }
            BleCommand::Connect(target) => {
                disconnect(&mut link, out);
                match Connection::open(target, out).await {
                    Ok(conn) => {
                        finish_connect(conn, &mut link, out, &mut poll_at, interval)
                            .await
                    }
                    Err(err) => Err(err),
                }
            }
            command => match link.as_mut() {
                None => Err(BleError::Link),
                Some(connection) => match command {
                    BleCommand::Refresh => connection.refresh(out).await,
                    BleCommand::ProbeFlags => connection.flags(out).await,
                    BleCommand::Send(req) => {
                        connection.send(req, out).await.map(|_| ())
                    }
                    BleCommand::Apply(eq, enable) => {
                        connection.apply(eq, enable, out).await
                    }
                    _ => unreachable!(),
                },
            },
        };
        if let Err(err) = result {
            report(err, &mut link, out);
        }
        out.send(BleEvent::Idle);
    }
}

fn report(error: BleError, link: &mut Option<Connection>, out: &Output) {
    out.send(BleEvent::Wire(format!("ERR  {}", error.log_text())));
    let broken = matches!(
        error,
        BleError::Link | BleError::Windows(_) | BleError::EncryptionRequired
    ) || matches!(
        error,
        BleError::Gatt(c) if c == GattCommunicationStatus::Unreachable.0
    );
    if broken {
        disconnect(link, out);
    }
    out.send(BleEvent::Error(error));
}
