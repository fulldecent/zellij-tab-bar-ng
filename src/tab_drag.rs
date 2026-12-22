//! Drag a tab to a new position.
//!
//! Zellij 0.46.1 sends `Mouse::Hold` and `Mouse::Release` to an unselectable
//! plugin pane. Turning on mouse selection paints a grid selection and swallows
//! those events, so the bar stays unselectable. The gesture matches
//! `default-plugins/bars/src/tab_drag.rs` at tag v0.46.1. `MoveTabToPosition`
//! goes out through `run_action`. A completion counts only when its context
//! contains `bars_tab_drag`, so some other move does not unblock this drag.
//! These plugins have one pane, so the stock `SlotId` is omitted.

use std::collections::BTreeMap;

use zellij_tile::prelude::actions::Action;
use zellij_tile::prelude::*;

pub const TAB_DRAG_CONTEXT_KEY: &str = "bars_tab_drag";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabSegment {
    pub start: usize,
    pub end: usize,
    pub position: usize,
}

impl TabSegment {
    fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }
    fn contains(&self, col: usize) -> bool {
        col >= self.start && col < self.end
    }
}

pub fn segment_at(segments: &[TabSegment], col: usize) -> Option<TabSegment> {
    segments.iter().copied().find(|s| s.contains(col))
}

/// Merge painted spans that belong to one tab. Each span is
/// `(start, end, 0-based position)`. A gap between ribbons is not a segment.
pub fn segments_from_spans(spans: &[(usize, usize, usize)]) -> Vec<TabSegment> {
    let mut by_position: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    for &(start, end, position) in spans {
        if end <= start {
            continue;
        }
        let entry = by_position.entry(position).or_insert((start, end));
        entry.0 = entry.0.min(start);
        entry.1 = entry.1.max(end);
    }
    by_position
        .into_iter()
        .map(|(position, (start, end))| TabSegment {
            start,
            end,
            position,
        })
        .collect()
}

pub fn drop_target(segments: &[TabSegment], dragged_position: usize, col: usize) -> Option<usize> {
    let dragged = segments.iter().find(|s| s.position == dragged_position)?;
    let hovered = segment_at(segments, col)?;
    let dragged_len = dragged.len();
    if hovered.position > dragged_position {
        if col >= hovered.end.saturating_sub(dragged_len) {
            Some(hovered.position)
        } else {
            None
        }
    } else if hovered.position < dragged_position {
        if col < hovered.start + dragged_len {
            Some(hovered.position)
        } else {
            None
        }
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseOutcome {
    Nothing,
    SwitchTo(u32),
    SwitchWhenSettled(PendingSwitch),
}

/// A switch that must wait until `tab_id` is seen at `target`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingSwitch {
    pub tab_id: usize,
    /// 0-based position passed to `MoveTabToPosition`.
    pub target: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    Wait,
    Drop,
    Switch(ReleaseOutcome),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabDrag {
    pub tab_id: usize,
    pub pending_target: Option<usize>,
    pub awaiting_layout: bool,
    /// A move was requested. A press that never moves is an ordinary click.
    moved: bool,
    /// 0-based position of the latest requested move, until a tab update shows it.
    goal: Option<usize>,
    /// Position when the latest move was requested. A stale tab update still
    /// shows this index, so a clamp is accepted only after the tab has left it
    /// or the host reports the move complete.
    from_position: Option<usize>,
    /// The host finished the latest `MoveTabToPosition`.
    completed: bool,
}

impl TabDrag {
    pub fn new(tab_id: usize) -> Self {
        TabDrag {
            tab_id,
            pending_target: None,
            awaiting_layout: false,
            moved: false,
            goal: None,
            from_position: None,
            completed: false,
        }
    }

    pub fn hold(
        &mut self,
        tabs: &[TabInfo],
        segments: &[TabSegment],
        col: usize,
    ) -> Option<(u64, usize)> {
        if self.pending_target.is_some() || self.awaiting_layout {
            return None;
        }
        let dragged_position = tabs.iter().find(|t| t.tab_id == self.tab_id)?.position;
        let target = drop_target(segments, dragged_position, col)?;
        self.pending_target = Some(target);
        self.goal = Some(target);
        self.from_position = Some(dragged_position);
        self.completed = false;
        self.moved = true;
        Some((self.tab_id as u64, target))
    }

    pub fn tabs_updated(&mut self, tabs: &[TabInfo]) {
        let Some(target) = self.goal.or(self.pending_target) else {
            return;
        };
        let reached = match tabs.iter().find(|t| t.tab_id == self.tab_id) {
            None => true,
            Some(tab) => landed(
                tabs,
                tab.position,
                target,
                self.completed,
                self.from_position,
            ),
        };
        if reached {
            self.pending_target = None;
            self.goal = None;
            self.from_position = None;
            self.completed = false;
            self.awaiting_layout = true;
        }
    }

    pub fn move_completed(&mut self) -> bool {
        if self.pending_target.take().is_some() || self.goal.is_some() {
            self.completed = true;
            self.awaiting_layout = true;
            true
        } else {
            false
        }
    }

    pub fn laid_out(&mut self) {
        if self.pending_target.is_none() {
            self.awaiting_layout = false;
        }
    }

    pub fn release(&self, tabs: &[TabInfo]) -> ReleaseOutcome {
        if !self.moved {
            return ReleaseOutcome::Nothing;
        }
        let Some(mut target) = self.goal else {
            return switch_outcome(tabs, self.tab_id);
        };
        if target >= tabs.len() {
            target = tabs.len().saturating_sub(1);
        }
        let pending = PendingSwitch {
            tab_id: self.tab_id,
            target,
        };
        match settle_pending(tabs, pending) {
            Settle::Switch(outcome) => outcome,
            Settle::Drop => ReleaseOutcome::Nothing,
            Settle::Wait => ReleaseOutcome::SwitchWhenSettled(pending),
        }
    }
}

pub fn switch_outcome(tabs: &[TabInfo], tab_id: usize) -> ReleaseOutcome {
    match tabs.iter().find(|t| t.tab_id == tab_id) {
        Some(tab) if !tab.active => ReleaseOutcome::SwitchTo(tab.position as u32 + 1),
        _ => ReleaseOutcome::Nothing,
    }
}

pub fn request_tab_move(tab_id: u64, position: usize) {
    let mut context = BTreeMap::new();
    context.insert(TAB_DRAG_CONTEXT_KEY.to_owned(), tab_id.to_string());
    run_action(
        Action::MoveTabToPosition {
            id: tab_id,
            position: position as u64,
        },
        context,
    );
}

pub fn is_tab_move_completion(event: &Event) -> bool {
    matches!(
        event,
        Event::ActionComplete(Action::MoveTabToPosition { .. }, _, context)
            if context.contains_key(TAB_DRAG_CONTEXT_KEY)
    )
}

pub fn apply_release(outcome: ReleaseOutcome) -> Option<PendingSwitch> {
    match outcome {
        ReleaseOutcome::Nothing => None,
        ReleaseOutcome::SwitchTo(position) => {
            switch_tab_to(position);
            None
        }
        ReleaseOutcome::SwitchWhenSettled(pending) => Some(pending),
    }
}

/// Switch only once the released tab is at the position the drag requested.
/// An earlier tab update still has the old index, so it waits.
fn landed(
    tabs: &[TabInfo],
    position: usize,
    target: usize,
    completed: bool,
    from_position: Option<usize>,
) -> bool {
    if position == target {
        return true;
    }
    let last = tabs.len().saturating_sub(1);
    let left_start = from_position != Some(position);
    // A closed tab can clamp the request to the new last index. Ignore a stale
    // update that still shows the pre-move position.
    target >= tabs.len() && position == last && (completed || left_start)
}

pub fn settle_pending(tabs: &[TabInfo], pending: PendingSwitch) -> Settle {
    match tabs.iter().find(|tab| tab.tab_id == pending.tab_id) {
        None => Settle::Drop,
        Some(tab) if landed(tabs, tab.position, pending.target, true, None) => {
            Settle::Switch(switch_outcome(tabs, pending.tab_id))
        }
        Some(_) => Settle::Wait,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segments(widths: &[usize]) -> Vec<TabSegment> {
        let mut start = 0;
        widths
            .iter()
            .enumerate()
            .map(|(position, width)| {
                let segment = TabSegment {
                    start,
                    end: start + width,
                    position,
                };
                start += width;
                segment
            })
            .collect()
    }

    fn tabs(ids: &[usize], active_id: usize) -> Vec<TabInfo> {
        ids.iter()
            .enumerate()
            .map(|(position, id)| TabInfo {
                position,
                tab_id: *id,
                active: *id == active_id,
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn a_narrow_tab_only_moves_past_a_wide_one_once_it_would_stay_under_the_mouse() {
        let segments = segments(&[4, 12]);
        assert_eq!(drop_target(&segments, 0, 2), None);
        assert_eq!(drop_target(&segments, 0, 5), None);
        assert_eq!(drop_target(&segments, 0, 11), None);
        assert_eq!(drop_target(&segments, 0, 12), Some(1));
        assert_eq!(drop_target(&segments, 0, 15), Some(1));
    }

    #[test]
    fn moving_left_requires_the_mouse_to_be_where_the_dragged_tab_would_land() {
        let segments = segments(&[12, 4]);
        assert_eq!(drop_target(&segments, 1, 13), None);
        assert_eq!(drop_target(&segments, 1, 4), None);
        assert_eq!(drop_target(&segments, 1, 3), Some(0));
        assert_eq!(drop_target(&segments, 1, 0), Some(0));
    }

    #[test]
    fn a_wide_tab_moves_as_soon_as_it_reaches_a_narrow_one() {
        let segments = segments(&[12, 4]);
        assert_eq!(drop_target(&segments, 0, 12), Some(1));
        let segments = super::tests::segments(&[4, 12]);
        assert_eq!(drop_target(&segments, 1, 3), Some(0));
    }

    #[test]
    fn after_a_move_the_mouse_is_over_the_dragged_tab_so_it_does_not_flip_back() {
        let before = segments(&[4, 12]);
        let col = 12;
        assert_eq!(drop_target(&before, 0, col), Some(1));
        let after = vec![
            TabSegment {
                start: 0,
                end: 12,
                position: 0,
            },
            TabSegment {
                start: 12,
                end: 16,
                position: 1,
            },
        ];
        assert_eq!(drop_target(&after, 1, col), None);
    }

    #[test]
    fn dragging_across_several_tabs_targets_the_tab_under_the_mouse() {
        let segments = segments(&[5, 5, 5, 5]);
        assert_eq!(drop_target(&segments, 0, 17), Some(3));
        assert_eq!(drop_target(&segments, 3, 1), Some(0));
    }

    #[test]
    fn nothing_happens_outside_tabs_or_for_a_hidden_dragged_tab() {
        let segments = segments(&[5, 5]);
        assert_eq!(drop_target(&segments, 0, 30), None);
        assert_eq!(drop_target(&segments, 4, 7), None);
    }

    #[test]
    fn a_drag_waits_for_its_move_and_a_new_layout_before_moving_again() {
        let segments = segments(&[5, 5, 5]);
        let mut tabs = tabs(&[10, 11, 12], 10);
        let mut drag = TabDrag::new(10);
        assert_eq!(drag.hold(&tabs, &segments, 7), Some((10, 1)));
        assert_eq!(drag.hold(&tabs, &segments, 12), None);
        drag.tabs_updated(&tabs);
        assert_eq!(drag.pending_target, Some(1));
        tabs[0].position = 1;
        tabs[1].position = 0;
        drag.tabs_updated(&tabs);
        assert_eq!(drag.pending_target, None);
        assert_eq!(drag.hold(&tabs, &segments, 12), None);
        drag.laid_out();
        assert_eq!(drag.hold(&tabs, &segments, 12), Some((10, 2)));
    }

    #[test]
    fn a_finished_move_without_a_tab_update_unblocks_the_drag() {
        let segments = segments(&[5, 5]);
        let tabs = tabs(&[10, 11], 10);
        let mut drag = TabDrag::new(10);
        assert!(!drag.move_completed());
        drag.hold(&tabs, &segments, 7);
        assert!(drag.move_completed());
        drag.laid_out();
        assert_eq!(drag.hold(&tabs, &segments, 7), Some((10, 1)));
    }

    #[test]
    fn releasing_without_a_move_leaves_the_click_alone() {
        let tabs = tabs(&[10, 11, 12], 10);
        assert_eq!(TabDrag::new(10).release(&tabs), ReleaseOutcome::Nothing);
        assert_eq!(TabDrag::new(12).release(&tabs), ReleaseOutcome::Nothing);
        assert_eq!(TabDrag::new(99).release(&tabs), ReleaseOutcome::Nothing);
    }

    #[test]
    fn releasing_after_the_move_lands_switches_unless_the_tab_is_active() {
        let segments = segments(&[5, 5, 5]);
        let mut tabs = tabs(&[10, 11, 12], 10);
        let mut drag = TabDrag::new(12);
        assert_eq!(drag.hold(&tabs, &segments, 0), Some((12, 0)));
        for tab in &mut tabs {
            tab.position = match tab.tab_id {
                12 => 0,
                10 => 1,
                _ => 2,
            };
        }
        drag.tabs_updated(&tabs);
        assert_eq!(drag.release(&tabs), ReleaseOutcome::SwitchTo(1));

        let mut active = TabDrag::new(10);
        assert_eq!(active.hold(&tabs, &segments, 12), Some((10, 2)));
        for tab in &mut tabs {
            tab.position = match tab.tab_id {
                10 => 2,
                12 => 0,
                _ => 1,
            };
            tab.active = tab.tab_id == 10;
        }
        active.tabs_updated(&tabs);
        assert_eq!(active.release(&tabs), ReleaseOutcome::Nothing);
    }

    #[test]
    fn releasing_during_a_move_waits_until_the_tab_is_at_the_target() {
        let segments = segments(&[5, 5]);
        let tabs = tabs(&[10, 11], 10);
        let mut drag = TabDrag::new(11);
        drag.hold(&tabs, &segments, 2);
        let pending = PendingSwitch {
            tab_id: 11,
            target: 0,
        };
        assert_eq!(
            drag.release(&tabs),
            ReleaseOutcome::SwitchWhenSettled(pending)
        );
        assert_eq!(settle_pending(&tabs, pending), Settle::Wait);
        let mut landed = tabs.clone();
        landed[0].position = 1;
        landed[1].position = 0;
        assert_eq!(
            settle_pending(&landed, pending),
            Settle::Switch(ReleaseOutcome::SwitchTo(1))
        );
        let gone = TabInfo {
            position: 0,
            tab_id: 10,
            active: true,
            ..Default::default()
        };
        assert_eq!(settle_pending(&[gone], pending), Settle::Drop);
    }

    #[test]
    fn a_clamped_move_settles_on_the_last_remaining_tab() {
        let segments = segments(&[5, 5, 5]);
        let mut tabs = tabs(&[10, 11, 12], 10);
        let mut drag = TabDrag::new(11);
        assert_eq!(drag.hold(&tabs, &segments, 14), Some((11, 2)));
        // Tab 12 closed while the move to the old last index was in flight.
        tabs.pop();
        drag.tabs_updated(&tabs);
        assert_eq!(drag.goal, Some(2));
        assert!(drag.move_completed());
        drag.tabs_updated(&tabs);
        assert_eq!(drag.goal, None);
        assert_eq!(drag.release(&tabs), ReleaseOutcome::SwitchTo(2));

        let pending = PendingSwitch {
            tab_id: 11,
            target: 2,
        };
        assert_eq!(
            settle_pending(&tabs, pending),
            Settle::Switch(ReleaseOutcome::SwitchTo(2))
        );
        let stale = vec![
            TabInfo {
                position: 1,
                tab_id: 10,
                active: true,
                ..Default::default()
            },
            TabInfo {
                position: 0,
                tab_id: 11,
                active: false,
                ..Default::default()
            },
        ];
        assert_eq!(settle_pending(&stale, pending), Settle::Wait);
    }

    #[test]
    fn spans_for_one_tab_merge_and_a_gap_is_not_a_segment() {
        let segments = segments_from_spans(&[(2, 4, 0), (5, 8, 0), (10, 14, 1)]);
        assert_eq!(
            segments,
            vec![
                TabSegment {
                    start: 2,
                    end: 8,
                    position: 0
                },
                TabSegment {
                    start: 10,
                    end: 14,
                    position: 1
                },
            ]
        );
        assert_eq!(segment_at(&segments, 8), None);
        assert_eq!(drop_target(&segments, 0, 9), None);
        assert_eq!(drop_target(&segments, 0, 12), Some(1));
    }

    #[test]
    fn only_tab_moves_requested_by_a_drag_count_as_completions() {
        let mut context = BTreeMap::new();
        context.insert(TAB_DRAG_CONTEXT_KEY.to_owned(), "3".to_owned());
        let action = Action::MoveTabToPosition { id: 3, position: 0 };
        assert!(is_tab_move_completion(&Event::ActionComplete(
            action.clone(),
            None,
            context
        )));
        assert!(!is_tab_move_completion(&Event::ActionComplete(
            action,
            None,
            BTreeMap::new()
        )));
    }
}
