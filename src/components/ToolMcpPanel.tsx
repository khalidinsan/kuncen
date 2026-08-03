import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw, Search } from "lucide-react";
import { Badge, type BadgeVariant } from "./Badge";
import { Spinner } from "./Spinner";
import { Toast } from "./Toast";
import type {
  CatalogToolId,
  GlobalMcpState,
  McpBindingView,
  McpServerView,
} from "../lib/types";
import type { OmpOverview } from "../adapters/omp/OverviewTab";

function statusPresentation(status: string | null | undefined): {
  label: string;
  variant: BadgeVariant;
} {
  switch (status?.toLowerCase()) {
    case "synced":
      return { label: "Synced", variant: "ok" };
    case "drift":
      return { label: "Drift", variant: "warn" };
    case "error":
    case "unavailable":
      return {
        label: status === "error" ? "Error" : "Unavailable",
        variant: "danger",
      };
    default:
      return {
        label: status ? status.replace(/_/g, " ") : "Unavailable",
        variant: status ? "warn" : "off",
      };
  }
}

function bindingFor(
  server: McpServerView,
  tool: CatalogToolId,
): McpBindingView | null {
  return server.bindings.find((binding) => binding.tool === tool) ?? null;
}

function endpointSummary(server: McpServerView): string {
  if (server.transport === "stdio") {
    return [server.command, ...server.args].filter(Boolean).join(" ");
  }
  return server.url ?? "No URL configured";
}

type Props = {
  tool: CatalogToolId;
};

export function ToolMcpPanel({ tool }: Props) {
  const toolLabel = tool === "grok" ? "Grok" : "OMP";
  const [state, setState] = useState<GlobalMcpState | null>(null);
  const [overview, setOverview] = useState<OmpOverview | null>(null);
  const [profile, setProfile] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [search, setSearch] = useState("");

  async function load(selectedProfile: string | null) {
    setLoading(true);
    setError(null);
    try {
      const next = await invoke<GlobalMcpState>("global_mcp_load", {
        profile: selectedProfile,
      });
      setState(next);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    let cancelled = false;
    async function start() {
      let initialProfile: string | null = null;
      if (tool === "omp") {
        try {
          const nextOverview = await invoke<OmpOverview>("omp_overview", {
            profile: null,
          });
          if (cancelled) return;
          setOverview(nextOverview);
          initialProfile =
            nextOverview.active_profile || nextOverview.profiles[0] || null;
          setProfile(initialProfile);
        } catch (reason) {
          if (!cancelled) {
            setError(`OMP profiles could not be loaded: ${String(reason)}`);
          }
        }
      }
      if (!cancelled) await load(initialProfile);
    }
    void start();
    return () => {
      cancelled = true;
    };
  }, [tool]);

  const visible = useMemo(() => {
    const query = search.trim().toLowerCase();
    const all = state?.servers ?? [];
    if (!query) return all;
    return all.filter((server) =>
      [
        server.name,
        server.slug,
        server.transport,
        server.command,
        server.url,
        server.cwd,
        server.source,
        ...server.args,
      ]
        .filter(Boolean)
        .join(" ")
        .toLowerCase()
        .includes(query),
    );
  }, [search, state?.servers]);

  const mutationPending = busy !== null;
  const enabledCount = (state?.servers ?? []).filter(
    (server) => bindingFor(server, tool)?.enabled,
  ).length;

  async function toggle(server: McpServerView, enabled: boolean) {
    setBusy(`toggle:${server.id}`);
    setError(null);
    setOk(null);
    try {
      const next = await invoke<GlobalMcpState>("global_mcp_set_tool_enabled", {
        id: server.id,
        tool,
        enabled,
        profile,
      });
      setState(next);
      setOk(`${enabled ? "Enabled" : "Disabled"} ${server.name} for ${toolLabel}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function sync() {
    setBusy("sync");
    setError(null);
    setOk(null);
    try {
      const next = await invoke<GlobalMcpState>("global_mcp_sync_tool", {
        tool,
        profile,
      });
      setState(next);
      setOk(`${toolLabel} MCP adapter synchronized`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function changeProfile(nextProfile: string) {
    setProfile(nextProfile);
    await load(nextProfile);
  }

  return (
    <div className="content">
      <div className="toast-stack">
        <Toast message={error} onClose={() => setError(null)} />
        <Toast message={ok} kind="success" onClose={() => setOk(null)} />
      </div>

      <section className="panel" aria-labelledby="tool-mcp-heading">
        <div className="panel-header">
          <div>
            <h2 id="tool-mcp-heading">MCP servers for {toolLabel}</h2>
            <div className="hint">
              Enable catalog servers for {toolLabel} here, then sync its adapter.
            </div>
          </div>
          <button
            className="btn btn-sm"
            type="button"
            onClick={() => void sync()}
            disabled={mutationPending || loading || !state}
          >
            {busy === "sync" ? (
              <Spinner size={12} label={`Syncing ${toolLabel} MCP`} />
            ) : (
              <RefreshCw />
            )}
            {busy === "sync" ? "Syncing…" : `Sync ${toolLabel}`}
          </button>
        </div>
        {tool === "omp" ? (
          <div className="field inline">
            <label htmlFor="tool-mcp-omp-profile">OMP profile</label>
            <select
              id="tool-mcp-omp-profile"
              className="select"
              value={profile ?? ""}
              onChange={(event) => void changeProfile(event.target.value)}
              disabled={loading || mutationPending}
              aria-label="OMP profile for MCP bindings"
            >
              {!overview?.profiles.length && <option value="">Default profile</option>}
              {overview?.profiles.map((item) => (
                <option key={item} value={item}>
                  {item}
                </option>
              ))}
            </select>
          </div>
        ) : null}
        <div className="provider-card-meta">
          {enabledCount} of {state?.servers.length ?? 0} catalog servers enabled for{" "}
          {toolLabel}
        </div>
      </section>

      <div className="field">
        <label className="sr-only" htmlFor={`tool-mcp-search-${tool}`}>
          Search MCP servers
        </label>
        <div style={{ position: "relative" }}>
          <Search
            size={14}
            strokeWidth={2}
            aria-hidden
            style={{ position: "absolute", left: 10, top: 10, color: "var(--text-dim)" }}
          />
          <input
            id={`tool-mcp-search-${tool}`}
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Search name, command, or URL…"
            style={{ paddingLeft: 32 }}
          />
        </div>
      </div>

      {loading && !state ? (
        <div className="empty" aria-live="polite">
          <Spinner label={`Loading MCP servers for ${toolLabel}`} />
          <div className="empty-title">Loading MCP servers…</div>
        </div>
      ) : !state ? (
        <div className="empty">
          <div className="empty-title">MCP catalog unavailable</div>
          <div className="empty-desc">Fix the error above, then refresh.</div>
          <button className="btn" type="button" onClick={() => void load(profile)}>
            <RefreshCw /> Retry
          </button>
        </div>
      ) : !visible.length ? (
        <div className="empty">
          <div className="empty-title">
            {search.trim() ? "No matching servers" : "No MCP servers in the catalog"}
          </div>
          <div className="empty-desc">
            {search.trim()
              ? "Try another name, command, or URL."
              : "Add servers from the Catalog page first."}
          </div>
        </div>
      ) : (
        <div className="list" style={{ gap: 8 }}>
          {visible.map((server) => {
            const binding = bindingFor(server, tool);
            const enabled = binding?.enabled ?? false;
            const presentation = statusPresentation(binding?.sync_status);
            const pendingKey = `toggle:${server.id}`;
            return (
              <article className="list-row" key={server.id}>
                <div className="list-main">
                  <strong>{server.name}</strong>{" "}
                  <Badge>{server.transport}</Badge>{" "}
                  <Badge variant="accent">{server.source || "catalog"}</Badge>{" "}
                  {server.conflict ? (
                    <span title={server.conflict}>
                      <Badge variant="warn">Conflict</Badge>
                    </span>
                  ) : null}{" "}
                  {server.auth_configured ? (
                    <Badge variant="ok">auth configured</Badge>
                  ) : null}
                  <div className="sub mono" title={endpointSummary(server)}>
                    {endpointSummary(server)}
                    {server.cwd ? ` · cwd ${server.cwd}` : ""}
                    {server.timeout_ms != null ? ` · ${server.timeout_ms}ms` : ""}
                  </div>
                </div>
                <div className="row-actions">
                  <span title={binding?.last_sync_error ?? undefined}>
                    <Badge variant={presentation.variant}>{presentation.label}</Badge>
                  </span>
                  <button
                    className={`toggle ${enabled ? "on" : ""} ${busy === pendingKey ? "is-busy" : ""}`}
                    type="button"
                    role="switch"
                    aria-checked={enabled}
                    aria-label={`${enabled ? "Disable" : "Enable"} ${server.name} for ${toolLabel}`}
                    title={`${enabled ? "Disable" : "Enable"} for ${toolLabel}`}
                    onClick={() => void toggle(server, !enabled)}
                    disabled={mutationPending || loading}
                  />
                </div>
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
}
