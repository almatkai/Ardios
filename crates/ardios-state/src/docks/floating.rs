use serde::{Deserialize, Serialize};

use super::{DockEdge, Docks, MAX_DOCK_PANELS, MAX_DOCK_SIZE, valid_panel_id};
use crate::json;

pub const MIN_FLOAT_WIDTH: u32 = 260;
pub const MIN_FLOAT_HEIGHT: u32 = 200;
pub const MAX_FLOAT_OFFSET: i32 = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FloatFrame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl FloatFrame {
    pub fn sane(self) -> Self {
        FloatFrame {
            x: self.x.clamp(-MAX_FLOAT_OFFSET, MAX_FLOAT_OFFSET),
            y: self.y.clamp(-MAX_FLOAT_OFFSET, MAX_FLOAT_OFFSET),
            width: self.width.clamp(MIN_FLOAT_WIDTH, MAX_DOCK_SIZE),
            height: self.height.clamp(MIN_FLOAT_HEIGHT, MAX_DOCK_SIZE),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FloatingPanel {
    pub panel: String,
    #[serde(default, skip_serializing_if = "json::is_false")]
    pub docked: bool,
    #[serde(flatten)]
    pub frame: FloatFrame,
}

pub(super) fn floating_panels<'de, D>(deserializer: D) -> Result<Vec<FloatingPanel>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let mut kept: Vec<FloatingPanel> = Vec::new();
    for item in value.as_array().into_iter().flatten() {
        if let Ok(saved) = FloatingPanel::deserialize(item)
            && valid_panel_id(&saved.panel)
        {
            remember_float(&mut kept, saved);
        }
    }
    Ok(kept)
}

pub(super) fn remember_float(kept: &mut Vec<FloatingPanel>, float: FloatingPanel) {
    kept.retain(|known| known.panel != float.panel);
    if kept.len() >= MAX_DOCK_PANELS {
        kept.remove(0);
    }
    kept.push(FloatingPanel {
        frame: float.frame.sane(),
        ..float
    });
}

impl Docks {
    pub fn float_frame(&self, panel: &str) -> Option<FloatFrame> {
        self.floating
            .iter()
            .find(|float| float.panel == panel)
            .map(|float| float.frame)
    }

    pub fn is_floating(&self, panel: &str) -> bool {
        self.floating
            .iter()
            .any(|float| !float.docked && float.panel == panel)
    }

    pub fn is_in_front(&self, panel: &str, home: DockEdge, starts_hidden: bool) -> bool {
        if !self.is_visible(panel, starts_hidden) || self.is_removed(panel) {
            return false;
        }
        let rail = self.rail(self.edge_of(panel).unwrap_or(home));
        self.is_floating(panel) || (!rail.collapsed && rail.active.as_deref() == Some(panel))
    }

    pub(super) fn settle_docked(&mut self, panel: &str) {
        for float in &mut self.floating {
            if float.panel == panel {
                float.docked = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::DockOp;
    use super::*;

    fn frame(x: i32, y: i32, width: u32, height: u32) -> FloatFrame {
        FloatFrame {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_floating_panel_returns_to_its_edge_and_remembers_where_it_floated() {
        let mut docks = Docks::default();
        let shown = |docks: &Docks| docks.is_in_front("chat", DockEdge::Right, true);
        let visible = |visible| DockOp::SetVisible {
            edge: DockEdge::Right,
            panel: "chat".into(),
            visible,
        };
        docks.apply(visible(true));
        assert!(shown(&docks) && !docks.is_floating("chat"));
        assert!(docks.apply(DockOp::Float {
            panel: "chat".into(),
            frame: frame(40, 60, 360, 500),
        }));
        assert!(shown(&docks) && docks.is_floating("chat"));
        docks.apply(visible(false));
        assert!(!shown(&docks), "a closed window is not in front");
        docks.apply(visible(true));
        assert!(
            shown(&docks) && docks.is_floating("chat"),
            "it opens again as the window it was"
        );
        docks.apply(DockOp::Dock {
            edge: DockEdge::Left,
            panel: "chat".into(),
        });
        assert!(shown(&docks) && !docks.is_floating("chat"));
        assert_eq!(docks.edge_of("chat"), Some(DockEdge::Right));
        assert_eq!(docks.float_frame("chat"), Some(frame(40, 60, 360, 500)));
    }

    #[test]
    fn floating_frames_survive_a_save_and_refuse_nonsense() {
        let mut docks = Docks::default();
        assert!(!docks.apply(DockOp::Float {
            panel: "a b".into(),
            frame: frame(0, 0, 300, 300),
        }));
        docks.apply(DockOp::Float {
            panel: "chat".into(),
            frame: frame(i32::MAX, i32::MIN, 1, u32::MAX),
        });
        assert_eq!(
            docks.float_frame("chat"),
            Some(frame(
                MAX_FLOAT_OFFSET,
                -MAX_FLOAT_OFFSET,
                MIN_FLOAT_WIDTH,
                MAX_DOCK_SIZE
            ))
        );
        assert!(!docks.is_empty());
        let saved = serde_json::to_value(&docks).unwrap();
        assert_eq!(serde_json::from_value::<Docks>(saved).unwrap(), docks);
        let lenient: Docks = serde_json::from_value(serde_json::json!({
            "floating": [4, {"panel": "chat"}, {"panel": "a b", "x": 1, "y": 1, "width": 300, "height": 300},
                {"panel": "notes", "x": 5, "y": 6, "width": 300, "height": 300}]
        }))
        .unwrap();
        assert_eq!(lenient.floating.len(), 1);
        assert!(lenient.is_floating("notes"));
        docks.apply(DockOp::RemovePanel {
            edge: DockEdge::Right,
            panel: "chat".into(),
        });
        assert!(docks.floating.is_empty());
    }

    #[test]
    fn the_last_touched_floating_panel_comes_to_the_front() {
        let mut docks = Docks::default();
        for panel in ["chat", "notes", "chat"] {
            docks.apply(DockOp::Float {
                panel: panel.into(),
                frame: frame(0, 0, 300, 300),
            });
        }
        let order: Vec<&str> = docks.floating.iter().map(|f| f.panel.as_str()).collect();
        assert_eq!(order, ["notes", "chat"]);
    }
}
