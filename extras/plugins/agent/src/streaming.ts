import { deltaText, isCli, opencodeText } from "./providers.ts";
import type { Provider } from "./providers.ts";

const BUNDLE = /(?:^|\n)[ \t]*```[ \t]*(?:json|jsonc)?[ \t]*\r?\n\s*\{/;
const OPEN_FENCE = /(?:^|\n)[ \t]*```[ \t]*(?:json|jsonc)?[ \t]*(?:\r?\n\s*)?$/;

export type Live = { text: string; making: boolean };

export function liveText(text: string): Live {
  const bundle = BUNDLE.exec(text);
  if (bundle) return { text: text.slice(0, bundle.index).trimEnd(), making: true };
  const fence = OPEN_FENCE.exec(text);
  const opens = fence !== null && (text.match(/(?:^|\n)[ \t]*```/g) ?? []).length % 2 === 1;
  return { text: opens ? text.slice(0, fence.index).trimEnd() : text, making: false };
}

function lineText(provider: Provider, line: string): string {
  if (isCli(provider.kind)) {
    if (!line.trim().startsWith("{")) return "";
    try {
      return opencodeText(line);
    } catch {
      return "";
    }
  }
  if (!line.startsWith("data:")) return "";
  try {
    return deltaText(provider, JSON.parse(line.slice(5).trim()));
  } catch {
    return "";
  }
}

export function replyReader(provider: Provider, onText: (text: string) => void): (data: string) => void {
  let partial = "";
  let text = "";
  const plain = isCli(provider.kind) && provider.kind !== "opencode";
  return (data) => {
    let added = "";
    if (plain) {
      added = data;
    } else {
      const lines = (partial + data).split(/\r?\n/);
      partial = lines.pop() ?? "";
      for (const line of lines) added += lineText(provider, line);
    }
    if (!added) return;
    text += added;
    onText(text);
  };
}
