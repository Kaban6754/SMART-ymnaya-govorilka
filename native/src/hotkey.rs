//! Pure, device-independent hotkey gesture recognizer.
//! Polling never suppresses system key events; a shortcut conflict discards the gesture.
pub const MODIFIER_GUARD_MS: u64 = 100;
pub const DOUBLE_TAP_WINDOW_MS: u64 = 350;
pub const MAX_TAP_MS: u64 = 300;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Hold,
    Toggle,
    DoubleTap,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Activity {
    Idle,
    Recording,
    Recognizing,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    None,
    Start,
    Finish,
    Cancel,
}

/// Exact chord matching: AltGr is never interpreted as an explicit Right Alt
/// or Ctrl+Alt gesture; additional keys/modifiers invalidate the press.
pub fn chord_match(
    raw_down: bool,
    actual: u8,
    wanted: u8,
    altgr: bool,
    other: bool,
) -> (bool, bool) {
    let conflict = altgr || actual & !wanted != 0 || other;
    (raw_down && actual == wanted && !conflict, conflict)
}

#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub now: u64,
    pub target: usize,
    /// Physical primary virtual key, regardless of modifier chord validity.
    pub raw_down: bool,
    pub chord_down: bool,
    /// Extra modifiers, AltGr, another key during primary press.
    pub conflict: bool,
    /// Other nonmodifier key, even between double-tap presses.
    pub unrelated: bool,
    pub escape: bool,
    pub enabled: bool,
    /// Modifier-only bindings need a short grace period for shortcuts.
    pub guard: bool,
    /// Explicit pill click has independent capture lifetime.
    pub manual: bool,
    pub activity: Activity,
}
#[derive(Clone, Copy, Debug)]
struct Press {
    started: u64,
    target: usize,
}
#[derive(Default, Debug)]
pub struct HotkeyState {
    armed: bool,
    escape_was_down: bool,
    press: Option<Press>,
    first_tap: Option<(u64, usize)>,
    hold_started: bool,
}
impl HotkeyState {
    /// Require observed release after applying settings, cancellation or disabling.
    pub fn reset(&mut self, raw_down: bool) {
        self.armed = !raw_down;
        self.press = None;
        self.first_tap = None;
        self.hold_started = false;
    }
    pub fn step(&mut self, mode: Mode, i: Input) -> Action {
        let escape_edge = i.escape && !self.escape_was_down;
        self.escape_was_down = i.escape;
        if i.escape {
            self.reset(true);
            return if escape_edge && i.activity != Activity::Idle {
                Action::Cancel
            } else {
                Action::None
            };
        }
        // While recognition is running, a new gesture must begin after completion.
        if !i.enabled || i.activity == Activity::Recognizing {
            self.reset(i.raw_down);
            return Action::None;
        }
        if self.first_tap.is_some_and(|(t, target)| {
            i.now.saturating_sub(t) > DOUBLE_TAP_WINDOW_MS || i.target != target || i.unrelated
        }) {
            self.first_tap = None;
        }
        if self.hold_started && i.activity != Activity::Recording {
            // A failed/ended start is never retried while the key remains held.
            self.hold_started = false;
        }
        if i.raw_down && i.conflict {
            let cancel = self.hold_started && i.activity == Activity::Recording && !i.manual;
            self.reset(true);
            return if cancel { Action::Cancel } else { Action::None };
        }
        if self.press.is_some_and(|p| p.target != i.target) {
            let cancel = self.hold_started && i.activity == Activity::Recording && !i.manual;
            self.reset(i.raw_down);
            return if cancel { Action::Cancel } else { Action::None };
        }
        if self.hold_started && (!i.raw_down || !i.chord_down) {
            self.reset(i.raw_down);
            return if i.activity == Activity::Recording && !i.manual {
                Action::Finish
            } else {
                Action::None
            };
        }
        if i.raw_down {
            if self.armed {
                self.armed = false;
                if i.chord_down && !i.conflict {
                    self.press = Some(Press {
                        started: i.now,
                        target: i.target,
                    });
                } else {
                    self.press = None;
                    self.first_tap = None;
                }
            }
            if mode == Mode::Hold && i.activity == Activity::Idle && i.chord_down {
                if let Some(p) = self.press {
                    let delay = if i.guard { MODIFIER_GUARD_MS } else { 0 };
                    if i.now.saturating_sub(p.started) >= delay {
                        self.hold_started = true;
                        self.press = None; // one action per physical press
                        return Action::Start;
                    }
                }
            }
            // Modifier release before primary release ends an in-progress chord;
            // it cannot create a new gesture on subsequent modifier presses.
            if !i.chord_down && mode == Mode::Hold {
                self.press = None;
            }
            return Action::None;
        }
        self.armed = true;
        let press = self.press.take();
        if mode == Mode::Hold {
            return Action::None;
        }
        let Some(p) = press else {
            return Action::None;
        };
        if i.now.saturating_sub(p.started) > MAX_TAP_MS || i.unrelated || i.conflict {
            self.first_tap = None;
            return Action::None;
        }
        let fire = if mode == Mode::Toggle {
            true
        } else {
            match self.first_tap.take() {
                Some((time, target))
                    if i.now.saturating_sub(time) <= DOUBLE_TAP_WINDOW_MS && target == i.target =>
                {
                    true
                }
                _ => {
                    self.first_tap = Some((i.now, i.target));
                    false
                }
            }
        };
        if !fire {
            return Action::None;
        }
        match i.activity {
            Activity::Idle => Action::Start,
            Activity::Recording => Action::Finish,
            Activity::Recognizing => Action::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(now: u64, down: bool) -> Input {
        Input {
            now,
            target: 7,
            raw_down: down,
            chord_down: down,
            conflict: false,
            unrelated: false,
            escape: false,
            enabled: true,
            guard: false,
            manual: false,
            activity: Activity::Idle,
        }
    }
    #[test]
    fn hold_edges_and_release() {
        let mut h = HotkeyState::default();
        assert_eq!(h.step(Mode::Hold, input(0, true)), Action::None); // startup key held
        assert_eq!(h.step(Mode::Hold, input(20, false)), Action::None);
        assert_eq!(h.step(Mode::Hold, input(40, true)), Action::Start);
        let mut i = input(60, true);
        i.activity = Activity::Recording;
        assert_eq!(h.step(Mode::Hold, i), Action::None);
        i.now = 80;
        i.raw_down = false;
        i.chord_down = false;
        assert_eq!(h.step(Mode::Hold, i), Action::Finish);
    }
    #[test]
    fn held_modifier_shortcut_never_starts_before_grace() {
        let mut h = HotkeyState::default();
        h.step(Mode::Hold, input(0, false));
        let mut i = input(20, true);
        i.guard = true;
        assert_eq!(h.step(Mode::Hold, i), Action::None);
        i.now = 70;
        i.conflict = true;
        assert_eq!(h.step(Mode::Hold, i), Action::None);
        i.now = 150;
        i.conflict = false;
        assert_eq!(h.step(Mode::Hold, i), Action::None); // chord cannot re-arm while held
        h.step(Mode::Hold, input(170, false));
        i.now = 190;
        assert_eq!(h.step(Mode::Hold, i), Action::None);
        i.now = 290;
        assert_eq!(h.step(Mode::Hold, i), Action::Start);
        i.activity = Activity::Recording;
        i.conflict = true;
        i.now = 310;
        assert_eq!(h.step(Mode::Hold, i), Action::Cancel);
    }
    #[test]
    fn toggle_on_release_excludes_shortcuts() {
        let mut h = HotkeyState::default();
        h.step(Mode::Toggle, input(0, false));
        assert_eq!(h.step(Mode::Toggle, input(20, true)), Action::None);
        let mut c = input(40, true);
        c.conflict = true;
        assert_eq!(h.step(Mode::Toggle, c), Action::None);
        assert_eq!(h.step(Mode::Toggle, input(60, false)), Action::None);
        h.step(Mode::Toggle, input(80, true));
        assert_eq!(h.step(Mode::Toggle, input(100, false)), Action::Start);
        let mut i = input(120, true);
        i.activity = Activity::Recording;
        assert_eq!(h.step(Mode::Toggle, i), Action::None);
        i.now = 140;
        i.raw_down = false;
        i.chord_down = false;
        assert_eq!(h.step(Mode::Toggle, i), Action::Finish);
    }
    #[test]
    fn double_tap_same_target_can_start_and_stop() {
        let mut h = HotkeyState::default();
        h.step(Mode::DoubleTap, input(0, false));
        for (t, down) in [(20, true), (40, false), (80, true)] {
            assert_eq!(h.step(Mode::DoubleTap, input(t, down)), Action::None);
        }
        assert_eq!(h.step(Mode::DoubleTap, input(100, false)), Action::Start);
        for (t, down) in [(120, true), (140, false), (160, true), (180, false)] {
            let mut i = input(t, down);
            i.activity = Activity::Recording;
            assert_eq!(
                h.step(Mode::DoubleTap, i),
                if t == 180 {
                    Action::Finish
                } else {
                    Action::None
                }
            );
        }
    }
    #[test]
    fn double_tap_expires_on_delay_focus_or_typing() {
        for cause in 0..3 {
            let mut h = HotkeyState::default();
            h.step(Mode::DoubleTap, input(0, false));
            h.step(Mode::DoubleTap, input(20, true));
            h.step(Mode::DoubleTap, input(40, false));
            let mut i = input(if cause == 0 { 400 } else { 60 }, false);
            if cause == 1 {
                i.target = 8;
            } else if cause == 2 {
                i.unrelated = true;
            }
            assert_eq!(h.step(Mode::DoubleTap, i), Action::None);
            i.now += 20;
            i.raw_down = true;
            i.chord_down = true;
            i.unrelated = false;
            assert_eq!(h.step(Mode::DoubleTap, i), Action::None);
            i.now += 20;
            i.raw_down = false;
            i.chord_down = false;
            assert_eq!(h.step(Mode::DoubleTap, i), Action::None);
        }
    }
    #[test]
    fn escape_cancels_both_recording_and_recognition_once() {
        for phase in [Activity::Recording, Activity::Recognizing] {
            let mut h = HotkeyState::default();
            let mut i = input(0, false);
            i.escape = true;
            i.activity = phase;
            assert_eq!(h.step(Mode::Hold, i), Action::Cancel);
            i.now = 20;
            assert_eq!(h.step(Mode::Hold, i), Action::None);
            i.raw_down = true;
            i.chord_down = true;
            i.escape = false;
            i.activity = Activity::Idle;
            // While escape was held, pressing a key requires release before a fresh gesture.
            assert_eq!(h.step(Mode::Hold, i), Action::None);
        }
    }
    #[test]
    fn missing_modifier_at_primary_press_never_rearms_without_release() {
        let mut h = HotkeyState::default();
        h.step(Mode::Hold, input(0, false));
        let mut i = input(20, true);
        i.chord_down = false;
        assert_eq!(h.step(Mode::Hold, i), Action::None);
        i.now = 40;
        i.chord_down = true;
        assert_eq!(h.step(Mode::Hold, i), Action::None);
    }
    #[test]
    fn altgr_extra_modifiers_and_typing_reject_chords() {
        assert_eq!(chord_match(true, 3, 2, true, false), (false, true));
        assert_eq!(chord_match(true, 3, 3, true, false), (false, true));
        assert_eq!(chord_match(true, 3, 3, false, false), (true, false));
        assert_eq!(chord_match(true, 3, 1, false, false), (false, true));
        assert_eq!(chord_match(true, 1, 1, false, true), (false, true));
        assert_eq!(chord_match(true, 0, 1, false, false), (false, false));
    }
    #[test]
    fn explicit_pill_not_stopped_by_hotkey_release() {
        let mut h = HotkeyState::default();
        let mut i = input(0, false);
        i.activity = Activity::Recording;
        i.manual = true;
        assert_eq!(h.step(Mode::Hold, i), Action::None);
    }
}
