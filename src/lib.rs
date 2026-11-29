mod double_click;
mod from_palette;
mod render;
mod tab_ribbon;

pub use double_click::{
    target_at, ClickTarget, ClickTrack, DoubleClick, FollowUp, Outcome, Step, Zone,
};
pub use from_palette::chrome_from;
pub use render::{render_tab_hits, render_tab_line, strip_ansi, visible_width, TabState};
pub use tab_ribbon::{click_zone, prefix_columns, Chrome, TabAction, TabHit, TabSpec};
