use super::{Rect, Ui, PULL_REFRESH_THRESHOLD};

pub(super) fn track_pull_to_refresh(
    ui: &Ui,
    area: Rect,
    at_top: bool,
    start: &mut Option<egui::Pos2>,
    offset: &mut f32,
) -> bool {
    let (pressed, down, released, pos) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.pointer.interact_pos(),
        )
    });
    if pressed && at_top {
        *start = pos.filter(|p| area.contains(*p));
        *offset = 0.0;
    } else if down && at_top {
        if let (Some(origin), Some(now)) = (*start, pos) {
            let delta = now - origin;
            if delta.y > 0.0 && delta.y > delta.x.abs() * 1.2 {
                *offset = delta.y.min(100.0);
            } else {
                *offset = 0.0;
            }
        }
    } else if released {
        let triggered = *offset >= PULL_REFRESH_THRESHOLD;
        *start = None;
        *offset = 0.0;
        return triggered;
    } else if !down {
        *start = None;
        *offset = 0.0;
    }
    false
}
