mod double_click;
mod from_palette;
mod render;
mod tab_drag;
mod tab_ribbon;

pub use double_click::{
    target_at, ClickTarget, ClickTrack, DoubleClick, FollowUp, Outcome, Step, Zone,
};
pub use from_palette::chrome_from;
pub use render::{render_tab_hits, render_tab_line, strip_ansi, visible_width, TabState};
pub use tab_drag::{
    apply_release, is_tab_move_completion, request_tab_move, segments_from_spans, settle_pending,
    switch_outcome, PendingSwitch, Settle, TabDrag, TabSegment,
};
pub use tab_ribbon::{click_zone, prefix_columns, Chrome, TabAction, TabHit, TabSpec};
