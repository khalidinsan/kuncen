import { useEffect, useState } from "react";
import { Pencil, RotateCcw, Save, Settings2, SlidersHorizontal, RefreshCw } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Toast } from "../../components/Toast";
import { Modal } from "../../components/Modal";
import { IconButton } from "../../components/IconButton";
import type { OmpOverview } from "./OverviewTab";

// Local types mirroring the backend serde structs (settings.rs).
type SettingRow = {
  key: string;
  value: unknown;
  kind: string;
  description: string;
};

type SettingValue = {
  key: string;
  value: unknown;
  kind: string;
  description: string;
};

const invokeSettingsList = (profile: string | null) =>
  invoke<SettingRow[]>("omp_settings_list", { profile });
const invokeSettingsGet = (profile: string | null, key: string) =>
  invoke<SettingValue>("omp_settings_get", { profile, key });
const invokeSettingsSet = (profile: string | null, key: string, value: string) =>
  invoke<SettingValue>("omp_settings_set", { profile, key, value });
const invokeSettingsReset = (profile: string | null, key: string) =>
  invoke<SettingValue>("omp_settings_reset", { profile, key });

type FieldDef = {
  key: string;
  label: string;
  hint?: string;
  control: "select" | "toggle" | "number" | "text" | "array" | "record";
  options?: string[];
  full?: boolean;
};

const COMMON_FIELDS: FieldDef[] = [
  {
    key: "modelRoles",
    label: "Model roles",
    hint: 'Record { "role": "model" } — JSON',
    control: "record",
    full: true,
  },
  {
    key: "defaultThinkingLevel",
    label: "Default thinking",
    hint: "Effort level for reasoning",
    control: "select",
    options: ["minimal", "low", "medium", "high", "xhigh", "max", "auto"],
  },
  {
    key: "hideThinkingBlock",
    label: "Hide thinking block",
    hint: "Don't render thinking blocks in output",
    control: "toggle",
  },
  {
    key: "temperature",
    label: "Temperature",
    hint: "Sampling temperature (0–2)",
    control: "number",
  },
  { key: "topP", label: "Top-p", hint: "Nucleus sampling", control: "number" },
  {
    key: "cycleOrder",
    label: "Cycle order",
    hint: "Comma-separated rotation order",
    control: "array",
  },
  {
    key: "enabledModels",
    label: "Enabled models",
    hint: "Comma-separated model ids",
    control: "array",
  },
  {
    key: "disabledProviders",
    label: "Disabled providers",
    hint: "Comma-separated provider names",
    control: "array",
  },
  {
    key: "personality",
    label: "Personality",
    control: "select",
    options: ["default", "friendly", "pragmatic", "none"],
  },
  {
    key: "memory.backend",
    label: "Memory backend",
    control: "select",
    options: ["off", "local", "mnemopi", "hindsight"],
  },
  {
    key: "theme.dark",
    label: "Dark theme",
    hint: "Theme name or path",
    control: "text",
  },
  {
    key: "theme.light",
    label: "Light theme",
    hint: "Theme name or path",
    control: "text",
  },
  { key: "symbolPreset", label: "Symbol preset", control: "text" },
  { key: "statusLine.preset", label: "Status line preset", control: "text" },
  {
    key: "autoResume",
    label: "Auto resume",
    hint: "Resume last session on start",
    control: "toggle",
  },
  {
    key: "startup.checkUpdate",
    label: "Check for updates",
    control: "toggle",
    hint: "Check for updates on startup",
  },
];

/** Plain-string form of a raw JSON value (string stays as-is, everything else minified). */
function rawText(v: unknown): string {
  if (v === null || v === undefined) return "";
  if (typeof v === "string") return v;
  return JSON.stringify(v);
}

/** Canonical editor text for a field + freshly-resolved value. */
function draftTextFor(def: FieldDef | undefined, v: unknown): string {
  if (!def) return rawText(v);
  if (def.control === "array") {
    return Array.isArray(v) ? (v as unknown[]).map(String).join(", ") : rawText(v);
  }
  if (def.control === "record") {
    return JSON.stringify(v ?? null, null, 2);
  }
  return rawText(v);
}

/** Serialize an editor draft into the raw string sent to `omp config set`. */
function serialize(def: FieldDef, text: string): string {
  if (def.control === "array") {
    return JSON.stringify(
      text.split(",").map((s) => s.trim()).filter(Boolean),
    );
  }
  return text;
}

function jsonMinify(v: unknown, max = 80): string {
  const s = JSON.stringify(v);
  if (!s) return "";
  return s.length > max ? `${s.slice(0, max)}…` : s;
}

function kindBadge(kind: string) {
  return <span className="badge">{kind || "?"}</span>;
}

export function SettingsTab() {
  const [profile, setProfile] = useState<string | null>(null);
  const [profiles, setProfiles] = useState<string[]>([]);
  const [rows, setRows] = useState<SettingRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState(false);
  const [busy, setBusy] = useState<Record<string, "set" | "reset">>({});
  const [modalKey, setModalKey] = useState<string | null>(null);
  const [modalText, setModalText] = useState("");
  const [modalSaving, setModalSaving] = useState(false);

  function rowByKey(key: string): SettingRow | null {
    return rows?.find((r) => r.key === key) ?? null;
  }

  function buildDrafts(list: SettingRow[]) {
    const d: Record<string, string> = {};
    for (const def of COMMON_FIELDS) {
      d[def.key] = draftTextFor(def, list.find((r) => r.key === def.key)?.value);
    }
    return d;
  }

  /** Patch one row in place with a fresh value (keeps other in-progress drafts). */
  function applyFresh(fresh: SettingValue) {
    setRows((prev) =>
      prev
        ? prev.map((r) =>
            r.key === fresh.key
              ? {
                  key: fresh.key,
                  value: fresh.value,
                  kind: fresh.kind,
                  description: fresh.description,
                }
              : r,
          )
        : prev,
    );
    const def = COMMON_FIELDS.find((d) => d.key === fresh.key);
    setDrafts((d) => ({ ...d, [fresh.key]: draftTextFor(def, fresh.value) }));
  }

  async function load(p: string | null, init = false) {
    setLoading(true);
    setError(null);
    try {
      const ov = await invoke<OmpOverview>("omp_overview", { profile: null });
      setProfiles(ov.profiles);
      if (init) setProfile(ov.active_profile || null);
      const list = await invokeSettingsList(p);
      setRows(list);
      setDrafts(buildDrafts(list));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void load(null, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function changeProfile(next: string) {
    const p = next === "" ? null : next;
    setProfile(p);
    void load(p);
  }

  /** Autosave for instant controls (select/toggle). */
  async function autosave(def: FieldDef, text: string) {
    setError(null);
    setOk(null);
    setDrafts((d) => ({ ...d, [def.key]: text }));
    setBusy((b) => ({ ...b, [def.key]: "set" }));
    try {
      applyFresh(await invokeSettingsSet(profile, def.key, serialize(def, text)));
      setOk(`Saved ${def.key}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy((b) => {
        const n = { ...b };
        delete n[def.key];
        return n;
      });
    }
  }

  /** Apply every dirty Common field in one pass. */
  async function applyCommon() {
    if (!rows) return;
    setError(null);
    setOk(null);
    setSaving(true);
    let changed = false;
    try {
      for (const def of COMMON_FIELDS) {
        const row = rowByKey(def.key);
        if (!row) continue;
        const current = draftTextFor(def, row.value);
        const draft = drafts[def.key] ?? "";
        if (draft === current) continue;
        applyFresh(await invokeSettingsSet(profile, def.key, serialize(def, draft)));
        changed = true;
      }
      if (changed) setOk("Settings saved");
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  async function resetRow(key: string) {
    setError(null);
    setOk(null);
    setBusy((b) => ({ ...b, [key]: "reset" }));
    try {
      applyFresh(await invokeSettingsReset(profile, key));
      setOk(`Reset ${key} to default`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy((b) => {
        const n = { ...b };
        delete n[key];
        return n;
      });
    }
  }

  async function openEdit(row: SettingRow) {
    setModalKey(row.key);
    setModalText(JSON.stringify(row.value ?? null, null, 2));
    try {
      const fresh = await invokeSettingsGet(profile, row.key);
      setModalText(JSON.stringify(fresh.value ?? null, null, 2));
    } catch {
      // keep the cached value if a fresh read fails
    }
  }

  async function saveModal() {
    if (!modalKey) return;
    setError(null);
    setModalSaving(true);
    try {
      applyFresh(await invokeSettingsSet(profile, modalKey, modalText));
      setOk(`Saved ${modalKey}`);
      setModalKey(null);
    } catch (e) {
      setError(String(e));
    } finally {
      setModalSaving(false);
    }
  }

  return (
    <div>
      <div className="toast-stack">
        <Toast message={error} onClose={() => setError(null)} />
        <Toast message={ok} kind="success" onClose={() => setOk(null)} />
      </div>

      <div className="btn-row" style={{ marginBottom: 12 }}>
        <label className="field inline" style={{ margin: 0 }}>
          <span className="muted">Profile</span>
          <select value={profile ?? ""} onChange={(e) => changeProfile(e.target.value)}>
            <option value="">default</option>
            {profiles
              .filter((p) => p !== "default")
              .map((p) => (
                <option key={p} value={p}>
                  {p}
                </option>
              ))}
          </select>
        </label>
        <button className="btn" type="button" onClick={() => void load(profile)}>
          <RefreshCw size={14} strokeWidth={1.75} />
          Reload
        </button>
      </div>

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <SlidersHorizontal
                size={15}
                strokeWidth={1.75}
                style={{ display: "inline", verticalAlign: "-2px", marginRight: 6 }}
              />
              Common
            </h2>
          </div>
          <div className="btn-row">
            <button
              className="btn btn-primary"
              type="button"
              onClick={() => void applyCommon()}
              disabled={saving || loading}
            >
              <Save size={14} strokeWidth={1.75} />
              {saving ? "Saving…" : "Save changes"}
            </button>
          </div>
        </div>

        {loading && !rows ? (
          <div className="empty">Loading settings…</div>
        ) : !rows ? (
          <div className="empty">No settings returned (is omp installed?).</div>
        ) : (
          <>
            <div className="form-grid">
              {COMMON_FIELDS.filter((f) => f.control !== "toggle").map((def) => {
                const row = rowByKey(def.key);
                const val = drafts[def.key] ?? "";
                const onBusy = busy[def.key] === "set";
                const cls = ["field", def.full ? "full" : ""].filter(Boolean).join(" ");
                return (
                  <div className={cls} key={def.key}>
                    <label>
                      {def.label} {row && <span className="muted small">{kindBadge(row.kind)}</span>}
                      {onBusy && <span className="small muted"> …saving</span>}
                    </label>
                    {def.control === "select" ? (
                      <select
                        value={val}
                        onChange={(e) => void autosave(def, e.target.value)}
                      >
                        {(def.options ?? []).map((o) => (
                          <option key={o} value={o}>
                            {o}
                          </option>
                        ))}
                      </select>
                    ) : def.control === "number" ? (
                      <input
                        type="number"
                        step="any"
                        value={val}
                        onChange={(e) => setDrafts((d) => ({ ...d, [def.key]: e.target.value }))}
                      />
                    ) : def.control === "record" ? (
                      <textarea
                        value={val}
                        onChange={(e) => setDrafts((d) => ({ ...d, [def.key]: e.target.value }))}
                        spellCheck={false}
                        style={{ fontFamily: "var(--mono)", minHeight: 110 }}
                      />
                    ) : (
                      <input
                        value={val}
                        onChange={(e) => setDrafts((d) => ({ ...d, [def.key]: e.target.value }))}
                      />
                    )}
                    {def.hint ? <div className="field-hint">{def.hint}</div> : null}
                  </div>
                );
              })}
            </div>

            <div style={{ marginTop: 16, display: "grid", gap: 10 }}>
              {COMMON_FIELDS.filter((f) => f.control === "toggle").map((def) => {
                const on = drafts[def.key] === "true";
                const row = rowByKey(def.key);
                return (
                  <div className="field inline" key={def.key}>
                    <button
                      className={`toggle ${on ? "on" : ""} ${busy[def.key] === "set" ? "is-busy" : ""}`}
                      type="button"
                      aria-pressed={on}
                      title={def.hint ?? def.label}
                      onClick={() => void autosave(def, on ? "false" : "true")}
                    />
                    <label>
                      {def.label}
                      {row && <span className="small muted"> · {kindBadge(row.kind)}</span>}
                    </label>
                  </div>
                );
              })}
            </div>
          </>
        )}
      </div>

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <Settings2
                size={15}
                strokeWidth={1.75}
                style={{ display: "inline", verticalAlign: "-2px", marginRight: 6 }}
              />
              All settings
            </h2>
          </div>
        </div>

        {!rows ? (
          <div className="empty">Loading…</div>
        ) : !rows.length ? (
          <div className="empty">No settings returned.</div>
        ) : (
          <div className="list">
            {rows.map((row) => {
              const b = busy[row.key];
              return (
                <div className="list-row" key={row.key}>
                  <div className="list-main">
                    <strong className="mono">{row.key}</strong>
                    <div className="sub">
                      <span className="badge">{row.kind}</span>{" "}
                      <span className="mono">{jsonMinify(row.value)}</span>
                    </div>
                    {row.description ? (
                      <div className="sub small muted">{row.description}</div>
                    ) : null}
                  </div>
                  <div className="row-actions">
                    {b ? <span className="small muted">{b}…</span> : null}
                    <IconButton
                      label={`Edit ${row.key}`}
                      size="sm"
                      icon={<Pencil size={14} strokeWidth={1.75} />}
                      onClick={() => openEdit(row)}
                    />
                    <IconButton
                      label={`Reset ${row.key}`}
                      size="sm"
                      icon={<RotateCcw size={14} strokeWidth={1.75} />}
                      onClick={() => void resetRow(row.key)}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <Modal
        open={modalKey !== null}
        onClose={() => setModalKey(null)}
        title={modalKey ? `Edit ${modalKey}` : ""}
        description="Raw value — saved verbatim to omp config set"
        size="lg"
        closeOnBackdrop={!modalSaving}
        closeOnEscape={!modalSaving}
        footer={
          <>
            <button
              className="btn"
              type="button"
              onClick={() => setModalKey(null)}
              disabled={modalSaving}
            >
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={() => void saveModal()}
              disabled={modalSaving}
            >
              <Save size={14} strokeWidth={1.75} />
              {modalSaving ? "Saving…" : "Save"}
            </button>
          </>
        }
      >
        <textarea
          value={modalText}
          onChange={(e) => setModalText(e.target.value)}
          spellCheck={false}
          style={{ minHeight: 260, width: "100%", fontFamily: "var(--mono)" }}
        />
      </Modal>
    </div>
  );
}