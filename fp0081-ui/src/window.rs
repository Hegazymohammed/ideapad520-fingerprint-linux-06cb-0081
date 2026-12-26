//! The window: add, test and delete fingers.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use async_channel::{Receiver, Sender};
use gtk::glib;

use crate::device::{Fprintd, Outcome, Result, Step};
use crate::fingers::{Finger, FINGERS};
use crate::hands::Hands;
use crate::request::Signal;

const START_HINT: &str = "Click a finger to add it. Green fingers can unlock your laptop.";

pub struct Window {
    pub window: adw::ApplicationWindow,
    fprintd: Rc<Fprintd>,
    /// fprintd's signals while a finger is added or tested.
    signals: (Sender<Signal>, Receiver<Signal>),
    busy: Cell<bool>,
    added: RefCell<Vec<Finger>>,
    rows: RefCell<Vec<adw::ActionRow>>,
    hands: Hands,
    list: adw::PreferencesGroup,
    title: gtk::Label,
    hint: gtk::Label,
    progress: gtk::LevelBar,
    cancel: gtk::Button,
}

impl Window {
    pub fn new(app: &adw::Application, fprintd: Rc<Fprintd>) -> Rc<Self> {
        Rc::new_cyclic(|this: &Weak<Window>| {
            let clicked = this.clone();
            let hands = Hands::new(move |finger| {
                if let Some(window) = clicked.upgrade() {
                    window.finger_clicked(finger);
                }
            });
            let title = gtk::Label::builder()
                .css_classes(["title-4"])
                .wrap(true)
                .build();
            let hint = gtk::Label::builder()
                .css_classes(["dimmed"])
                .wrap(true)
                .justify(gtk::Justification::Center)
                .build();
            let progress = gtk::LevelBar::builder()
                .mode(gtk::LevelBarMode::Discrete)
                .visible(false)
                .build();
            for offset in [
                gtk::LEVEL_BAR_OFFSET_LOW,
                gtk::LEVEL_BAR_OFFSET_HIGH,
                gtk::LEVEL_BAR_OFFSET_FULL,
            ] {
                progress.remove_offset_value(Some(offset)); // one colour all the time
            }
            let cancel = gtk::Button::builder()
                .label("Cancel")
                .css_classes(["pill"])
                .halign(gtk::Align::Center)
                .visible(false)
                .build();
            let signals = async_channel::unbounded();
            let sender = signals.0.clone();
            cancel.connect_clicked(move |_| {
                let _ = sender.try_send(Signal::Cancel);
            });

            let list = adw::PreferencesGroup::builder()
                .title("Added fingers")
                .build();
            let content = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(14)
                .margin_top(12)
                .margin_bottom(24)
                .margin_start(20)
                .margin_end(20)
                .build();
            content.append(&hands.widget);
            let names = gtk::Box::builder().homogeneous(true).build();
            for name in ["Left hand", "Right hand"] {
                names.append(
                    &gtk::Label::builder()
                        .label(name)
                        .css_classes(["heading"])
                        .build(),
                );
            }
            content.append(&names);
            for part in [&title, &hint] {
                content.append(part);
            }
            content.append(&progress);
            content.append(&cancel);
            content.append(&list);

            let view = adw::ToolbarView::new();
            view.add_top_bar(&adw::HeaderBar::new());
            let scrolled = gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .child(
                    &adw::Clamp::builder()
                        .maximum_size(520)
                        .child(&content)
                        .build(),
                )
                .build();
            view.set_content(Some(&scrolled));
            let window = adw::ApplicationWindow::builder()
                .application(app)
                .title("Fingerprints")
                .default_width(480)
                .default_height(620)
                .content(&view)
                .build();
            // Closing the window also ends what it was doing.
            let sender = signals.0.clone();
            window.connect_close_request(move |_| {
                let _ = sender.try_send(Signal::Cancel);
                glib::Propagation::Proceed
            });
            Window {
                window,
                fprintd,
                signals,
                busy: Cell::new(false),
                added: RefCell::default(),
                rows: RefCell::default(),
                hands,
                list,
                title,
                hint,
                progress,
                cancel,
            }
        })
    }

    pub fn is_busy(&self) -> bool {
        self.busy.get()
    }

    pub fn signal(&self, signal: Signal) {
        if self.busy.get() {
            let _ = self.signals.0.try_send(signal);
        }
    }

    fn say(&self, title: &str, hint: &str) {
        self.title.set_label(title);
        self.title.set_visible(!title.is_empty());
        self.hint.set_label(hint);
        let text = format!("{title} {hint}");
        self.title
            .announce(&text, gtk::AccessibleAnnouncementPriority::Medium);
    }

    /// Reads the list of fingers from fprintd and shows it.
    pub async fn refresh(self: &Rc<Self>) {
        match self.fprintd.enrolled().await {
            Ok(added) => {
                if self.title.label().is_empty() {
                    self.say("", START_HINT);
                }
                self.show_list(&added);
                self.added.replace(added);
                self.hands.update(&self.added.borrow(), None);
            }
            Err(e) => self.say("Fingerprints are not available", &e),
        }
    }

    fn show_list(self: &Rc<Self>, added: &[Finger]) {
        for row in self.rows.take() {
            self.list.remove(&row);
        }
        for finger in FINGERS.into_iter().filter(|f| added.contains(f)) {
            let row = adw::ActionRow::builder().title(finger.label()).build();
            row.add_prefix(&gtk::Image::from_icon_name("auth-fingerprint-symbolic"));
            let test = gtk::Button::builder()
                .label("Test")
                .valign(gtk::Align::Center)
                .build();
            let window = self.clone();
            test.connect_clicked(move |_| window.start(finger, false));
            let delete = gtk::Button::builder()
                .icon_name("user-trash-symbolic")
                .tooltip_text("Delete this finger")
                .css_classes(["flat"])
                .valign(gtk::Align::Center)
                .build();
            let window = self.clone();
            delete.connect_clicked(move |_| window.ask_to_delete(finger));
            row.add_suffix(&test);
            row.add_suffix(&delete);
            self.list.add(&row);
            self.rows.borrow_mut().push(row);
        }
        if added.is_empty() {
            let row = adw::ActionRow::builder()
                .title("No finger yet")
                .subtitle("You unlock your laptop with your password")
                .build();
            self.list.add(&row);
            self.rows.borrow_mut().push(row);
        }
    }

    fn finger_clicked(self: &Rc<Self>, finger: Finger) {
        let is_added = self.added.borrow().contains(&finger);
        self.start(finger, !is_added);
    }

    /// Adds (true) or tests (false) a finger.
    fn start(self: &Rc<Self>, finger: Finger, add: bool) {
        if self.busy.replace(true) {
            return;
        }
        let this = self.clone();
        glib::spawn_future_local(async move {
            this.hands.update(&this.added.borrow(), Some(finger));
            this.list.set_sensitive(false);
            this.cancel.set_visible(true);
            let result = if add {
                this.add(finger).await
            } else {
                this.test(finger).await
            };
            this.cancel.set_visible(false);
            this.progress.set_visible(false);
            this.list.set_sensitive(true);
            this.busy.set(false);
            let (title, hint) = match result {
                Ok(text) => text,
                Err(e) => ("That did not work", e),
            };
            this.say(title, &hint);
            this.refresh().await;
        });
    }

    async fn add(&self, finger: Finger) -> Result<(&'static str, String)> {
        let name = finger.label();
        self.say("One moment", "You may be asked for your password first.");
        let touches = self.fprintd.touches().await?;
        self.progress.set_max_value(f64::from(touches));
        self.progress.set_value(0.0);
        self.progress.set_visible(true);
        let done = Cell::new(0);
        self.say(
            &format!("Adding: {name}"),
            "Touch the sensor with this finger and hold it for a second.",
        );
        let on_step = |step| match step {
            Step::Touched => {
                done.set(done.get() + 1);
                self.progress.set_value(f64::from(done.get()));
                self.say(
                    &format!("Good! {} of {touches}", done.get()),
                    "Lift your finger, then touch again.",
                );
            }
            Step::TouchAgain => self.say(
                "Please touch again",
                "Cover the whole sensor and hold your finger for a second.",
            ),
        };
        let outcome = self.fprintd.add(finger, &self.signals.1, on_step).await?;
        Ok(match outcome {
            Outcome::Yes => (
                "Finger added",
                format!("{name} can now unlock your laptop."),
            ),
            Outcome::Cancelled => ("Cancelled", "No finger was added.".into()),
            Outcome::Duplicate | Outcome::No => (
                "This finger is already added",
                "Use a finger that is not green, or delete the old one first.".into(),
            ),
        })
    }

    async fn test(&self, finger: Finger) -> Result<(&'static str, String)> {
        let name = finger.label();
        self.say(&format!("Testing: {name}"), "Touch the sensor.");
        let on_step = |_| {
            self.say(
                "Please touch again",
                "Cover the whole sensor and hold your finger for a second.",
            );
        };
        let outcome = self.fprintd.test(finger, &self.signals.1, on_step).await?;
        Ok(match outcome {
            Outcome::Yes => ("It works", format!("Recognised: {name}.")),
            Outcome::Cancelled => ("Cancelled", START_HINT.into()),
            _ => ("Not recognised", format!("Please try again with: {name}.")),
        })
    }

    fn ask_to_delete(self: &Rc<Self>, finger: Finger) {
        if self.busy.get() {
            return;
        }
        let last = self.added.borrow().len() == 1;
        let result = if last {
            "This is your last finger. After this you unlock your laptop with your password."
        } else {
            "It will no longer unlock your laptop."
        };
        let body = format!("{}. {result}", finger.label());
        let dialog = adw::AlertDialog::new(Some("Delete this finger?"), Some(&body));
        dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
        dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let this = self.clone();
        glib::spawn_future_local(async move {
            let answer = dialog.choose_future(Some(&this.window)).await;
            if answer != "delete" || this.busy.replace(true) {
                return;
            }
            let result = this.fprintd.delete(finger).await;
            this.busy.set(false);
            match result {
                Ok(()) => this.say("Finger deleted", &finger.label()),
                Err(e) => this.say("That did not work", &e),
            }
            this.refresh().await;
        });
    }
}
