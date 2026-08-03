import { useEffect, useState } from "react";
import {
  FileText,
  Folder,
  Pencil,
  Plus,
  RefreshCw,
  Save,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Toast } from "../../components/Toast";
import { Modal } from "../../components/Modal";

export type ContextFile = {
  path: string;
  name: string;
  scope: "user" | "project";
  exists: boolean;
  size_bytes: number;
};

const KINDS = [
  "AGENTS.md",
  "RULES.md",
  "SYSTEM.md",
  "APPEND_SYSTEM.md",
  "TITLE_SYSTEM.md",
] as const;

type Kind = (typeof KINDS)[number];

const KIND_HINT: Record<Kind, string> = {
  "AGENTS.md": "project instructions for the agent",
  "RULES.md": "sticky rules re-attached near the current turn",
  "SYSTEM.md": "replaces the default system prompt block",
  "APPEND_SYSTEM.md": "appended to the default system prompt",
  "TITLE_SYSTEM.md": "title block for the system prompt",
};

function fmtBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function dirOf(path: string): string {
  const i = path.lastIndexOf("/");
  return i > 0 ? path.slice(0, i) : path;
}

export function ContextTab() {
  const [files, setFiles] = useState<ContextFile[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [cwd, setCwd] = useState("");
  const [loading, setLoading] = useState(false);

  // edit modal
  const [editing, setEditing] = useState<ContextFile | null>(null);
  const [content, setContent] = useState("");
  const [saving, setSaving] = useState(false);

  // create modal
  const [creating, setCreating] = useState<"user" | "project" | null>(null);
  const [createKind, setCreateKind] = useState<Kind>("AGENTS.md");

  async function load() {
    setError(null);
    setLoading(true);
    try {
      const f = await invoke<ContextFile[]>("omp_context_state", {
        profile: null,
        cwd: cwd.trim() || null,
      });
      setFiles(f);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function byScope(sc: "user" | "project") {
    return (files ?? []).filter((f) => f.scope === sc);
  }

  async function openEdit(f: ContextFile) {
    setError(null);
    try {
      const text = await invoke<string>("omp_context_read", {
        profile: null,
        path: f.path,
      });
      setEditing(f);
      setContent(text);
    } catch (e) {
      setError(String(e));
    }
  }

  async function saveEdit() {
    if (!editing) return;
    setSaving(true);
    try {
      const updated = await invoke<ContextFile>("omp_context_write", {
        profile: null,
        path: editing.path,
        content,
      });
      setFiles((prev) =>
        (prev ?? []).map((f) =>
          f.path === updated.path ? updated : f,
        ),
      );
      setEditing(null);
      setOk(`Saved ${updated.name}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  async function createFile() {
    if (!creating) return;
    setSaving(true);
    try {
      const created = await invoke<ContextFile>("omp_context_create", {
        profile: null,
        cwd: cwd.trim() || null,
        scope: creating,
        name: createKind,
        template: "",
      });
      setFiles((prev) => {
        const next = (prev ?? []).filter(
          (f) => !(f.scope === creating && f.name === createKind),
        );
        next.push(created);
        return next;
      });
      setCreating(null);
      setOk(`Created ${created.name}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  const userFiles = byScope("user");
  const projectFiles = byScope("project");
  const agentDir = userFiles.length ? dirOf(userFiles[0].path) : null;

  function row(f: ContextFile) {
    return (
      <div className="list-row" key={f.path}>
        <div className="list-main">
          <strong>
            {f.name}{" "}
            {f.exists ? (
              <span className="badge ok">exists</span>
            ) : (
              <span className="badge off">missing</span>
            )}
          </strong>
          <div className="sub muted" title={KIND_HINT[f.name as Kind] ?? undefined}>
            {f.exists ? `${fmtBytes(f.size_bytes)} · ` : ""}
            {KIND_HINT[f.name as Kind]}
          </div>
        </div>
        <div className="row-actions">
          {f.exists ? (
            <button
              className="btn btn-sm"
              type="button"
              onClick={() => openEdit(f)}
            >
              <Pencil size={13} strokeWidth={1.75} />
              Edit
            </button>
          ) : (
            <button
              className="btn btn-sm"
              type="button"
              onClick={() => {
                setCreateKind(f.name as Kind);
                setCreating(f.scope);
              }}
              title={`Create ${f.name}`}
            >
              <Plus size={13} strokeWidth={1.75} />
              Create
            </button>
          )}
        </div>
      </div>
    );
  }

  return (
    <div>
      <div className="toast-stack">
        <Toast message={error} onClose={() => setError(null)} />
        <Toast message={ok} kind="success" onClose={() => setOk(null)} />
      </div>

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <FileText
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              Context files
            </h2>
          </div>
          <div className="btn-row">
            <button
              className="btn"
              type="button"
              onClick={load}
              disabled={loading}
              title="Reload context files"
            >
              <RefreshCw size={14} strokeWidth={1.75} />
              Refresh
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={() => {
                setCreateKind("AGENTS.md");
                setCreating("user");
              }}
            >
              <Plus size={14} strokeWidth={2} />
              Create
            </button>
          </div>
        </div>

        <div className="sub muted" style={{ marginBottom: 12 }}>
          Scope precedence: project files (when <span className="mono">.omp</span>{" "}
          is present in the project) take precedence over the user files.{" "}
          <span className="mono">SYSTEM.md</span> replaces the default system
          prompt; <span className="mono">APPEND_SYSTEM.md</span> appends to it.
        </div>

        <div className="form-grid" style={{ marginBottom: 12 }}>
          <div className="field">
            <label>Project path (cwd)</label>
            <input
              value={cwd}
              onChange={(e) => setCwd(e.target.value)}
              placeholder="/path/to/project"
              className="mono"
              onKeyDown={(e) => {
                if (e.key === "Enter") load();
              }}
            />
          </div>
        </div>

        {!files ? (
          <div className="empty">Loading…</div>
        ) : (
          <>
            <div style={{ marginBottom: 18 }}>
              <div style={{ marginBottom: 8 }}>
                <strong style={{ fontSize: 13 }} title={agentDir ?? undefined}>
                  User{" "}
                  {agentDir && <span className="sub mono muted">· {agentDir}</span>}
                </strong>
              </div>
              <div className="list">{userFiles.map(row)}</div>
            </div>

            <div>
              <div style={{ marginBottom: 8 }}>
                <strong style={{ fontSize: 13 }}>
                  <Folder
                    size={13}
                    strokeWidth={1.75}
                    style={{
                      display: "inline",
                      verticalAlign: "-2px",
                      marginRight: 5,
                    }}
                  />
                  Project
                </strong>
                {cwd.trim() ? (
                  projectFiles.length ? (
                    <span className="sub mono muted">
                      {" "}
                      · {dirOf(projectFiles[0].path)}
                    </span>
                  ) : (
                    <span className="sub muted">
                      {" "}
                      — no valid <span className="mono">.omp</span> at this path
                      (needs a non-empty .omp dir)
                    </span>
                  )
                ) : (
                  <span className="sub muted">
                    {" "}
                    — enter a project path above to edit project-scope files
                  </span>
                )}
              </div>
              {cwd.trim() && projectFiles.length > 0 && (
                <div className="list">{projectFiles.map(row)}</div>
              )}
            </div>
          </>
        )}
      </div>

      <Modal
        open={!!editing}
        onClose={() => {
          if (!saving) setEditing(null);
        }}
        title={`Edit ${editing?.name ?? ""}`}
        description={
          editing?.name === "SYSTEM.md"
            ? "This file replaces the default system prompt (block 0)."
            : editing
              ? KIND_HINT[editing.name as Kind] ?? undefined
              : undefined
        }
        size="lg"
        closeOnBackdrop={!saving}
        closeOnEscape={!saving}
        footer={
          <>
            <button
              className="btn"
              type="button"
              onClick={() => setEditing(null)}
              disabled={saving}
            >
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={saveEdit}
              disabled={saving}
            >
              <Save size={14} strokeWidth={1.75} />
              {saving ? "Saving…" : "Save"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field full">
            <label>Content</label>
            <textarea
              value={content}
              onChange={(e) => setContent(e.target.value)}
              style={{ minHeight: 320, fontFamily: "var(--mono)", fontSize: 12 }}
              spellCheck={false}
            />
          </div>
        </div>
      </Modal>

      <Modal
        open={!!creating}
        onClose={() => {
          if (!saving) setCreating(null);
        }}
        title="Create context file"
        description="Creates the file with a starter template in the chosen scope."
        size="sm"
        closeOnBackdrop={!saving}
        closeOnEscape={!saving}
        footer={
          <>
            <button
              className="btn"
              type="button"
              onClick={() => setCreating(null)}
              disabled={saving}
            >
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={createFile}
              disabled={saving || creating === "project" && !cwd.trim()}
            >
              <Plus size={14} strokeWidth={1.75} />
              {saving ? "Creating…" : "Create"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field full">
            <label>Kind</label>
            <select
              value={createKind}
              onChange={(e) => setCreateKind(e.target.value as Kind)}
            >
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {k}
                </option>
              ))}
            </select>
            <div className="field-hint">{KIND_HINT[createKind]}</div>
          </div>
          <div className="field full">
            <label>Scope</label>
            <select
              value={creating ?? "user"}
              onChange={(e) =>
                setCreating(e.target.value as "user" | "project")
              }
            >
              <option value="user">User (~/.omp/agent)</option>
              <option value="project">Project (.omp)</option>
            </select>
            {creating === "project" && !cwd.trim() && (
              <div className="field-hint">
                Enter a project path at the top first.
              </div>
            )}
          </div>
        </div>
      </Modal>
    </div>
  );
}
