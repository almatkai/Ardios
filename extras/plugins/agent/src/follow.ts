import type { AgentView } from "./agent/agent.ts";

export function followStamp(view: AgentView): number {
  const steps = view.turns.reduce((count, turn) => count + turn.steps.length, 0);
  const key = `${view.turns.length}|${steps}|${view.pending?.requestId ?? ""}|${view.problem ? 1 : 0}|${view.busy ? 1 : 0}`;
  let hash = 5381;
  for (let index = 0; index < key.length; index += 1) hash = ((hash * 33) ^ key.charCodeAt(index)) >>> 0;
  return hash;
}

export const BOTTOM_SLACK = 32;
const SETTLED = 1;
const MAX_BUMPS = 1_000_000;

export type Viewport = { scrollTop: number; viewportHeight: number; contentHeight: number };
export type Follow = { stuck: boolean; bumps: number; last: Viewport | null };

export const FOLLOWING: Follow = { stuck: true, bumps: 0, last: null };

export function followViewport(follow: Follow, next: Viewport): Follow {
  const last = follow.last;
  const gap = next.contentHeight - next.viewportHeight - next.scrollTop;
  const resized = last !== null && (next.contentHeight !== last.contentHeight || next.viewportHeight !== last.viewportHeight);
  if (follow.stuck && resized && gap > SETTLED && next.scrollTop >= last.scrollTop) return { stuck: true, bumps: (follow.bumps + 1) % MAX_BUMPS, last: next };
  if (gap <= BOTTOM_SLACK) return { ...follow, stuck: true, last: next };
  return { ...follow, stuck: false, last: next };
}

export function followNonce(stamp: number, follow: Follow): number {
  return stamp * MAX_BUMPS + follow.bumps;
}
