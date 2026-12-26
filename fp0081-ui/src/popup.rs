//! The message that appears when a program asks for a finger.
//!
//! It is a GNOME notification and not a window, because GNOME gives a new window the keyboard:
//! somebody typing a password in a terminal would type into our window instead.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::gio::{Notification, NotificationPriority, ThemedIcon};
use gtk::glib;

use crate::request::{Change, Request, Signal, View};

/// How long a result stays visible.
const RESULT_TIME: Duration = Duration::from_millis(1800);
/// A new message with the same id replaces the old one.
const ID: &str = "finger-needed";

pub struct Popup {
    app: adw::Application,
    request: RefCell<Request>,
    /// Counts the changes, so that an old timer does not close a newer message.
    changes: Cell<u32>,
}

impl Popup {
    pub fn new(app: &adw::Application) -> Rc<Self> {
        app.withdraw_notification(ID); // left over from a crash
        Rc::new(Popup {
            app: app.clone(),
            request: RefCell::default(),
            changes: Cell::new(0),
        })
    }

    /// `quiet` keeps it hidden, for example while the screen is locked.
    pub fn signal(self: &Rc<Self>, signal: &Signal, quiet: bool) {
        let change = self.request.borrow_mut().signal(signal);
        match change {
            Some(_) if quiet => self.close(),
            Some(Change::Show(view)) => self.show(view),
            Some(Change::Close) => self.close(),
            None => {}
        }
    }

    fn close(&self) {
        self.request.borrow_mut().closed();
        self.changes.set(self.changes.get() + 1);
        self.app.withdraw_notification(ID);
    }

    fn show(self: &Rc<Self>, view: View) {
        let (icon, title, text) = match view {
            View::Waiting => (
                "auth-fingerprint-symbolic",
                "Touch the fingerprint sensor",
                "A program asks for your finger.",
            ),
            View::TouchAgain => (
                "auth-fingerprint-symbolic",
                "Please touch again",
                "Cover the whole sensor and hold for a second.",
            ),
            View::Recognised => (
                "object-select-symbolic",
                "Recognised",
                "Your finger was accepted.",
            ),
            View::NotRecognised => (
                "dialog-error-symbolic",
                "Not recognised",
                "Use your password if you are asked for it.",
            ),
            View::TryAgain => (
                "dialog-warning-symbolic",
                "Not recognised",
                "Please try again.",
            ),
        };
        let message = Notification::new(title);
        message.set_body(Some(text));
        message.set_icon(&ThemedIcon::new(icon));
        // Urgent messages stay until we take them away.
        message.set_priority(NotificationPriority::Urgent);
        message.set_default_action("app.open");
        self.app.send_notification(Some(ID), &message);

        self.changes.set(self.changes.get() + 1);
        if view.is_result() {
            let (this, change) = (self.clone(), self.changes.get());
            glib::timeout_add_local_once(RESULT_TIME, move || {
                if this.changes.get() == change {
                    this.close();
                }
            });
        }
    }
}
