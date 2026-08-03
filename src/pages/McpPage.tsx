import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Pencil,
  Plug,
  Plus,
  RefreshCw,
  Search,
  Server,
  Trash2,
} from "lucide-react";
import { Badge } from "../components/Badge";
import { IconButton } from "../components/IconButton";
import { Modal } from "../components/Modal";
import { Spinner } from "../components/Spinner";
import { Toast } from "../components/Toast";
import type {
  GlobalMcpState,
  McpInput,
  McpServerView,
} from "../lib/types";

type Transport = "stdio" | "http" | "sse";

type McpForm = {
  name: string;
  slug: string;
  transport: Transport;
  command: string;
  args: string;
  url: string;
  env: string;
  headers: string;
  cwd: string;
  timeout_ms: string;
};

const EMPTY_FORM: McpForm = {
  name: "",
  slug: "",
  transport: "stdio",
  command: "",
  args: "",
  url: "",
  env: "",
  headers: "",
  cwd: "",
  timeout_ms: "",
};

function mapToLines(values: Record<string, string>): string {
  return Object.entries(values)
    .map(([key, value]) => `${key}=${value}`)
    .join("\n");
}

function linesToMap(value: string, label: string): Record<string, string> {
  const result: Record<string, string> = {};
  for (const [index, raw] of value.split("\n").entries()) {
    const line = raw.trim();
    if (!line) continue;
    const separator = line.indexOf("=");
    if (separator <= 0) {
      throw new Error(`${label} line ${index + 1} must use KEY=VALUE`);
    }
    const key = line.slice(0, separator).trim();
    if (!key) throw new Error(`${label} line ${index + 1} needs a key`);
    result[key] = line.slice(separator + 1).trim();
  }
  return result;
}

function argsToLines(args: string[]): string {
  return args.join("\n");
}

function linesToArgs(value: string): string[] {
  return value
    .split("\n")
    .map((argument) => argument.trim())
    .filter(Boolean);
}

function optionalTimeout(value: string): number | null {
  if (!value.trim()) return null;
  const timeout = Number(value);
  if (!Number.isFinite(timeout) || timeout < 0 || !Number.isInteger(timeout)) {
    throw new Error("Timeout must be a non-negative whole number of milliseconds");
  }
  return timeout;
}

function endpointSummary(server: McpServerView): string {
  if (server.transport === "stdio") {
    return [server.command, ...server.args].filter(Boolean).join(" ");
  }
  return server.url ?? "No URL configured";
}

function searchText(server: McpServerView): string {
  return [
    server.name,
    server.slug,
    server.transport,
    server.command,
    server.url,
    server.cwd,
    server.source,
    server.conflict,
    ...server.args,
  ]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
}

export function McpPage() {
  const [state, setState] = useState<GlobalMcpState | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [centralDirInput, setCentralDirInput] = useState("");
  const [editing, setEditing] = useState<McpServerView | null | undefined>(undefined);
  const [form, setForm] = useState<McpForm>(EMPTY_FORM);

  async function load() {
    setLoading(true);
    setError(null);
    try {
      const next = await invoke<GlobalMcpState>("global_mcp_load", {
        profile: null,
      });
      setState(next);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  useEffect(() => {
    if (state?.central_dir) setCentralDirInput(state.central_dir);
  }, [state?.central_dir]);

  const visibleServers = useMemo(() => {
    const query = search.trim().toLowerCase();
    if (!query) return state?.servers ?? [];
    return (state?.servers ?? []).filter((server) => searchText(server).includes(query));
  }, [search, state?.servers]);

  const mutationPending = busy !== null;

  function openEditor(server: McpServerView | null) {
    setForm(
      server
        ? {
            name: server.name,
            slug: server.slug,
            transport:
              server.transport === "http" || server.transport === "sse"
                ? server.transport
                : "stdio",
            command: server.command ?? "",
            args: argsToLines(server.args),
            url: server.url ?? "",
            env: mapToLines(server.env),
            headers: mapToLines(server.headers),
            cwd: server.cwd ?? "",
            timeout_ms: server.timeout_ms?.toString() ?? "",
          }
        : EMPTY_FORM,
    );
    setEditing(server);
  }

  function closeEditor() {
    if (mutationPending) return;
    setEditing(undefined);
    setForm(EMPTY_FORM);
  }

  async function saveServer() {
    if (editing === undefined || !form.name.trim()) return;
    if (form.transport === "stdio" && !form.command.trim()) {
      setError("A command is required for a stdio server");
      return;
    }
    if (form.transport !== "stdio" && !form.url.trim()) {
      setError(`A URL is required for a ${form.transport} server`);
      return;
    }
    setBusy("save");
    setError(null);
    setOk(null);
    try {
      const input: McpInput = {
        id: editing?.id,
        slug: form.slug.trim() || undefined,
        name: form.name.trim(),
        transport: form.transport,
        command: form.transport === "stdio" ? form.command.trim() : null,
        args: form.transport === "stdio" ? linesToArgs(form.args) : [],
        url: form.transport === "stdio" ? null : form.url.trim(),
        env: linesToMap(form.env, "Environment"),
        headers: linesToMap(form.headers, "Header"),
        cwd: form.cwd.trim() || null,
        timeout_ms: optionalTimeout(form.timeout_ms),
        source: editing?.source ?? "catalog",
        extra_json: editing?.extra_json ?? null,
      };
      const next = await invoke<GlobalMcpState>("global_mcp_save", {
        input,
      });
      setState(next);
      setEditing(undefined);
      setForm(EMPTY_FORM);
      setOk(editing ? `Updated ${form.name}` : `Added ${form.name}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function saveCentralDir(dir: string) {
    setBusy("central-dir");
    setError(null);
    setOk(null);
    try {
      const next = await invoke<GlobalMcpState>("mcp_set_central_dir", {
        dir: dir.trim() || null,
        profile: null,
      });
      setState(next);
      setCentralDirInput(next.central_dir ?? "");
      setOk(
        dir.trim()
          ? "Central MCP directory updated; servers imported into the catalog"
          : "Central MCP directory reset to default",
      );
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function deleteServer(server: McpServerView) {
    if (!confirm(`Remove “${server.name}” from the global MCP catalog?`)) return;
    setBusy(`delete:${server.id}`);
    setError(null);
    setOk(null);
    try {
      const next = await invoke<GlobalMcpState>("global_mcp_delete", {
        id: server.id,
      });
      setState(next);
      setOk(`Removed ${server.name}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="main">
      <header className="main-header">
        <div className="main-title">
          <Plug size={16} strokeWidth={1.75} aria-hidden />
          <div>
            <h1>MCP</h1>
            <p>Shared catalog — manage servers here. Enable per CLI in each tool.</p>
          </div>
        </div>
        <div className="btn-row">
          <button
            className="btn btn-sm"
            type="button"
            onClick={() => void load()}
            disabled={loading || mutationPending}
          >
            {loading ? <Spinner size={13} label="Refreshing MCP catalog" /> : <RefreshCw />}
            {loading ? "Refreshing…" : "Refresh"}
          </button>
        </div>
      </header>

      <div className="content">
        <div className="toast-stack">
          <Toast message={error} onClose={() => setError(null)} />
          <Toast message={ok} kind="success" onClose={() => setOk(null)} />
        </div>

        {state?.import_errors.length ? (
          <div className="error-banner" role="alert" style={{ marginBottom: 12 }}>
            Some sources could not be refreshed: {state.import_errors.join(" · ")}
          </div>
        ) : null}

        <section className="panel" aria-labelledby="mcp-central-heading">
          <div className="panel-header">
            <div>
              <h2 id="mcp-central-heading">Central MCP directory</h2>
              <div className="hint">
                Servers in <span className="mono">mcp-paths.json</span> here are imported
                into this catalog automatically.
              </div>
            </div>
          </div>
          <div className="split">
            <div className="field">
              <label htmlFor="mcp-central-dir">Directory</label>
              <input
                id="mcp-central-dir"
                className="mono"
                value={centralDirInput}
                onChange={(event) => setCentralDirInput(event.target.value)}
                placeholder="~/Documents/Code/MCP"
                disabled={loading || mutationPending}
              />
            </div>
            <div className="btn-row" style={{ alignItems: "flex-end", paddingBottom: 2 }}>
              <button
                className="btn btn-sm"
                type="button"
                onClick={() => void saveCentralDir(centralDirInput)}
                disabled={loading || mutationPending}
              >
                {busy === "central-dir" ? (
                  <Spinner size={12} label="Saving central MCP directory" />
                ) : null}
                {busy === "central-dir" ? "Saving…" : "Save"}
              </button>
              <button
                className="btn btn-sm"
                type="button"
                onClick={() => void saveCentralDir("")}
                disabled={loading || mutationPending}
                title="Reset to the default directory"
              >
                Reset
              </button>
            </div>
          </div>
        </section>

        <section className="panel" aria-labelledby="mcp-catalog-heading">
          <div className="panel-header">
            <div>
              <h2 id="mcp-catalog-heading">Servers</h2>
              <div className="hint">
                {state ? `${state.servers.length} server${state.servers.length === 1 ? "" : "s"}` : "Loading sources…"}
                {" — enable servers per CLI from each tool's MCP tab."}
              </div>
            </div>
            <button
              className="btn btn-primary btn-sm"
              type="button"
              onClick={() => openEditor(null)}
              disabled={mutationPending || loading}
            >
              <Plus /> Add server
            </button>
          </div>
          <div className="field">
            <label className="sr-only" htmlFor="mcp-search">Search MCP servers</label>
            <div style={{ position: "relative" }}>
              <Search
                size={14}
                strokeWidth={2}
                aria-hidden
                style={{ position: "absolute", left: 10, top: 10, color: "var(--text-dim)" }}
              />
              <input
                id="mcp-search"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                placeholder="Search name, command, URL, or source…"
                style={{ paddingLeft: 32 }}
              />
            </div>
          </div>
        </section>

        {loading && !state ? (
          <div className="empty" aria-live="polite">
            <Spinner label="Loading global MCP catalog" />
            <div className="empty-title">Loading MCP catalog…</div>
          </div>
        ) : !state ? (
          <div className="empty">
            <div className="empty-icon"><Server /></div>
            <div className="empty-title">MCP catalog unavailable</div>
            <div className="empty-desc">Fix the error above, then refresh the catalog.</div>
            <button className="btn" type="button" onClick={() => void load()}>
              <RefreshCw /> Retry
            </button>
          </div>
        ) : !visibleServers.length ? (
          <div className="empty">
            <div className="empty-icon">{search.trim() ? <Search /> : <Plug />}</div>
            <div className="empty-title">
              {search.trim() ? "No matching servers" : "No MCP servers yet"}
            </div>
            <div className="empty-desc">
              {search.trim()
                ? "Try another name, command, URL, or source."
                : "Add a server once, then enable it from each tool's MCP tab."}
            </div>
            {!search.trim() ? (
              <button className="btn btn-primary" type="button" onClick={() => openEditor(null)}>
                <Plus /> Add server
              </button>
            ) : null}
          </div>
        ) : (
          <div className="list" style={{ gap: 8 }}>
            {visibleServers.map((server) => (
              <article className="list-row" key={server.id} aria-labelledby={`mcp-server-${server.id}`}>
                <div className="list-main">
                  <strong id={`mcp-server-${server.id}`}>{server.name}</strong>{" "}
                  <Badge>{server.transport}</Badge>{" "}
                  <Badge variant="accent">{server.source || "catalog"}</Badge>{" "}
                  {server.conflict ? (
                    <span title={server.conflict}>
                      <Badge variant="warn">Conflict</Badge>
                    </span>
                  ) : null}{" "}
                  {server.auth_configured ? <Badge variant="ok">auth configured</Badge> : null}
                  <div className="sub mono" title={endpointSummary(server)}>
                    {endpointSummary(server)}
                    {server.cwd ? ` · cwd ${server.cwd}` : ""}
                    {server.timeout_ms != null ? ` · ${server.timeout_ms}ms` : ""}
                  </div>
                  {Object.keys(server.env).length || Object.keys(server.headers).length ? (
                    <div className="sub">
                      {Object.keys(server.env).length
                        ? `env: ${Object.keys(server.env).join(", ")}`
                        : ""}
                      {Object.keys(server.env).length && Object.keys(server.headers).length
                        ? " · "
                        : ""}
                      {Object.keys(server.headers).length
                        ? `headers: ${Object.keys(server.headers).join(", ")}`
                        : ""}
                    </div>
                  ) : null}
                </div>
                <div className="row-actions">
                  <IconButton
                    label={`Edit ${server.name}`}
                    size="sm"
                    icon={<Pencil />}
                    onClick={() => openEditor(server)}
                    disabled={mutationPending}
                  />
                  <IconButton
                    label={`Delete ${server.name}`}
                    size="sm"
                    variant="danger"
                    icon={<Trash2 />}
                    onClick={() => void deleteServer(server)}
                    disabled={mutationPending}
                  />
                </div>
              </article>
            ))}
          </div>
        )}
      </div>

      <Modal
        open={editing !== undefined}
        onClose={closeEditor}
        title={editing ? `Edit ${editing.name}` : "Add MCP server"}
        description="Canonical server details shared by both CLI adapters."
        size="lg"
        closeOnBackdrop={!mutationPending}
        closeOnEscape={!mutationPending}
        footer={
          <>
            <button className="btn btn-ghost" type="button" onClick={closeEditor} disabled={mutationPending}>
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={() => void saveServer()}
              disabled={mutationPending || !form.name.trim()}
            >
              {busy === "save" ? <Spinner size={13} label="Saving MCP server" /> : null}
              {busy === "save" ? "Saving…" : "Save server"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field">
            <label htmlFor="mcp-server-name">Name</label>
            <input
              id="mcp-server-name"
              value={form.name}
              onChange={(event) => setForm({ ...form, name: event.target.value })}
              placeholder="server-name"
            />
          </div>
          <div className="field">
            <label htmlFor="mcp-server-slug">Slug</label>
            <input
              id="mcp-server-slug"
              className="mono"
              value={form.slug}
              onChange={(event) => setForm({ ...form, slug: event.target.value })}
              placeholder="server-slug"
            />
          </div>
          <div className="field">
            <label htmlFor="mcp-server-transport">Transport</label>
            <select
              id="mcp-server-transport"
              value={form.transport}
              onChange={(event) =>
                setForm({ ...form, transport: event.target.value as Transport })
              }
            >
              <option value="stdio">stdio</option>
              <option value="http">HTTP</option>
              <option value="sse">SSE</option>
            </select>
          </div>
          <div className="field">
            <label htmlFor="mcp-server-timeout">Timeout (ms)</label>
            <input
              id="mcp-server-timeout"
              inputMode="numeric"
              value={form.timeout_ms}
              onChange={(event) => setForm({ ...form, timeout_ms: event.target.value })}
              placeholder="30000"
            />
          </div>
          {form.transport === "stdio" ? (
            <>
              <div className="field full">
                <label htmlFor="mcp-server-command">Command</label>
                <input
                  id="mcp-server-command"
                  className="mono"
                  value={form.command}
                  onChange={(event) => setForm({ ...form, command: event.target.value })}
                  placeholder="npx"
                />
              </div>
              <div className="field full">
                <label htmlFor="mcp-server-args">Arguments</label>
                <textarea
                  id="mcp-server-args"
                  value={form.args}
                  onChange={(event) => setForm({ ...form, args: event.target.value })}
                  placeholder={"-y\n@modelcontextprotocol/server-filesystem\n/path/to/share"}
                />
                <span className="field-hint">One argument per line; spaces inside an argument are preserved.</span>
              </div>
            </>
          ) : (
            <div className="field full">
              <label htmlFor="mcp-server-url">URL</label>
              <input
                id="mcp-server-url"
                className="mono"
                type="url"
                value={form.url}
                onChange={(event) => setForm({ ...form, url: event.target.value })}
                placeholder={
                  form.transport === "sse"
                    ? "https://mcp.example.com/sse"
                    : "https://mcp.example.com/mcp"
                }
              />
            </div>
          )}
          <div className="field full">
            <label htmlFor="mcp-server-cwd">Working directory</label>
            <input
              id="mcp-server-cwd"
              className="mono"
              value={form.cwd}
              onChange={(event) => setForm({ ...form, cwd: event.target.value })}
              placeholder="/path/to/project"
            />
          </div>
          <div className="field full">
            <label htmlFor="mcp-server-env">Environment</label>
            <textarea
              id="mcp-server-env"
              value={form.env}
              onChange={(event) => setForm({ ...form, env: event.target.value })}
              placeholder={"API_KEY=value\nREGION=us-east-1"}
              spellCheck={false}
            />
            <span className="field-hint">
              One KEY=VALUE per line. Configured secret values appear as __configured__; leave that marker unchanged to keep them.
            </span>
          </div>
          <div className="field full">
            <label htmlFor="mcp-server-headers">Headers</label>
            <textarea
              id="mcp-server-headers"
              value={form.headers}
              onChange={(event) => setForm({ ...form, headers: event.target.value })}
              placeholder="Authorization=Bearer token"
              spellCheck={false}
            />
            <span className="field-hint">
              One KEY=VALUE per line. Existing sensitive values are masked and never displayed.
            </span>
          </div>
        </div>
      </Modal>
    </div>
  );
}
