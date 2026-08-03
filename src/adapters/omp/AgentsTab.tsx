import { useEffect, useState } from "react";
import {
  FilePlus2,
  Pencil,
  RefreshCw,
  Save,
  Sparkles,
  Trash2,
  Users,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Toast } from "../../components/Toast";
import { Modal } from "../../components/Modal";
import { IconButton } from "../../components/IconButton";
import { Badge } from "../../components/Badge";
import type { OmpOverview } from "./OverviewTab";

export type NamedId = { name: string; description: string };
export type AgentFile = {
  path: string;
  name: string;
  scope: "user" | "project";
  exists: boolean;
  size_bytes: number;
  frontmatter: Record<string, string> | null;
  body: string | null;
};
export type AgentState = {
  bundled: NamedId[];
  user_files: AgentFile[];
  project_files: AgentFile[];
};

// Wrapper invoke untuk command OMP agents (di-file, bukan lib/api).
const api = {
  overview: () => invoke<OmpOverview>("omp_overview", { profile: null }),
  state: (profile: string | null, cwd: string | null) =>
    invoke<AgentState>("omp_agents_state", { profile, cwd }),
  read: (profile: string | null, path: string) =>
    invoke<AgentFile>("omp_agent_read", { profile, path }),
  write: (profile: string | null, path: string, content: string) =>
    invoke<AgentFile>("omp_agent_write", { profile, path, content }),
  create: (
    profile: string | null,
    scope: string,
    name: string,
    description: string,
    model: string,
    cwd: string | null,
  ) =>
    invoke<AgentFile>("omp_agent_create", {
      profile,
      scope,
      name,
      description,
      model,
      cwd,
    }),
  remove: (profile: string | null, path: string) =>
    invoke<void>("omp_agent_delete", { profile, path }),
};

/** Rebuild the full file text (frontmatter + body) for the editor. */
function fullContent(f: AgentFile): string {
  const fm = f.frontmatter;
  if (!fm) return f.body ?? "";
  const preferred = ["name", "description", "model"];
  const keys = [
    ...preferred.filter((k) => k in fm),
    ...Object.keys(fm)
      .filter((k) => !preferred.includes(k))
      .sort(),
  ];
  const lines = keys.map((k) => `${k}: ${fm[k]}`).join("\n");
  const body = f.body ?? "";
  return body.trim() === ""
    ? `---\n${lines}\n---\n`
    : `---\n${lines}\n---\n\n${body}`;
}

function scopeBadge(scope: string) {
  return scope === "project" ? (
    <Badge variant="warn">project</Badge>
  ) : (
    <Badge variant="accent">user</Badge>
  );
}

export function AgentsTab() {
  const [state, setState] = useState<AgentState | null>(null);
  const [profiles, setProfiles] = useState<string[]>([]);
  const [profile, setProfile] = useState<string>("default");
  const [cwd, setCwd] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);

  // Editor
  const [editFile, setEditFile] = useState<AgentFile | null>(null);
  const [editContent, setEditContent] = useState("");
  const [saving, setSaving] = useState(false);

  // Create
  const [newOpen, setNewOpen] = useState(false);
  const [newScope, setNewScope] = useState<"user" | "project">("user");
  const [newName, setNewName] = useState("");
  const [newDesc, setNewDesc] = useState("");
  const [newModel, setNewModel] = useState("");
  const [creating, setCreating] = useState(false);

  // Delete confirm
  const [pendingDelete, setPendingDelete] = useState<AgentFile | null>(null);
  const [deleting, setDeleting] = useState(false);

  async function loadState(effProfile?: string) {
    setError(null);
    try {
      const s = await api.state((effProfile ?? profile) || null, cwd || null);
      setState(s);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  async function init() {
    setLoading(true);
    setError(null);
    try {
      const ov = await api.overview();
      setProfiles(ov.profiles);
      const active = ov.active_profile || "default";
      setProfile(active);
      const s = await api.state(active || null, null);
      setState(s);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    init();
  }, []);

  function onProfileChange(p: string) {
    setProfile(p);
    setLoading(true);
    api
      .state(p || null, cwd || null)
      .then(setState)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }

  async function openEdit(f: AgentFile) {
    setError(null);
    try {
      const full = await api.read(profile || null, f.path);
      setEditFile(full);
      setEditContent(fullContent(full));
    } catch (e) {
      setError(String(e));
    }
  }

  function closeEditor() {
    if (saving) return;
    setEditFile(null);
  }

  async function save() {
    if (!editFile) return;
    setError(null);
    setSaving(true);
    try {
      const f = await api.write(profile || null, editFile.path, editContent);
      setOk(`Saved ${f.name}`);
      setEditFile(null);
      await loadState();
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  function openNew() {
    setNewScope(cwd.trim() ? "project" : "user");
    setNewName("");
    setNewDesc("");
    setNewModel("");
    setNewOpen(true);
  }

  function closeNew() {
    if (creating) return;
    setNewOpen(false);
  }

  async function create() {
    setError(null);
    setCreating(true);
    try {
      const f = await api.create(
        profile || null,
        newScope,
        newName.trim(),
        newDesc,
        newModel,
        cwd || null,
      );
      setOk(`Created ${f.name}`);
      setNewOpen(false);
      await loadState();
    } catch (e) {
      setError(String(e));
    } finally {
      setCreating(false);
    }
  }

  async function confirmDelete() {
    if (!pendingDelete) return;
    setError(null);
    setDeleting(true);
    try {
      await api.remove(profile || null, pendingDelete.path);
      setOk(`Deleted ${pendingDelete.name}`);
      setPendingDelete(null);
      await loadState();
    } catch (e) {
      setError(String(e));
    } finally {
      setDeleting(false);
    }
  }

  return (
    <div>
      <Toast message={error} onClose={() => setError(null)} />
      <Toast message={ok} kind="success" onClose={() => setOk(null)} />

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>Scope</h2>
            <span className="hint">
              Agent files live in the profile agent dir or a project .omp
            </span>
          </div>
        </div>
        <div className="btn-row">
          <select
            className="select"
            value={profile}
            onChange={(e) => onProfileChange(e.target.value)}
            title="OMP profile"
          >
            {profiles.map((p) => (
              <option key={p} value={p}>
                {p}
              </option>
            ))}
          </select>
          <input
            style={{ flex: 1, minWidth: 200 }}
            value={cwd}
            onChange={(e) => setCwd(e.target.value)}
            placeholder="Project path (.omp)"
            title="Scans <project>/.omp/agents when the .omp directory exists"
          />
          <button
            className="btn btn-primary"
            type="button"
            onClick={() => loadState()}
            disabled={loading}
          >
            <RefreshCw size={14} strokeWidth={1.75} />
            {loading ? "Loading…" : "Refresh"}
          </button>
        </div>
      </div>

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <Sparkles
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              Bundled agents
            </h2>
          </div>
        </div>
        {!state ? (
          <div className="empty">Loading…</div>
        ) : (
          <div className="list">
            {state.bundled.map((b) => (
              <div key={b.name} className="list-row">
                <div className="list-main">
                  <strong>{b.name}</strong>
                  <div className="sub">{b.description}</div>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <Users
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              Custom agents
            </h2>
            <span className="hint">
              {state
                ? `${state.user_files.length + state.project_files.length} file(s)`
                : ""}
            </span>
          </div>
          <button className="btn btn-primary" type="button" onClick={openNew}>
            <FilePlus2 size={14} strokeWidth={1.75} />
            New agent
          </button>
        </div>

        {!state ? (
          <div className="empty">Loading…</div>
        ) : state.user_files.length + state.project_files.length === 0 ? (
          <div className="empty">No custom agents yet.</div>
        ) : (
          <>
            {state.user_files.length > 0 && (
              <>
                <h2 style={{ fontSize: 14, margin: "0 0 8px" }}>User</h2>
                <div className="list">
                  {state.user_files.map((f) => (
                    <div key={f.path} className="list-row">
                      <div className="list-main">
                        <strong>{f.name}</strong>
                        <div className="sub path">{f.path}</div>
                      </div>
                      <div className="row-actions">
                        {scopeBadge(f.scope)}
                        <IconButton
                          label={`Edit ${f.name}`}
                          size="sm"
                          icon={<Pencil size={14} strokeWidth={1.75} />}
                          onClick={() => openEdit(f)}
                        />
                        <IconButton
                          label={`Delete ${f.name}`}
                          size="sm"
                          variant="danger"
                          icon={<Trash2 size={14} strokeWidth={1.75} />}
                          onClick={() => setPendingDelete(f)}
                        />
                      </div>
                    </div>
                  ))}
                </div>
              </>
            )}
            {state.project_files.length > 0 && (
              <>
                <h2 style={{ fontSize: 14, margin: "12px 0 8px" }}>Project</h2>
                <div className="list">
                  {state.project_files.map((f) => (
                    <div key={f.path} className="list-row">
                      <div className="list-main">
                        <strong>{f.name}</strong>
                        <div className="sub path">{f.path}</div>
                      </div>
                      <div className="row-actions">
                        {scopeBadge(f.scope)}
                        <IconButton
                          label={`Edit ${f.name}`}
                          size="sm"
                          icon={<Pencil size={14} strokeWidth={1.75} />}
                          onClick={() => openEdit(f)}
                        />
                        <IconButton
                          label={`Delete ${f.name}`}
                          size="sm"
                          variant="danger"
                          icon={<Trash2 size={14} strokeWidth={1.75} />}
                          onClick={() => setPendingDelete(f)}
                        />
                      </div>
                    </div>
                  ))}
                </div>
              </>
            )}
          </>
        )}
      </div>

      <Modal
        open={editFile !== null}
        onClose={closeEditor}
        title={editFile ? `Edit ${editFile.name}` : "Edit agent"}
        description={editFile?.path}
        size="lg"
        closeOnBackdrop={!saving}
        closeOnEscape={!saving}
        footer={
          <>
            <button
              className="btn"
              type="button"
              onClick={closeEditor}
              disabled={saving}
            >
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={save}
              disabled={saving || !editFile}
            >
              <Save size={14} strokeWidth={1.75} />
              {saving ? "Saving…" : "Save"}
            </button>
          </>
        }
      >
        <textarea
          value={editContent}
          onChange={(e) => setEditContent(e.target.value)}
          style={{ minHeight: 360, width: "100%" }}
          spellCheck={false}
        />
      </Modal>

      <Modal
        open={newOpen}
        onClose={closeNew}
        title="New agent"
        description="Creates agents/<name>.md with a name/description/model frontmatter"
        closeOnBackdrop={!creating}
        closeOnEscape={!creating}
        footer={
          <>
            <button
              className="btn"
              type="button"
              onClick={closeNew}
              disabled={creating}
            >
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={create}
              disabled={creating || !newName.trim()}
            >
              <Save size={14} strokeWidth={1.75} />
              {creating ? "Creating…" : "Create"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field full">
            <label>Name</label>
            <input
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              placeholder="e.g. code-reviewer"
              autoFocus
            />
          </div>
          <div className="field">
            <label>Scope</label>
            <select
              className="select"
              value={newScope}
              onChange={(e) =>
                setNewScope(e.target.value as "user" | "project")
              }
            >
              <option value="user">user</option>
              <option value="project" disabled={!cwd.trim()}>
                project
              </option>
            </select>
            {!cwd.trim() && (
              <div className="field-hint">Enter a project path to use project scope</div>
            )}
          </div>
          <div className="field">
            <label>Model</label>
            <input
              value={newModel}
              onChange={(e) => setNewModel(e.target.value)}
              placeholder="e.g. claude-sonnet-4"
            />
          </div>
          <div className="field full">
            <label>Description</label>
            <input
              value={newDesc}
              onChange={(e) => setNewDesc(e.target.value)}
              placeholder="Short role description"
            />
          </div>
        </div>
      </Modal>

      <Modal
        open={pendingDelete !== null}
        onClose={() => !deleting && setPendingDelete(null)}
        title="Delete agent"
        description="This removes the agent markdown file permanently."
        size="sm"
        closeOnBackdrop={!deleting}
        closeOnEscape={!deleting}
        footer={
          <>
            <button
              className="btn"
              type="button"
              onClick={() => setPendingDelete(null)}
              disabled={deleting}
            >
              Cancel
            </button>
            <button
              className="btn btn-danger"
              type="button"
              onClick={confirmDelete}
              disabled={deleting}
            >
              <Trash2 size={14} strokeWidth={1.75} />
              {deleting ? "Deleting…" : `Delete ${pendingDelete?.name ?? ""}`}
            </button>
          </>
        }
      >
        <p className="muted">
          {pendingDelete?.path}
        </p>
      </Modal>
    </div>
  );
}
