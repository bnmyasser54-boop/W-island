use crate::widgets::WidgetKind;

pub(super) const RELAY_HEADER_Y: f32 = 308.0;
pub(super) const RELAY_TOP: f32 = 326.0;
pub(super) const FEATURE_HEADER_Y: f32 = 400.0;
pub(super) const FEATURE_TOP: f32 = 418.0;
/// Bottom of the scrollable widget list: the rail's lower edge minus a margin,
/// so the last row (and its hover pill) is never cut off by the window edge.
pub(super) const FEATURE_BOTTOM: f32 = super::SETTINGS_H_DIP - 12.0 - 14.0;
pub(super) const STEP: f32 = 30.0;
pub(super) const ROW_H: f32 = 28.0;
const GRIP_FADE_DURATION: f32 = 0.2;
/// How fast the list scrolls while a row is dragged against its top or bottom edge.
const DRAG_SCROLL_SPEED: f32 = 240.0;
/// The band at either end of the list that starts the drag auto-scroll.
const DRAG_SCROLL_MARGIN: f32 = 22.0;

pub(super) struct Sidebar {
    pub order: Vec<WidgetKind>,
    pub y: [f32; WidgetKind::COUNT],
    pub grip_alpha: [f32; WidgetKind::COUNT],
    pub floating: Option<WidgetKind>,
    pub dragging: bool,
    pub lift: f32,
    /// How far the widget list is scrolled (0 = first row at FEATURE_TOP).
    pub scroll: f32,
    /// Where the scroll is heading; `scroll` eases towards it.
    pub scroll_target: f32,
    /// The furthest the widget list can scroll; 0 when every row fits.
    pub max_scroll: f32,
    /// The pointer's y in view coordinates while a row is being dragged,
    /// used to scroll the list when it nears an edge.
    pointer_y: f32,
    grab: f32,
}

impl Sidebar {
    pub fn new(order: &[WidgetKind]) -> Self {
        let mut normalized = Vec::with_capacity(WidgetKind::COUNT);
        for kind in order
            .iter()
            .copied()
            .chain(WidgetKind::DEFAULT_SIDEBAR_ORDER)
        {
            if !normalized.contains(&kind) {
                normalized.push(kind);
            }
        }
        let mut y = [0.0; WidgetKind::COUNT];
        let mut relay_i = 0usize;
        let mut feat_i = 0usize;
        let feat_count = normalized
            .iter()
            .filter(|k| !k.is_relay_section())
            .count();
        for &kind in &normalized {
            if kind.is_relay_section() {
                y[kind.index()] = RELAY_TOP + relay_i as f32 * STEP;
                relay_i += 1;
            } else {
                y[kind.index()] = FEATURE_TOP + feat_i as f32 * STEP;
                feat_i += 1;
            }
        }
        let view_h = FEATURE_BOTTOM - FEATURE_TOP;
        let max_scroll = (feat_count as f32 * STEP - view_h).max(0.0);
        Self {
            order: normalized,
            y,
            grip_alpha: [0.0; WidgetKind::COUNT],
            floating: None,
            dragging: false,
            lift: 0.0,
            scroll: 0.0,
            scroll_target: 0.0,
            max_scroll,
            pointer_y: 0.0,
            grab: 0.0,
        }
    }

    /// Scrolls the widget list by `delta` pixels (positive = down). Returns
    /// whether the target moved.
    pub fn scroll_by(&mut self, delta: f32) -> bool {
        if self.max_scroll <= 0.5 {
            return false;
        }
        let next = (self.scroll_target + delta).clamp(0.0, self.max_scroll);
        let changed = (next - self.scroll_target).abs() > 0.01;
        self.scroll_target = next;
        changed
    }

    /// Scrolls just enough to bring `kind`'s row into view.
    pub fn reveal(&mut self, kind: WidgetKind) {
        if kind.is_relay_section() || self.max_scroll <= 0.5 {
            return;
        }
        let top = self.y[kind.index()];
        let bottom = top + ROW_H;
        if top - self.scroll_target < FEATURE_TOP {
            self.scroll_target = (top - FEATURE_TOP).clamp(0.0, self.max_scroll);
        } else if bottom - self.scroll_target > FEATURE_BOTTOM {
            self.scroll_target = (bottom - FEATURE_BOTTOM).clamp(0.0, self.max_scroll);
        }
    }

    /// Where the scroll thumb sits, 0..=1.
    pub fn scroll_fraction(&self) -> f32 {
        if self.max_scroll <= 0.5 {
            0.0
        } else {
            (self.scroll / self.max_scroll).clamp(0.0, 1.0)
        }
    }

    pub fn begin(&mut self, kind: WidgetKind, pointer: f32) {
        self.floating = Some(kind);
        self.dragging = true;
        self.pointer_y = pointer;
        // Rows live in list coordinates; the pointer is in view coordinates.
        self.grab = pointer + self.scroll - self.y[kind.index()];
    }

    pub fn move_to(&mut self, pointer: f32) {
        self.pointer_y = pointer;
        let Some(kind) = self.floating.filter(|_| self.dragging) else {
            return;
        };
        let is_relay = kind.is_relay_section();
        let group_positions: Vec<usize> = self
            .order
            .iter()
            .enumerate()
            .filter_map(|(idx, &k)| (k.is_relay_section() == is_relay).then_some(idx))
            .collect();
        if group_positions.is_empty() {
            return;
        }
        let top = if is_relay { RELAY_TOP } else { FEATURE_TOP };
        let step = STEP;
        let max_slot = group_positions.len() - 1;
        let y = (pointer + self.scroll - self.grab).clamp(top, top + max_slot as f32 * step);
        self.y[kind.index()] = y;
        let target_slot = (((y - top) / step).round() as usize).min(max_slot);
        let old_group_slot = group_positions
            .iter()
            .position(|&pos| self.order[pos] == kind)
            .unwrap();
        if old_group_slot != target_slot {
            let mut group_kinds: Vec<WidgetKind> = group_positions
                .iter()
                .map(|&pos| self.order[pos])
                .collect();
            let moved = group_kinds.remove(old_group_slot);
            group_kinds.insert(target_slot, moved);
            for (pos, k) in group_positions.into_iter().zip(group_kinds) {
                self.order[pos] = k;
            }
        }
    }

    pub fn finish(&mut self) {
        self.dragging = false;
    }

    pub fn cancel(&mut self, saved: &[WidgetKind]) {
        self.order = Self::new(saved).order;
        self.finish();
    }

    pub fn advance(&mut self, dt: f32, hovered: Option<WidgetKind>) -> bool {
        let clamped_dt = dt.clamp(0.0, 0.05);
        let t = 1.0 - (-24.0 * clamped_dt).exp();
        let mut moving = false;
        let mut relay_i = 0usize;
        let mut feat_i = 0usize;
        for &kind in &self.order {
            let target = if kind.is_relay_section() {
                let ty = RELAY_TOP + relay_i as f32 * STEP;
                relay_i += 1;
                ty
            } else {
                let ty = FEATURE_TOP + feat_i as f32 * STEP;
                feat_i += 1;
                ty
            };
            if self.dragging && self.floating == Some(kind) {
                continue;
            }
            let y = &mut self.y[kind.index()];
            *y += (target - *y) * t;
            if (target - *y).abs() < 0.05 {
                *y = target;
            } else {
                moving = true;
            }
        }
        // Dragging a row against the list's top or bottom edge scrolls it.
        if self.dragging && self.floating.is_some_and(|k| !k.is_relay_section()) {
            let dir = if self.pointer_y < FEATURE_TOP + DRAG_SCROLL_MARGIN {
                -1.0
            } else if self.pointer_y > FEATURE_BOTTOM - DRAG_SCROLL_MARGIN {
                1.0
            } else {
                0.0
            };
            if dir != 0.0 {
                self.scroll_target =
                    (self.scroll_target + dir * DRAG_SCROLL_SPEED * clamped_dt).clamp(0.0, self.max_scroll);
            }
        }
        let scroll_diff = self.scroll_target - self.scroll;
        if scroll_diff.abs() > 0.05 {
            self.scroll += scroll_diff * t;
            moving = true;
        } else {
            self.scroll = self.scroll_target;
        }
        let target = if self.dragging { 1.0 } else { 0.0 };
        self.lift += (target - self.lift) * t;
        if (target - self.lift).abs() < 0.005 {
            self.lift = target;
        } else {
            moving = true;
        }
        let fade_step = clamped_dt / GRIP_FADE_DURATION;
        for &kind in &WidgetKind::ALL {
            let show_grip = hovered == Some(kind) || (self.dragging && self.floating == Some(kind));
            let target_alpha = if show_grip { 1.0 } else { 0.0 };
            let alpha = &mut self.grip_alpha[kind.index()];
            if (*alpha - target_alpha).abs() <= fade_step + 0.0005 {
                *alpha = target_alpha;
            } else if *alpha < target_alpha {
                *alpha = (*alpha + fade_step).min(1.0);
                moving = true;
            } else {
                *alpha = (*alpha - fade_step).max(0.0);
                moving = true;
            }
        }
        if !moving && !self.dragging {
            self.floating = None;
        }
        moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widget_list_scrolls_when_rows_overflow_the_rail() {
        let mut s = Sidebar::new(&WidgetKind::ALL);
        // Ten widget rows do not fit between FEATURE_TOP and FEATURE_BOTTOM.
        assert!(s.max_scroll > 0.0);
        let last = s.y[WidgetKind::Prayer.index()] + ROW_H;
        assert!(last > FEATURE_BOTTOM);
        // Revealing the last row brings it inside the visible band.
        s.reveal(WidgetKind::Prayer);
        assert!(last - s.scroll_target <= FEATURE_BOTTOM + 0.01);
        // The wheel cannot scroll past either end.
        s.scroll_by(-1000.0);
        assert_eq!(s.scroll_target, 0.0);
        assert!(s.scroll_by(1000.0));
        assert_eq!(s.scroll_target, s.max_scroll);
        // It eases towards the target over a few frames.
        s.scroll = 0.0;
        s.scroll_target = s.max_scroll;
        assert!(s.advance(1.0 / 60.0, None));
        assert!(s.scroll > 0.0 && s.scroll < s.max_scroll);
        for _ in 0..120 {
            s.advance(1.0 / 60.0, None);
        }
        assert_eq!(s.scroll, s.max_scroll);
    }

    #[test]
    fn drag_crosses_multiple_slots_and_settles_without_overshoot() {
        let mut s = Sidebar::new(&WidgetKind::ALL);
        s.begin(WidgetKind::Resource, FEATURE_TOP + 12.0);
        s.move_to(10000.0);
        let feat_order: Vec<WidgetKind> = s
            .order
            .iter()
            .copied()
            .filter(|k| !k.is_relay_section())
            .collect();
        assert_eq!(
            feat_order,
            [
                WidgetKind::Network,
                WidgetKind::Weather,
                WidgetKind::Battery,
                WidgetKind::Calendar,
                WidgetKind::Clock,
                WidgetKind::AiQuota,
                WidgetKind::Disk,
                WidgetKind::Search,
                WidgetKind::Resource
            ]
        );
        assert_eq!(s.y[WidgetKind::Resource.index()], FEATURE_TOP + 8.0 * STEP);
        s.advance(1.0 / 60.0, None);
        assert!(s.y[WidgetKind::Network.index()] > FEATURE_TOP);
        s.finish();
        for _ in 0..120 {
            s.advance(1.0 / 60.0, None);
        }
        assert!(!s.advance(1.0 / 60.0, None));
        assert!(s.floating.is_none());
        assert_eq!(s.y[WidgetKind::Network.index()], FEATURE_TOP);
    }

    #[test]
    fn relay_section_reorders_independently_of_feature_section() {
        let mut s = Sidebar::new(&WidgetKind::DEFAULT_SIDEBAR_ORDER);
        assert_eq!(s.y[WidgetKind::FileRelay.index()], RELAY_TOP);
        assert_eq!(s.y[WidgetKind::Clipboard.index()], RELAY_TOP + STEP);
        s.begin(WidgetKind::FileRelay, RELAY_TOP + 10.0);
        s.move_to(RELAY_TOP + STEP + 10.0);
        let relay_order: Vec<WidgetKind> = s
            .order
            .iter()
            .copied()
            .filter(|k| k.is_relay_section())
            .collect();
        assert_eq!(relay_order, [WidgetKind::Clipboard, WidgetKind::FileRelay]);
    }

    #[test]
    fn hover_grip_bar_fades_in_and_out_over_200ms() {
        let mut s = Sidebar::new(&WidgetKind::ALL);
        let idx = WidgetKind::Weather.index();
        assert_eq!(s.grip_alpha[idx], 0.0);
        assert!(s.advance(0.05, Some(WidgetKind::Weather)));
        assert!(s.advance(0.05, Some(WidgetKind::Weather)));
        assert!((s.grip_alpha[idx] - 0.5).abs() < 0.01);
        s.advance(0.05, Some(WidgetKind::Weather));
        assert!(!s.advance(0.05, Some(WidgetKind::Weather)));
        assert_eq!(s.grip_alpha[idx], 1.0);
        assert!(s.advance(0.05, None));
        assert!((s.grip_alpha[idx] - 0.75).abs() < 0.01);
        s.advance(0.05, None);
        s.advance(0.05, None);
        assert!(!s.advance(0.05, None));
        assert_eq!(s.grip_alpha[idx], 0.0);
    }

    #[test]
    fn cancel_restores_saved_order_and_normalizes_missing_entries() {
        let mut s = Sidebar::new(&[WidgetKind::Weather, WidgetKind::Weather]);
        assert_eq!(
            s.order,
            [
                WidgetKind::Weather,
                WidgetKind::AiQuota,
                WidgetKind::Clock,
                WidgetKind::Calendar,
                WidgetKind::Resource,
                WidgetKind::Network,
                WidgetKind::Battery,
                WidgetKind::Disk,
                WidgetKind::FileRelay,
                WidgetKind::Clipboard
            ]
        );
        s.begin(WidgetKind::Weather, FEATURE_TOP);
        s.move_to(FEATURE_TOP + 2.0 * STEP);
        s.cancel(&[WidgetKind::Weather]);
        assert_eq!(s.order[0], WidgetKind::Weather);
        assert!(!s.dragging);
    }
}
