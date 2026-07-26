import { useEffect, useState } from "react";
import { Palette, RefreshCw, Save } from "lucide-react";
import { api } from "../../lib/api";
import type { UiPrefs } from "../../lib/types";
import { Toast } from "../../components/Toast";

export function UiTab() {
  const [prefs, setPrefs] = useState<UiPrefs | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  async function load() {
    try {
      setPrefs(await api.grokLoadUi());
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    load();
  }, []);

  async function save() {
    if (!prefs) return;
    setError(null);
    setSaving(true);
    try {
      const next = await api.grokSaveUi({
        theme: prefs.theme,
        yolo: prefs.yolo,
        compact_mode: prefs.compact_mode,
        permission_mode: prefs.permission_mode,
        simple_mode: prefs.simple_mode,
        vim_mode: prefs.vim_mode,
        screen_mode: prefs.screen_mode,
        max_thoughts_width: prefs.max_thoughts_width,
        show_thinking_blocks: prefs.show_thinking_blocks,
      });
      setPrefs(next);
      setOk("UI prefs saved");
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  if (!prefs) {
    return (
      <div>
        <Toast message={error} onClose={() => setError(null)} />
        <div className="empty">Loading UI preferences…</div>
      </div>
    );
  }

  return (
    <div>
      <Toast message={error} onClose={() => setError(null)} />
      <Toast message={ok} kind="success" onClose={() => setOk(null)} />

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <Palette
                size={15}
                strokeWidth={1.75}
                style={{
                  display: "inline",
                  verticalAlign: "-2px",
                  marginRight: 6,
                }}
              />
              UI & permissions
            </h2>
          </div>
          <div className="btn-row">
            <button
              className="btn"
              type="button"
              onClick={load}
              title={prefs.config_path}
            >
              <RefreshCw size={14} strokeWidth={1.75} />
              Reload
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
          </div>
        </div>

        <div className="form-grid">
          <div className="field">
            <label>Theme</label>
            <select
              value={prefs.theme ?? ""}
              onChange={(e) =>
                setPrefs({ ...prefs, theme: e.target.value || null })
              }
            >
              <option value="">— default —</option>
              <option value="auto">auto</option>
              <option value="groknight">groknight</option>
              <option value="grokday">grokday</option>
              <option value="tokyonight">tokyonight</option>
              <option value="rosepine">rosepine</option>
              <option value="oscura">oscura</option>
            </select>
          </div>
          <div className="field">
            <label>Screen mode</label>
            <select
              value={prefs.screen_mode ?? ""}
              onChange={(e) =>
                setPrefs({ ...prefs, screen_mode: e.target.value || null })
              }
            >
              <option value="">— unset —</option>
              <option value="fullscreen">fullscreen</option>
              <option value="minimal">minimal</option>
            </select>
          </div>
          <div className="field">
            <label>Permission mode</label>
            <input
              value={prefs.permission_mode ?? ""}
              onChange={(e) =>
                setPrefs({ ...prefs, permission_mode: e.target.value || null })
              }
              placeholder="always-approve / default"
            />
          </div>
          <div className="field">
            <label>Max thoughts width</label>
            <input
              type="number"
              value={prefs.max_thoughts_width ?? ""}
              onChange={(e) =>
                setPrefs({
                  ...prefs,
                  max_thoughts_width: e.target.value
                    ? Number(e.target.value)
                    : null,
                })
              }
            />
          </div>
        </div>

        <div style={{ marginTop: 16, display: "grid", gap: 10 }}>
          {(
            [
              ["yolo", "YOLO (auto-approve tools)"],
              ["compact_mode", "Compact mode"],
              ["simple_mode", "Simple prompt mode (readline)"],
              ["vim_mode", "Vim scrollback navigation"],
              ["show_thinking_blocks", "Show thinking blocks"],
            ] as const
          ).map(([key, label]) => {
            const on = Boolean(prefs[key]);
            return (
              <div className="field inline" key={key}>
                <button
                  className={`toggle ${on ? "on" : ""}`}
                  type="button"
                  onClick={() => setPrefs({ ...prefs, [key]: !on })}
                  aria-pressed={on}
                />
                <label>{label}</label>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
