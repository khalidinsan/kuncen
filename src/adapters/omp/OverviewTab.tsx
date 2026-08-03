import { useEffect, useState } from "react";
import {
  Activity,
  Boxes,
  FileText,
  Folder,
  LayoutDashboard,
  Plug,
  RefreshCw,
  Shield,
  Sparkles,
  Terminal,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Toast } from "../../components/Toast";

export type OmpOverview = {
  available: boolean;
  binary_path: string | null;
  version: string | null;
  active_profile: string;
  profiles: string[];
  agent_dir: string;
  config_path: string;
  config_exists: boolean;
  models_yml_exists: boolean;
  mcp_json_exists: boolean;
  runtime_models: number;
  runtime_providers: number;
  catalog_models: number;
  catalog_providers: number;
  permission_mode: string | null;
  memory_backend: string | null;
  mcp_server_count: number;
  skills: number;
  agents: number;
  error: string | null;
};

export function OverviewTab() {
  const [data, setData] = useState<OmpOverview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  async function load() {
    setError(null);
    setLoading(true);
    try {
      const ov = await invoke<OmpOverview>("omp_overview", { profile: null });
      setData(ov);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    load();
  }, []);

  if (loading && !data) {
    return <div className="empty">Loading OMP overview…</div>;
  }

  return (
    <div>
      <Toast message={error} onClose={() => setError(null)} />

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <LayoutDashboard
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              Overview
            </h2>
          </div>
          <div className="btn-row">
            <button
              className="btn"
              type="button"
              onClick={load}
              title={data?.config_path ?? undefined}
            >
              <RefreshCw size={14} strokeWidth={1.75} />
              Refresh
            </button>
          </div>
        </div>

        <div className="stats">
          <div className="stat">
            <div className="label">
              <Terminal
                size={12}
                strokeWidth={1.75}
                style={{ marginRight: 4 }}
              />
              Version
            </div>
            <div className="value small">
              {data?.version ?? (data?.available ? "unknown" : "not found")}
            </div>
          </div>
          <div className="stat">
            <div className="label">
              <Boxes size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Runtime models
            </div>
            <div className="value">
              {data?.runtime_models ?? 0}
              <span className="muted"> / {data?.runtime_providers ?? 0} prov</span>
            </div>
          </div>
          <div className="stat">
            <div className="label">
              <Sparkles
                size={12}
                strokeWidth={1.75}
                style={{ marginRight: 4 }}
              />
              Catalog (omp)
            </div>
            <div className="value">
              {data?.catalog_models ?? 0}
              <span className="muted"> / {data?.catalog_providers ?? 0} prov</span>
            </div>
          </div>
          <div className="stat">
            <div className="label">
              <Plug size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              MCP
            </div>
            <div className="value">{data?.mcp_server_count ?? 0}</div>
          </div>
          <div className="stat">
            <div className="label">
              <Shield size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Approval
            </div>
            <div className="value small">
              {data?.permission_mode?.replace(/-/g, " ") ?? "—"}
            </div>
          </div>
          <div className="stat">
            <div className="label">
              <Activity
                size={12}
                strokeWidth={1.75}
                style={{ marginRight: 4 }}
              />
              Memory
            </div>
            <div className="value small">{data?.memory_backend ?? "—"}</div>
          </div>
          <div className="stat">
            <div className="label">
              <FileText size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Skills / Agents
            </div>
            <div className="value small">
              {data?.skills ?? 0} / {data?.agents ?? 0}
            </div>
          </div>
          <div className="stat">
            <div className="label">
              <Folder size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Config
            </div>
            <div
              className="value small"
              title={data?.config_path ?? undefined}
            >
              {data?.config_exists ? "ok" : "missing"}
            </div>
          </div>
        </div>

        <div className="sub" style={{ marginTop: 12 }}>
          Profile: <strong>{data?.active_profile ?? "default"}</strong>
          {data && data.profiles.length > 1
            ? ` · available: ${data.profiles.join(", ")}`
            : ""}
        </div>
        {data?.binary_path && (
          <div className="sub mono">{data.binary_path}</div>
        )}
        {data?.error && <div className="error-banner">{data.error}</div>}
      </div>
    </div>
  );
}
