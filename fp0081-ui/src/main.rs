//! Window and messages for fingerprint login.
//!   fp0081-ui            opens the window
//!   fp0081-ui --watch    stays in the background and shows a message when a finger is needed
//!
//! Read in this order: `fingers`, `request`, `device`, then `hands`, `window` and `popup`.

mod device;
mod fingers;
mod hands;
mod popup;
mod request;
mod window;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio::{self, ApplicationCommandLine, ApplicationFlags, ApplicationHoldGuard};
use gtk::glib;

use device::Fprintd;
use popup::Popup;
use request::Signal;
use window::Window;

const APP_ID: &str = "org.fp0081.Fingerprints";

#[derive(Default)]
struct State {
    fprintd: RefCell<Option<Rc<Fprintd>>>,
    window: RefCell<Option<Rc<Window>>>,
    popup: RefCell<Option<Rc<Popup>>>,
    /// Keeps the program running without a window.
    background: RefCell<Option<ApplicationHoldGuard>>,
    locked: Cell<bool>,
}

impl State {
    fn signal(&self, signal: Signal) {
        let window = self.window.borrow().clone();
        let busy = window.as_ref().is_some_and(|w| w.is_busy());
        if let Some(popup) = self.popup.borrow().as_ref() {
            // Our own window shows its messages itself, and the lock screen has its own.
            popup.signal(&signal, busy || self.locked.get());
        }
        if let Some(window) = window {
            window.signal(signal);
        }
    }
}

async fn open(app: adw::Application, state: Rc<State>, watch: bool) {
    let known = state.fprintd.borrow().clone();
    let fprintd = match known {
        Some(fprintd) => fprintd,
        None => {
            let weak = Rc::downgrade(&state);
            let on_signal = move |signal| {
                if let Some(state) = weak.upgrade() {
                    state.signal(signal);
                }
            };
            match Fprintd::connect(on_signal).await {
                Ok(fprintd) => state.fprintd.borrow_mut().insert(fprintd).clone(),
                Err(e) => {
                    eprintln!("error: {e}");
                    return;
                }
            }
        }
    };
    if watch {
        if state.popup.borrow().is_none() {
            state.popup.replace(Some(Popup::new(&app)));
            state.background.replace(Some(app.hold()));
            watch_lock_screen(&state).await;
        }
        return;
    }
    let open = state.window.borrow().clone();
    let window = open.unwrap_or_else(|| {
        let window = Window::new(&app, fprintd);
        let weak = Rc::downgrade(&state);
        window.window.connect_destroy(move |_| {
            if let Some(state) = weak.upgrade() {
                state.window.replace(None);
            }
        });
        state.window.replace(Some(window.clone()));
        window
    });
    window.window.present();
    if !window.is_busy() {
        window.refresh().await;
    }
}

/// While the screen is locked, GNOME shows its own fingerprint message.
async fn watch_lock_screen(state: &Rc<State>) {
    const NAME: &str = "org.gnome.ScreenSaver";
    let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else {
        return;
    };
    let weak = Rc::downgrade(state);
    // Lives as long as the program.
    std::mem::forget(bus.subscribe_to_signal(
        Some(NAME),
        Some(NAME),
        Some("ActiveChanged"),
        None,
        None,
        gio::DBusSignalFlags::NONE,
        move |s| {
            if let (Some(state), Some((locked,))) = (weak.upgrade(), s.parameters.get()) {
                state.locked.set(locked);
            }
        },
    ));
    let path = "/org/gnome/ScreenSaver";
    let flags = gio::DBusCallFlags::NO_AUTO_START;
    let answer = bus
        .call_future(Some(NAME), path, NAME, "GetActive", None, None, flags, 5000)
        .await;
    if let Some((locked,)) = answer.ok().and_then(|a| a.get()) {
        state.locked.set(locked);
    }
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let state = Rc::new(State::default());
    let for_action = state.clone();
    app.connect_startup(move |app| {
        // A click on the message opens the window.
        let action = gio::SimpleAction::new("open", None);
        let (weak, state) = (app.downgrade(), for_action.clone());
        action.connect_activate(move |_, _| {
            if let Some(app) = weak.upgrade() {
                glib::spawn_future_local(open(app, state.clone(), false));
            }
        });
        app.add_action(&action);
        // For the install script, to replace a running program.
        let quit = gio::SimpleAction::new("quit", None);
        let weak = app.downgrade();
        quit.connect_activate(move |_, _| {
            if let Some(app) = weak.upgrade() {
                app.quit();
            }
        });
        app.add_action(&quit);
        let style = gtk::CssProvider::new();
        style.load_from_string(include_str!("style.css"));
        if let Some(display) = gtk::gdk::Display::default() {
            let priority = gtk::STYLE_PROVIDER_PRIORITY_APPLICATION;
            gtk::style_context_add_provider_for_display(&display, &style, priority);
        }
        gtk::Window::set_default_icon_name(APP_ID);
    });
    app.connect_command_line(move |app, line: &ApplicationCommandLine| {
        let watch = match &line.arguments()[1..] {
            [] => false,
            [option] if option == "--watch" => true,
            _ => {
                eprintln!("usage: fp0081-ui [--watch]");
                return glib::ExitCode::from(2);
            }
        };
        let hold = app.hold(); // until the window is open
        let opening = open(app.clone(), state.clone(), watch);
        glib::spawn_future_local(async move {
            opening.await;
            drop(hold);
        });
        glib::ExitCode::SUCCESS
    });
    app.run()
}
