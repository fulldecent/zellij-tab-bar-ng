use std::collections::BTreeMap;
use zellij_tile::prelude::actions::Action;
use zellij_tile::prelude::*;

use plugin::{
    apply_release, chrome_from, click_zone, is_tab_move_completion, prefix_columns,
    render_tab_hits, render_tab_line, request_tab_move, segments_from_spans, settle_pending,
    target_at, Chrome, ClickTarget, ClickTrack, FollowUp, PendingSwitch, Settle, Step, TabAction,
    TabDrag, TabHit, TabSegment, TabSpec, TabState,
};

/// A control action captured at the press, so a later replay does not hit-test again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Switch(u64),
    NewTab,
}

#[derive(Default)]
struct State {
    tabs: Vec<TabSpec>,
    tab_ids: BTreeMap<u32, u64>,
    host_tabs: Vec<TabInfo>,
    hits: Vec<TabHit>,
    segments: Vec<TabSegment>,
    session_name: Option<String>,
    hide_session_name: bool,
    chrome: Chrome,
    hover_col: Option<usize>,
    dimmed: bool,
    prefix_cols: usize,
    clicks: ClickTrack<Held>,
    drag: Option<TabDrag>,
    switch_when_settled: Option<PendingSwitch>,
}

register_plugin!(State);

impl ZellijPlugin for State {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        self.clicks = ClickTrack::from_configuration(&configuration);
        request_permission(&[
            PermissionType::ReadApplicationState,
            PermissionType::ChangeApplicationState,
            PermissionType::RunActionsAsUser,
        ]);
        subscribe(&[
            EventType::ModeUpdate,
            EventType::TabUpdate,
            EventType::Mouse,
            EventType::Timer,
            EventType::PermissionRequestResult,
            EventType::ActionComplete,
        ]);
    }

    fn update(&mut self, event: Event) -> bool {
        match event {
            Event::PermissionRequestResult(status) => {
                if status == PermissionStatus::Granted {
                    // Chrome, not a pane. Stay selectable until this event so
                    // the y/n permission prompt can receive a key.
                    set_selectable(false);
                }
                true
            }
            Event::ModeUpdate(info) => {
                self.session_name = info.session_name;
                self.hide_session_name = info.style.hide_session_name;
                self.chrome = chrome_from(&info.style);
                self.dimmed =
                    info.session_dimmed == Some(true) || info.session_ascended == Some(true);
                true
            }
            Event::TabUpdate(tabs) => {
                if let Some(drag) = self.drag.as_mut() {
                    drag.tabs_updated(&tabs);
                }
                let active = tabs
                    .iter()
                    .find(|tab| tab.active)
                    .map(|tab| tab.tab_id as u64);
                let previous = self
                    .host_tabs
                    .iter()
                    .find(|tab| tab.active)
                    .map(|tab| tab.tab_id as u64);
                if previous != active {
                    self.switch_when_settled = None;
                }
                self.consider_pending(&tabs);
                self.host_tabs = tabs.clone();
                self.clicks.active_changed(active);
                let tab_ids = tabs
                    .iter()
                    .map(|tab| ((tab.position + 1) as u32, tab.tab_id as u64))
                    .collect();
                self.clicks.tabs_changed(&tab_ids);
                self.tab_ids = tab_ids;
                self.tabs = tabs
                    .into_iter()
                    .map(|tab| TabSpec {
                        index: (tab.position + 1) as u32,
                        name: tab.name,
                        active: tab.active,
                        fullscreen: tab.is_fullscreen_active,
                        sync: tab.is_sync_panes_active,
                    })
                    .collect();
                true
            }
            // Zellij 0.46.1 delivers Hold and Release while this pane stays
            // unselectable. Mouse selection would paint a grid and swallow them.
            // https://github.com/zellij-org/zellij/blob/v0.46.1/zellij-server/src/panes/plugin_pane.rs
            // https://github.com/zellij-org/zellij/blob/v0.46.1/default-plugins/bars/src/tab_drag.rs
            Event::Mouse(Mouse::LeftClick(_, col)) => self.left_click(col),
            Event::Mouse(Mouse::Hold(_, col)) => self.hold(col),
            Event::Mouse(Mouse::Release(_, col)) => self.release(col),
            Event::Mouse(Mouse::DoubleClick(_, col)) => self.double_click(col),
            Event::Mouse(Mouse::RightClick(_, _)) => {
                self.drag.take();
                self.clicks.host_reset();
                false
            }
            ref event @ Event::ActionComplete(..) if is_tab_move_completion(event) => {
                self.finish_move()
            }
            Event::Timer(_) => self.on_timer(),
            Event::Mouse(Mouse::Hover(_, col)) => {
                if self.hover_col == Some(col) {
                    false
                } else {
                    self.hover_col = Some(col);
                    true
                }
            }
            _ => false,
        }
    }

    fn render(&mut self, _rows: usize, cols: usize) {
        let state = TabState {
            tabs: &self.tabs,
            session_name: self.session_name.as_deref(),
            hide_session_name: self.hide_session_name,
            chrome: self.chrome,
            hover_col: self.hover_col,
            dimmed: self.dimmed,
        };
        self.prefix_cols = prefix_columns(state.session_name, state.hide_session_name, cols);
        self.hits = render_tab_hits(cols, &state);
        self.segments = switch_segments(&self.hits);
        if let Some(drag) = self.drag.as_mut() {
            drag.laid_out();
        }
        print!("{}", render_tab_line(cols, &state));
    }
}

fn switch_segments(hits: &[TabHit]) -> Vec<TabSegment> {
    let spans: Vec<(usize, usize, usize)> = hits
        .iter()
        .filter_map(|hit| match hit.action {
            TabAction::Switch(index) if index > 0 => {
                Some((hit.start, hit.end, (index - 1) as usize))
            }
            _ => None,
        })
        .collect();
    segments_from_spans(&spans)
}

impl State {
    fn apply(&mut self, steps: Vec<Step<Held>>) -> bool {
        for step in steps {
            match step {
                Step::Act(held) => self.run(held),
                Step::Switch(id) => self.switch_to_id(id),
                Step::Arm(secs) => set_timeout(secs),
            }
        }
        false
    }

    fn on_timer(&mut self) -> bool {
        let steps = self.clicks.timer();
        self.apply(steps)
    }

    fn switch_unless_active(&self, index: u32) {
        let active = self.tabs.iter().any(|tab| tab.active && tab.index == index);
        if !active {
            switch_tab_to(index);
        }
    }

    fn switch_to_id(&self, id: u64) {
        let Some((&index, _)) = self.tab_ids.iter().find(|(_, tab_id)| **tab_id == id) else {
            return;
        };
        self.switch_unless_active(index);
    }

    fn id_at(&self, target: ClickTarget) -> Option<u64> {
        match target {
            ClickTarget::Tab(index) => self.tab_ids.get(&index).copied(),
            ClickTarget::Empty | ClickTarget::Other => None,
        }
    }

    fn held_at(&self, col: usize) -> Option<Held> {
        let hit = self
            .hits
            .iter()
            .find(|hit| col >= hit.start && col < hit.end)?;
        match hit.action {
            TabAction::Switch(index) | TabAction::Reveal(index) => {
                self.tab_ids.get(&index).copied().map(Held::Switch)
            }
            TabAction::NewTab => Some(Held::NewTab),
        }
    }

    fn hit_navigates(&self, col: usize) -> bool {
        self.hits.iter().any(|hit| {
            col >= hit.start
                && col < hit.end
                && matches!(
                    hit.action,
                    TabAction::Switch(_) | TabAction::Reveal(_) | TabAction::NewTab
                )
        })
    }

    fn run(&mut self, held: Held) {
        match held {
            Held::Switch(id) => self.switch_to_id(id),
            Held::NewTab => {
                new_tab::<&str>(None, None);
            }
        }
    }

    fn click_target(&self, col: usize) -> ClickTarget {
        let zones: Vec<_> = self
            .hits
            .iter()
            .map(|hit| (hit.start, hit.end, click_zone(hit.action)))
            .collect();
        target_at(col, self.prefix_cols, &zones)
    }

    fn left_click(&mut self, col: usize) -> bool {
        if self.hit_navigates(col) {
            self.switch_when_settled = None;
        }
        self.drag = self.switch_tab_at(col).map(TabDrag::new);
        let target = self.click_target(col);
        let id = self.id_at(target);
        let held = self.held_at(col);
        let navigates = self.hit_navigates(col);
        let steps = self.clicks.press(col, target, id, held, navigates);
        self.apply(steps)
    }

    fn hold(&mut self, col: usize) -> bool {
        let hover_changed = self.hover_col != Some(col);
        self.hover_col = Some(col);
        let moved = if let Some(drag) = self.drag.as_mut() {
            drag.hold(&self.host_tabs, &self.segments, col)
        } else {
            None
        };
        if let Some((tab_id, target)) = moved {
            request_tab_move(tab_id, target);
            self.clicks.drop_deferred_switch();
        }
        hover_changed || moved.is_some()
    }

    fn release(&mut self, col: usize) -> bool {
        let hover_changed = self.hover_col != Some(col);
        self.hover_col = Some(col);
        let Some(drag) = self.drag.take() else {
            return hover_changed;
        };
        self.switch_when_settled = apply_release(drag.release(&self.host_tabs));
        true
    }

    fn finish_move(&mut self) -> bool {
        let rendered = self.drag.as_mut().is_some_and(|drag| drag.move_completed());
        let tabs = self.host_tabs.clone();
        if let Some(pending) = self.switch_when_settled {
            if tabs.iter().any(|tab| tab.tab_id == pending.tab_id) {
                self.switch_when_settled = None;
                apply_release(plugin::switch_outcome(&tabs, pending.tab_id));
                return true;
            }
        }
        self.consider_pending(&tabs);
        rendered
    }

    /// Switch only after the released tab is at the position this drag requested.
    fn consider_pending(&mut self, tabs: &[TabInfo]) {
        let Some(pending) = self.switch_when_settled else {
            return;
        };
        match settle_pending(tabs, pending) {
            Settle::Wait => {}
            Settle::Drop => self.switch_when_settled = None,
            Settle::Switch(outcome) => {
                self.switch_when_settled = None;
                apply_release(outcome);
            }
        }
    }

    /// Host tab id under a ribbon. An overflow chip is not a drag handle.
    fn switch_tab_at(&self, col: usize) -> Option<usize> {
        let hit = self
            .hits
            .iter()
            .find(|hit| col >= hit.start && col < hit.end)?;
        match hit.action {
            TabAction::Switch(index) => self.tab_ids.get(&index).copied().map(|id| id as usize),
            _ => None,
        }
    }

    fn double_click(&mut self, col: usize) -> bool {
        self.drag.take();
        let target = self.click_target(col);
        let id = self.id_at(target);
        let follow = self.clicks.double_click(target, id);
        if let Some(held) = self.clicks.released_action() {
            self.run(held);
        }
        match follow {
            FollowUp::Rename(id) => self.rename_id(id),
            FollowUp::Switch(id) => self.switch_to_id(id),
            FollowUp::NewTab => {
                new_tab::<&str>(None, None);
            }
            FollowUp::Nothing => {}
        }
        false
    }

    fn rename_id(&self, id: u64) {
        if let Some((&index, _)) = self.tab_ids.iter().find(|(_, tab_id)| **tab_id == id) {
            self.switch_unless_active(index);
        } else {
            return;
        }
        run_action(Action::StartRenameTabByTabId { id }, BTreeMap::new());
    }
}
