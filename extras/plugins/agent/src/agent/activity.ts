import type { AgentView, Step, Turn } from "./agent.ts";

export type Phase = "starting" | "thinking" | "writing" | "making" | "acting";
export type Activity = { phase: Phase; startedAt: number };

type Verb = { done: string; doing: string; icon: string };

const VERBS: readonly Verb[] = [
  { done: "Read ", doing: "Reading ", icon: "doc.text" },
  { done: "Opened ", doing: "Opening ", icon: "globe" },
  { done: "Looked at ", doing: "Looking at ", icon: "eye" },
  { done: "Clicked ", doing: "Clicking ", icon: "cursorarrow" },
  { done: "Typed into ", doing: "Typing into ", icon: "keyboard" },
  { done: "Chose ", doing: "Choosing ", icon: "checkmark" },
  { done: "Checked ", doing: "Checking ", icon: "checkmark" },
  { done: "Unchecked ", doing: "Unchecking ", icon: "xmark" },
  { done: "Pressed ", doing: "Pressing ", icon: "keyboard" },
  { done: "Took ", doing: "Taking ", icon: "camera" },
  { done: "Scrolled", doing: "Scrolling", icon: "chevron.down" },
  { done: "Waited", doing: "Waiting", icon: "clock" },
  { done: "Went back", doing: "Going back", icon: "chevron.left" },
  { done: "Went forward", doing: "Going forward", icon: "chevron.right" },
  { done: "Reloaded", doing: "Reloading", icon: "arrow.clockwise" },
  { done: "Listed ", doing: "Listing ", icon: "square.on.square" },
  { done: "Switched ", doing: "Switching ", icon: "square.on.square" },
  { done: "Closed ", doing: "Closing ", icon: "xmark" },
  { done: "Asked for ", doing: "Asking for ", icon: "hammer" },
];

function verbOf(label: string): Verb | null {
  return VERBS.find((verb) => label.startsWith(verb.done)) ?? null;
}

export function doingLabel(label: string): string {
  const verb = verbOf(label);
  return verb ? `${verb.doing}${label.slice(verb.done.length)}` : `Running ${label}`;
}

export function stepIcon(label: string): string {
  return verbOf(label)?.icon ?? "terminal";
}

export function runningStep(turns: Turn[]): Step | null {
  return [...(turns.at(-1)?.steps ?? [])].reverse().find((step) => step.state === "running") ?? null;
}

export function activityLabel(view: Pick<AgentView, "activity" | "pending" | "turns">): string {
  if (view.pending) return "Waiting for your OK";
  const running = runningStep(view.turns);
  if (running) return doingLabel(running.label);
  switch (view.activity?.phase) {
    case "starting":
      return "Starting";
    case "writing":
      return "Writing";
    case "making":
      return "Making the files";
    default:
      return "Thinking";
  }
}

export function clock(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  return seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} min ${seconds % 60} s`;
}

export function stepsSummary(steps: Step[]): { text: string; trouble: string } {
  const actions = steps.filter((step) => !step.said);
  const denied = actions.filter((step) => step.state === "denied").length;
  const failed = actions.filter((step) => step.state === "failed").length;
  const trouble = [denied ? `${denied} not allowed` : "", failed ? `${failed} failed` : ""].filter(Boolean).join(", ");
  return { text: actions.length === 1 ? "1 step" : `${actions.length} steps`, trouble };
}
