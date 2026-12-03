//! Double-click follows Zellij 0.46.1 `default-plugins/bars`.
//!
//! A second click on the same tab starts a rename. A second click on empty
//! space opens a tab. The `+` button, the session placard, and any other
//! control do neither. `double_click_tab "none"` and `double_click_empty
//! "none"` turn the two actions off.
//!
//! Zellij counts clicks on the server tab (`mouse_click_tracker`, same
//! button, same screen position, `as_millis() <= 400`). The second press is a
//! `LeftClick` and then, when the count is 2, a `DoubleClick`. A tab click
//! waits for a local 450 ms deadline, so both presses stay on that server tab.
//! `Event::Timer` reports how long the host slept, not the delay that was
//! requested. The second press on the same column keeps the first target
//! while that millisecond window is open. A new press does not switch the
//! previous tab during the window. A control that switches or opens a tab
//! cancels that deferred switch. Closing a tab clears its id and keeps the
//! gesture, so the second press cannot rename the replacement. `DoubleClick`
//! trusts the host for the time window. The two latest presses must still
//! share a column, and a restarted host count still breaks the pair. A second
//! press does not drop the tab selection, and neither does a later press on
//! that column after the tab has moved. A second press on a control is held
//! until `DoubleClick`. That event runs the held control, and so does the
//! timer when the event does not arrive. A new press on empty space does not
//! replay older navigation, so both of its clicks stay on this server tab. A
//! later change of the active tab drops the deferred switch and leaves a held
//! control in place. The gesture stores the tab id, so a later reorder does
//! not switch or rename whatever tab now sits at the old index.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickTarget {
    Tab(u32),
    Empty,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Rename(u32),
    NewTab,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoubleClick {
    pub rename_tab: bool,
    pub new_tab: bool,
}

impl Default for DoubleClick {
    fn default() -> Self {
        Self {
            rename_tab: true,
            new_tab: true,
        }
    }
}

impl DoubleClick {
    pub fn from_configuration(configuration: &BTreeMap<String, String>) -> Self {
        let off = |key: &str| configuration.get(key).map(|value| value.trim()) == Some("none");
        Self {
            rename_tab: !off("double_click_tab"),
            new_tab: !off("double_click_empty"),
        }
    }

    pub fn outcome(self, last: Option<ClickTarget>, target: ClickTarget) -> Outcome {
        if last != Some(target) {
            return Outcome::Nothing;
        }
        match target {
            ClickTarget::Tab(index) if self.rename_tab => Outcome::Rename(index),
            ClickTarget::Empty if self.new_tab => Outcome::NewTab,
            _ => Outcome::Nothing,
        }
    }
}

/// A painted control. A tab can be renamed. Anything else cannot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Tab(u32),
    Other,
}

/// Zellij emits `DoubleClick` when `elapsed.as_millis() <= 400`.
const HOST_CLICK_WINDOW_MS: u128 = 400;
/// A single click switches after this. It is past the host window, so a
/// second press at 400 ms is still a double-click when the timer wakes.
const SWITCH_DELAY: Duration = Duration::from_millis(450);
/// Passed to `set_timeout`. The host answers with elapsed time, not this value.
const SWITCH_DELAY_SECS: f64 = 0.45;

/// What the plugin should do for one step of a click.
///
/// `A` is the control action captured when the press arrived. Replaying it
/// does not hit-test the column again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step<A> {
    /// Run this captured control action now. Tabs are not in this set.
    Act(A),
    /// Switch to the tab with this id. The index may have moved.
    Switch(u64),
    /// Ask the host to wake the plugin. The payload is not an identity.
    Arm(f64),
}

/// What a `DoubleClick` should do after the open gesture is consumed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowUp {
    Rename(u64),
    /// Rename is off. The single click still selects this tab id.
    Switch(u64),
    NewTab,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OpenClick<A> {
    first: ClickTarget,
    /// `Some` when `first` is a tab that is still open. `None` after it closes.
    tab_id: Option<u64>,
    col: usize,
    started: Instant,
    second_press: bool,
    /// A control action held back because it might be the second half of a pair.
    suppressed_act: Option<A>,
    /// That held action switches or opens a tab, so it wins over `owed`.
    suppressed_navigates: bool,
}

/// One left press, in the order the host uses to pair clicks.
#[derive(Clone, Copy, Debug, PartialEq)]
struct HostPress {
    col: usize,
    at: Instant,
    target: ClickTarget,
    tab_id: Option<u64>,
    /// A right-click, or another restart, landed before this press.
    broke: bool,
}

/// First press of the gesture that is still open, and the deadline that closes it.
#[derive(Clone, Debug, PartialEq)]
pub struct ClickTrack<A> {
    config: DoubleClick,
    open: Option<OpenClick<A>>,
    /// A tab switch that must wait until the open gesture can no longer be a pair.
    owed: Option<u64>,
    /// A right-click, or any other press the host used to restart its count.
    host_reset: bool,
    prev_press: Option<HostPress>,
    last_press: Option<HostPress>,
    /// Set once a tab update has reported the active tab.
    saw_active: bool,
    active: Option<u64>,
    /// The control held by the pair `double_click` just closed.
    released: Option<A>,
}

impl<A: Copy + PartialEq> Default for ClickTrack<A> {
    fn default() -> Self {
        Self::new(DoubleClick::default())
    }
}

impl<A: Copy + PartialEq> ClickTrack<A> {
    pub fn new(config: DoubleClick) -> Self {
        Self {
            config,
            open: None,
            owed: None,
            host_reset: false,
            prev_press: None,
            last_press: None,
            saw_active: false,
            active: None,
            released: None,
        }
    }

    /// The active tab changed after the gesture started. Drop the deferred
    /// switch. A held control still runs when its timer or double-click arrives.
    pub fn active_changed(&mut self, active: Option<u64>) {
        if self.saw_active && self.active != active {
            self.owed = None;
            if let Some(open) = &mut self.open {
                if matches!(open.first, ClickTarget::Tab(_)) {
                    open.tab_id = None;
                }
            }
        }
        self.saw_active = true;
        self.active = active;
    }

    /// A drag has taken this press. The deferred switch must not run.
    pub fn drop_deferred_switch(&mut self) {
        self.owed = None;
        if let Some(open) = &mut self.open {
            if matches!(open.first, ClickTarget::Tab(_)) {
                open.tab_id = None;
            }
        }
    }

    /// The control action held for the pair that `double_click` just closed.
    pub fn released_action(&mut self) -> Option<A> {
        self.released.take()
    }

    pub fn from_configuration(configuration: &BTreeMap<String, String>) -> Self {
        Self::new(DoubleClick::from_configuration(configuration))
    }

    pub fn press(
        &mut self,
        col: usize,
        target: ClickTarget,
        tab_id: Option<u64>,
        act: Option<A>,
        navigates: bool,
    ) -> Vec<Step<A>> {
        self.press_at(col, target, tab_id, act, navigates, Instant::now())
    }

    /// The host click count restarted. The next left press is a new gesture.
    pub fn host_reset(&mut self) {
        self.host_reset = true;
    }

    fn note(&mut self, col: usize, target: ClickTarget, tab_id: Option<u64>, now: Instant) {
        let tab_id = match target {
            ClickTarget::Tab(_) => tab_id,
            ClickTarget::Empty | ClickTarget::Other => None,
        };
        let press = HostPress {
            col,
            at: now,
            target,
            tab_id,
            broke: self.host_reset,
        };
        self.prev_press = self.last_press.take();
        self.last_press = Some(press);
    }

    fn press_at(
        &mut self,
        col: usize,
        target: ClickTarget,
        tab_id: Option<u64>,
        act: Option<A>,
        navigates: bool,
        now: Instant,
    ) -> Vec<Step<A>> {
        self.note(col, target, tab_id, now);
        let mut steps = Vec::new();
        if let Some(open) = self.open {
            let age = now.saturating_duration_since(open.started);
            let second_half = open.col == col
                && !open.second_press
                && !self.host_reset
                && age.as_millis() <= HOST_CLICK_WINDOW_MS;
            if second_half {
                let open = self.open.as_mut().unwrap();
                open.second_press = true;
                if matches!(target, ClickTarget::Other) {
                    open.suppressed_act = act;
                    open.suppressed_navigates = navigates;
                }
                return steps;
            }
            let open = self.open.take().unwrap();
            // The first press of a new tab or reveal already moved the server
            // tab, so this same control is the rest of that host pair and runs
            // once below. The pair is only the two presses inside the host
            // window. A later press runs the click that was waiting. A resize
            // stays, because it did not move the tab.
            let starting_tab = matches!(target, ClickTarget::Tab(_));
            let within_host = self.prev_press.is_some_and(|press| {
                now.saturating_duration_since(press.at).as_millis() <= HOST_CLICK_WINDOW_MS
            });
            let same_navigation = !self.host_reset
                && within_host
                && open.suppressed_navigates
                && open.suppressed_act.is_some()
                && open.suppressed_act == act
                && open.col == col;
            let drop_held = same_navigation
                || ((starting_tab || matches!(target, ClickTarget::Empty))
                    && open.suppressed_navigates);
            if let Some(held) = open.suppressed_act {
                if !drop_held {
                    steps.push(Step::Act(held));
                }
            }
            let ran_navigation = open.suppressed_navigates && !drop_held;
            // A press that does not navigate keeps the tab. That includes a
            // later press on this column after the tab has moved.
            if ran_navigation || starting_tab || navigates {
                self.owed = None;
            } else if let (ClickTarget::Tab(_), Some(id)) = (open.first, open.tab_id) {
                self.owed = Some(id);
            }
        }
        self.host_reset = false;
        if matches!(target, ClickTarget::Other) {
            if let Some(act) = act {
                steps.push(Step::Act(act));
            }
        }
        steps.push(Step::Arm(SWITCH_DELAY_SECS));
        self.open = Some(OpenClick {
            first: target,
            tab_id: match target {
                ClickTarget::Tab(_) => tab_id,
                ClickTarget::Empty | ClickTarget::Other => None,
            },
            col,
            started: now,
            second_press: false,
            suppressed_act: None,
            suppressed_navigates: false,
        });
        steps
    }

    /// The earlier press of the host pair, when the two latest presses are one.
    fn paired_press(&self) -> Option<HostPress> {
        let last = self.last_press?;
        let prev = self.prev_press?;
        if last.broke || prev.col != last.col {
            return None;
        }
        // The host already decided this was a double-click. Plugin delivery
        // can make a pair inside 400 ms look later than that.
        Some(prev)
    }

    pub fn double_click(&mut self, target: ClickTarget, tab_id_now: Option<u64>) -> FollowUp {
        let (held, held_navigates, pending_tab) = match self.open.as_ref() {
            Some(open) => (
                open.suppressed_act,
                open.suppressed_navigates,
                match open.first {
                    ClickTarget::Tab(_) => open.tab_id,
                    ClickTarget::Empty | ClickTarget::Other => None,
                },
            ),
            None => (None, false, None),
        };
        self.released = held;
        let paired = self.paired_press();
        self.open = None;
        // A released new tab or reveal already moved the server tab.
        // The deferred selection must not switch back.
        let owed = self.owed.take().filter(|_| !held_navigates);
        self.prev_press = None;
        self.last_press = None;
        let Some(first) = paired else {
            return FollowUp::Nothing;
        };
        if let ClickTarget::Tab(_) = first.target {
            if first.tab_id.is_some() && first.tab_id != tab_id_now {
                // The tab moved and this cell is empty. Keep its selection.
                if matches!(target, ClickTarget::Empty) {
                    if let Some(id) = pending_tab {
                        return FollowUp::Switch(id);
                    }
                }
                return FollowUp::Nothing;
            }
        }
        let same_tab = matches!(first.target, ClickTarget::Tab(_)) && first.target == target;
        match self.config.outcome(Some(first.target), target) {
            Outcome::Rename(_) => match first.tab_id {
                Some(id) => FollowUp::Rename(id),
                None => FollowUp::Nothing,
            },
            Outcome::NewTab => FollowUp::NewTab,
            Outcome::Nothing if same_tab => match first.tab_id {
                Some(id) => FollowUp::Switch(id),
                None => FollowUp::Nothing,
            },
            Outcome::Nothing => match owed {
                Some(id) => FollowUp::Switch(id),
                None => FollowUp::Nothing,
            },
        }
    }

    /// Steps once this wakeup is at or past the open deadline.
    /// An earlier wakeup belongs to an older `set_timeout` and leaves the gesture open.
    pub fn timer(&mut self) -> Vec<Step<A>> {
        self.timer_at(Instant::now())
    }

    fn timer_at(&mut self, now: Instant) -> Vec<Step<A>> {
        let Some(open) = self.open else {
            return Vec::new();
        };
        if now.saturating_duration_since(open.started) < SWITCH_DELAY {
            return Vec::new();
        }
        let open = self.open.take().unwrap();
        let mut steps = Vec::new();
        if let Some(act) = open.suppressed_act {
            steps.push(Step::Act(act));
        }
        if open.suppressed_navigates {
            self.owed = None;
            return steps;
        }
        match open.first {
            ClickTarget::Tab(_) => {
                self.owed = None;
                if let Some(id) = open.tab_id {
                    steps.push(Step::Switch(id));
                }
            }
            ClickTarget::Empty | ClickTarget::Other => {
                if let Some(id) = self.owed.take() {
                    steps.push(Step::Switch(id));
                }
            }
        }
        steps
    }

    /// Keep a pending tab pointed at the same id after tabs move or close.
    pub fn tabs_changed(&mut self, ids: &BTreeMap<u32, u64>) {
        if let Some(id) = self.owed {
            if !ids.values().any(|tab_id| *tab_id == id) {
                self.owed = None;
            }
        }
        if let Some(press) = &mut self.prev_press {
            retarget(press, ids);
        }
        if let Some(press) = &mut self.last_press {
            retarget(press, ids);
        }
        let Some(open) = &mut self.open else {
            return;
        };
        let Some(id) = open.tab_id else {
            return;
        };
        match ids.iter().find(|(_, tab_id)| **tab_id == id) {
            Some((&index, _)) => open.first = ClickTarget::Tab(index),
            None => open.tab_id = None,
        }
    }
}

fn retarget(press: &mut HostPress, ids: &BTreeMap<u32, u64>) {
    let Some(id) = press.tab_id else {
        return;
    };
    match ids.iter().find(|(_, tab_id)| **tab_id == id) {
        Some((&index, _)) => press.target = ClickTarget::Tab(index),
        None => press.tab_id = None,
    }
}

pub fn target_at(col: usize, prefix_cols: usize, zones: &[(usize, usize, Zone)]) -> ClickTarget {
    if let Some((_, _, zone)) = zones
        .iter()
        .find(|(start, end, _)| col >= *start && col < *end)
    {
        return match *zone {
            Zone::Tab(index) => ClickTarget::Tab(index),
            Zone::Other => ClickTarget::Other,
        };
    }
    if col < prefix_cols {
        ClickTarget::Other
    } else {
        ClickTarget::Empty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured(tab: &str, empty: &str) -> DoubleClick {
        let mut configuration = BTreeMap::new();
        configuration.insert("double_click_tab".to_owned(), tab.to_owned());
        configuration.insert("double_click_empty".to_owned(), empty.to_owned());
        DoubleClick::from_configuration(&configuration)
    }

    #[test]
    fn defaults_rename_and_open() {
        let clicks = DoubleClick::from_configuration(&BTreeMap::new());
        assert!(clicks.rename_tab);
        assert!(clicks.new_tab);
    }

    #[test]
    fn none_turns_each_action_off() {
        let clicks = configured(" none ", "none");
        assert!(!clicks.rename_tab);
        assert!(!clicks.new_tab);
        assert!(configured("rename", "new_tab").rename_tab);
        assert!(configured("rename", "new_tab").new_tab);
    }

    #[test]
    fn the_second_click_must_land_on_the_same_target() {
        let clicks = DoubleClick::default();
        assert_eq!(
            clicks.outcome(Some(ClickTarget::Tab(2)), ClickTarget::Tab(2)),
            Outcome::Rename(2)
        );
        assert_eq!(
            clicks.outcome(Some(ClickTarget::Empty), ClickTarget::Empty),
            Outcome::NewTab
        );
        assert_eq!(
            clicks.outcome(Some(ClickTarget::Tab(1)), ClickTarget::Tab(2)),
            Outcome::Nothing
        );
        assert_eq!(clicks.outcome(None, ClickTarget::Tab(1)), Outcome::Nothing);
        assert_eq!(
            clicks.outcome(Some(ClickTarget::Other), ClickTarget::Other),
            Outcome::Nothing
        );
    }

    #[test]
    fn a_disabled_action_does_nothing() {
        assert_eq!(
            configured("none", "new_tab").outcome(Some(ClickTarget::Tab(2)), ClickTarget::Tab(2)),
            Outcome::Nothing
        );
        assert_eq!(
            configured("rename", "none").outcome(Some(ClickTarget::Empty), ClickTarget::Empty),
            Outcome::Nothing
        );
    }

    #[test]
    fn columns_are_a_tab_a_control_the_placard_or_empty() {
        let zones = [(8, 16, Zone::Tab(1)), (16, 20, Zone::Other)];
        assert_eq!(target_at(9, 8, &zones), ClickTarget::Tab(1));
        assert_eq!(target_at(16, 8, &zones), ClickTarget::Other);
        assert_eq!(target_at(2, 8, &zones), ClickTarget::Other);
        assert_eq!(target_at(20, 8, &zones), ClickTarget::Empty);
    }

    fn poke(
        track: &mut ClickTrack<usize>,
        col: usize,
        target: ClickTarget,
        tab_id: Option<u64>,
        now: Instant,
    ) -> Vec<Step<usize>> {
        let act = match target {
            ClickTarget::Other => Some(col),
            ClickTarget::Tab(_) | ClickTarget::Empty => None,
        };
        track.press_at(col, target, tab_id, act, false, now)
    }

    fn press_tab(track: &mut ClickTrack<usize>, col: usize, index: u32, id: u64, now: Instant) {
        let steps = poke(track, col, ClickTarget::Tab(index), Some(id), now);
        assert!(steps
            .iter()
            .all(|step| !matches!(step, Step::Switch(_) | Step::Act(_))));
        assert!(steps
            .iter()
            .any(|step| matches!(step, Step::Arm(secs) if *secs == SWITCH_DELAY_SECS)));
    }

    fn switch_of<A>(steps: &[Step<A>]) -> Option<u64> {
        steps.iter().find_map(|step| match step {
            Step::Switch(id) => Some(*id),
            _ => None,
        })
    }

    #[test]
    fn a_tab_click_waits_until_the_local_deadline() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        // The host reports elapsed sleep, which is not the requested delay.
        assert!(track.timer_at(t0 + Duration::from_millis(10)).is_empty());
        assert_eq!(
            switch_of(&track.timer_at(t0 + Duration::from_millis(500))),
            Some(20)
        );
        assert!(track.timer_at(t0 + Duration::from_millis(900)).is_empty());
    }

    #[test]
    fn a_drag_drops_the_deferred_tab_switch() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        track.drop_deferred_switch();
        assert!(track.timer_at(t0 + Duration::from_millis(500)).is_empty());
    }

    #[test]
    fn an_earlier_wakeup_does_not_close_the_newer_gesture() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 1, 10, t0);
        let steps = poke(
            &mut track,
            9,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(200),
        );
        assert!(steps.iter().all(|step| !matches!(step, Step::Switch(_))));
        assert!(track.timer_at(t0 + Duration::from_millis(450)).is_empty());
        assert_eq!(
            switch_of(&track.timer_at(t0 + Duration::from_millis(650))),
            Some(20)
        );
    }

    #[test]
    fn a_double_click_renames_the_pressed_tab_id() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        assert!(poke(
            &mut track,
            4,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(120)
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Tab(2), Some(20)),
            FollowUp::Rename(20)
        );
        assert!(track.timer_at(t0 + Duration::from_millis(500)).is_empty());
    }

    #[test]
    fn rename_off_still_switches_the_pressed_tab() {
        let t0 = Instant::now();
        let mut track = ClickTrack::new(configured("none", "none"));
        press_tab(&mut track, 4, 2, 20, t0);
        assert!(poke(
            &mut track,
            4,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(120)
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Tab(2), Some(20)),
            FollowUp::Switch(20)
        );
    }

    #[test]
    fn the_second_press_keeps_the_first_target_when_the_column_changes_meaning() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        let first = poke(&mut track, 12, ClickTarget::Other, None, t0);
        assert!(first.iter().any(|step| matches!(step, Step::Act(12))));
        assert!(poke(
            &mut track,
            12,
            ClickTarget::Empty,
            None,
            t0 + Duration::from_millis(80)
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Empty, None),
            FollowUp::Nothing
        );
    }

    #[test]
    fn a_same_column_press_after_the_host_window_runs_again() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        poke(&mut track, 12, ClickTarget::Other, None, t0);
        let steps = poke(
            &mut track,
            12,
            ClickTarget::Other,
            None,
            t0 + Duration::from_millis(425),
        );
        assert!(steps.iter().any(|step| matches!(step, Step::Act(12))));
    }

    #[test]
    fn a_moved_tab_keeps_its_id_and_a_closed_tab_is_dropped() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        let mut ids = BTreeMap::new();
        ids.insert(1, 20);
        track.tabs_changed(&ids);
        assert!(poke(
            &mut track,
            4,
            ClickTarget::Tab(1),
            Some(20),
            t0 + Duration::from_millis(80),
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Tab(1), Some(20)),
            FollowUp::Rename(20)
        );

        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        track.tabs_changed(&BTreeMap::new());
        assert!(track.timer_at(t0 + Duration::from_millis(500)).is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Tab(2), Some(99)),
            FollowUp::Nothing
        );
    }

    #[test]
    fn a_different_id_at_the_same_index_is_not_renamed() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        assert!(poke(
            &mut track,
            4,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(80),
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Tab(2), Some(99)),
            FollowUp::Nothing
        );
    }

    #[test]
    fn an_empty_double_click_opens_a_tab() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        assert!(poke(&mut track, 3, ClickTarget::Empty, None, t0)
            .iter()
            .all(|step| !matches!(step, Step::Act(_))));
        assert!(poke(
            &mut track,
            3,
            ClickTarget::Empty,
            None,
            t0 + Duration::from_millis(80),
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Empty, None),
            FollowUp::NewTab
        );
    }

    #[test]
    fn a_fractional_millisecond_stays_inside_the_host_window() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        let steps = poke(
            &mut track,
            4,
            ClickTarget::Empty,
            None,
            t0 + Duration::from_micros(400_500),
        );
        assert!(steps.is_empty(), "{steps:?}");
        assert_eq!(
            track.double_click(ClickTarget::Empty, None),
            FollowUp::Switch(20)
        );
    }

    #[test]
    fn an_empty_second_click_keeps_the_moved_tab() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        let mut ids = BTreeMap::new();
        ids.insert(1, 20);
        track.tabs_changed(&ids);
        assert!(poke(
            &mut track,
            4,
            ClickTarget::Empty,
            None,
            t0 + Duration::from_millis(80),
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Empty, None),
            FollowUp::Switch(20)
        );
    }

    #[test]
    fn a_then_b_then_b_renames_b_without_switching_to_a() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 1, 10, t0);
        let onto_b = poke(
            &mut track,
            9,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(100),
        );
        assert!(onto_b.iter().all(|step| !matches!(step, Step::Switch(_))));
        assert!(poke(
            &mut track,
            9,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(200)
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Tab(2), Some(20)),
            FollowUp::Rename(20)
        );
        assert!(track.timer_at(t0 + Duration::from_millis(700)).is_empty());
    }

    #[test]
    fn a_closed_tab_does_not_rename_its_replacement() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        track.tabs_changed(&BTreeMap::new());
        assert!(poke(
            &mut track,
            4,
            ClickTarget::Tab(2),
            Some(99),
            t0 + Duration::from_millis(80)
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Tab(2), Some(99)),
            FollowUp::Nothing
        );
    }

    #[test]
    fn a_held_control_runs_when_the_host_does_not_double_click() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        poke(&mut track, 12, ClickTarget::Other, None, t0);
        assert!(poke(
            &mut track,
            12,
            ClickTarget::Other,
            None,
            t0 + Duration::from_millis(80)
        )
        .is_empty());
        let steps = track.timer_at(t0 + Duration::from_millis(500));
        assert!(steps.iter().any(|step| matches!(step, Step::Act(12))));
    }

    #[test]
    fn a_right_click_lets_the_next_press_run() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        poke(&mut track, 12, ClickTarget::Other, None, t0);
        track.host_reset();
        let steps = poke(
            &mut track,
            12,
            ClickTarget::Other,
            None,
            t0 + Duration::from_millis(80),
        );
        assert!(steps.iter().any(|step| matches!(step, Step::Act(12))));
    }

    #[test]
    fn a_right_click_keeps_the_pending_resize() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        assert!(track
            .press_at(12, ClickTarget::Other, None, Some(8), false, t0)
            .iter()
            .any(|step| matches!(step, Step::Act(8))));
        assert!(track
            .press_at(
                12,
                ClickTarget::Other,
                None,
                Some(8),
                false,
                t0 + Duration::from_millis(80),
            )
            .is_empty());
        track.host_reset();
        let steps = track.press_at(
            12,
            ClickTarget::Other,
            None,
            Some(8),
            false,
            t0 + Duration::from_millis(120),
        );
        let acts = steps
            .iter()
            .filter(|step| matches!(step, Step::Act(8)))
            .count();
        assert_eq!(acts, 2);
    }

    #[test]
    fn a_right_click_keeps_the_pending_new_tab() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        assert!(track
            .press_at(12, ClickTarget::Other, None, Some(1), true, t0)
            .iter()
            .any(|step| matches!(step, Step::Act(1))));
        assert!(track
            .press_at(
                12,
                ClickTarget::Other,
                None,
                Some(1),
                true,
                t0 + Duration::from_millis(80),
            )
            .is_empty());
        track.host_reset();
        let steps = track.press_at(
            12,
            ClickTarget::Other,
            None,
            Some(1),
            true,
            t0 + Duration::from_millis(120),
        );
        let acts = steps
            .iter()
            .filter(|step| matches!(step, Step::Act(1)))
            .count();
        assert_eq!(acts, 2);
    }

    #[test]
    fn an_empty_double_click_does_not_switch_the_tab_pressed_first() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 1, 10, t0);
        let onto_empty = poke(
            &mut track,
            20,
            ClickTarget::Empty,
            None,
            t0 + Duration::from_millis(100),
        );
        assert!(onto_empty
            .iter()
            .all(|step| !matches!(step, Step::Switch(_))));
        assert!(poke(
            &mut track,
            20,
            ClickTarget::Empty,
            None,
            t0 + Duration::from_millis(200)
        )
        .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Empty, None),
            FollowUp::NewTab
        );
        assert!(track.timer_at(t0 + Duration::from_millis(700)).is_empty());
    }

    #[test]
    fn a_new_tab_cancels_the_deferred_switch() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 1, 10, t0);
        let steps = track.press_at(
            20,
            ClickTarget::Other,
            None,
            Some(1),
            true,
            t0 + Duration::from_millis(100),
        );
        assert!(steps.iter().any(|step| matches!(step, Step::Act(1))));
        assert_eq!(switch_of(&steps), None);
        assert_eq!(
            switch_of(&track.timer_at(t0 + Duration::from_millis(600))),
            None
        );
    }

    #[test]
    fn a_placard_keeps_the_deferred_switch() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 1, 10, t0);
        let steps = track.press_at(
            1,
            ClickTarget::Other,
            None,
            None,
            false,
            t0 + Duration::from_millis(100),
        );
        assert!(steps
            .iter()
            .all(|step| !matches!(step, Step::Act(_) | Step::Switch(_))));
        assert_eq!(
            switch_of(&track.timer_at(t0 + Duration::from_millis(600))),
            Some(10)
        );
    }

    #[test]
    fn a_third_press_does_not_open_a_tab_for_a_pair_that_began_on_a_tab() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        assert!(poke(
            &mut track,
            4,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(100),
        )
        .is_empty());
        let third = poke(
            &mut track,
            4,
            ClickTarget::Empty,
            None,
            t0 + Duration::from_millis(200),
        );
        assert!(third
            .iter()
            .all(|step| !matches!(step, Step::Act(_) | Step::Switch(_))));
        assert_eq!(
            track.double_click(ClickTarget::Empty, None),
            FollowUp::Nothing
        );
    }

    #[test]
    fn a_third_press_on_the_same_tab_still_renames_it() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        assert!(poke(
            &mut track,
            4,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(100),
        )
        .is_empty());
        let third = poke(
            &mut track,
            4,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(200),
        );
        assert_eq!(switch_of(&third), None);
        assert_eq!(
            track.double_click(ClickTarget::Tab(2), Some(20)),
            FollowUp::Rename(20)
        );
    }

    #[test]
    fn a_held_press_replays_the_action_from_that_press() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        let first = track.press_at(12, ClickTarget::Other, None, Some(7), false, t0);
        assert!(first.iter().any(|step| matches!(step, Step::Act(7))));
        assert!(track
            .press_at(
                12,
                ClickTarget::Other,
                None,
                Some(9),
                false,
                t0 + Duration::from_millis(80),
            )
            .is_empty());
        let steps = track.timer_at(t0 + Duration::from_millis(500));
        assert!(steps.iter().any(|step| matches!(step, Step::Act(9))));
        assert!(steps
            .iter()
            .all(|step| !matches!(step, Step::Act(7) | Step::Act(12))));
    }

    #[test]
    fn a_third_press_on_plus_opens_one_more_tab() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        let first = track.press_at(12, ClickTarget::Other, None, Some(1), true, t0);
        assert!(first.iter().any(|step| matches!(step, Step::Act(1))));
        assert!(track
            .press_at(
                12,
                ClickTarget::Other,
                None,
                Some(1),
                true,
                t0 + Duration::from_millis(80),
            )
            .is_empty());
        let third = track.press_at(
            12,
            ClickTarget::Other,
            None,
            Some(1),
            true,
            t0 + Duration::from_millis(160),
        );
        let acts = third
            .iter()
            .filter(|step| matches!(step, Step::Act(1)))
            .count();
        assert_eq!(acts, 1);
    }

    #[test]
    fn a_late_third_press_runs_the_held_new_tab() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        // Presses at 0, 20, and 430 ms. The last two are 410 ms apart.
        assert!(track
            .press_at(12, ClickTarget::Other, None, Some(1), true, t0)
            .iter()
            .any(|step| matches!(step, Step::Act(1))));
        assert!(track
            .press_at(
                12,
                ClickTarget::Other,
                None,
                Some(1),
                true,
                t0 + Duration::from_millis(20),
            )
            .is_empty());
        let third = track.press_at(
            12,
            ClickTarget::Other,
            None,
            Some(1),
            true,
            t0 + Duration::from_millis(430),
        );
        let acts = third
            .iter()
            .filter(|step| matches!(step, Step::Act(1)))
            .count();
        assert_eq!(acts, 2);
    }

    #[test]
    fn a_held_reveal_does_not_run_under_a_new_tab_press() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        assert!(track
            .press_at(3, ClickTarget::Other, None, Some(5), true, t0)
            .iter()
            .any(|step| matches!(step, Step::Act(5))));
        assert!(track
            .press_at(
                3,
                ClickTarget::Other,
                None,
                Some(5),
                true,
                t0 + Duration::from_millis(80),
            )
            .is_empty());
        let onto_tab = track.press_at(
            9,
            ClickTarget::Tab(2),
            Some(20),
            None,
            false,
            t0 + Duration::from_millis(160),
        );
        assert!(onto_tab
            .iter()
            .all(|step| !matches!(step, Step::Act(5) | Step::Switch(_))));
    }

    #[test]
    fn an_unconfirmed_second_press_still_selects_the_tab() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 1, 10, t0);
        assert!(poke(
            &mut track,
            4,
            ClickTarget::Tab(1),
            Some(10),
            t0 + Duration::from_millis(80),
        )
        .is_empty());
        let onto_placard = track.press_at(
            1,
            ClickTarget::Other,
            None,
            None,
            false,
            t0 + Duration::from_millis(150),
        );
        assert_eq!(switch_of(&onto_placard), None);
        assert_eq!(
            switch_of(&track.timer_at(t0 + Duration::from_millis(700))),
            Some(10)
        );
    }

    #[test]
    fn a_later_press_on_the_same_column_still_selects_the_tab() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 2, 20, t0);
        // The tab moved. This column is empty, past the host window, and still
        // inside the switch deadline.
        let steps = poke(
            &mut track,
            4,
            ClickTarget::Empty,
            None,
            t0 + Duration::from_millis(425),
        );
        assert_eq!(switch_of(&steps), None);
        assert_eq!(
            switch_of(&track.timer_at(t0 + Duration::from_millis(450))),
            None
        );
        assert_eq!(
            switch_of(&track.timer_at(t0 + Duration::from_millis(900))),
            Some(20)
        );
    }

    #[test]
    fn a_delayed_delivery_still_honors_the_host_double_click() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        // The host paired these inside 400 ms. The plugin saw them 420 ms apart.
        press_tab(&mut track, 4, 2, 20, t0);
        poke(
            &mut track,
            4,
            ClickTarget::Tab(2),
            Some(20),
            t0 + Duration::from_millis(420),
        );
        assert_eq!(
            track.double_click(ClickTarget::Tab(2), Some(20)),
            FollowUp::Rename(20)
        );
    }

    #[test]
    fn a_double_click_runs_the_held_control() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        assert!(track
            .press_at(12, ClickTarget::Other, None, Some(7), false, t0)
            .iter()
            .any(|step| matches!(step, Step::Act(7))));
        assert!(track
            .press_at(
                12,
                ClickTarget::Other,
                None,
                Some(7),
                false,
                t0 + Duration::from_millis(80),
            )
            .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Other, None),
            FollowUp::Nothing
        );
        assert_eq!(track.released_action(), Some(7));
    }

    #[test]
    fn a_released_new_tab_drops_the_deferred_switch() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        press_tab(&mut track, 4, 1, 10, t0);
        let onto_empty = track.press_at(
            20,
            ClickTarget::Empty,
            None,
            None,
            false,
            t0 + Duration::from_millis(100),
        );
        assert_eq!(switch_of(&onto_empty), None);
        // A redraw moved + onto that column before the second press.
        assert!(track
            .press_at(
                20,
                ClickTarget::Other,
                None,
                Some(1),
                true,
                t0 + Duration::from_millis(180),
            )
            .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Other, None),
            FollowUp::Nothing
        );
        assert_eq!(track.released_action(), Some(1));
    }

    #[test]
    fn a_held_new_tab_does_not_run_under_an_empty_press() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        assert!(track
            .press_at(12, ClickTarget::Other, None, Some(1), true, t0)
            .iter()
            .any(|step| matches!(step, Step::Act(1))));
        assert!(track
            .press_at(
                12,
                ClickTarget::Other,
                None,
                Some(1),
                true,
                t0 + Duration::from_millis(80),
            )
            .is_empty());
        let onto_empty = track.press_at(
            30,
            ClickTarget::Empty,
            None,
            None,
            false,
            t0 + Duration::from_millis(160),
        );
        assert!(onto_empty.iter().all(|step| !matches!(step, Step::Act(1))));
        assert!(track
            .press_at(
                30,
                ClickTarget::Empty,
                None,
                None,
                false,
                t0 + Duration::from_millis(240),
            )
            .is_empty());
        assert_eq!(
            track.double_click(ClickTarget::Empty, None),
            FollowUp::NewTab
        );
    }

    #[test]
    fn a_keyboard_tab_change_drops_the_deferred_switch() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        track.active_changed(Some(1));
        press_tab(&mut track, 4, 2, 20, t0);
        track.active_changed(Some(3));
        assert!(track.timer_at(t0 + Duration::from_millis(500)).is_empty());
    }

    #[test]
    fn a_keyboard_tab_change_keeps_a_held_resize() {
        let t0 = Instant::now();
        let mut track = ClickTrack::default();
        track.active_changed(Some(1));
        assert!(track
            .press_at(12, ClickTarget::Other, None, Some(8), false, t0)
            .iter()
            .any(|step| matches!(step, Step::Act(8))));
        assert!(track
            .press_at(
                12,
                ClickTarget::Other,
                None,
                Some(8),
                false,
                t0 + Duration::from_millis(80),
            )
            .is_empty());
        track.active_changed(Some(3));
        let steps = track.timer_at(t0 + Duration::from_millis(500));
        assert!(steps.iter().any(|step| matches!(step, Step::Act(8))));
        assert_eq!(switch_of(&steps), None);
    }
}
