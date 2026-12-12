use std::{error::Error, rc::Rc};

use slint::{Color, ToSharedString, VecModel};
use spell_framework::{
    Action, cast_spell,
    layer_properties::{LayerAnchor, LayerType, WindowConf},
    vault::{
        Observer,
        notification::{CloseReason, NotiError, NotificationAction, NotifyEvent, Timeout},
    },
};
slint::include_modules!();
spell_framework::generate_widgets![YoungNC];

fn main() -> Result<(), Box<dyn Error>> {
    let notinc = YoungNCSpell::invoke_spell(
        "youngnc",
        WindowConf::builder()
            .width(950_u32)
            .height(830_u32)
            .anchor_1(LayerAnchor::RIGHT)
            .anchor_2(LayerAnchor::BOTTOM)
            .margins(0, -250, 0, 0)
            .layer_type(LayerType::Top)
            .build()
            .unwrap(),
    );

    notinc.on_a_input_region({
        let handle = notinc.get_handler().clone();
        move |x, y, width, height| {
            handle.add_input_region(x, y, width, height);
        }
    });

    notinc.on_r_input_region({
        let handle = notinc.get_handler().clone();
        move |x, y, width, height| {
            handle.subtract_input_region(x, y, width, height);
        }
    });

    notinc.on_noti_close({
        let handle = notinc.get_handler().clone();
        move |id| {
            handle.perform_action(Action::NotificationMessage(NotificationAction::CallClose {
                id: id.try_into().unwrap(),
                reason: CloseReason::Dismissed,
            }));
        }
    });

    notinc.on_action_called({
        let handle = notinc.get_handler().clone();
        move |action, id| {
            handle.perform_action(Action::NotificationMessage(
                NotificationAction::ActionInvoked {
                    id: id as u32,
                    action_key: action.to_string(),
                },
            ));
        }
    });

    notinc.subtract_input_region(0, 0, 950, 830);

    cast_spell!(notification: notinc)
}

impl Observer<NotifyEvent> for YoungNC {
    type ResultOutput = ();
    type ErrorOutput = NotiError;

    fn process_message(&self, event: NotifyEvent) -> Result<Self::ResultOutput, Self::ErrorOutput> {
        match event {
            NotifyEvent::Noti(notification) => {
                println!("New Notification called: {:#?}", notification);
                let actions: Vec<NotiAction> = notification
                    .actions
                    .chunks_exact(2)
                    .map(|val| NotiAction {
                        action: val[0].to_shared_string(), //SharedString::from(val[0]),
                        display: val[1].to_shared_string(),
                    })
                    .collect();
                self.invoke_add_notif(
                    notification.id as i32,
                    notification.appname.to_shared_string(),
                    notification.summary.to_shared_string(),
                    notification.body.to_shared_string(),
                    give_timeout(notification.timeout),
                    Color::from_rgb_u8(63, 185, 80),
                    Rc::new(VecModel::from(actions)).into(),
                );
            }
            NotifyEvent::NotificationClosed(_id) => {}
        }
        Ok(())
    }
}

fn give_timeout(timeout: Timeout) -> i32 {
    match timeout {
        Timeout::Default => 5,
        Timeout::Never => 10,
        Timeout::Milliseconds(val) => val,
    }
}
