import type { ViewContext } from "ardia/ui";
import { toggleDock } from "ardia/chrome";
import { Icon } from "ardia/widgets";

const PANEL = "agent.panel";

export default function AgentButton(_props: {}, _cx: ViewContext<{}>) {
  return (
    <div
      class="flex flex-row items-center gap-1 h-6 px-2 rounded-full bg-surface-hover cursor-pointer shrink-0 hover:opacity-80"
      onClick={() => {
        toggleDock(PANEL).catch(() => {});
      }}
    >
      <Icon name="sparkles" size={13} color="current" />
      <div class="text-xs font-medium whitespace-nowrap">Ask AI</div>
    </div>
  );
}
