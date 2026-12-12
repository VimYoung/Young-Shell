use crate::{portmanteau::Portmanteau, process_handler::initialise_executor};
use std::{
    env,
    error::Error,
    process::{Command, Stdio},
    rc::Rc,
};

mod bar;
mod menu;
mod portmanteau;
mod process_handler;
mod workspace;
use bar::configure_bar;
use menu::configure_menu;
use slint::ComponentHandle;
use spell_framework::{
    Action, AsyncAction, cast_spell,
    layer_properties::{Dimension, LayerAnchor, LayerType, WindowConf},
    vault::{
        Observer, Registry,
        ipc::IpcEvent,
        wifi::{ConnectionStatus as SpellConnectionStatus, WifiAction, WifiEvent},
    },
};
use workspace::configure_workpaces;

slint::include_modules!();
spell_framework::generate_widgets![TopBar, Menu, Workspaces, Dock];

fn main() -> Result<(), Box<dyn Error>> {
    unsafe {
        env::set_var("RUST_BACKTRACE", "1");
    }
    let mut bar = TopBarSpell::invoke_spell(
        "top-bar",
        WindowConf::builder()
            .width(Dimension::Full)
            .height(610_u32)
            .anchor_1(LayerAnchor::TOP)
            .layer_type(LayerType::Top)
            .exclusive_zone(30)
            .natural_scroll(true)
            .monitor("eDP-1".to_string())
            .build()
            .unwrap(),
    );
    let mut menu = MenuSpell::invoke_spell(
        "menu",
        WindowConf::builder()
            .width(376_u32)
            .height(576_u32)
            .anchor_1(LayerAnchor::TOP)
            .anchor_2(LayerAnchor::LEFT)
            .layer_type(LayerType::Top)
            .build()
            .unwrap(),
    );
    let mut workspace = WorkspacesSpell::invoke_spell(
        "workspace",
        WindowConf::builder()
            .width(9_u32)
            .height(830_u32)
            .anchor_1(LayerAnchor::LEFT)
            .layer_type(LayerType::Top)
            .build()
            .unwrap(),
    );
    let dock = DockSpell::invoke_spell(
        "dock",
        WindowConf::builder()
            .width(420_u32)
            .height(80_u32)
            .anchor_1(LayerAnchor::BOTTOM)
            .margins(0, 0, -20, 0)
            .layer_type(LayerType::Top)
            .build()
            .unwrap(),
    );

    let bar_x = bar.as_weak().clone();
    let (sender, receiver) = calloop::channel::channel::<Portmanteau>();

    std::thread::spawn(move || {
        if let Err(err) = initialise_executor(bar_x, receiver) {
            panic!("Error in helper thread: {:?}", err);
        };
    });

    let bar_tx = bar.get_handler();
    let menu_tx = menu.get_handler();
    let menu_tx_another = menu_tx.clone();

    configure_menu(
        &mut menu,
        bar.as_weak().clone(),
        workspace.as_weak().clone(),
    );
    let dock_apps = configure_bar(
        &mut bar,
        bar_tx,
        menu_tx_another,
        menu.as_weak().clone(),
        sender,
    );
    let dock_model = Rc::new(slint::VecModel::from(dock_apps));
    dock.set_docked_apps(dock_model.clone().into());
    // dock.subtract_input_region(0, 0, 420, 80);
    dock.on_hovered_on({
        let hx = dock.get_handler();
        move || {
            hx.add_input_region(0, 0, 420, 60);
        }
    });

    dock.on_hovered_off({
        let hx = dock.get_handler();
        move || {
            hx.subtract_input_region(0, 0, 420, 60);
        }
    });
    dock.on_open_app(|string_val| {
        let binding = string_val.to_string();
        let mut final_comm = Command::new("setsid");
        final_comm.arg("sh");
        final_comm.arg("-c");
        final_comm.arg(binding);
        println!("{:?}", final_comm);
        final_comm
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
    });
    configure_workpaces(&mut workspace);
    menu_tx.toggle();
    let mut registry = Registry::default();
    registry.add_ipc_listener(
        "top-bar".to_string(),
        Box::new(bar.ui.clone_strong())
            as Box<dyn Observer<IpcEvent, ResultOutput = String, ErrorOutput = Box<dyn Error>>>,
    );
    registry.add_wifi_listener(Box::new(WifiObserver {
        ui: bar.ui.clone_strong(),
        handler: bar.get_handler(),
    }));

    cast_spell!(
        windows: [menu, bar, workspace, dock],
        registry: registry
    )
}

impl Observer<IpcEvent> for TopBar {
    type ResultOutput = String;
    type ErrorOutput = Box<dyn Error>;

    fn process_message(&self, event: IpcEvent) -> Result<Self::ResultOutput, Self::ErrorOutput> {
        match event {
            IpcEvent::GetType { key: _ } => {}
            IpcEvent::ChangeVal { key: _, val: _ } => {}
            IpcEvent::CustomCommand { command } => match command.as_str() {
                "toggle_search" => {
                    let val = !self.get_search_active();
                    self.set_search_active(val);
                }
                "toggle_clip" => {
                    self.set_selected(SelectedSection::Clipboard);
                    self.set_search_active(true);
                }
                "toggle_wifi" => {
                    self.set_selected(SelectedSection::Wifi);
                    self.set_search_active(true);
                }
                _ => {}
            },
        }

        Ok(String::from(""))
    }
}

struct WifiObserver {
    ui: TopBar,
    handler: spell_framework::wayland_adapter::WinHandle,
}

impl Observer<WifiEvent> for WifiObserver {
    type ResultOutput = ();
    type ErrorOutput = Box<dyn Error>;

    fn process_message(&self, event: WifiEvent) -> Result<Self::ResultOutput, Self::ErrorOutput> {
        match event {
            WifiEvent::Networks(networks, _) => {
                let wifi_lines: Vec<WifiLineData> = networks
                    .into_iter()
                    .map(|network| WifiLineData {
                        connection_status: match network.connection_status {
                            SpellConnectionStatus::Connected => ConnectionStatus::Connected,
                            SpellConnectionStatus::Known => ConnectionStatus::Known,
                            SpellConnectionStatus::Unknown => ConnectionStatus::Unknown,
                        },
                        name: network.name.into(),
                        pass_error: network.pass_error,
                        strength: network.strength,
                    })
                    .collect();
                let mut wifi_lines = wifi_lines;
                wifi_lines.sort_by(|left, right| {
                    let priority = |network: &WifiLineData| match &network.connection_status {
                        ConnectionStatus::Connected | ConnectionStatus::Known => 0,
                        ConnectionStatus::Connecting => 1,
                        ConnectionStatus::Unknown => 2,
                    };
                    priority(left)
                        .cmp(&priority(right))
                        .then_with(|| left.name.as_str().cmp(right.name.as_str()))
                });
                let connected_network = wifi_lines
                    .iter()
                    .position(|network| {
                        matches!(network.connection_status, ConnectionStatus::Connected)
                    })
                    .map(|index| index as i32)
                    .unwrap_or(-1);
                self.ui
                    .set_wifi_lines(Rc::new(slint::VecModel::from(wifi_lines)).into());
                self.ui.set_connected_network(connected_network);
            }
            WifiEvent::AccessPointsChanged
            | WifiEvent::DeviceChanged { .. }
            | WifiEvent::ActiveConnectionsChanged
            | WifiEvent::WirelessEnabledChanged
            | WifiEvent::SettingsChanged(_)
            | WifiEvent::ConnectivityChanged
            | WifiEvent::NetworkManagerRestarted
            | WifiEvent::Unknown => {
                self.handler
                    .perform_action(Action::AsyncMessage(AsyncAction::NetworkAction(
                        WifiAction::FetchNetworkInfo,
                    )));
            }
        }
        Ok(())
    }
}
