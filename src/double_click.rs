//! Double-click follows Zellij 0.46.1 `default-plugins/bars`.
//!
//! A second click on the same tab starts a rename. A second click on empty
//! space opens a tab. The `+` button, the session placard, and any other
//! control do neither. `double_click_tab "none"` and `double_click_empty
//! "none"` turn the two actions off.
//!
//! Zellij counts clicks on the server tab (`mouse_click_tracker`, 400 ms,
//! same screen position). The second press is a `LeftClick` and then, when
//! the count is 2, a `DoubleClick`. A tab click waits for the timer below, so
//! both presses stay on that server tab. The second press on the same column
//! keeps the first target. The double-click compares that target with the
//! column as it is when `DoubleClick` arrives.

use std::collections::BTreeMap;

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

/// Host double-click window is 400 ms. The timer is a little later so a
/// second press still inside that window is classified first.
const DOUBLE_CLICK_WINDOW_SECS: f64 = 0.45;
const TIMER_SLOT_SECS: f64 = 0.000_001;

/// What the plugin should do for one step of a click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Run the control under this column now. Tabs are not in this set.
    Act(usize),
    /// The previous gesture was a tab and this press ended it.
    Switch(u32),
    /// `set_timeout` payload. `Event::Timer` returns the same `f64`.
    Arm(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OpenClick {
    first: ClickTarget,
    col: usize,
    timer: f64,
    second_press: bool,
}

/// First press of the gesture that is still open, and the timer that closes it.
#[derive(Clone, Debug, PartialEq)]
pub struct ClickTrack {
    config: DoubleClick,
    open: Option<OpenClick>,
    timer_n: u16,
}

impl Default for ClickTrack {
    fn default() -> Self {
        Self::new(DoubleClick::default())
    }
}

impl ClickTrack {
    pub fn new(config: DoubleClick) -> Self {
        Self {
            config,
            open: None,
            timer_n: 0,
        }
    }

    pub fn from_configuration(configuration: &BTreeMap<String, String>) -> Self {
        Self::new(DoubleClick::from_configuration(configuration))
    }

    pub fn press(&mut self, col: usize, target: ClickTarget) -> Vec<Step> {
        let mut steps = Vec::new();
        if let Some(open) = self.open {
            if open.col == col && !open.second_press {
                self.open.as_mut().unwrap().second_press = true;
                return steps;
            }
            self.open = None;
            if !open.second_press {
                if let ClickTarget::Tab(index) = open.first {
                    steps.push(Step::Switch(index));
                }
            }
        }
        let timer = self.alloc_timer();
        if matches!(target, ClickTarget::Other) {
            steps.push(Step::Act(col));
        }
        steps.push(Step::Arm(timer));
        self.open = Some(OpenClick {
            first: target,
            col,
            timer,
            second_press: false,
        });
        steps
    }

    pub fn double_click(&mut self, target: ClickTarget) -> Outcome {
        let first = self.open.take().map(|open| open.first);
        self.config.outcome(first, target)
    }

    /// Tab index to switch to when this timer belongs to the open gesture.
    pub fn timer(&mut self, secs: f64) -> Option<u32> {
        let open = self.open?;
        if open.timer.to_bits() != secs.to_bits() {
            return None;
        }
        self.open = None;
        match open.first {
            ClickTarget::Tab(index) => Some(index),
            ClickTarget::Empty | ClickTarget::Other => None,
        }
    }

    fn alloc_timer(&mut self) -> f64 {
        self.timer_n = self.timer_n.wrapping_add(1) % 1000;
        if self.timer_n == 0 {
            self.timer_n = 1;
        }
        DOUBLE_CLICK_WINDOW_SECS + f64::from(self.timer_n) * TIMER_SLOT_SECS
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

    fn arm(track: &mut ClickTrack, col: usize, target: ClickTarget) -> f64 {
        track
            .press(col, target)
            .into_iter()
            .find_map(|step| match step {
                Step::Arm(secs) => Some(secs),
                _ => None,
            })
            .expect("timer")
    }

    #[test]
    fn a_tab_click_waits_for_its_timer() {
        let mut track = ClickTrack::default();
        let steps = track.press(4, ClickTarget::Tab(2));
        assert!(steps
            .iter()
            .all(|step| !matches!(step, Step::Switch(_) | Step::Act(_))));
        let secs = steps
            .iter()
            .find_map(|step| match step {
                Step::Arm(secs) => Some(*secs),
                _ => None,
            })
            .unwrap();
        assert_eq!(track.timer(secs), Some(2));
        assert_eq!(track.timer(secs), None);
    }

    #[test]
    fn a_double_click_renames_and_the_timer_does_not_switch() {
        let mut track = ClickTrack::default();
        let secs = arm(&mut track, 4, ClickTarget::Tab(2));
        assert!(track.press(4, ClickTarget::Tab(2)).is_empty());
        assert_eq!(track.double_click(ClickTarget::Tab(2)), Outcome::Rename(2));
        assert_eq!(track.timer(secs), None);
    }

    #[test]
    fn the_second_press_keeps_the_first_target_when_the_column_changes_meaning() {
        let mut track = ClickTrack::default();
        let first = track.press(12, ClickTarget::Other);
        assert!(first.iter().any(|step| matches!(step, Step::Act(12))));
        assert!(track.press(12, ClickTarget::Empty).is_empty());
        assert_eq!(track.double_click(ClickTarget::Empty), Outcome::Nothing);
    }

    #[test]
    fn a_later_column_does_not_reuse_the_open_tab() {
        let mut track = ClickTrack::default();
        let first = arm(&mut track, 4, ClickTarget::Tab(1));
        let steps = track.press(9, ClickTarget::Tab(2));
        assert!(steps.iter().any(|step| matches!(step, Step::Switch(1))));
        let second = steps
            .iter()
            .find_map(|step| match step {
                Step::Arm(secs) => Some(*secs),
                _ => None,
            })
            .unwrap();
        assert_ne!(first.to_bits(), second.to_bits());
        assert_eq!(track.timer(first), None);
        assert_eq!(track.timer(second), Some(2));
    }

    #[test]
    fn an_empty_double_click_opens_a_tab_and_a_control_does_not() {
        let mut track = ClickTrack::default();
        assert!(track
            .press(3, ClickTarget::Empty)
            .iter()
            .all(|step| !matches!(step, Step::Act(_))));
        assert_eq!(track.double_click(ClickTarget::Empty), Outcome::NewTab);

        let mut track = ClickTrack::new(configured("none", "none"));
        let secs = arm(&mut track, 4, ClickTarget::Tab(2));
        assert_eq!(track.double_click(ClickTarget::Tab(2)), Outcome::Nothing);
        assert_eq!(track.timer(secs), None);
    }
}
