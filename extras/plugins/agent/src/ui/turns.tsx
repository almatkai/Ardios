import type { Child } from "ardia/ui";
import { Icon, Markdown } from "ardia/widgets";
import { agent } from "../runtime.ts";
import type { Pending, Step, Turn } from "../agent/agent.ts";
import { activityLabel, clock, stepIcon, stepsSummary } from "../agent/activity.ts";
import { Button, Card, Detail, Pulse } from "./parts.tsx";

const CLOCK_AFTER_MS = 2000;

function StepRow(props: { step: Step; open: boolean; toggle: () => void }) {
  const { step } = props;
  if (step.said) {
    return (
      <div class="py-1 text-sm">
        <Markdown source={step.label} />
      </div>
    );
  }
  const trouble = step.state === "denied" ? "Not allowed" : step.state === "failed" ? "Failed" : "";
  return (
    <div class="flex flex-col gap-1">
      <div class="flex flex-row items-center gap-2 py-1 cursor-pointer hover:opacity-80" onClick={() => props.toggle()}>
        <Icon name={stepIcon(step.label)} size={13} color={trouble ? "danger" : "muted"} />
        <div class="flex-1 min-w-0 text-xs text-muted truncate">{step.label}</div>
        {trouble ? <div class="text-xs text-danger shrink-0">{trouble}</div> : null}
      </div>
      {props.open && step.detail ? <Detail text={step.detail} /> : null}
    </div>
  );
}

function Steps(props: { turn: Turn; index: number; live: boolean; open: string | null; setOpen: (key: string | null) => void; group: string | null; setGroup: (key: string | null) => void }) {
  const { turn, index } = props;
  const settled = turn.steps.filter((step) => step.state !== "running");
  if (!settled.length) return null;
  const key = `steps:${index}`;
  const shown = props.live || props.group === key;
  const summary = stepsSummary(turn.steps);
  return (
    <div class="flex flex-col gap-1">
      {props.live ? null : (
        <div class="flex flex-row items-center gap-1 self-start py-1 cursor-pointer hover:opacity-80" onClick={() => props.setGroup(shown ? null : key)}>
          <Icon name={shown ? "chevron.down" : "chevron.right"} size={10} color="muted" />
          <div class="text-xs text-muted">{summary.text}</div>
          {summary.trouble ? <div class="text-xs text-danger">{`· ${summary.trouble}`}</div> : null}
        </div>
      )}
      {shown
        ? settled.map((step) => {
            const row = `${index}:${step.id}`;
            return <StepRow key={row} step={step} open={props.open === row} toggle={() => props.setOpen(props.open === row ? null : row)} />;
          })
        : null}
    </div>
  );
}

export function TurnView(props: {
  turn: Turn;
  index: number;
  live: boolean;
  open: string | null;
  setOpen: (key: string | null) => void;
  group: string | null;
  setGroup: (key: string | null) => void;
  result: Child;
}) {
  const { turn, live } = props;
  if (turn.role === "you") {
    return (
      <div class="flex flex-row justify-end pl-8">
        <div class="min-w-0 px-3 py-2 rounded-2xl rounded-br-md bg-surface-hover text-[13px]">{turn.text}</div>
      </div>
    );
  }
  const by = [turn.by ?? "", turn.took !== undefined && turn.took >= 1000 ? clock(turn.took) : ""].filter(Boolean).join(" · ");
  return (
    <div class="flex flex-col gap-2">
      <Steps turn={turn} index={props.index} live={live} open={props.open} setOpen={props.setOpen} group={props.group} setGroup={props.setGroup} />
      {turn.text ? (
        <div class="text-sm">
          <Markdown source={turn.text} />
        </div>
      ) : null}
      {turn.note ? <div class="text-xs text-muted">{turn.note}</div> : null}
      {props.result}
      {!live && by ? <div class="text-xs text-muted truncate opacity-70">{by}</div> : null}
    </div>
  );
}

export function ActivityLine(props: { beat: boolean }) {
  const view = agent.view;
  if (!view.busy || !view.activity || view.pending) return null;
  const elapsed = Date.now() - view.activity.startedAt;
  return (
    <div class="flex flex-row items-center gap-2 shrink-0">
      <Pulse on={props.beat}>
        <Icon name="sparkles" size={14} color="accent" />
      </Pulse>
      <div class="min-w-0 text-xs font-medium truncate">{`${activityLabel(view)}…`}</div>
      {elapsed >= CLOCK_AFTER_MS ? <div class="text-xs text-muted shrink-0">{clock(elapsed)}</div> : null}
    </div>
  );
}

export function ConfirmCard(props: { pending: Pending }) {
  const { card } = props.pending;
  return (
    <Card tone="accent">
      <div class="flex flex-row items-center gap-2">
        <Icon name="hand.raised" size={14} color="accent" />
        <div class="flex-1 min-w-0 text-xs text-muted truncate">{`Needs your OK on ${card.site}`}</div>
      </div>
      <div class="text-sm font-semibold">{card.target}</div>
      {card.text ? <div class="text-sm p-2 rounded-lg bg-surface-hover">{card.text}</div> : null}
      <div class="text-xs text-muted">{card.why}</div>
      <div class="flex flex-row gap-2 justify-end">
        <Button label="Don't Allow" onClick={() => agent.answer(false)} />
        <Button label="Allow" primary onClick={() => agent.answer(true)} />
      </div>
    </Card>
  );
}

export function ProblemCard() {
  const view = agent.view;
  if (!view.problem) return null;
  const again = !view.busy && view.turns.some((turn) => turn.role === "you");
  return (
    <Card tone="danger">
      <div class="flex flex-row items-start gap-2">
        <Icon name="exclamationmark.triangle" size={14} color="danger" />
        <div class="flex flex-col flex-1 min-w-0 gap-1">
          <div class="text-sm">{view.problem.text}</div>
          {view.problem.fix ? <div class="text-xs text-muted">{view.problem.fix}</div> : null}
        </div>
      </div>
      <div class="flex flex-row gap-2 justify-end">
        <Button label="Dismiss" muted onClick={() => agent.dismissProblem()} />
        {again ? <Button label="Try Again" primary onClick={() => void agent.again()} /> : null}
      </div>
    </Card>
  );
}
