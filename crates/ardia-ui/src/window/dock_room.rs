use crate::window::layout::{ChromeLayout, Rect};

const DOCK_ROOM_SHARE: f32 = 0.6;

impl ChromeLayout {
    fn reserve_dock_room_with_side_room(
        &mut self,
        sizes: [f32; 4],
        held: [f32; 4],
        side_room: f32,
    ) -> [Option<Rect>; 4] {
        let gap = self.frame.split_gap.max(0.0);
        let room = |size: f32| {
            if size.is_finite() && size > 0.0 {
                size + gap
            } else {
                0.0
            }
        };
        let fit = |rooms: [f32; 2], span: f32| {
            let total = rooms[0] + rooms[1];
            let most = (span * DOCK_ROOM_SHARE).max(0.0);
            if total > most && total > 0.0 {
                let scale = most / total;
                [rooms[0] * scale, rooms[1] * scale]
            } else {
                rooms
            }
        };
        let drop_empty = |extent: f32| if extent > gap { extent } else { 0.0 };
        let card = self.card;
        let horizontal_span = (card.w - side_room.max(0.0)).max(0.0);
        let [left, right] = fit([room(sizes[0]), room(sizes[1])], horizontal_span);
        let [left, right] = [drop_empty(left), drop_empty(right)];
        let [top, bottom] = fit([room(sizes[2]), room(sizes[3])], card.h);
        let [top, bottom] = [drop_empty(top), drop_empty(bottom)];
        let inner_x = card.x + left;
        let inner_w = (card.w - left - right).max(0.0);
        let rail = |extent: f32| (extent - gap).max(0.0);
        let rects = [
            (left > 0.0).then(|| Rect::new(card.x, card.y, rail(left), card.h)),
            (right > 0.0)
                .then(|| Rect::new(card.right() - rail(right), card.y, rail(right), card.h)),
            (top > 0.0).then(|| Rect::new(inner_x, card.y, inner_w, rail(top))),
            (bottom > 0.0)
                .then(|| Rect::new(inner_x, card.bottom() - rail(bottom), inner_w, rail(bottom))),
        ];
        self.card = Rect::new(
            inner_x,
            card.y + top,
            inner_w,
            (card.h - top - bottom).max(0.0),
        );
        if let Some(corner) = self.caption_corner.as_mut().filter(|at| at[1] >= card.y) {
            corner[0] = (corner[0] - (card.right() - self.card.right()))
                .max(crate::window::caption_buttons::corner_floor());
            corner[1] += top;
        }
        let fit_h = |span| {
            let [l, r] = fit([room(held[0]), room(held[1])], span);
            [drop_empty(l), drop_empty(r)]
        };
        self.held.reserve_docks(side_room.max(0.0), fit_h);
        rects
    }

    pub fn reserve_docks_and_side_panels(
        &mut self,
        dock_sizes: [f32; 4],
        side_room: f32,
    ) -> ([Option<Rect>; 4], Option<Rect>) {
        self.reserve_sliding_docks(dock_sizes, dock_sizes, side_room)
    }

    pub(crate) fn reserve_sliding_docks(
        &mut self,
        dock_sizes: [f32; 4],
        held_sizes: [f32; 4],
        side_room: f32,
    ) -> ([Option<Rect>; 4], Option<Rect>) {
        let side_room = if side_room.is_finite() {
            side_room.max(0.0)
        } else {
            0.0
        };
        let rails = self.reserve_dock_room_with_side_room(dock_sizes, held_sizes, side_room);
        let room = side_room.clamp(0.0, self.card.w);
        let undocked_room = side_room.clamp(0.0, self.held.undocked_width());
        self.reserve_side_panel_room_beside(room, undocked_room);
        let side =
            (room > 0.0).then(|| Rect::new(self.card.right(), self.card.y, room, self.card.h));
        (rails, side)
    }
}
