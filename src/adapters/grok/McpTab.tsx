import { useEffect, useState } from "react";
import {
  Download,
  Pencil,
  Plus,
  Power,
  RefreshCw,
  Server,
  Trash2,
} from "lucide-react";
import { api } from "../../lib/api";
import type { McpServer, McpState } from "../../lib/types";
import { Toast } from "../../components/Toast";
import { Modal } from "../../components/Modal";
import { IconButton } from "../../components/IconButton";

const emptyForm = {
  name: "",
  transport: "stdio",
  command: "",
  args: "",
  url: "",
  enabled: true,
  startup_timeout_sec: "",
};

function statusBadge(s: McpServer) {
  if (s.status === "disabled" || s.in_disabled_list || !s.enabled) {
    return <span className="badge off">disabled</span>;
  }
  if (s.status === "compat") {
    return <span className="badge warn">compat</span>;
  }
  return <span className="badge ok">on</span>;
}

export function McpTab() {
  const [state, setState] = useState<McpState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [form, setForm] = useState(emptyForm);
  const [modalOpen, setModalOpen] = useState(false);
  const [isEdit, setIsEdit] = useState(false);
  const [saving, setSaving] = useState(false);

  async function load() {
    try {
      setState(await api.grokLoadMcp());
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    load();
  }, []);

  function openNew() {
    setForm(emptyForm);
    setIsEdit(false);
    setModalOpen(true);
  }

  function openEdit(s: McpServer) {
    if (!s.editable) {
      setError(
        `“${s.name}” is read-only here. Import it first to edit.`,
      );
      return;
    }
    setForm({
      name: s.name,
      transport: s.transport === "http" ? "http" : "stdio",
      command: s.command ?? "",
      args: s.args.join(" "),
      url: s.url ?? "",
      enabled: s.enabled,
      startup_timeout_sec: s.startup_timeout_sec?.toString() ?? "",
    });
    setIsEdit(true);
    setModalOpen(true);
  }

  function closeModal() {
    if (saving) return;
    setModalOpen(false);
  }

  async function save() {
    setError(null);
    setOk(null);
    setSaving(true);
    try {
      const s = await api.grokUpsertMcp({
        name: form.name.trim(),
        transport: form.transport,
        command: form.command || null,
        args: form.args ? form.args.split(/\s+/).filter(Boolean) : [],
        url: form.url || null,
        enabled: form.enabled,
        startup_timeout_sec: form.startup_timeout_sec
          ? Number(form.startup_timeout_sec)
          : null,
      });
      setState(s);
      setModalOpen(false);
      setOk(`Saved MCP server ${form.name}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  async function toggle(name: string, enabled: boolean) {
    try {
      setState(await api.grokSetMcpEnabled(name, enabled));
      setOk(enabled ? `Enabled ${name}` : `Disabled ${name}`);
    } catch (e) {
      setError(String(e));
    }
  }

  async function remove(name: string) {
    if (!confirm(`Remove “${name}”?`)) return;
    try {
      setState(await api.grokDeleteMcp(name));
      setOk(`Removed ${name}`);
    } catch (e) {
      setError(String(e));
    }
  }

  async function importToConfig(name: string) {
    try {
      setState(await api.grokImportMcp(name));
      setOk(`Imported ${name}`);
    } catch (e) {
      setError(String(e));
    }
  }

  const bySource = (source: string) =>
    state?.servers.filter((s) => s.source === source) ?? [];

  const sections: { key: string; title: string; titleTip: string }[] = [
    {
      key: "config",
      title: "Grok",
      titleTip: state?.config_path ?? "Grok config",
    },
    {
      key: "claude",
      title: "Claude",
      titleTip: "~/.claude.json",
    },
    {
      key: "cursor",
      title: "Cursor",
      titleTip: "~/.cursor/mcp.json",
    },
  ];

  return (
    <div>
      <div className="toast-stack">
        <Toast message={error} onClose={() => setError(null)} />
        <Toast message={ok} kind="success" onClose={() => setOk(null)} />
      </div>

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2
              title={
                state?.disabled?.length
                  ? `Disabled: ${state.disabled.join(", ")}`
                  : undefined
              }
            >
              <Server
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              MCP
            </h2>
          </div>
          <div className="btn-row">
            <button
              className="btn"
              type="button"
              onClick={load}
              title="Reload servers"
            >
              <RefreshCw size={14} strokeWidth={1.75} />
              Refresh
            </button>
            <button className="btn btn-primary" type="button" onClick={openNew}>
              <Plus size={14} strokeWidth={2} />
              Add
            </button>
          </div>
        </div>

        {!state ? (
          <div className="empty">Loading…</div>
        ) : !state.servers.length ? (
          <div className="empty">No servers yet.</div>
        ) : (
          sections.map((sec) => {
            const list = bySource(sec.key);
            if (!list.length) return null;
            return (
              <div key={sec.key} style={{ marginBottom: 18 }}>
                <div style={{ marginBottom: 8 }}>
                  <strong style={{ fontSize: 13 }} title={sec.titleTip}>
                    {sec.title}
                  </strong>
                </div>
                <div className="list">
                  {list.map((s) => (
                    <div className="list-row" key={`${s.source}:${s.name}`}>
                      <div className="list-main">
                        <strong>
                          {s.name} {statusBadge(s)}{" "}
                          <span className="badge" title={s.source_path ?? s.source}>
                            {s.transport}
                          </span>
                        </strong>
                        <div className="sub mono">
                          {s.transport === "http"
                            ? s.url
                            : `${s.command ?? ""} ${s.args.join(" ")}`.trim()}
                        </div>
                        {s.status_detail && (
                          <div className="sub">{s.status_detail}</div>
                        )}
                      </div>
                      <div className="row-actions">
                        <button
                          className={`toggle ${s.enabled ? "on" : ""}`}
                          type="button"
                          title={s.enabled ? "Disable" : "Enable"}
                          aria-label={s.enabled ? "Disable" : "Enable"}
                          onClick={() => toggle(s.name, !s.enabled)}
                        />
                        {s.editable ? (
                          <>
                            <IconButton
                              label="Edit"
                              size="sm"
                              icon={<Pencil size={14} strokeWidth={1.75} />}
                              onClick={() => openEdit(s)}
                            />
                            <IconButton
                              label="Delete"
                              size="sm"
                              variant="danger"
                              icon={<Trash2 size={14} strokeWidth={1.75} />}
                              onClick={() => remove(s.name)}
                            />
                          </>
                        ) : (
                          <button
                            className="btn btn-sm"
                            type="button"
                            onClick={() => importToConfig(s.name)}
                            title="Import into Grok"
                          >
                            <Download size={13} strokeWidth={1.75} />
                            Import
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            );
          })
        )}
      </div>

      <Modal
        open={modalOpen}
        onClose={closeModal}
        title={isEdit ? `Edit ${form.name}` : "New MCP server"}
        description={isEdit ? undefined : "stdio process or remote HTTP/SSE"}
        size="md"
        closeOnBackdrop={!saving}
        closeOnEscape={!saving}
        footer={
          <>
            <button
              className="btn"
              type="button"
              onClick={closeModal}
              disabled={saving}
            >
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={save}
              disabled={saving || !form.name.trim()}
            >
              <Power size={14} strokeWidth={1.75} />
              {saving ? "Saving…" : "Save server"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field">
            <label>Name</label>
            <input
              value={form.name}
              onChange={(e) => setForm({ ...form, name: e.target.value })}
              placeholder="my-server"
              disabled={isEdit}
            />
          </div>
          <div className="field">
            <label>Transport</label>
            <select
              value={form.transport}
              onChange={(e) =>
                setForm({ ...form, transport: e.target.value })
              }
            >
              <option value="stdio">stdio (local process)</option>
              <option value="http">http / SSE</option>
            </select>
          </div>
          {form.transport === "http" ? (
            <div className="field full">
              <label>URL</label>
              <input
                value={form.url}
                onChange={(e) => setForm({ ...form, url: e.target.value })}
                placeholder="https://mcp.example.com/mcp"
              />
            </div>
          ) : (
            <>
              <div className="field">
                <label>Command</label>
                <input
                  value={form.command}
                  onChange={(e) =>
                    setForm({ ...form, command: e.target.value })
                  }
                  placeholder="npx"
                />
              </div>
              <div className="field">
                <label>Args (space-separated)</label>
                <input
                  value={form.args}
                  onChange={(e) => setForm({ ...form, args: e.target.value })}
                  placeholder="-y @modelcontextprotocol/server-filesystem /path"
                />
              </div>
            </>
          )}
          <div className="field">
            <label>Startup timeout (sec)</label>
            <input
              value={form.startup_timeout_sec}
              onChange={(e) =>
                setForm({ ...form, startup_timeout_sec: e.target.value })
              }
              placeholder="30"
            />
          </div>
          <div className="field inline" style={{ paddingTop: 22 }}>
            <button
              className={`toggle ${form.enabled ? "on" : ""}`}
              type="button"
              onClick={() => setForm({ ...form, enabled: !form.enabled })}
            />
            <label>Enabled</label>
          </div>
        </div>
      </Modal>
    </div>
  );
}
