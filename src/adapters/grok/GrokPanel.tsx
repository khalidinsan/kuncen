import { useState, type ReactNode } from "react";
import {
  Boxes,
  Code2,
  FileText,
  LayoutDashboard,
  Palette,
  Plug,
} from "lucide-react";
import type { GrokTab, ToolInfo } from "../../lib/types";
import { OverviewTab } from "./OverviewTab";
import { InstructionsTab } from "./InstructionsTab";
import { UiTab } from "./UiTab";
import { RawTab } from "./RawTab";
import { ToolModelsPanel } from "../../components/ToolModelsPanel";
import { ToolMcpPanel } from "../../components/ToolMcpPanel";

const TABS: { id: GrokTab; label: string; icon: ReactNode }[] = [
  {
    id: "overview",
    label: "Overview",
    icon: <LayoutDashboard size={14} strokeWidth={1.75} />,
  },
  {
    id: "models",
    label: "Models",
    icon: <Boxes size={14} strokeWidth={1.75} />,
  },
  {
    id: "mcp",
    label: "MCP",
    icon: <Plug size={14} strokeWidth={1.75} />,
  },
  {
    id: "instructions",
    label: "Instructions",
    icon: <FileText size={14} strokeWidth={1.75} />,
  },
  {
    id: "ui",
    label: "UI",
    icon: <Palette size={14} strokeWidth={1.75} />,
  },
  {
    id: "raw",
    label: "Config",
    icon: <Code2 size={14} strokeWidth={1.75} />,
  },
];

type Props = {
  tool: ToolInfo;
};

export function GrokPanel({ tool }: Props) {
  const [tab, setTab] = useState<GrokTab>("overview");

  return (
    <div className="main">
      <div className="main-header">
        <div>
          <h1>{tool.name}</h1>
          {tool.config_path ? (
            <p className="path" title={tool.config_path}>
              {tool.config_path}
            </p>
          ) : null}
        </div>
      </div>

      <div className="tabs">
        {TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            className={`tab ${tab === t.id ? "active" : ""}`}
            onClick={() => setTab(t.id)}
          >
            {t.icon}
            {t.label}
          </button>
        ))}
      </div>

      <div className="content">
        {tab === "overview" && <OverviewTab />}
        {tab === "models" && <ToolModelsPanel tool="grok" />}
        {tab === "mcp" && <ToolMcpPanel tool="grok" />}
        {tab === "instructions" && <InstructionsTab />}
        {tab === "ui" && <UiTab />}
        {tab === "raw" && <RawTab />}
      </div>
    </div>
  );
}
