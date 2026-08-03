import { useEffect, useState } from "react";
import { Boxes, Info, Plug } from "lucide-react";
import { getVersion } from "@tauri-apps/api/app";
import { api } from "./lib/api";
import type { ToolInfo } from "./lib/types";
import { GrokPanel } from "./adapters/grok/GrokPanel";
import { OmpPanel } from "./adapters/omp/OmpPanel";
import { AboutPage } from "./pages/AboutPage";
import { ModelsPage } from "./pages/ModelsPage";
import { McpPage } from "./pages/McpPage";
import {
  ClaudeBrandIcon,
  CodexBrandIcon,
  GrokBrandIcon,
  toolBrandIcon,
} from "./components/brands/BrandIcons";
import kuncenIcon from "./assets/kuncen-icon.png";
import "./styles/app.css";

type View =
  | { kind: "tool"; id: string }
  | { kind: "catalog"; page: "models" | "mcp" }
  | { kind: "about" };

export default function App() {
  const [tools, setTools] = useState<ToolInfo[]>([]);
  const [view, setView] = useState<View>({ kind: "catalog", page: "models" });
  const [error, setError] = useState<string | null>(null);
  const [version, setVersion] = useState("0.1.0");

  useEffect(() => {
    api
      .listTools()
      .then((t) => {
        setTools(t);
        if (
          view.kind === "tool" &&
          t.length &&
          !t.find((x) => x.id === view.id)
        ) {
          setView({ kind: "tool", id: t[0].id });
        }
      })
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => undefined);
  }, []);

  const current =
    view.kind === "tool"
      ? (tools.find((t) => t.id === view.id) ?? tools[0])
      : undefined;

  return (
    <div className="app">
      <aside className="sidebar">
        <button
          type="button"
          className="brand brand-btn"
          onClick={() => setView({ kind: "about" })}
          title="About kuncén"
        >
          <div className="brand-mark" aria-hidden>
            <img src={kuncenIcon} alt="" width={28} height={28} draggable={false} />
          </div>
          <div className="brand-text">
            <strong>kuncén</strong>
            <span>juru kunci CLI</span>
          </div>
        </button>

        <div className="sidebar-section">
          <div className="sidebar-section-label">Catalog</div>
          <div className="tool-list">
            <button
              type="button"
              className={`tool-item ${
                view.kind === "catalog" && view.page === "models" ? "active" : ""
              }`}
              onClick={() => setView({ kind: "catalog", page: "models" })}
            >
              <span className="tool-icon"><Boxes size={16} strokeWidth={1.75} /></span>
              <span className="tool-meta">
                <strong>Models</strong>
                <span>shared by all CLIs</span>
              </span>
            </button>
            <button
              type="button"
              className={`tool-item ${
                view.kind === "catalog" && view.page === "mcp" ? "active" : ""
              }`}
              onClick={() => setView({ kind: "catalog", page: "mcp" })}
            >
              <span className="tool-icon"><Plug size={16} strokeWidth={1.75} /></span>
              <span className="tool-meta">
                <strong>MCP</strong>
                <span>shared by all CLIs</span>
              </span>
            </button>
          </div>
        </div>

        <div className="sidebar-section">
          <div className="sidebar-section-label">Tools</div>
          <div className="tool-list">
            {tools.map((t) => (
              <button
                key={t.id}
                type="button"
                className={`tool-item ${
                  view.kind === "tool" && view.id === t.id ? "active" : ""
                } ${t.available ? "available" : ""}`}
                onClick={() => setView({ kind: "tool", id: t.id })}
              >
                <span className="tool-icon brand-icon">{toolBrandIcon(t.id)}</span>
                <span className="tool-meta">
                  <strong>{t.name}</strong>
                  <span>{t.available ? "ready" : "not found"}</span>
                </span>
                <span
                  className="tool-dot"
                  title={t.available ? "Available" : "Not found"}
                  aria-hidden
                />
              </button>
            ))}

            <button type="button" className="tool-item disabled" disabled>
              <span className="tool-icon brand-icon">
                <ClaudeBrandIcon />
              </span>
              <span className="tool-meta">
                <strong>Claude</strong>
                <span>soon</span>
              </span>
            </button>
            <button type="button" className="tool-item disabled" disabled>
              <span className="tool-icon brand-icon">
                <CodexBrandIcon />
              </span>
              <span className="tool-meta">
                <strong>Codex</strong>
                <span>soon</span>
              </span>
            </button>
          </div>
        </div>

        <div className="sidebar-footer">
          <button
            type="button"
            className={`sidebar-about ${view.kind === "about" ? "active" : ""}`}
            onClick={() => setView({ kind: "about" })}
          >
            <Info size={13} strokeWidth={1.75} />
            About
          </button>
          <span className="mono sidebar-ver">v{version}</span>
        </div>
      </aside>

      {error && (
        <div className="main">
          <div className="content">
            <div className="error-banner">{error}</div>
          </div>
        </div>
      )}

      {!error && view.kind === "about" && <AboutPage />}

      {!error && view.kind === "catalog" && view.page === "models" && (
        <ModelsPage />
      )}
      {!error && view.kind === "catalog" && view.page === "mcp" && <McpPage />}

      {!error && view.kind === "tool" && current && (
        <>
          {current.id === "grok" && <GrokPanel tool={current} />}
          {current.id === "omp" && <OmpPanel tool={current} />}
          {current.id !== "grok" && current.id !== "omp" && (
            <div className="main">
              <div className="content">
                <div className="empty">
                  <div className="empty-icon brand-icon">
                    {toolBrandIcon(current.id, 28)}
                  </div>
                  <div className="empty-title">Adapter not ready</div>
                  <div className="empty-desc">
                    Adapter for {current.name} is not implemented yet.
                  </div>
                </div>
              </div>
            </div>
          )}
        </>
      )}

      {!error && view.kind === "tool" && !current && (
        <div className="main">
          <div className="content">
            <div className="empty">
              <div className="empty-icon brand-icon">
                <GrokBrandIcon size={28} />
              </div>
              <div className="empty-title">Loading tools…</div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
