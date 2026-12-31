use std::time::Instant;

use ardia_state::docks::DockEdge;
use ardia_theme::motion::{Spring, duration};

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
                    let alive = stage.plan.handles.iter().any(|handle| live.contains(handle));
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
                stage
                    .motion
                    .go(0.0, duration::FAST, Curve::EaseOut, now);
            }
            if stage.motion.running(now) {
                self.floats.push(stage);
            }
        }
    }
}