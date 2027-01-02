import type { Child } from "ardia/ui";
import { Animated, Icon, LiquidGlass, Markdown } from "ardia/widgets";
import { extensionOf } from "../validate.ts";
import type { ProviderKind } from "../providers.ts";

export type Confirm = { kind: "provider" | "entry" | "conversation"; id: string; title: string; message: string; label: string } | null;

export function when(stamp: number): string {
  if (!stamp) return "";
  const date = new Date(stamp);
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

const PREVIEW_CHARS = 64 * 1024;

const LANGUAGES: Record<string, string> = {
  js: "js",
  mjs: "js",
  jsx: "jsx",
  ts: "ts",
  tsx: "tsx",
  json: "json",
  css: "css",
  html: "html",
  md: "markdown",
  svg: "xml",
};

export function preview(path: string, content: string): string {
  const language = LANGUAGES[extensionOf(path)] ?? "";
  const shown = content.length > PREVIEW_CHARS ? `${content.slice(0, PREVIEW_CHARS)}\n…` : content;
  let longest = 2;
  for (const run of shown.match(/`{3,}/g) ?? []) longest = Math.max(longest, run.length);
  const fence = "`".repeat(longest + 1);
  const note = content.length > PREVIEW_CHARS ? `\n\nShowing the first ${PREVIEW_CHARS / 1024} KB.` : "";
  return `${fence}${language}\n${shown}\n${fence}${note}`;
}

export function Button(props: { label: string; onClick: () => void; primary?: boolean; danger?: boolean; muted?: boolean }) {
  const tone = props.primary
    ? "bg-accent text-accent-foreground hover:opacity-90"
    : props.danger
      ? "bg-surface-hover text-danger hover:opacity-80"
      : props.muted
        ? "text-muted hover:bg-surface-hover"
        : "bg-surface-hover hover:opacity-80";
  return (
    <div class={`px-3 py-1 rounded-full text-xs font-medium cursor-pointer shrink-0 ${tone}`} onClick={() => props.onClick()}>
      {props.label}
    </div>
  );
}

export function IconButton(props: { icon: string; onClick: () => void; on?: boolean; off?: boolean }) {
  const look = props.off ? "opacity-40" : props.on ? "bg-surface-hover cursor-pointer" : "cursor-pointer hover:bg-surface-hover";
  return (
    <div
      class={`flex items-center justify-center size-7 rounded-lg shrink-0 ${look}`}
      onClick={() => {
        if (!props.off) props.onClick();
      }}
    >
      <Icon name={props.icon} size={14} color={props.on ? "foreground" : "muted"} />
    </div>
  );
}

export function ClickAway(props: { everywhere?: boolean; onClick: () => void }) {
  return <div class={`absolute occlude ${props.everywhere ? "-inset-[4096px]" : "inset-0"}`} onClick={() => props.onClick()} />;
}

export function Floating(props: { children: Child; place?: string }) {
  return (
    <div class={`flex flex-col min-h-0 rounded-2xl shadow-lg occlude ${props.place ?? "relative"}`}>
      <LiquidGlass radius={16} tint={1} />
      <div class="relative flex flex-col min-h-0 rounded-2xl bg-elevated border border-border overflow-hidden">{props.children}</div>
    </div>
  );
}

export function Pulse(props: { on: boolean; children: Child }) {
  return (
    <Animated class="flex items-center shrink-0" opacity={props.on ? 1 : 0.5} durationMs={950} easing="ease-in-out">
      {props.children}
    </Animated>
  );
}

const MARKS: Record<ProviderKind, { letter: string; tone: string }> = {
  claude: { letter: "C", tone: "bg-[#d9775733] text-[#d97757]" },
  anthropic: { letter: "A", tone: "bg-[#d9775733] text-[#d97757]" },
  codex: { letter: "O", tone: "bg-[#10a37f33] text-[#10a37f]" },
  openai: { letter: "O", tone: "bg-[#10a37f33] text-[#10a37f]" },
  gemini: { letter: "G", tone: "bg-[#4285f433] text-[#4285f4]" },
  "gemini-api": { letter: "G", tone: "bg-[#4285f433] text-[#4285f4]" },
  opencode: { letter: "O", tone: "bg-[#8b8b9433] text-foreground" },
  openrouter: { letter: "R", tone: "bg-[#7c6cf233] text-[#7c6cf2]" },
  "custom-cli": { letter: "›", tone: "bg-[#8b8b9433] text-foreground" },
  "custom-api": { letter: "•", tone: "bg-[#8b8b9433] text-foreground" },
};

export function ProviderMark(props: { kind: ProviderKind; large?: boolean }) {
  const mark = MARKS[props.kind];
  const size = props.large ? "size-7 rounded-lg text-sm" : "size-4 rounded-[5px] text-[10px]";
  return <div class={`flex items-center justify-center shrink-0 leading-none font-bold ${size} ${mark.tone}`}>{mark.letter}</div>;
}

export function Card(props: { children: Child; tone?: "plain" | "accent" | "danger" }) {
  const edge = props.tone === "accent" ? "border-accent" : props.tone === "danger" ? "border-danger" : "border-border";
  return <div class={`flex flex-col gap-3 p-3 rounded-xl bg-surface border shrink-0 ${edge}`}>{props.children}</div>;
}

export function Detail(props: { text: string }) {
  return (
    <div class="text-xs">
      <Markdown source={preview("step.txt", props.text)} />
    </div>
  );
}
