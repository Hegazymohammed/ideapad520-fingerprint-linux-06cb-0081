//! Decides what the pop-up shows. It only knows what fprintd announces to every program, so it
//! can show a result but never cause one.

/// What fprintd announces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    /// A program wants to check a finger. (Not sent when a finger is being added.)
    CheckStarted,
    /// The sensor starts (true) or stops (false) waiting for a finger.
    Needed(bool),
    /// Result of a check, and whether the check is over.
    Checked(String, bool),
    /// Result of one touch while adding a finger, and whether adding is over.
    Added(String, bool),
    /// fprintd has ended.
    Gone,
    /// Not from fprintd: the user pressed Cancel in our window.
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Waiting,
    /// The pictures were too weak.
    TouchAgain,
    Recognised,
    NotRecognised,
    /// Not recognised, and the program lets the user try again.
    TryAgain,
}

impl View {
    /// Results close by themselves; the others stay until something changes.
    pub fn is_result(self) -> bool {
        matches!(self, View::Recognised | View::NotRecognised)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Show(View),
    Close,
}

#[derive(Default)]
pub struct Request {
    checking: bool,
    view: Option<View>,
}

impl Request {
    pub fn signal(&mut self, signal: &Signal) -> Option<Change> {
        let view = match signal {
            Signal::CheckStarted => {
                self.checking = true;
                return None;
            }
            Signal::Needed(true) if self.checking => match self.view {
                Some(View::NotRecognised) => View::TryAgain,
                Some(View::TouchAgain | View::TryAgain) => return None,
                _ => View::Waiting,
            },
            // When a program gives up, fprintd still sends "no match" afterwards.
            Signal::Checked(..) if !self.checking => return None,
            Signal::Checked(result, _) if result == "verify-match" => View::Recognised,
            Signal::Checked(result, _) if result == "verify-no-match" => View::NotRecognised,
            Signal::Checked(_, false) => View::TouchAgain,
            Signal::Needed(false) => {
                self.checking = false;
                // The program gave up. A result stays visible for a moment.
                return match self.view {
                    Some(view) if !view.is_result() => self.close(),
                    _ => None,
                };
            }
            Signal::Checked(_, true) | Signal::Gone => {
                self.checking = false;
                return self.close();
            }
            Signal::Needed(true) | Signal::Added(..) | Signal::Cancel => return None,
        };
        self.view = Some(view);
        Some(Change::Show(view))
    }

    /// The pop-up was closed, by its timer or by the user.
    pub fn closed(&mut self) {
        self.view = None;
    }

    fn close(&mut self) -> Option<Change> {
        self.view.take().map(|_| Change::Close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Signal::*;

    fn changes(request: &mut Request, signals: &[Signal]) -> Vec<Change> {
        signals.iter().filter_map(|s| request.signal(s)).collect()
    }

    fn checked(result: &str) -> Signal {
        Checked(result.into(), result != "verify-retry-scan")
    }

    // The orders below were recorded from the real fprintd.

    #[test]
    fn a_match() {
        let signals = [
            CheckStarted,
            Needed(true),
            checked("verify-match"),
            Needed(false),
        ];
        let expected = [Change::Show(View::Waiting), Change::Show(View::Recognised)];
        assert_eq!(changes(&mut Request::default(), &signals), expected);
    }

    #[test]
    fn no_match_then_another_try() {
        let mut request = Request::default();
        let first = [
            CheckStarted,
            Needed(true),
            checked("verify-no-match"),
            Needed(false),
        ];
        let expected = [
            Change::Show(View::Waiting),
            Change::Show(View::NotRecognised),
        ];
        assert_eq!(changes(&mut request, &first), expected);
        // At once: the user still reads "not recognised".
        let again = changes(&mut request, &[CheckStarted, Needed(true)]);
        assert_eq!(again, [Change::Show(View::TryAgain)]);
        // Later: a new request.
        request.signal(&Needed(false));
        request.closed();
        let later = changes(&mut request, &[CheckStarted, Needed(true)]);
        assert_eq!(later, [Change::Show(View::Waiting)]);
    }

    #[test]
    fn a_weak_touch() {
        let signals = [
            CheckStarted,
            Needed(true),
            checked("verify-retry-scan"),
            Needed(true),
        ];
        let expected = [Change::Show(View::Waiting), Change::Show(View::TouchAgain)];
        assert_eq!(changes(&mut Request::default(), &signals), expected);
    }

    #[test]
    fn closes_when_the_program_gives_up_or_fprintd_ends() {
        for end in [Needed(false), Gone, checked("verify-disconnected")] {
            let signals = [CheckStarted, Needed(true), end];
            let expected = [Change::Show(View::Waiting), Change::Close];
            assert_eq!(changes(&mut Request::default(), &signals), expected);
        }
    }

    #[test]
    fn a_stopped_program_is_not_a_wrong_finger() {
        let end = [Needed(false), checked("verify-no-match")];
        let mut request = Request::default();
        request.signal(&CheckStarted);
        request.signal(&Needed(true));
        assert_eq!(changes(&mut request, &end), [Change::Close]);
    }

    #[test]
    fn adding_a_finger_shows_nothing() {
        let stage = Added("enroll-stage-passed".into(), false);
        let done = Added("enroll-completed".into(), true);
        let signals = [Needed(true), stage, Needed(false), done];
        assert_eq!(changes(&mut Request::default(), &signals), []);
    }
}
