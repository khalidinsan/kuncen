import { useEffect, useState } from "react";
import {
  Boxes,
  FileText,
  Folder,
  LayoutDashboard,
  Plug,
  RefreshCw,
  Search,
  Shield,
  Sparkles,
} from "lucide-react";
import { api } from "../../lib/api";
import type { GrokOverview } from "../../lib/types";
import { Toast } from "../../components/Toast";

export function OverviewTab() {
  const [data, setData] = useState<GrokOverview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [inspecting, setInspecting] = useState(false);

  async function load(runInspect = false) {
    setError(null);
    if (runInspect) setInspecting(true);
    else setLoading(true);
    try {
      const ov = await api.grokOverview(runInspect);
      setData(ov);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
      setInspecting(false);
    }
  }

  useEffect(() => {
    load(false);
  }, []);

  if (loading && !data) {
    return <div className="empty">Loading Grok overview…</div>;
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
              onClick={() => load(false)}
              title={
                data
                  ? `${data.grok_version ?? "Grok"}\n${data.config_path}`
                  : "Refresh"
              }
            >
              <RefreshCw size={14} strokeWidth={1.75} />
              Refresh
            </button>
            <button
              className="btn btn-primary"
              type="button"
              disabled={inspecting}
              onClick={() => load(true)}
              title="Run grok inspect"
            >
              <Search size={14} strokeWidth={1.75} />
              {inspecting ? "Running…" : "Inspect"}
            </button>
          </div>
        </div>

        <div className="stats">
          <div className="stat">
            <div className="label">
              <Sparkles size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Model
            </div>
            <div className="value small">{data?.default_model ?? "—"}</div>
          </div>
          <div className="stat">
            <div className="label">
              <Boxes size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Models
            </div>
            <div className="value">{data?.model_count ?? 0}</div>
          </div>
          <div className="stat">
            <div className="label">
              <Plug size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              MCP
            </div>
            <div className="value">
              {data?.mcp_enabled_count ?? 0}
              <span className="muted"> / {data?.mcp_count ?? 0}</span>
            </div>
          </div>
          <div className="stat">
            <div className="label">
              <Shield size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Permissions
            </div>
            <div
              className="value small"
              title={data?.ui_permission_mode ?? undefined}
            >
              {data?.ui_yolo
                ? "yolo"
                : data?.ui_permission_mode?.replace(/-/g, " ") ?? "default"}
            </div>
          </div>
          <div className="stat">
            <div className="label">
              <FileText size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Rules
            </div>
            <div className="value">{data?.global_rules_count ?? 0}</div>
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
      </div>

      {(data?.inspect_text || data?.inspect_error) && (
        <div className="panel">
          <div className="panel-header">
            <h2>
              <Search
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              grok inspect
            </h2>
          </div>
          {data.inspect_error && (
            <div className="error-banner">{data.inspect_error}</div>
          )}
          {data.inspect_text && <pre className="pre">{data.inspect_text}</pre>}
        </div>
      )}
    </div>
  );
}
