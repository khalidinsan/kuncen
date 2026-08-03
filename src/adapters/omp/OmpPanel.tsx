import { useState, type ReactNode } from "react";
import {
  Activity,
  Boxes,
  FileText,
  LayoutDashboard,
  Plug,
  Shield,
  Sparkles,
  Users,
} from "lucide-react";
import type { ToolInfo } from "../../lib/types";
import { OverviewTab } from "./OverviewTab";
import { SettingsTab } from "./SettingsTab";
import { ToolsTab } from "./ToolsTab";
import { ContextTab } from "./ContextTab";
import { AgentsTab } from "./AgentsTab";
import { SkillsTab } from "./SkillsTab";
import { ObservabilityTab } from "./ObservabilityTab";
import { ToolModelsPanel } from "../../components/ToolModelsPanel";
import { ToolMcpPanel } from "../../components/ToolMcpPanel";

export type OmpTab =
  | "overview"
  | "models"
  | "mcp"
  | "settings"
  | "tools"
  | "context"
  | "agents"
  | "skills"
  | "observability";

const TABS: { id: OmpTab; label: string; icon: ReactNode }[] = [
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
    id: "settings",
    label: "Settings",
    icon: <Sparkles size={14} strokeWidth={1.75} />,
  },
  {
    id: "tools",
    label: "Tools & Safety",
    icon: <Shield size={14} strokeWidth={1.75} />,
  },
  {
    id: "context",
    label: "Context",
    icon: <FileText size={14} strokeWidth={1.75} />,
  },
  {
    id: "agents",
    label: "Agents",
    icon: <Users size={14} strokeWidth={1.75} />,
  },
  {
    id: "skills",
    label: "Skills",
    icon: <Sparkles size={14} strokeWidth={1.75} />,
  },
  {
    id: "observability",
    label: "Observability",
    icon: <Activity size={14} strokeWidth={1.75} />,
  },
];

type Props = {
  tool: ToolInfo;
};

export function OmpPanel({ tool }: Props) {
  const [tab, setTab] = useState<OmpTab>("overview");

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
        {tab === "models" && <ToolModelsPanel tool="omp" />}
        {tab === "mcp" && <ToolMcpPanel tool="omp" />}
        {tab === "settings" && <SettingsTab />}
        {tab === "tools" && <ToolsTab />}
        {tab === "context" && <ContextTab />}
        {tab === "agents" && <AgentsTab />}
        {tab === "skills" && <SkillsTab />}
        {tab === "observability" && <ObservabilityTab />}
      </div>
    </div>
  );
}
