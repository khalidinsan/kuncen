import { useEffect, useState } from "react";
import { Code2, FileCode2, RefreshCw, Save } from "lucide-react";
import { api } from "../../lib/api";
import { Toast } from "../../components/Toast";
import { Modal } from "../../components/Modal";

const PREVIEW_CHARS = 1200;

export function RawTab() {
  const [text, setText] = useState("");
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);

  async function load() {
    setLoading(true);
    try {
      const t = await api.grokReadRaw();
      setText(t);
      setDraft(t);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    load();
  }, []);

  function openEditor() {
    setDraft(text);
    setOpen(true);
  }

  function closeEditor() {
    if (saving) return;
    setOpen(false);
  }

  async function save() {
    setError(null);
    setSaving(true);
    try {
      await api.grokWriteRaw(draft);
      setText(draft);
      setOk("Saved");
      setOpen(false);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  async function reloadInModal() {
    setError(null);
    try {
      const t = await api.grokReadRaw();
      setText(t);
      setDraft(t);
      setOk("Reloaded from disk");
    } catch (e) {
      setError(String(e));
    }
  }

  const preview =
    text.length > PREVIEW_CHARS
      ? `${text.slice(0, PREVIEW_CHARS)}\n…`
      : text;
  const lineCount = text ? text.split("\n").length : 0;

  return (
    <div>
      <Toast message={error} onClose={() => setError(null)} />
      <Toast message={ok} kind="success" onClose={() => setOk(null)} />

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <FileCode2
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              Config
            </h2>
          </div>
          <div className="btn-row">
            <button
              className="btn"
              type="button"
              onClick={load}
              disabled={loading}
              title={text ? `${lineCount} lines` : undefined}
            >
              <RefreshCw size={14} strokeWidth={1.75} />
              Reload
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={openEditor}
              disabled={loading}
            >
              <Code2 size={14} strokeWidth={1.75} />
              Edit
            </button>
          </div>
        </div>

        {loading ? (
          <div className="empty">Loading…</div>
        ) : !text ? (
          <div className="empty">Empty or missing.</div>
        ) : (
          <pre
            className="pre"
            style={{
              maxHeight: 320,
              overflow: "auto",
              margin: 0,
              opacity: 0.9,
            }}
          >
            {preview}
          </pre>
        )}
      </div>

      <Modal
        open={open}
        onClose={closeEditor}
        title="Edit config"
        description="Full raw TOML — validated before write"
        size="lg"
        closeOnBackdrop={!saving}
        closeOnEscape={!saving}
        footer={
          <>
            <button
              className="btn"
              type="button"
              onClick={reloadInModal}
              disabled={saving}
            >
              <RefreshCw size={14} strokeWidth={1.75} />
              Reload
            </button>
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
              disabled={saving}
            >
              <Save size={14} strokeWidth={1.75} />
              {saving ? "Saving…" : "Save"}
            </button>
          </>
        }
      >
        <textarea
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          style={{ minHeight: 420, width: "100%", fontFamily: "var(--mono)" }}
          spellCheck={false}
        />
      </Modal>
    </div>
  );
}
