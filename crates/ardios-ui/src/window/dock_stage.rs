use std::time::Instant;

use ardios_state::docks::DockEdge;
use ardios_theme::motion::{Spring, duration};

use crate::window::dock_floats::FloatPlan;
use crate::window::dock_rails::RailPlan;
use crate::window::motion::{Curve, Motion};

struct RailStage {
    plan: RailPlan,
    motion: Motion,
}

struct FloatStage {
    plan: FloatPlan,
    motion: Motion,
}

#[derive(Default)]
pub struct DockStage {
    rails: Vec<RailStage>,
    floats: Vec<FloatStage>,
    seen: Vec<u64>,
}

#[derive(Default)]
pub struct Staged {
    pub rails: Vec<RailPlan>,
    pub floats: Vec<FloatPlan>,
    pub sliding: bool,
    pub moving: bool,
}

impl DockStage {
    pub fn forget(&mut self) -> Staged {
        *self = DockStage::default();
        Staged::default()
    }

    pub fn step(
        &mut self,
        rails: Vec<RailPlan>,
        floats: Vec<FloatPlan>,
        live: Vec<u64>,
        still: bool,
        now: Instant,
    ) -> Staged {
        let docked: Vec<u64> = rails.iter().flat_map(|plan| plan.handles.clone()).collect();
        let floating: Vec<u64> = floats.iter().map(|plan| plan.handle).collect();
        self.step_rails(rails, &floating, &docked, &live, still, now);
        self.step_floats(floats, &docked, &live, still, now);
        self.seen = live;
        let sliding = self.rails.iter().any(|stage| stage.motion.running(now));
        let fading = self.floats.iter().any(|stage| stage.motion.running(now));
        Staged {
            rails: self
                .rails
                .iter()
                .map(|stage| RailPlan {
                    shown: stage.motion.value(now),
                    leaving: stage.motion.target() < 1.0,
                    ..stage.plan.clone()
                })
                .collect(),
            floats: self
                .floats
                .iter()
                .map(|stage| FloatPlan {
                    shown: stage.motion.value(now),
                    leaving: stage.motion.target() < 1.0,
                    ..stage.plan.clone()
                })
                .collect(),
            sliding,
            moving: sliding || fading,
        }
    }

    fn step_rails(
        &mut self,
        mut wanted: Vec<RailPlan>,
        floating: &[u64],
        docked: &[u64],
        live: &[u64],
        still: bool,
        now: Instant,
    ) {
        for edge in DockEdge::ALL {
            let slides = !still && edge.sizes_width();
            let at = self.rails.iter().position(|stage| stage.plan.edge == edge);
            let plan = wanted
                .iter()
                .position(|plan| plan.edge == edge)
                .map(|index| wanted.remove(index));
            match (plan, at) {
                (Some(plan), None) => {
                    let known = plan.handles.iter().any(|handle| self.seen.contains(handle));
                    let mut motion = Motion::rest(1.0);
                    if slides && known {
                        motion.snap(0.0);
                        motion.go_spring(1.0, Spring::SIDEBAR_DOCK, now);
                    }
                    self.rails.push(RailStage { plan, motion });
                }
                (Some(plan), Some(at)) => {
                    let stage = &mut self.rails[at];
                    stage.plan = plan;
                    if !slides {
                        stage.motion.snap(1.0);
                    } else if stage.motion.target() < 1.0 {
                        stage.motion.go_spring(1.0, Spring::SIDEBAR_DOCK, now);
                    }
                }
                (None, Some(at)) => {
                    let stage = &mut self.rails[at];
                    let alive = stage
                        .plan
                        .handles
                        .iter()
                        .any(|handle| live.contains(handle));
                    if stage.motion.target() > 0.0 {
                        stage.motion.go_spring(0.0, Spring::SIDEBAR_DOCK, now);
                    }
                    let showing = stage.plan.handles.get(stage.plan.active);
                    stage.plan.vacant = showing
                        .is_some_and(|handle| floating.contains(handle) || docked.contains(handle));
                    if !slides || !alive || !stage.motion.running(now) {
                        self.rails.remove(at);
                    }
                }
                (None, None) => {}
            }
        }
    }

    fn step_floats(
        &mut self,
        wanted: Vec<FloatPlan>,
        docked: &[u64],
        live: &[u64],
        still: bool,
        now: Instant,
    ) {
        let mut before = std::mem::take(&mut self.floats);
        for plan in wanted {
            let at = before
                .iter()
                .position(|stage| stage.plan.handle == plan.handle);
            let mut motion = match at.map(|at| before.remove(at)) {
                Some(stage) => stage.motion,
                None if self.seen.contains(&plan.handle) => Motion::rest(0.0),
                None => Motion::rest(1.0),
            };
            if still {
                motion.snap(1.0);
            } else if motion.target() < 1.0 {
                motion.go(1.0, duration::BASE, Curve::EaseOut, now);
            }
            self.floats.push(FloatStage { plan, motion });
        }
        for mut stage in before {
            let handle = stage.plan.handle;
            if still || !live.contains(&handle) || docked.contains(&handle) {
                continue;
            }
            if stage.motion.target() > 0.0 {
                stage.motion.go(0.0, duration::FAST, Curve::EaseOut, now);
            }
            if stage.motion.running(now) {
                self.floats.push(stage);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn rail(edge: DockEdge, handles: &[u64]) -> RailPlan {
        RailPlan {
            edge,
            rect: None,
            rest: None,
            panels: Vec::new(),
            handles: handles.to_vec(),
            active: 0,
            shown: 1.0,
            leaving: false,
            vacant: false,
        }
    }

    fn step(stage: &mut DockStage, rails: &[RailPlan], live: &[u64], now: Instant) -> Staged {
        stage.step(rails.to_vec(), Vec::new(), live.to_vec(), false, now)
    }

    #[test]
    fn only_a_panel_that_was_already_there_slides() {
        let now = Instant::now();
        let right = rail(DockEdge::Right, &[7]);
        let mut stage = DockStage::default();
        let started = step(&mut stage, std::slice::from_ref(&right), &[7], now);
        assert!(!started.moving, "nothing moves at startup or on load");
        assert_eq!(started.rails[0].shown, 1.0);

        let hiding = step(&mut stage, &[], &[7], now);
        assert!(hiding.sliding && hiding.rails[0].leaving);
        let half = step(&mut stage, &[], &[7], now + Duration::from_millis(60));
        assert!(half.rails[0].shown > 0.0 && half.rails[0].shown < 1.0);
        let gone = step(&mut stage, &[], &[7], now + Duration::from_secs(2));
        assert!(gone.rails.is_empty() && !gone.moving);

        let later = now + Duration::from_secs(3);
        let showing = step(&mut stage, std::slice::from_ref(&right), &[7], later);
        assert!(showing.sliding && showing.rails[0].shown < 0.1);
        let unloaded = step(&mut stage, &[], &[], later + Duration::from_millis(16));
        assert!(unloaded.rails.is_empty() && !unloaded.moving);
    }

    #[test]
    fn reduce_motion_and_the_top_and_bottom_edges_place_a_rail_at_once() {
        let now = Instant::now();
        for (edge, still) in [
            (DockEdge::Right, true),
            (DockEdge::Top, false),
            (DockEdge::Bottom, false),
        ] {
            let mut stage = DockStage::default();
            stage.step(Vec::new(), Vec::new(), vec![7], still, now);
            let shown = stage.step(vec![rail(edge, &[7])], Vec::new(), vec![7], still, now);
            assert!(!shown.moving && shown.rails[0].shown == 1.0, "{edge:?}");
            let hidden = stage.step(Vec::new(), Vec::new(), vec![7], still, now);
            assert!(hidden.rails.is_empty() && !hidden.moving, "{edge:?}");
        }
    }

    #[test]
    fn a_slide_turned_around_keeps_its_place() {
        let now = Instant::now();
        let right = rail(DockEdge::Right, &[7]);
        let mut stage = DockStage::default();
        step(&mut stage, std::slice::from_ref(&right), &[7], now);
        step(&mut stage, &[], &[7], now);
        let at = now + Duration::from_millis(70);
        let before = step(&mut stage, &[], &[7], at).rails[0].shown;
        let turned = step(&mut stage, std::slice::from_ref(&right), &[7], at);
        assert!((turned.rails[0].shown - before).abs() < 0.01);
        assert!(!turned.rails[0].leaving);
    }
}
