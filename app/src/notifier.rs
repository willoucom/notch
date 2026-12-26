//! The notification of the design system, which the domains display: a new one
//! replaces the one that is displayed, whichever domain displays it.

use std::{cell::RefCell, rc::Rc};

use slint::{ComponentHandle, Weak};

use crate::{IslandWindow, NotificationWindow, System};

pub struct Notifier {
    island: Weak<IslandWindow>,
    window: NotificationWindow,
    system: Rc<dyn System>,
    /// The link that the action opens, while the notification is displayed.
    link: RefCell<Option<String>>,
}

impl Notifier {
    pub fn new(
        island: &IslandWindow,
        window: NotificationWindow,
        system: Rc<dyn System>,
    ) -> Rc<Self> {
        let notifier = Rc::new(Self {
            island: island.as_weak(),
            window,
            system,
            link: RefCell::default(),
        });
        let weak = Rc::downgrade(&notifier);
        notifier.window.on_action_run(move || {
            if let Some(notifier) = weak.upgrade() {
                notifier.open_link();
            }
        });
        let weak = Rc::downgrade(&notifier);
        notifier.window.on_closed(move || {
            if let Some(notifier) = weak.upgrade() {
                notifier.end();
            }
        });
        notifier
    }

    /// Displays the notification with these texts. Its action opens the link.
    pub fn notify(&self, title: &str, message: &str, link: &str) {
        if self.link.borrow().is_none() {
            let Some(island) = self.island.upgrade() else {
                return;
            };
            self.system.place_notification(&island, &self.window);
            self.window.show().expect("the notification has a window");
            self.system.bring_notification_to_front(&self.window);
        }
        self.window.invoke_notify(title.into(), message.into());
        self.link.replace(Some(link.into()));
    }

    /// Whether the notification is displayed, with this link.
    pub fn displays(&self, link: &str) -> bool {
        self.link.borrow().as_deref() == Some(link)
    }

    fn open_link(&self) {
        let link = self.link.borrow().clone();
        if let Some(link) = link {
            self.system.open_in_browser(&link);
        }
    }

    /// The closing of the notification has ended.
    fn end(&self) {
        self.link.take();
        self.window.hide().expect("the notification has a window");
    }
}
