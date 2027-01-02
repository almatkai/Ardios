use ardios_ui::sidebar::edge_peek::SidebarEdgeWatch;

pub fn watch(
    _window: &gpui::Window,
    _window_id: ardios_state::WindowId,
    _watch: Option<(
        SidebarEdgeWatch,
        ardios_ui::sidebar::edge_peek::SidebarEdgeSink,
    )>,
    _background: bool,
) {
}
