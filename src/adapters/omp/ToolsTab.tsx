import { useEffect, useState } from "react";
import { RefreshCw, Save, ShieldCheck } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Toast } from "../../components/Toast";
import type { OmpOverview } from "./OverviewTab";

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
const invokeSettingsSet = (profile: string | null, key: string, value: string) =>
  invoke<SettingValue>("omp_settings_set", { profile, key, value });

type ToggleDef = {
  /** One or more backing config keys (e.g. eval.py + eval.js share a toggle). */
  keys: string[];
  label: string;
  hint?: string;
};

const TOOL_TOGGLES: ToggleDef[] = [
  { keys: ["bash.enabled"], label: "Bash", hint: "Shell command execution" },
  {
    keys: ["eval.py", "eval.js"],
    label: "Eval",
    hint: "Python / JavaScript eval kernels",
  },
  { keys: ["lsp.enabled"], label: "LSP", hint: "Language server integration" },
  { keys: ["browser.enabled"], label: "Browser", hint: "Headless browser control" },
  { keys: ["computer.enabled"], label: "Computer", hint: "Desktop / computer control" },
  { keys: ["web_search.enabled"], label: "Web search", hint: "Web search tool" },
  { keys: ["fetch.enabled"], label: "Fetch", hint: "URL fetch tool" },
  { keys: ["git.enabled"], label: "Git", hint: "Git operations" },
  { keys: ["github.enabled"], label: "GitHub", hint: "GitHub API access" },
  { keys: ["checkpoint.enabled"], label: "Checkpoint", hint: "Session checkpoints" },
  { keys: ["debug.enabled"], label: "Debug", hint: "Debugger integration" },
];

const DRAFT_KEYS = ["tools.approval", "bash.patterns", "tools.maxTimeout"] as const;

type Group = {
  id: string;
  title: string;
  hint?: string;
  drafts: readonly string[];
  toggles?: ToggleDef[];
};

const GROUPS: Group[] = [
  { id: "approval", title: "Approval", drafts: ["tools.approval"] },
  { id: "tools", title: "Tools", drafts: [], toggles: TOOL_TOGGLES },
  { id: "bash", title: "Bash", drafts: ["bash.patterns"] },
  { id: "limits", title: "Limits", drafts: ["tools.maxTimeout"] },
];

const DRAFT_LABELS: Record<string, { label: string; hint: string }> = {
  "tools.approval": {
    label: "Approval rules",
    hint: "Record of tool → approval policy (JSON)",
  },
  "bash.patterns": {
    label: "Bash patterns",
    hint: "Record of pattern → policy (JSON)",
  },
  "tools.maxTimeout": {
    label: "Max tool timeout",
    hint: "Seconds before a tool call times out",
  },
};

function rawText(v: unknown): string {
  if (v === null || v === undefined) return "";
  if (typeof v === "string") return v;
  return JSON.stringify(v);
}

/** Editor text for a draft field (records pretty-printed, numbers plain). */
function draftText(key: string, v: unknown): string {
  return key === "tools.maxTimeout" ? rawText(v) : JSON.stringify(v ?? null, null, 2);
}

export function ToolsTab() {
  const [profile, setProfile] = useState<string | null>(null);
  const [profiles, setProfiles] = useState<string[]>([]);
  const [rows, setRows] = useState<SettingRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<Record<string, "set">>({});
  const [saving, setSaving] = useState(false);

  function rowByKey(key: string): SettingRow | null {
    return rows?.find((r) => r.key === key) ?? null;
  }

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
    if ((DRAFT_KEYS as readonly string[]).includes(fresh.key)) {
      setDrafts((d) => ({ ...d, [fresh.key]: draftText(fresh.key, fresh.value) }));
    }
  }

  function boolOf(key: string): boolean {
    const v = rowByKey(key)?.value;
    return v === true || v === "true";
  }

  function toggleState(def: ToggleDef): boolean {
    return def.keys.some((k) => boolOf(k));
  }

  function buildDrafts(list: SettingRow[]) {
    const d: Record<string, string> = {};
    for (const k of DRAFT_KEYS) {
      d[k] = draftText(k, list.find((r) => r.key === k)?.value);
    }
    return d;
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

  async function saveToggle(def: ToggleDef, on: boolean) {
    const id = def.keys.join("+");
    const val = on ? "true" : "false";
    setError(null);
    setOk(null);
    setBusy((b) => ({ ...b, [id]: "set" }));
    try {
      for (const k of def.keys) {
        applyFresh(await invokeSettingsSet(profile, k, val));
      }
      setOk(`${on ? "Enabled" : "Disabled"} ${def.label}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy((b) => {
        const n = { ...b };
        delete n[id];
        return n;
      });
    }
  }

  async function saveApprovalMode(value: string) {
    setError(null);
    setOk(null);
    setBusy((b) => ({ ...b, "tools.approvalMode": "set" }));
    try {
      applyFresh(await invokeSettingsSet(profile, "tools.approvalMode", value));
      setOk("Saved tools.approvalMode");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy((b) => {
        const n = { ...b };
        delete n["tools.approvalMode"];
        return n;
      });
    }
  }

  async function saveDrafts(keys: readonly string[]) {
    setError(null);
    setOk(null);
    setSaving(true);
    try {
      for (const k of keys) {
        const row = rowByKey(k);
        if (!row) continue;
        const current = draftText(k, row.value);
        const draft = drafts[k] ?? "";
        if (draft === current) continue;
        applyFresh(await invokeSettingsSet(profile, k, draft));
      }
      setOk("Saved");
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  const approvalMode = rawText(rowByKey("tools.approvalMode")?.value);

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

      {loading && !rows ? (
        <div className="empty">Loading settings…</div>
      ) : !rows ? (
        <div className="empty">No settings returned (is omp installed?).</div>
      ) : (
        GROUPS.map((g) => (
          <div className="panel" key={g.id}>
            <div className="panel-header">
              <div>
                <h2>
                  <ShieldCheck
                    size={15}
                    strokeWidth={1.75}
                    style={{ display: "inline", verticalAlign: "-2px", marginRight: 6 }}
                  />
                  {g.title}
                  {g.hint ? <span className="muted small"> · {g.hint}</span> : null}
                </h2>
              </div>
              {g.drafts.length ? (
                <button
                  className="btn btn-sm"
                  type="button"
                  onClick={() => void saveDrafts(g.drafts)}
                  disabled={saving}
                >
                  <Save size={13} strokeWidth={1.75} />
                  {saving ? "Saving…" : "Save"}
                </button>
              ) : null}
            </div>

            {g.id === "approval" ? (
              <div className="field" style={{ marginBottom: 12, maxWidth: 320 }}>
                <label>
                  Approval mode{" "}
                  {busy["tools.approvalMode"] === "set" && (
                    <span className="small muted"> …saving</span>
                  )}
                </label>
                <select
                  value={approvalMode}
                  onChange={(e) => void saveApprovalMode(e.target.value)}
                >
                  <option value="always-ask">always-ask</option>
                  <option value="write">write</option>
                  <option value="yolo">yolo</option>
                </select>
              </div>
            ) : null}

            {g.toggles ? (
              <div style={{ display: "grid", gap: 10, gridTemplateColumns: "repeat(auto-fill, minmax(240px, 1fr))" }}>
                {g.toggles.map((def) => {
                  const on = toggleState(def);
                  const id = def.keys.join("+");
                  return (
                    <div className="field inline" key={id}>
                      <button
                        className={`toggle ${on ? "on" : ""} ${busy[id] === "set" ? "is-busy" : ""}`}
                        type="button"
                        aria-pressed={on}
                        title={def.hint ?? def.label}
                        onClick={() => void saveToggle(def, !on)}
                      />
                      <label>
                        {def.label}
                        {def.keys.length > 1 && (
                          <span className="small muted"> · {def.keys.join(", ")}</span>
                        )}
                      </label>
                    </div>
                  );
                })}
              </div>
            ) : null}

            {g.drafts.map((k) => (
              <div className="field full" key={k} style={{ marginTop: g.toggles ? 14 : 0 }}>
                <label>{DRAFT_LABELS[k]?.label ?? k}</label>
                <textarea
                  value={drafts[k] ?? ""}
                  onChange={(e) => setDrafts((d) => ({ ...d, [k]: e.target.value }))}
                  spellCheck={false}
                  style={{ fontFamily: "var(--mono)", minHeight: 96 }}
                />
                {DRAFT_LABELS[k]?.hint ? (
                  <div className="field-hint">{DRAFT_LABELS[k].hint}</div>
                ) : null}
              </div>
            ))}
          </div>
        ))
      )}
    </div>
  );
}