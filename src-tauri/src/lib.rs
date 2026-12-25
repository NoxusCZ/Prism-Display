pub mod codec;
pub mod discovery;
pub mod display;
pub mod error;
pub mod input;
pub mod media;
pub mod protocol;
pub mod renderer;
pub mod transport;
use crossbeam_channel::{bounded, Sender};
use discovery::Peers;
use error::{Error, ResultOf};
use protocol::{DeviceInfo, DisplayConfig, HidEvent};
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use transport::{Action, Network, Settings, Status};

struct Engine {
    me: DeviceInfo,
    peers: Peers,
    status: Arc<Mutex<Status>>,
    tx: Sender<Action>,
    discovery: Mutex<Option<mdns_sd::ServiceDaemon>>,
    warning: String,
}
impl Engine {
    fn send(&self, a: Action) -> ResultOf<()> {
        self.tx.try_send(a).map_err(|_| {
            Error::Message("Connection service unavailable. Restart PrismDisplay.".into())
        })
    }
}
#[derive(serde::Serialize)]
struct Snapshot {
    me: DeviceInfo,
    devices: Vec<DeviceInfo>,
    session: Status,
    discoverable: bool,
    warning: String,
    addresses: Vec<String>,
}
#[tauri::command]
fn snapshot(engine: State<Engine>) -> Snapshot {
    let mut devices: Vec<_> = engine.peers.lock().unwrap().values().cloned().collect();
    devices.sort_by_key(|d| {
        (
            d.connection_type != protocol::ConnectionType::UsbBridge,
            d.name.clone(),
        )
    });
    let mut ids = std::collections::HashSet::new();
    devices.retain(|d| ids.insert(d.id.clone()));
    let addresses: Vec<String> = discovery::addresses()
        .iter()
        .map(ToString::to_string)
        .collect();
    let mut me = engine.me.clone();
    if let Some(ip) = addresses.first() {
        me.ip = ip.clone();
    }
    Snapshot {
        me,
        addresses,
        devices,
        session: engine.status.lock().unwrap().clone(),
        discoverable: engine.discovery.lock().unwrap().is_some(),
        warning: engine.warning.clone(),
    }
}
#[tauri::command]
fn refresh(engine: State<Engine>) -> ResultOf<()> {
    let mut guard = engine.discovery.lock().unwrap();
    if let Some(old) = guard.take() {
        let _ = old.shutdown();
    }
    engine.peers.lock().unwrap().clear();
    *guard = Some(discovery::browse(engine.me.clone(), engine.peers.clone())?);
    Ok(())
}
#[tauri::command]
fn connect(device: DeviceInfo, settings: Settings, engine: State<Engine>) -> ResultOf<()> {
    if discovery::addresses()
        .iter()
        .any(|ip| ip.to_string() == device.ip)
    {
        return Err(Error::Message(
            "Enter the other computer’s IP address.".into(),
        ));
    }
    engine.send(Action::Connect(device, settings))
}
#[tauri::command]
fn confirm(engine: State<Engine>) -> ResultOf<()> {
    engine.send(Action::Confirm)
}
#[tauri::command]
fn disconnect(engine: State<Engine>) -> ResultOf<()> {
    engine.send(Action::Stop)
}
#[tauri::command]
fn set_control(code: String, enabled: bool, engine: State<Engine>) -> ResultOf<()> {
    let status = engine.status.lock().unwrap();
    if !status.host || !status.live_control || status.state != "active" || status.code != code {
        return Err(Error::Message(
            "Reconnect both devices with PrismDisplay 0.1.8 or later.".into(),
        ));
    }
    engine.send(Action::SetControl(code, enabled))
}
#[tauri::command]
fn hid(event: HidEvent, engine: State<Engine>) -> ResultOf<()> {
    engine.send(Action::Input(event))
}
#[tauri::command]
fn change(config: DisplayConfig, engine: State<Engine>) -> ResultOf<()> {
    engine.send(Action::Change(config))
}
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        if let Some(e) = app.try_state::<Engine>() {
                            let _ = e.send(Action::Stop);
                        }
                    }
                })
                .build(),
        )
        .setup(|app| {
            let win = app.get_webview_window("main").unwrap();
            media::effects(&win);
            let me = discovery::local();
            let peers = Peers::default();
            let (tx, rx) = bounded(1024);
            let size = win
                .current_monitor()?
                .map(|m| [m.size().width, m.size().height])
                .unwrap_or([1920, 1080]);
            let mut warning = String::new();
            let mut daemon = None;
            let status = match Network::bind(
                me.clone(),
                size,
                rx,
                app.handle().clone(),
                peers.clone(),
                Arc::new(move |m| media::run(m, &win)),
            ) {
                Ok(net) => {
                    let status = net.status.clone();
                    std::thread::spawn(move || net.run());
                    match discovery::browse(me.clone(), peers.clone()) {
                        Ok(d) => daemon = Some(d),
                        Err(e) => {
                            warning = format!("Bonjour unavailable. Using LAN discovery. {e}")
                        }
                    }
                    status
                }
                Err(e) => {
                    warning = format!(
                        "Cannot listen on UDP {}. Close other copies of PrismDisplay. {e}",
                        me.port
                    );
                    Arc::new(Mutex::new(Status {
                        state: "idle".into(),
                        ..Default::default()
                    }))
                }
            };
            if app
                .global_shortcut()
                .register("CommandOrControl+Shift+D")
                .is_err()
            {
                warning.push_str(" Disconnect shortcut unavailable.")
            }
            let handle = app.handle().clone();
            let _ = ctrlc::set_handler(move || {
                handle.exit(0);
            });
            let stop = tx.clone();
            let hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let _ = stop.try_send(Action::Stop);
                hook(info)
            }));
            app.manage(Engine {
                me,
                peers,
                status,
                tx,
                discovery: Mutex::new(daemon),
                warning,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            refresh,
            connect,
            confirm,
            disconnect,
            set_control,
            hid,
            change
        ])
        .build(tauri::generate_context!())
        .expect("Cannot open PrismDisplay");
    app.run(|app, event| {
        if matches!(
            event,
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
        ) {
            if let Some(e) = app.try_state::<Engine>() {
                let _ = e.send(Action::Quit);
                if let Some(d) = e.discovery.lock().unwrap().take() {
                    let _ = d.shutdown();
                }
            }
        }
    });
}
