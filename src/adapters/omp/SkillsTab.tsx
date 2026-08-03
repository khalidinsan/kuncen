import { useEffect, useState } from "react";
import {
  EyeOff,
  Eye,
  FilePlus2,
  Pencil,
  RefreshCw,
  Save,
  Trash2,
  Wrench,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Toast } from "../../components/Toast";
import { Modal } from "../../components/Modal";
import { IconButton } from "../../components/IconButton";
import { Badge } from "../../components/Badge";
import type { OmpOverview } from "./OverviewTab";

export type SkillInfo = {
  name: string;
  description: string;
  dir: string;
  scope: "user" | "project";
  path: string;
};
export type SkillsState = {
  skills: SkillInfo[];
  ignored: string[];
};

// Wrapper invoke untuk command OMP skills (di-file, bukan lib/api).
const api = {
  overview: () => invoke<OmpOverview>("omp_overview", { profile: null }),
  state: (profile: string | null, cwd: string | null) =>
    invoke<SkillsState>("omp_skills_state", { profile, cwd }),
  read: (profile: string | null, path: string) =>
    invoke<string>("omp_skill_read", { profile, path }),
  write: (profile: string | null, path: string, content: string) =>
    invoke<void>("omp_skill_write", { profile, path, content }),
  create: (
    profile: string | null,
    scope: string,
    name: string,
    description: string,
    cwd: string | null,
  ) =>
    invoke<SkillInfo>("omp_skill_create", {
      profile,
      scope,
      name,
      description,
      cwd,
    }),
  ignore: (profile: string | null, name: string, ignored: boolean) =>
    invoke<string[]>("omp_skill_ignore", { profile, name, ignored }),
  remove: (profile: string | null, path: string) =>
    invoke<void>("omp_skill_delete", { profile, path }),
};

function scopeBadge(scope: string) {
  return scope === "project" ? (
    <Badge variant="warn">project</Badge>
  ) : (
    <Badge variant="accent">user</Badge>
  );
}

export function SkillsTab() {
  const [state, setState] = useState<SkillsState | null>(null);
  const [profiles, setProfiles] = useState<string[]>([]);
  const [profile, setProfile] = useState<string>("default");
  const [cwd, setCwd] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);

  // Editor
  const [editSkill, setEditSkill] = useState<SkillInfo | null>(null);
  const [editContent, setEditContent] = useState("");
  const [saving, setSaving] = useState(false);

  // Create
  const [newOpen, setNewOpen] = useState(false);
  const [newScope, setNewScope] = useState<"user" | "project">("user");
  const [newName, setNewName] = useState("");
  const [newDesc, setNewDesc] = useState("");
  const [creating, setCreating] = useState(false);

  // Delete confirm
  const [pendingDelete, setPendingDelete] = useState<SkillInfo | null>(null);
  const [deleting, setDeleting] = useState(false);

  // Ignore toggling
  const [toggling, setToggling] = useState<string | null>(null);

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

  async function openEdit(s: SkillInfo) {
    setError(null);
    try {
      const content = await api.read(profile || null, s.path);
      setEditSkill(s);
      setEditContent(content);
    } catch (e) {
      setError(String(e));
    }
  }

  function closeEditor() {
    if (saving) return;
    setEditSkill(null);
  }

  async function save() {
    if (!editSkill) return;
    setError(null);
    setSaving(true);
    try {
      await api.write(profile || null, editSkill.path, editContent);
      setOk(`Saved ${editSkill.name}`);
      setEditSkill(null);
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
      const s = await api.create(
        profile || null,
        newScope,
        newName.trim(),
        newDesc,
        cwd || null,
      );
      setOk(`Created ${s.name}`);
      setNewOpen(false);
      await loadState();
    } catch (e) {
      setError(String(e));
    } finally {
      setCreating(false);
    }
  }

  async function toggleIgnore(s: SkillInfo) {
    if (!state || toggling) return;
    const ignored = state.ignored.includes(s.name);
    setToggling(s.name);
    setError(null);
    try {
      const next = await api.ignore(profile || null, s.name, !ignored);
      setState({ ...state, ignored: next });
      setOk(
        !ignored
          ? `Ignored ${s.name}`
          : `Unignored ${s.name}`,
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setToggling(null);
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

  const isIgnored = (name: string) => state?.ignored.includes(name) ?? false;

  return (
    <div>
      <Toast message={error} onClose={() => setError(null)} />
      <Toast message={ok} kind="success" onClose={() => setOk(null)} />

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>Scope</h2>
            <span className="hint">
              Skills live in skills/&lt;name&gt;/SKILL.md (user or project .omp)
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
            title="Scans <project>/.omp/skills when the .omp directory exists"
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
              <Wrench
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              Skills
            </h2>
            <span className="hint">
              {state
                ? `${state.skills.length} skill(s) · ignored: ${state.ignored.length}`
                : ""}
            </span>
          </div>
          <button className="btn btn-primary" type="button" onClick={openNew}>
            <FilePlus2 size={14} strokeWidth={1.75} />
            New skill
          </button>
        </div>

        {!state ? (
          <div className="empty">Loading…</div>
        ) : state.skills.length === 0 ? (
          <div className="empty">No skills found.</div>
        ) : (
          <div className="list">
            {state.skills.map((s) => {
              const ignored = isIgnored(s.name);
              return (
                <div key={s.path} className="list-row">
                  <div className="list-main">
                    <strong>{s.name}</strong>
                    {s.description && <div className="sub">{s.description}</div>}
                    <div className="sub path">{s.path}</div>
                  </div>
                  <div className="row-actions">
                    {scopeBadge(s.scope)}
                    {ignored && <Badge variant="off">ignored</Badge>}
                    <button
                      className="btn btn-sm"
                      type="button"
                      onClick={() => toggleIgnore(s)}
                      disabled={toggling === s.name}
                    >
                      {ignored ? (
                        <>
                          <Eye size={13} strokeWidth={1.75} /> Unignore
                        </>
                      ) : (
                        <>
                          <EyeOff size={13} strokeWidth={1.75} /> Ignore
                        </>
                      )}
                    </button>
                    <IconButton
                      label={`Edit ${s.name}`}
                      size="sm"
                      icon={<Pencil size={14} strokeWidth={1.75} />}
                      onClick={() => openEdit(s)}
                    />
                    <IconButton
                      label={`Delete ${s.name}`}
                      size="sm"
                      variant="danger"
                      icon={<Trash2 size={14} strokeWidth={1.75} />}
                      onClick={() => setPendingDelete(s)}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <Modal
        open={editSkill !== null}
        onClose={closeEditor}
        title={editSkill ? `Edit ${editSkill.name}` : "Edit skill"}
        description={editSkill?.path}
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
              disabled={saving || !editSkill}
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
        title="New skill"
        description="Creates skills/<slug>/SKILL.md with a name/description frontmatter"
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
              placeholder="e.g. Git Commit Style"
              autoFocus
            />
          </div>
          <div className="field full">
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
          <div className="field full">
            <label>Description</label>
            <input
              value={newDesc}
              onChange={(e) => setNewDesc(e.target.value)}
              placeholder="Short description of when to use this skill"
            />
          </div>
        </div>
      </Modal>

      <Modal
        open={pendingDelete !== null}
        onClose={() => !deleting && setPendingDelete(null)}
        title="Delete skill"
        description="This removes SKILL.md (and the skill directory when empty)."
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
        <p className="muted">{pendingDelete?.path}</p>
      </Modal>
    </div>
  );
}
