//! Talks to fprintd, with the same requests as `fprintd-enroll`, `-verify` and `-delete`.
//! fprintd and polkit decide what is allowed; pictures never come through here.

use std::rc::Rc;

use adw::prelude::*;
use async_channel::Receiver;
use gtk::gio::{BusType, DBusCallFlags, DBusConnection, DBusError, DBusSignalFlags};
use gtk::glib::{self, Variant};

use crate::fingers::Finger;
use crate::request::Signal;

const FPRINTD: &str = "net.reactivated.Fprint";
const MANAGER: &str = "net.reactivated.Fprint.Manager";
const DEVICE: &str = "net.reactivated.Fprint.Device";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const QUICK: i32 = 25_000;
/// The user may first have to type a password.
const WITH_PASSWORD: i32 = 180_000;

/// An error as a sentence for the user.
pub type Result<T> = std::result::Result<T, String>;

pub struct Fprintd {
    bus: DBusConnection,
}

/// One step while a finger is added or tested.
pub enum Step {
    Touched,
    TouchAgain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Yes,
    No,
    /// This finger is already stored under another name.
    Duplicate,
    Cancelled,
}

impl Fprintd {
    /// `on_signal` is called for everything fprintd announces, whoever asked for it.
    pub async fn connect(on_signal: impl Fn(Signal) + 'static) -> Result<Rc<Self>> {
        let bus = gtk::gio::bus_get_future(BusType::System)
            .await
            .map_err(|_| "The system bus cannot be reached.".to_owned())?;
        let on_signal = Rc::new(on_signal);
        // The bus itself checks that these come from fprintd. The subscriptions live as long as
        // the program, so they are leaked on purpose.
        for interface in [DEVICE, PROPERTIES] {
            let on_signal = on_signal.clone();
            std::mem::forget(bus.subscribe_to_signal(
                Some(FPRINTD),
                Some(interface),
                None,
                None,
                None,
                DBusSignalFlags::NONE,
                move |s| {
                    if let Some(signal) = read_signal(s.signal_name, s.parameters) {
                        on_signal(signal);
                    }
                },
            ));
        }
        std::mem::forget(bus.subscribe_to_signal(
            Some("org.freedesktop.DBus"),
            Some("org.freedesktop.DBus"),
            Some("NameOwnerChanged"),
            None,
            Some(FPRINTD),
            DBusSignalFlags::NONE,
            move |s| {
                if s.parameters.child_value(2).str() == Some("") {
                    on_signal(Signal::Gone);
                }
            },
        ));
        Ok(Rc::new(Fprintd { bus }))
    }

    async fn call(
        &self,
        path: &str,
        interface: &str,
        method: &str,
        arguments: Option<Variant>,
        timeout: i32,
    ) -> std::result::Result<Variant, glib::Error> {
        self.bus
            .call_future(
                Some(FPRINTD),
                path,
                interface,
                method,
                arguments.as_ref(),
                None,
                DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
                timeout,
            )
            .await
    }

    async fn device(&self) -> Result<String> {
        let manager = "/net/reactivated/Fprint/Manager";
        let answer = self
            .call(manager, MANAGER, "GetDefaultDevice", None, QUICK)
            .await
            .map_err(explain)?;
        let path = answer.child_value(0).str().map(str::to_owned);
        path.ok_or_else(|| "fprintd gave an unexpected answer.".to_owned())
    }

    /// The fingers that were added for the current user.
    pub async fn enrolled(&self) -> Result<Vec<Finger>> {
        let device = self.device().await?;
        let arguments = Some(("",).to_variant());
        let answer = self
            .call(&device, DEVICE, "ListEnrolledFingers", arguments, QUICK)
            .await;
        match answer {
            Ok(answer) => {
                let (names,): (Vec<String>,) = answer.get().unwrap_or_default();
                Ok(names.iter().filter_map(|n| Finger::by_id(n)).collect())
            }
            Err(e) if name_of(&e).ends_with("NoEnrolledPrints") => Ok(Vec::new()),
            Err(e) => Err(explain(e)),
        }
    }

    /// How many touches adding a finger takes.
    pub async fn touches(&self) -> Result<u32> {
        let device = self.device().await?;
        let arguments = Some((DEVICE, "num-enroll-stages").to_variant());
        let answer = self
            .call(&device, PROPERTIES, "Get", arguments, QUICK)
            .await
            .map_err(explain)?;
        let stages = answer
            .child_value(0)
            .as_variant()
            .and_then(|v| v.get::<i32>());
        Ok(stages
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(5)
            .max(1))
    }

    /// Reserves the sensor, does something, and always gives the sensor back.
    async fn with_sensor<T>(
        &self,
        action: impl AsyncFnOnce(&str) -> std::result::Result<T, glib::Error>,
    ) -> Result<T> {
        let device = self.device().await?;
        let user = Some(("",).to_variant());
        self.call(&device, DEVICE, "Claim", user, WITH_PASSWORD)
            .await
            .map_err(explain)?;
        let result = action(&device).await;
        let _ = self.call(&device, DEVICE, "Release", None, QUICK).await;
        result.map_err(explain)
    }

    pub async fn delete(&self, finger: Finger) -> Result<()> {
        self.with_sensor(async |device| {
            let name = Some((finger.id,).to_variant());
            self.call(device, DEVICE, "DeleteEnrolledFinger", name, WITH_PASSWORD)
                .await
                .map(|_| ())
        })
        .await
    }

    pub async fn add(
        &self,
        finger: Finger,
        signals: &Receiver<Signal>,
        on_step: impl Fn(Step),
    ) -> Result<Outcome> {
        self.touch(finger, "EnrollStart", "EnrollStop", signals, on_step)
            .await
    }

    pub async fn test(
        &self,
        finger: Finger,
        signals: &Receiver<Signal>,
        on_step: impl Fn(Step),
    ) -> Result<Outcome> {
        self.touch(finger, "VerifyStart", "VerifyStop", signals, on_step)
            .await
    }

    async fn touch(
        &self,
        finger: Finger,
        start: &str,
        stop: &str,
        signals: &Receiver<Signal>,
        on_step: impl Fn(Step),
    ) -> Result<Outcome> {
        while signals.try_recv().is_ok() {} // left over from before
        let outcome = self
            .with_sensor(async |device| {
                let name = Some((finger.id,).to_variant());
                self.call(device, DEVICE, start, name, WITH_PASSWORD)
                    .await?;
                let outcome = wait_for_end(signals, &on_step).await;
                let _ = self.call(device, DEVICE, stop, None, QUICK).await;
                Ok(outcome)
            })
            .await?;
        outcome
    }
}

async fn wait_for_end(signals: &Receiver<Signal>, on_step: &impl Fn(Step)) -> Result<Outcome> {
    while let Ok(signal) = signals.recv().await {
        match signal {
            Signal::Added(result, done) | Signal::Checked(result, done) => match result.as_str() {
                "enroll-stage-passed" => on_step(Step::Touched),
                "enroll-completed" | "verify-match" => return Ok(Outcome::Yes),
                "verify-no-match" => return Ok(Outcome::No),
                "enroll-duplicate" => return Ok(Outcome::Duplicate),
                "enroll-failed" => {
                    return Err("The finger could not be added. Please try again.".into())
                }
                _ if done => return Err("The sensor stopped answering. Please try again.".into()),
                _ => on_step(Step::TouchAgain),
            },
            Signal::Cancel => return Ok(Outcome::Cancelled),
            Signal::Gone => break,
            Signal::CheckStarted | Signal::Needed(_) => {}
        }
    }
    Err("The fingerprint service has stopped. Please try again.".into())
}

fn read_signal(name: &str, arguments: &Variant) -> Option<Signal> {
    match name {
        "VerifyFingerSelected" => Some(Signal::CheckStarted),
        "VerifyStatus" => {
            let (result, done) = arguments.get()?;
            Some(Signal::Checked(result, done))
        }
        "EnrollStatus" => {
            let (result, done) = arguments.get()?;
            Some(Signal::Added(result, done))
        }
        "PropertiesChanged" => {
            let changed = glib::VariantDict::new(Some(&arguments.try_child_value(1)?));
            let needed = changed.lookup::<bool>("finger-needed").ok()??;
            Some(Signal::Needed(needed))
        }
        _ => None,
    }
}

fn name_of(error: &glib::Error) -> String {
    DBusError::remote_error(error).unwrap_or_default().into()
}

fn explain(error: glib::Error) -> String {
    let name = name_of(&error);
    match name.rsplit('.').next().unwrap_or_default() {
        "NoSuchDevice" => "No fingerprint sensor was found.",
        "AlreadyInUse" => "Another program is using the sensor. Please try again in a moment.",
        "PermissionDenied" => "Not allowed: the password was not entered.",
        "NoEnrolledPrints" => "This finger has not been added.",
        "ServiceUnknown" => "The fingerprint service (fprintd) is not installed.",
        _ => "The fingerprint service did not answer as expected. Please try again.",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(signals: &[Signal]) -> (Result<Outcome>, usize) {
        let (sender, receiver) = async_channel::unbounded();
        signals
            .iter()
            .for_each(|s| sender.try_send(s.clone()).unwrap());
        drop(sender);
        let steps = std::cell::Cell::new(0);
        let count = |s| steps.set(steps.get() + usize::from(matches!(s, Step::Touched)));
        let result = glib::MainContext::new().block_on(wait_for_end(&receiver, &count));
        (result, steps.get())
    }

    #[test]
    fn adding_counts_the_touches() {
        let added = |r: &str, done| Signal::Added(r.into(), done);
        let weak = added("enroll-retry-scan", false);
        let passed = added("enroll-stage-passed", false);
        let signals = [Signal::Needed(true), weak, passed.clone(), passed.clone()];
        let mut all = signals.to_vec();
        all.push(added("enroll-completed", true));
        assert_eq!(run(&all), (Ok(Outcome::Yes), 2));
        all[4] = Signal::Cancel;
        assert_eq!(run(&all), (Ok(Outcome::Cancelled), 2));
        all[4] = Signal::Gone;
        assert!(run(&all).0.is_err());
        all[4] = added("enroll-unknown-error", true);
        assert!(run(&all).0.is_err());
    }

    #[test]
    fn reads_signals() {
        let read = |name, v: Variant| read_signal(name, &v);
        let result = read("VerifyStatus", ("verify-match", true).to_variant());
        assert_eq!(result, Some(Signal::Checked("verify-match".into(), true)));
        let properties = |name: &str| {
            let changed = glib::VariantDict::new(None);
            changed.insert(name, true);
            let none: Vec<String> = Vec::new();
            Variant::tuple_from_iter([DEVICE.to_variant(), changed.end(), none.to_variant()])
        };
        let needed = read("PropertiesChanged", properties("finger-needed"));
        assert_eq!(needed, Some(Signal::Needed(true)));
        assert_eq!(
            read("PropertiesChanged", properties("finger-present")),
            None
        );
        assert_eq!(read("VerifyStatus", ("wrong",).to_variant()), None);
    }
}
