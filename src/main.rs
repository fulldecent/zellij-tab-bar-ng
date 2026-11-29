use std::collections::BTreeMap;
use zellij_tile::prelude::actions::Action;
use zellij_tile::prelude::*;

use plugin::{
    chrome_from, click_zone, prefix_columns, render_tab_hits, render_tab_line, target_at, Chrome,
    ClickTarget, ClickTrack, FollowUp, Step, TabAction, TabHit, TabSpec, TabState,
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
    hits: Vec<TabHit>,
    session_name: Option<String>,
    hide_session_name: bool,
    chrome: Chrome,
    hover_col: Option<usize>,
    prefix_cols: usize,
    clicks: ClickTrack<Held>,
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
                true
            }
            Event::TabUpdate(tabs) => {
                let active = tabs
                    .iter()
                    .find(|tab| tab.active)
                    .map(|tab| tab.tab_id as u64);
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
            // Click-drag reorder is abandoned. Zellij 0.45.1 cannot deliver the
            // gesture to this pane, and nothing in the plugin API reconstructs it.
            //
            // The press arrives as Mouse::LeftClick. Buttonless motion arrives as
            // Mouse::Hover. Mouse::Hold and Mouse::Release are sent only from
            // PluginPane::update_selection and end_selection. The mouse handler
            // calls those only while selecting_with_mouse_in_pane is set, and it
            // sets that latch only when supports_mouse_selection() is already
            // true. With the latch set, those methods paint a grid selection and
            // do not send Hold or Release. The plugin does not run between the
            // two reads of that flag, so set_self_mouse_selection_support during
            // the gesture cannot change which branch this press took.
            //
            // This pane is unselectable, and that path calls start_selection
            // without setting the latch, so update_selection and end_selection
            // never run here. Making the pane selectable focuses it on the first
            // press instead of sending LeftClick. A pane stacked above this one
            // takes the hit and does not forward it. There is no open Zellij
            // issue for the missing Hold and Release.
            //
            // https://github.com/zellij-org/zellij/blob/v0.45.1/zellij-server/src/panes/plugin_pane.rs
            // https://github.com/zellij-org/zellij/blob/v0.45.1/zellij-server/src/tab/mouse_handler.rs
            Event::Mouse(Mouse::LeftClick(_, col)) => {
                let target = self.click_target(col);
                let id = self.id_at(target);
                let held = self.held_at(col);
                let navigates = self.hit_navigates(col);
                let steps = self.clicks.press(col, target, id, held, navigates);
                self.apply(steps)
            }
            Event::Mouse(Mouse::DoubleClick(_, col)) => self.double_click(col),
            Event::Mouse(Mouse::RightClick(_, _)) => {
                self.clicks.host_reset();
                false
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
        };
        self.prefix_cols = prefix_columns(state.session_name, state.hide_session_name, cols);
        self.hits = render_tab_hits(cols, &state);
        print!("{}", render_tab_line(cols, &state));
    }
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

    fn double_click(&mut self, col: usize) -> bool {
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
