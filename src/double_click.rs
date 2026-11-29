//! Double-click follows Zellij 0.46.1 `default-plugins/bars`.
//!
//! A second click on the same tab starts a rename. A second click on empty
//! space opens a tab. The `+` button, the session placard, and any other
//! control do neither. `double_click_tab "none"` and `double_click_empty
//! "none"` turn the two actions off.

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
}
