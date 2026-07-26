import { useEffect, useState } from "react";
import {
  FilePlus2,
  FileText,
  FolderSearch,
  FolderOpen,
  Save,
} from "lucide-react";
import { api } from "../../lib/api";
import type { InstructionFile, InstructionsState } from "../../lib/types";
import { Toast } from "../../components/Toast";
import { Modal } from "../../components/Modal";

export function InstructionsTab() {
  const [state, setState] = useState<InstructionsState | null>(null);
  const [projectCwd, setProjectCwd] = useState("");
  const [selected, setSelected] = useState<InstructionFile | null>(null);
  const [content, setContent] = useState("");
  const [editorOpen, setEditorOpen] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [newName, setNewName] = useState("");
  const [newContent, setNewContent] = useState("# New rule\n\n");
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [creating, setCreating] = useState(false);
  const [scanning, setScanning] = useState(false);

  async function load(cwd?: string) {
    try {
      const s = await api.grokLoadInstructions(cwd || null, false);
      setState(s);
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    load();
  }, []);

  async function openFile(f: InstructionFile) {
    setError(null);
    try {
      const full = await api.grokReadInstruction(f.path);
      setSelected(full);
      setContent(full.content ?? "");
      setEditorOpen(true);
    } catch (e) {
      setError(String(e));
    }
  }

  function closeEditor() {
    if (saving) return;
    setEditorOpen(false);
  }

  async function save() {
    if (!selected) return;
    setError(null);
    setSaving(true);
    try {
      const f = await api.grokWriteInstruction(selected.path, content);
      setSelected(f);
      setOk(`Saved ${f.name}`);
      await load(projectCwd || undefined);
      setEditorOpen(false);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  function openCreate() {
    setNewName("");
    setNewContent("# New rule\n\n");
    setCreateOpen(true);
  }

  function closeCreate() {
    if (creating) return;
    setCreateOpen(false);
  }

  async function createRule() {
    const name = newName.trim();
    if (!name) return;
    setError(null);
    setCreating(true);
    try {
      const f = await api.grokCreateGlobalRule(name, newContent);
      setOk(`Created ${f.name}`);
      setCreateOpen(false);
      await load(projectCwd || undefined);
      await openFile(f);
    } catch (e) {
      setError(String(e));
    } finally {
      setCreating(false);
    }
  }

  async function scan() {
    setScanning(true);
    setError(null);
    try {
      await load(projectCwd);
    } finally {
      setScanning(false);
    }
  }

  return (
    <div>
      <Toast message={error} onClose={() => setError(null)} />
      <Toast message={ok} kind="success" onClose={() => setOk(null)} />

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <FolderSearch
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              Project
            </h2>
          </div>
        </div>
        <div className="btn-row">
          <input
            style={{ flex: 1, minWidth: 200 }}
            value={projectCwd}
            onChange={(e) => setProjectCwd(e.target.value)}
            placeholder="Project path"
            title="Looks for AGENTS.md, CLAUDE.md, .grok/rules"
          />
          <button
            className="btn btn-primary"
            type="button"
            onClick={scan}
            disabled={scanning}
          >
            <FolderOpen size={14} strokeWidth={1.75} />
            {scanning ? "Scanning…" : "Scan"}
          </button>
        </div>
      </div>

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2 title={state?.global_rules_dir ?? undefined}>
              <FileText
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              Rules
            </h2>
          </div>
          <button className="btn btn-primary" type="button" onClick={openCreate}>
            <FilePlus2 size={14} strokeWidth={1.75} />
            New rule
          </button>
        </div>

        {!state ? (
          <div className="empty">Loading…</div>
        ) : !state.global.length ? (
          <div className="empty">No global rules yet.</div>
        ) : (
          <div className="list">
            {state.global.map((f) => (
              <button
                key={f.path}
                type="button"
                className="list-row"
                style={{ width: "100%", textAlign: "left", cursor: "pointer" }}
                onClick={() => openFile(f)}
              >
                <div className="list-main">
                  <strong>{f.name}</strong>
                  <div className="sub">{f.size_bytes} bytes</div>
                </div>
              </button>
            ))}
          </div>
        )}

        <div style={{ marginTop: 16 }}>
          <h2 style={{ fontSize: 14, margin: "0 0 8px" }}>Project files</h2>
          {!state?.project.length ? (
            <div className="muted">
              {projectCwd
                ? "No project instruction files found."
                : "Scan a project to find instruction files."}
            </div>
          ) : (
            <div className="list">
              {state.project.map((f) => (
                <button
                  key={f.path}
                  type="button"
                  className="list-row"
                  style={{
                    width: "100%",
                    textAlign: "left",
                    cursor: "pointer",
                  }}
                  onClick={() => openFile(f)}
                >
                  <div className="list-main">
                    <strong>{f.name}</strong>
                    <div className="sub path">{f.path}</div>
                  </div>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>

      <Modal
        open={editorOpen}
        onClose={closeEditor}
        title={selected?.name ?? "Edit instruction"}
        description={selected?.path}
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
              disabled={saving || !selected}
            >
              <Save size={14} strokeWidth={1.75} />
              {saving ? "Saving…" : "Save"}
            </button>
          </>
        }
      >
        <textarea
          value={content}
          onChange={(e) => setContent(e.target.value)}
          style={{ minHeight: 360, width: "100%" }}
          spellCheck={false}
        />
      </Modal>

      <Modal
        open={createOpen}
        onClose={closeCreate}
        title="Create global rule"

        size="lg"
        closeOnBackdrop={!creating}
        closeOnEscape={!creating}
        footer={
          <>
            <button
              className="btn"
              type="button"
              onClick={closeCreate}
              disabled={creating}
            >
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={createRule}
              disabled={creating || !newName.trim()}
            >
              <FilePlus2 size={14} strokeWidth={1.75} />
              {creating ? "Creating…" : "Create"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field full">
            <label>File name</label>
            <input
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              placeholder="my-rule.md"
              autoFocus
            />
          </div>
          <div className="field full">
            <label>Content</label>
            <textarea
              value={newContent}
              onChange={(e) => setNewContent(e.target.value)}
              style={{ minHeight: 280, width: "100%" }}
              spellCheck={false}
            />
          </div>
        </div>
      </Modal>
    </div>
  );
}
