import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Download,
  GitCompareArrows,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Server,
  Sparkles,
  Star,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import { api } from "../../lib/api";
import type {
  CatalogState,
  ModelRow,
  ProviderRow,
} from "../../lib/types";
import { Badge } from "../../components/Badge";
import { IconButton } from "../../components/IconButton";
import { Modal } from "../../components/Modal";
import { Spinner } from "../../components/Spinner";
import { Toast } from "../../components/Toast";
import { yieldToPaint } from "../../lib/ui";

type ModalMode =
  | { kind: "none" }
  | { kind: "add-provider" }
  | { kind: "edit-provider"; provider: ProviderRow }
  | { kind: "add-custom-model"; provider: ProviderRow }
  | { kind: "edit-model"; model: ModelRow };

function slugify(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

export function ModelsTab() {
  const [state, setState] = useState<CatalogState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [filter, setFilter] = useState<"all" | "enabled" | "disabled">("all");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [firstSyncOpen, setFirstSyncOpen] = useState(false);
  const [mTemp, setMTemp] = useState("");

  const [modal, setModal] = useState<ModalMode>({ kind: "none" });

  // Provider form
  const [pName, setPName] = useState("");
  const [pSlug, setPSlug] = useState("");
  const [pGroup, setPGroup] = useState("Default");
  const [pKind, setPKind] = useState("openai_compatible");
  const [pColor, setPColor] = useState("blue");
  const [pIcon, setPIcon] = useState("server");
  const [pFavorite, setPFavorite] = useState(false);
  const [pSort, setPSort] = useState("0");
  const [pBaseUrl, setPBaseUrl] = useState("");
  const [pBackend, setPBackend] = useState("chat_completions");
  const [pApiKey, setPApiKey] = useState("");
  const [pEnvKey, setPEnvKey] = useState("");
  const [pNotes, setPNotes] = useState("");
  const [pWebsite, setPWebsite] = useState("");
  const [pDefCtx, setPDefCtx] = useState("");
  const [pDefTemp, setPDefTemp] = useState("");
  const [pShowAdvanced, setPShowAdvanced] = useState(false);

  // Custom model form
  const [mId, setMId] = useState("");
  const [mName, setMName] = useState("");
  const [mSlug, setMSlug] = useState("");
  const [mCtx, setMCtx] = useState("");
  const [slugTouched, setSlugTouched] = useState(false);

  // Defaults
  const [defaultModel, setDefaultModel] = useState("");
  const [effort, setEffort] = useState("");

  const load = useCallback(async () => {
    try {
      const s = await api.grokLoadCatalog();
      setState(s);
      setDefaultModel(s.default_model ?? "");
      setEffort(s.default_reasoning_effort ?? "");
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  const modelsByProvider = useMemo(() => {
    const map = new Map<string, ModelRow[]>();
    for (const m of state?.models ?? []) {
      const list = map.get(m.provider_id) ?? [];
      list.push(m);
      map.set(m.provider_id, list);
    }
    return map;
  }, [state?.models]);

  const enabledModels = useMemo(
    () => (state?.models ?? []).filter((m) => m.enabled),
    [state?.models],
  );

  const providersByGroup = useMemo(() => {
    const map = new Map<string, ProviderRow[]>();
    for (const p of state?.providers ?? []) {
      const g = p.group_name?.trim() || "Default";
      const list = map.get(g) ?? [];
      list.push(p);
      map.set(g, list);
    }
    // Favorites bubble: keep sort from backend (already favorite-first overall),
    // but group keys sorted with favorites-containing groups first-ish by name.
    return [...map.entries()].sort(([a], [b]) => a.localeCompare(b));
  }, [state?.providers]);

  const existingGroups = useMemo(() => {
    const set = new Set<string>();
    for (const p of state?.providers ?? []) {
      set.add(p.group_name?.trim() || "Default");
    }
    return [...set].sort((a, b) => a.localeCompare(b));
  }, [state?.providers]);

  function resetProviderForm() {
    setPName("");
    setPSlug("");
    setPGroup("Default");
    setPKind("openai_compatible");
    setPColor("blue");
    setPIcon("server");
    setPFavorite(false);
    setPSort("0");
    setPBaseUrl("");
    setPBackend("chat_completions");
    setPApiKey("");
    setPEnvKey("");
    setPNotes("");
    setPWebsite("");
    setPDefCtx("");
    setPDefTemp("");
    setPShowAdvanced(false);
  }

  function closeModal() {
    setModal({ kind: "none" });
    resetProviderForm();
    setMId("");
    setMName("");
    setMSlug("");
    setMCtx("");
    setMTemp("");
    setSlugTouched(false);
  }

  function openAddProvider() {
    closeModal();
    setModal({ kind: "add-provider" });
  }

  function openEditProvider(p: ProviderRow) {
    closeModal();
    setPName(p.name);
    setPSlug(p.slug ?? "");
    setPGroup(p.group_name ?? "Default");
    setPKind(p.kind || "openai_compatible");
    setPColor(p.color ?? "blue");
    setPIcon(p.icon || "server");
    setPFavorite(p.is_favorite);
    setPSort(String(p.sort_order ?? 0));
    setPBaseUrl(p.base_url);
    setPBackend(p.api_backend);
    setPApiKey("");
    setPEnvKey(p.env_key ?? "");
    setPNotes(p.notes ?? "");
    setPWebsite(p.website ?? "");
    setPDefCtx(p.default_context_window?.toString() ?? "");
    setPDefTemp(p.default_temperature?.toString() ?? "");
    setModal({ kind: "edit-provider", provider: p });
  }

  function providerPayload(isEdit: boolean) {
    return {
      id: isEdit && modal.kind === "edit-provider" ? modal.provider.id : undefined,
      name: pName.trim(),
      slug: pSlug.trim() || null,
      group_name: pGroup.trim() || "Default",
      kind: pKind,
      color: pColor || null,
      icon: pIcon,
      sort_order: pSort ? Number(pSort) : 0,
      is_favorite: pFavorite,
      base_url: pBaseUrl.trim(),
      api_backend: pBackend,
      api_key: pApiKey === "" ? (isEdit ? undefined : null) : pApiKey,
      env_key: pEnvKey || null,
      notes: pNotes || null,
      website: pWebsite || null,
      default_context_window: pDefCtx ? Number(pDefCtx) : null,
      default_temperature: pDefTemp ? Number(pDefTemp) : null,
    };
  }

  function colorDot(color: string | null | undefined) {
    const map: Record<string, string> = {
      blue: "#3b82f6",
      green: "#22c55e",
      amber: "#f59e0b",
      rose: "#f43f5e",
      violet: "#8b5cf6",
      zinc: "#a1a1aa",
    };
    const c = color && map[color] ? map[color] : color?.startsWith("#") ? color : map.blue;
    return (
      <span
        aria-hidden
        style={{
          width: 8,
          height: 8,
          borderRadius: 99,
          background: c,
          display: "inline-block",
          flexShrink: 0,
        }}
      />
    );
  }

  function providerIcon(icon: string) {
    const style = { width: 14, height: 14, opacity: 0.85 } as const;
    switch (icon) {
      case "openai":
      case "spark":
        return <Sparkles strokeWidth={2} style={style} />;
      case "local":
      case "proxy":
        return <Zap strokeWidth={2} style={style} />;
      default:
        return <Server strokeWidth={2} style={style} />;
    }
  }

  function openAddCustom(p: ProviderRow) {
    closeModal();
    setModal({ kind: "add-custom-model", provider: p });
  }

  function openEditModel(m: ModelRow) {
    closeModal();
    setMId(m.model_id);
    setMName(m.display_name ?? "");
    setMSlug(m.slug);
    setMCtx(m.context_window?.toString() ?? "");
    setMTemp(m.temperature?.toString() ?? "");
    setSlugTouched(true);
    setModal({ kind: "edit-model", model: m });
  }

  // ── actions ─────────────────────────────────────────────────────────

  async function saveProvider() {
    if (!pName.trim() || !pBaseUrl.trim()) {
      setError("Name and base URL are required");
      return;
    }
    setBusy("save-provider");
    setError(null);
    await yieldToPaint();
    try {
      const isEdit = modal.kind === "edit-provider";
      const payload = providerPayload(isEdit);
      const s = isEdit
        ? await api.grokUpdateProvider(payload)
        : await api.grokAddProvider(payload);
      setState(s);
      setOk(isEdit ? "Provider updated · config re-synced" : "Provider added");
      closeModal();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function toggleFavorite(p: ProviderRow) {
    setBusy(`fav-${p.id}`);
    try {
      setState(await api.grokToggleProviderFavorite(p.id, !p.is_favorite));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function removeProvider(p: ProviderRow) {
    if (
      !confirm(
        `Delete “${p.name}” and its models?`,
      )
    )
      return;
    setBusy(`del-${p.id}`);
    try {
      setState(await api.grokDeleteProvider(p.id));
      setOk(`Deleted ${p.name}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function testProvider(p: ProviderRow) {
    setBusy(`test-${p.id}`);
    setError(null);
    setOk(null);
    await yieldToPaint();
    try {
      const r = await api.grokTestProvider(p.id);
      // refresh catalog (updates last_test_* for optional chip) + toast
      const s = await api.grokLoadCatalog();
      setState(s);
      if (r.ok) setOk(`${p.name}: ${r.message}`);
      else setError(`${p.name}: ${r.message}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function dismissTestStatus(p: ProviderRow) {
    try {
      setState(await api.grokClearProviderTest(p.id));
    } catch (e) {
      setError(String(e));
    }
  }

  async function fetchProvider(p: ProviderRow) {
    setBusy(`fetch-${p.id}`);
    setError(null);
    setOk(null);
    await yieldToPaint();
    try {
      const r = await api.grokFetchProviderCatalog(p.id);
      const s = await api.grokLoadCatalog();
      setState(s);
      if (r.error) setError(r.error);
      else setOk(`${p.name}: ${r.count} model(s)`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function toggleModel(m: ModelRow) {
    setBusy(`tog-${m.id}`);
    setError(null);
    await yieldToPaint();
    try {
      const r = await api.grokToggleModel(m.id, !m.enabled);
      setState(r.catalog);
      setDefaultModel(r.catalog.default_model ?? "");
      setEffort(r.catalog.default_reasoning_effort ?? "");
      setOk(r.message);
      if (r.needs_first_confirm) setFirstSyncOpen(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  function toggleSelect(id: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function selectVisible(ids: string[]) {
    setSelected((prev) => {
      const next = new Set(prev);
      const allSelected = ids.length > 0 && ids.every((id) => next.has(id));
      if (allSelected) {
        for (const id of ids) next.delete(id);
      } else {
        for (const id of ids) next.add(id);
      }
      return next;
    });
  }

  async function bulkToggle(enabled: boolean) {
    const ids = [...selected];
    if (!ids.length) {
      setError("Select at least one model");
      return;
    }
    setBusy("bulk");
    setError(null);
    await yieldToPaint();
    try {
      const r = await api.grokBulkToggleModels(ids, enabled);
      setState(r.catalog);
      setDefaultModel(r.catalog.default_model ?? "");
      setEffort(r.catalog.default_reasoning_effort ?? "");
      setOk(r.message);
      setSelected(new Set());
      if (r.needs_first_confirm) setFirstSyncOpen(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function confirmFirstSync() {
    setBusy("first-sync");
    setError(null);
    await yieldToPaint();
    try {
      const r = await api.grokConfirmFirstSync();
      setState(r.catalog);
      setOk(r.message);
      setFirstSyncOpen(false);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function forceSync() {
    setBusy("force-sync");
    setError(null);
    await yieldToPaint();
    try {
      const r = await api.grokForceSyncToConfig();
      setState(r.catalog);
      setOk(r.message);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function saveCustomModel() {
    if (modal.kind !== "add-custom-model" && modal.kind !== "edit-model") return;
    if (!mId.trim()) {
      setError("Model id is required");
      return;
    }
    setBusy("save-model");
    setError(null);
    await yieldToPaint();
    try {
      if (modal.kind === "edit-model") {
        setState(
          await api.grokUpdateModel({
            id: modal.model.id,
            provider_id: modal.model.provider_id,
            slug: mSlug.trim() || modal.model.slug,
            model_id: mId.trim(),
            display_name: mName.trim() || mId.trim(),
            context_window: mCtx ? Number(mCtx) : null,
            temperature: mTemp === "" ? null : Number(mTemp),
          }),
        );
        setOk("Model updated");
      } else {
        setState(
          await api.grokAddCustomModel({
            provider_id: modal.provider.id,
            slug: mSlug.trim() || slugify(mId),
            model_id: mId.trim(),
            display_name: mName.trim() || mId.trim(),
            context_window: mCtx ? Number(mCtx) : null,
            temperature: mTemp === "" ? null : Number(mTemp),
            is_custom: true,
          }),
        );
        setOk("Custom model saved (off by default — toggle to enable)");
      }
      closeModal();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function removeModel(m: ModelRow) {
    if (!confirm(`Delete model “${m.model_id}” from Kuncen?`)) return;
    setBusy(`delm-${m.id}`);
    try {
      setState(await api.grokDeleteModel(m.id));
      setOk(`Deleted ${m.slug}`);
      if (modal.kind === "edit-model" && modal.model.id === m.id) closeModal();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function saveDefaults() {
    setBusy("defaults");
    try {
      const s = await api.grokSetCatalogDefaults(
        defaultModel || null,
        effort || null,
      );
      setState(s);
      setOk("Defaults saved");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  function filterModels(list: ModelRow[]): ModelRow[] {
    let out = list;
    if (filter === "enabled") out = out.filter((m) => m.enabled);
    if (filter === "disabled") out = out.filter((m) => !m.enabled);
    if (search.trim()) {
      const q = search.trim().toLowerCase();
      out = out.filter(
        (m) =>
          m.model_id.toLowerCase().includes(q) ||
          m.slug.toLowerCase().includes(q) ||
          (m.display_name ?? "").toLowerCase().includes(q),
      );
    }
    return out;
  }

  // ── render ──────────────────────────────────────────────────────────

  return (
    <div>
      <div className="toast-stack">
        <Toast message={error} onClose={() => setError(null)} />
        <Toast message={ok} kind="success" onClose={() => setOk(null)} />
      </div>

      {/* Defaults + summary */}
      <div className="panel">
        <div className="panel-header">
          <div>
            <div>
              <h2>Providers</h2>
              {state?.config_path ? (
                <div className="hint path" title={state.config_path}>
                  {state.config_path}
                </div>
              ) : null}
            </div>
          </div>
          <div className="btn-row">
            <button
              className="btn btn-sm"
              type="button"
              onClick={load}
              title="Reload catalog"
            >
              <RefreshCw strokeWidth={2} />
              Refresh
            </button>
            <button
              className="btn btn-primary btn-sm"
              type="button"
              onClick={openAddProvider}
            >
              <Plus strokeWidth={2} />
              Add provider
            </button>
          </div>
        </div>

        <div className="stats" style={{ marginBottom: 12 }}>
          <div className="stat">
            <div className="label">Providers</div>
            <div className="value">{state?.providers.length ?? 0}</div>
          </div>
          <div className="stat">
            <div className="label">In catalog</div>
            <div className="value">{state?.models.length ?? 0}</div>
          </div>
          <div className="stat">
            <div className="label">Enabled in config</div>
            <div className="value">{enabledModels.length}</div>
          </div>
          <div className="stat">
            <div className="label">Sync status</div>
            <div className="value small" style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
              {state?.sync?.state === "synced" && (
                <Badge variant="ok">synced</Badge>
              )}
              {state?.sync?.state === "drift" && (
                <Badge variant="warn">drift</Badge>
              )}
              {state?.sync?.state === "pending_first_sync" && (
                <Badge variant="warn">first sync</Badge>
              )}
              {!state?.sync && <Badge>…</Badge>}
            </div>
          </div>
        </div>

        {state?.sync && (
          <div
            style={{
              display: "flex",
              alignItems: "flex-start",
              justifyContent: "space-between",
              gap: 12,
              marginBottom: 12,
              padding: "10px 12px",
              borderRadius: "var(--radius-sm)",
              border: "1px solid var(--border)",
              background:
                state.sync.state === "synced"
                  ? "rgba(34,197,94,0.06)"
                  : "rgba(245,158,11,0.08)",
            }}
          >
            <div style={{ minWidth: 0, fontSize: 12, lineHeight: 1.45 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 550 }}>
                {state.sync.state === "synced" ? (
                  <CheckCircle2 strokeWidth={2} style={{ width: 14, height: 14 }} />
                ) : (
                  <AlertTriangle strokeWidth={2} style={{ width: 14, height: 14 }} />
                )}
                {state.sync.summary}
              </div>
              {(state.sync.only_in_db.length > 0 ||
                state.sync.only_in_config.length > 0 ||
                state.sync.field_mismatches.length > 0) && (
                <div className="muted" style={{ marginTop: 4 }}>
                  {state.sync.only_in_db.length > 0 && (
                    <div>DB only: {state.sync.only_in_db.slice(0, 6).join(", ")}{state.sync.only_in_db.length > 6 ? "…" : ""}</div>
                  )}
                  {state.sync.only_in_config.length > 0 && (
                    <div>Config only: {state.sync.only_in_config.slice(0, 6).join(", ")}{state.sync.only_in_config.length > 6 ? "…" : ""}</div>
                  )}
                  {state.sync.field_mismatches.slice(0, 3).map((m) => (
                    <div key={m}>{m}</div>
                  ))}
                </div>
              )}
            </div>
            <div className="btn-row" style={{ flexShrink: 0 }}>
              {state.sync.needs_first_confirm && (
                <button
                  className="btn btn-sm btn-primary"
                  type="button"
                  onClick={() => setFirstSyncOpen(true)}
                >
                  Review
                </button>
              )}
              {state.sync.sync_acknowledged && !state.sync.in_sync && (
                <button
                  type="button"
                  className={`btn btn-sm ${busy === "force-sync" ? "is-busy" : ""}`}
                  disabled={busy === "force-sync"}
                  onClick={forceSync}
                >
                  {busy === "force-sync" ? (
                    <Spinner size={13} />
                  ) : (
                    <GitCompareArrows strokeWidth={2} />
                  )}
                  {busy === "force-sync" ? "Syncing…" : "Sync to Grok"}
                </button>
              )}
            </div>
          </div>
        )}

        <div className="btn-row" style={{ flexWrap: "wrap", gap: 10 }}>
          <div className="field inline" style={{ margin: 0, gap: 6 }}>
            <label style={{ fontSize: 11 }}>Default</label>
            <select
              className="select"
              value={defaultModel}
              onChange={(e) => setDefaultModel(e.target.value)}
              style={{ minWidth: 160, padding: "4px 8px", fontSize: 12 }}
            >
              <option value="">— unset —</option>
              {enabledModels.map((m) => (
                <option key={m.id} value={m.slug}>
                  {m.display_name || m.slug}
                </option>
              ))}
            </select>
          </div>
          <div className="field inline" style={{ margin: 0, gap: 6 }}>
            <label style={{ fontSize: 11 }}>Effort</label>
            <select
              className="select"
              value={effort}
              onChange={(e) => setEffort(e.target.value)}
              style={{ minWidth: 100, padding: "4px 8px", fontSize: 12 }}
            >
              <option value="">—</option>
              <option value="low">low</option>
              <option value="medium">medium</option>
              <option value="high">high</option>
              <option value="xhigh">xhigh</option>
            </select>
          </div>
          <button
            className={`btn btn-sm btn-primary ${busy === "defaults" ? "is-busy" : ""}`}
            type="button"
            onClick={saveDefaults}
            disabled={busy === "defaults"}
          >
            {busy === "defaults" && <Spinner size={12} />}
            {busy === "defaults" ? "Saving…" : "Save defaults"}
          </button>
        </div>
      </div>

      {/* Toolbar */}
      <div className="panel">
        <div className="btn-row" style={{ marginBottom: 12 }}>
          <div
            className="field"
            style={{ flex: 1, margin: 0, minWidth: 160, position: "relative" }}
          >
            <Search
              strokeWidth={2}
              style={{
                position: "absolute",
                left: 10,
                top: 10,
                width: 14,
                height: 14,
                opacity: 0.45,
                pointerEvents: "none",
              }}
            />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter models…"
              style={{ paddingLeft: 30 }}
            />
          </div>
          <div className="btn-row">
            {(["all", "enabled", "disabled"] as const).map((f) => (
              <button
                key={f}
                type="button"
                className={`btn btn-sm ${filter === f ? "btn-primary" : ""}`}
                onClick={() => setFilter(f)}
              >
                {f}
              </button>
            ))}
          </div>
        </div>

        {selected.size > 0 && (
          <div
            className="btn-row"
            style={{
              marginBottom: 12,
              padding: "8px 10px",
              borderRadius: "var(--radius-sm)",
              border: "1px solid var(--border)",
              background: "var(--bg-soft)",
            }}
          >
            <span className="muted" style={{ fontSize: 12, marginRight: 4 }}>
              {selected.size} selected
            </span>
            <button
              className={`btn btn-sm btn-primary ${busy === "bulk" ? "is-busy" : ""}`}
              type="button"
              disabled={busy === "bulk"}
              onClick={() => bulkToggle(true)}
            >
              {busy === "bulk" && <Spinner size={12} />}
              Enable
            </button>
            <button
              className={`btn btn-sm ${busy === "bulk" ? "is-busy" : ""}`}
              type="button"
              disabled={busy === "bulk"}
              onClick={() => bulkToggle(false)}
            >
              Disable
            </button>
            <button
              className="btn btn-sm btn-ghost"
              type="button"
              onClick={() => setSelected(new Set())}
            >
              Clear
            </button>
          </div>
        )}

        {!state?.providers.length ? (
          <div className="empty">
            <div className="empty-icon">
              <Server strokeWidth={1.5} />
            </div>
            <div className="empty-title">No providers yet</div>
            <div className="empty-desc">
              Add an endpoint, fetch models, then enable what you need.
            </div>
            <button
              className="btn btn-primary"
              type="button"
              style={{ marginTop: 12 }}
              onClick={openAddProvider}
            >
              <Plus strokeWidth={2} />
              Add provider
            </button>
          </div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 18 }}>
            {providersByGroup.map(([group, providers]) => (
              <div key={group}>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 8,
                    marginBottom: 8,
                    fontSize: 11,
                    fontWeight: 600,
                    letterSpacing: "0.04em",
                    textTransform: "uppercase",
                    color: "var(--text-muted)",
                  }}
                >
                  <span>{group}</span>
                  <span className="muted" style={{ fontWeight: 500, textTransform: "none" }}>
                    {providers.length} provider{providers.length === 1 ? "" : "s"}
                  </span>
                </div>
                <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
                  {providers.map((p) => {
                    const models = filterModels(modelsByProvider.get(p.id) ?? []);
                    const isCollapsed = collapsed[p.id];
                    const testing = busy === `test-${p.id}`;
                    const fetching = busy === `fetch-${p.id}`;

                    return (
                      <div key={p.id} className="provider-card">
                        <div className="provider-card-header">
                          <button
                            type="button"
                            className="btn-ghost"
                            style={{
                              display: "flex",
                              alignItems: "flex-start",
                              gap: 8,
                              flex: 1,
                              minWidth: 0,
                              textAlign: "left",
                              padding: 0,
                              border: "none",
                              background: "transparent",
                              cursor: "pointer",
                            }}
                            onClick={() =>
                              setCollapsed((c) => ({ ...c, [p.id]: !c[p.id] }))
                            }
                          >
                            {isCollapsed ? (
                              <ChevronRight
                                strokeWidth={2}
                                style={{ width: 16, height: 16, marginTop: 2, flexShrink: 0 }}
                              />
                            ) : (
                              <ChevronDown
                                strokeWidth={2}
                                style={{ width: 16, height: 16, marginTop: 2, flexShrink: 0 }}
                              />
                            )}
                            <div style={{ minWidth: 0 }}>
                              <div
                                className="provider-card-title"
                                style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}
                              >
                                {colorDot(p.color)}
                                {providerIcon(p.icon)}
                                <span>{p.name}</span>
                                {p.is_favorite && (
                                  <Star
                                    strokeWidth={2}
                                    style={{ width: 12, height: 12, color: "var(--warning)", fill: "var(--warning)" }}
                                  />
                                )}
                                <Badge variant="accent">
                                  {p.enabled_count}/{p.model_count}
                                </Badge>
                                <Badge>{p.kind.replace(/_/g, " ")}</Badge>
                              </div>
                              <div className="provider-card-meta">
                                {p.slug ? `${p.slug} · ` : ""}
                                {p.base_url}
                                {p.has_api_key ? " · key" : ""}
                                {p.env_key ? ` · env:${p.env_key}` : ""}
                                {` · ${p.api_backend}`}
                              </div>
                              {p.last_test_msg && (
                                <div
                                  className={`status-chip ${p.last_test_ok ? "ok" : "err"}`}
                                  onClick={(e) => e.stopPropagation()}
                                  onKeyDown={(e) => e.stopPropagation()}
                                >
                                  <span className="status-chip-text" title={p.last_test_msg}>
                                    {p.last_test_msg}
                                  </span>
                                  <IconButton
                                    label="Dismiss test status"
                                    size="sm"
                                    icon={<X strokeWidth={2} />}
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      dismissTestStatus(p);
                                    }}
                                  />
                                </div>
                              )}
                            </div>
                          </button>

                          <div className="row-actions">
                            <button
                              className="btn btn-sm btn-ghost"
                              type="button"
                              title={p.is_favorite ? "Unfavorite" : "Favorite"}
                              disabled={busy === `fav-${p.id}`}
                              onClick={() => toggleFavorite(p)}
                            >
                              <Star
                                strokeWidth={2}
                                style={
                                  p.is_favorite
                                    ? { color: "var(--warning)", fill: "var(--warning)" }
                                    : undefined
                                }
                              />
                            </button>
                            <button
                              className={`btn btn-sm ${testing ? "is-busy" : ""}`}
                              type="button"
                              title="Test connection"
                              disabled={testing || fetching}
                              onClick={() => testProvider(p)}
                            >
                              {testing ? (
                                <Spinner size={13} label="Testing" />
                              ) : (
                                <Activity strokeWidth={2} />
                              )}
                              {testing ? "Testing…" : "Test"}
                            </button>
                            <button
                              className={`btn btn-sm ${fetching ? "is-busy" : ""}`}
                              type="button"
                              title="Fetch models into catalog"
                              disabled={fetching || testing}
                              onClick={() => fetchProvider(p)}
                            >
                              {fetching ? (
                                <Spinner size={13} label="Fetching" />
                              ) : (
                                <Download strokeWidth={2} />
                              )}
                              {fetching ? "Fetching…" : "Fetch"}
                            </button>
                            <button
                              className="btn btn-sm"
                              type="button"
                              onClick={() => openEditProvider(p)}
                            >
                              <Pencil strokeWidth={2} />
                            </button>
                            <button
                              className="btn btn-sm btn-primary"
                              type="button"
                              title="Add custom model"
                              onClick={() => openAddCustom(p)}
                            >
                              <Plus strokeWidth={2} />
                            </button>
                            <button
                              className="btn btn-sm btn-danger"
                              type="button"
                              onClick={() => removeProvider(p)}
                            >
                              <Trash2 strokeWidth={2} />
                            </button>
                          </div>
                        </div>

                        {!isCollapsed && (
                          <div className="provider-card-body">
                            {models.length === 0 ? (
                              <div className="muted" style={{ fontSize: 12 }}>
                                {p.model_count === 0
                                  ? "No models yet. Click Fetch to pull the catalog, or + for a custom id."
                                  : "No models match this filter."}
                              </div>
                            ) : (
                              <>
                              <div className="btn-row" style={{ marginBottom: 8 }}>
                                <button
                                  className="btn btn-sm btn-ghost"
                                  type="button"
                                  onClick={() =>
                                    selectVisible(models.map((m) => m.id))
                                  }
                                >
                                  {models.every((m) => selected.has(m.id))
                                    ? "Deselect visible"
                                    : "Select visible"}
                                </button>
                              </div>
                              <div className="list">
                                {models.map((m) => (
                                  <div className="list-row" key={m.id}>
                                    <label
                                      style={{
                                        display: "flex",
                                        alignItems: "center",
                                        gap: 10,
                                        minWidth: 0,
                                        flex: 1,
                                        cursor: "pointer",
                                      }}
                                    >
                                      <input
                                        type="checkbox"
                                        checked={selected.has(m.id)}
                                        onChange={() => toggleSelect(m.id)}
                                        style={{ flexShrink: 0 }}
                                      />
                                      <div className="list-main">
                                        <strong>
                                          {m.display_name || m.model_id}{" "}
                                          {m.enabled && (
                                            <Badge variant="ok">in config</Badge>
                                          )}{" "}
                                          {m.is_custom && <Badge>custom</Badge>}{" "}
                                          {state.default_model === m.slug && (
                                            <Badge variant="accent">default</Badge>
                                          )}
                                        </strong>
                                        <div className="sub mono">
                                          {m.slug}
                                          {` · ${m.model_id}`}
                                          {m.context_window
                                            ? ` · ctx ${m.context_window.toLocaleString()}`
                                            : ""}
                                          {m.temperature != null
                                            ? ` · t ${m.temperature}`
                                            : ""}
                                          {` · ${m.source}`}
                                        </div>
                                      </div>
                                    </label>
                                    <div className="row-actions">
                                      {m.enabled && (
                                        <button
                                          className="btn btn-sm btn-ghost"
                                          type="button"
                                          title="Set as default"
                                          onClick={() => {
                                            setDefaultModel(m.slug);
                                          }}
                                        >
                                          <Star strokeWidth={2} />
                                        </button>
                                      )}
                                      <button
                                        className={`toggle ${m.enabled ? "on" : ""} ${busy === `tog-${m.id}` ? "is-busy" : ""}`}
                                        type="button"
                                        title={
                                          m.enabled
                                            ? "Disable in Grok"
                                            : "Enable in Grok"
                                        }
                                        disabled={busy === `tog-${m.id}`}
                                        onClick={() => toggleModel(m)}
                                      />
                                      <button
                                        className="btn btn-sm"
                                        type="button"
                                        onClick={() => openEditModel(m)}
                                      >
                                        <Pencil strokeWidth={2} />
                                      </button>
                                      <button
                                        className="btn btn-sm btn-danger"
                                        type="button"
                                        onClick={() => removeModel(m)}
                                      >
                                        <Trash2 strokeWidth={2} />
                                      </button>
                                    </div>
                                  </div>
                                ))}
                              </div>
                              </>
                            )}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* ── Modal: Add / Edit provider ─────────────────────────────────── */}
      <Modal
        open={modal.kind === "add-provider" || modal.kind === "edit-provider"}
        onClose={closeModal}
        title={
          modal.kind === "edit-provider" ? "Edit provider" : "Add provider"
        }
        size="lg"
        footer={
          <>
            {modal.kind === "edit-provider" && (
              <button
                className={`btn btn-sm ${busy === `test-${modal.provider.id}` ? "is-busy" : ""}`}
                type="button"
                style={{ marginRight: "auto" }}
                disabled={busy === `test-${modal.provider.id}`}
                onClick={() => testProvider(modal.provider)}
              >
                {busy === `test-${modal.provider.id}` ? (
                  <Spinner size={13} />
                ) : (
                  <Activity strokeWidth={2} />
                )}
                {busy === `test-${modal.provider.id}` ? "Testing…" : "Test"}
              </button>
            )}
            <button className="btn btn-ghost" type="button" onClick={closeModal}>
              Cancel
            </button>
            <button
              type="button"
              onClick={saveProvider}
              className={`btn btn-primary ${busy === "save-provider" ? "is-busy" : ""}`}
              disabled={busy === "save-provider"}
            >
              {busy === "save-provider" && <Spinner size={13} />}
              {busy === "save-provider" ? "Saving…" : "Save provider"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field">
            <label>Name</label>
            <input
              value={pName}
              onChange={(e) => {
                setPName(e.target.value);
                if (!pSlug) setPSlug(slugify(e.target.value));
              }}
              placeholder="Local proxy :20127"
            />
          </div>
          <div className="field">
            <label>Slug</label>
            <input
              value={pSlug}
              onChange={(e) => setPSlug(e.target.value)}
              placeholder="local-proxy"
              className="mono"
            />
          </div>
          <div className="field">
            <label>Group</label>
            <input
              list="provider-groups"
              value={pGroup}
              onChange={(e) => setPGroup(e.target.value)}
              placeholder="Local / Work / Cloud"
            />
            <datalist id="provider-groups">
              {existingGroups.map((g) => (
                <option key={g} value={g} />
              ))}
              <option value="Local" />
              <option value="Work" />
              <option value="Cloud" />
            </datalist>
          </div>
          <div className="field">
            <label>Kind</label>
            <select value={pKind} onChange={(e) => setPKind(e.target.value)}>
              <option value="openai_compatible">OpenAI compatible</option>
              <option value="anthropic">Anthropic</option>
              <option value="proxy">Proxy / gateway</option>
              <option value="local">Local</option>
              <option value="custom">Custom</option>
            </select>
          </div>
          <div className="field full">
            <label>Base URL</label>
            <input
              value={pBaseUrl}
              onChange={(e) => setPBaseUrl(e.target.value)}
              placeholder="http://localhost:20127/v1"
            />
          </div>
          <div className="field">
            <label>API backend</label>
            <select
              value={pBackend}
              onChange={(e) => setPBackend(e.target.value)}
            >
              <option value="chat_completions">chat_completions</option>
              <option value="responses">responses</option>
              <option value="messages">messages</option>
            </select>
          </div>
          <div className="field">
            <label>Env key</label>
            <input
              value={pEnvKey}
              onChange={(e) => setPEnvKey(e.target.value)}
              placeholder="OPENAI_API_KEY"
            />
          </div>
          <div className="field full">
            <label>
              API key{" "}
              {modal.kind === "edit-provider" && modal.provider.has_api_key
                ? "(blank = keep)"
                : ""}
            </label>
            <input
              type="password"
              value={pApiKey}
              onChange={(e) => setPApiKey(e.target.value)}
              placeholder="sk-…"
              autoComplete="off"
            />
          </div>

          <div className="field full">
            <button
              className="btn btn-ghost btn-sm"
              type="button"
              onClick={() => setPShowAdvanced((v) => !v)}
              style={{ alignSelf: "flex-start", paddingLeft: 0 }}
            >
              {pShowAdvanced ? "▾" : "▸"} Appearance & defaults
            </button>
          </div>

          {pShowAdvanced && (
            <>
              <div className="field">
                <label>Color</label>
                <select value={pColor} onChange={(e) => setPColor(e.target.value)}>
                  <option value="blue">blue</option>
                  <option value="green">green</option>
                  <option value="amber">amber</option>
                  <option value="rose">rose</option>
                  <option value="violet">violet</option>
                  <option value="zinc">zinc</option>
                </select>
              </div>
              <div className="field">
                <label>Icon</label>
                <select value={pIcon} onChange={(e) => setPIcon(e.target.value)}>
                  <option value="server">server</option>
                  <option value="local">local</option>
                  <option value="proxy">proxy</option>
                  <option value="openai">openai</option>
                  <option value="spark">spark</option>
                </select>
              </div>
              <div className="field">
                <label>Sort order</label>
                <input
                  value={pSort}
                  onChange={(e) => setPSort(e.target.value)}
                  inputMode="numeric"
                />
              </div>
              <div className="field inline" style={{ paddingTop: 22 }}>
                <button
                  className={`toggle ${pFavorite ? "on" : ""}`}
                  type="button"
                  onClick={() => setPFavorite((v) => !v)}
                />
                <label>Favorite</label>
              </div>
              <div className="field">
                <label>Default context window</label>
                <input
                  value={pDefCtx}
                  onChange={(e) => setPDefCtx(e.target.value)}
                  placeholder="optional"
                  inputMode="numeric"
                />
              </div>
              <div className="field">
                <label>Default temperature</label>
                <input
                  value={pDefTemp}
                  onChange={(e) => setPDefTemp(e.target.value)}
                  placeholder="optional"
                  inputMode="decimal"
                />
              </div>
              <div className="field full">
                <label>Website</label>
                <input
                  value={pWebsite}
                  onChange={(e) => setPWebsite(e.target.value)}
                  placeholder="https://…"
                />
              </div>
              <div className="field full">
                <label>Notes</label>
                <textarea
                  value={pNotes}
                  onChange={(e) => setPNotes(e.target.value)}
                  placeholder="Internal notes for this provider"
                  rows={3}
                />
              </div>
            </>
          )}
        </div>
      </Modal>

      {/* ── Modal: custom / edit model ─────────────────────────────────── */}
      <Modal
        open={
          modal.kind === "add-custom-model" || modal.kind === "edit-model"
        }
        onClose={closeModal}
        title={
          modal.kind === "edit-model" ? "Edit model" : "Add custom model"
        }
        description={
          modal.kind === "add-custom-model"
            ? `Saved to ${modal.provider.name} catalog (off until you toggle)`
            : modal.kind === "edit-model"
              ? modal.model.provider_name ?? undefined
              : undefined
        }
        size="md"
        footer={
          <>
            {modal.kind === "edit-model" && (
              <button
                className="btn btn-danger"
                type="button"
                style={{ marginRight: "auto" }}
                onClick={() => removeModel(modal.model)}
              >
                <Trash2 strokeWidth={2} />
                Delete
              </button>
            )}
            <button className="btn btn-ghost" type="button" onClick={closeModal}>
              Cancel
            </button>
            <button
              type="button"
              onClick={saveCustomModel}
              className={`btn btn-primary ${busy === "save-model" ? "is-busy" : ""}`}
              disabled={busy === "save-model" || !mId.trim()}
            >
              {busy === "save-model" && <Spinner size={13} />}
              {busy === "save-model" ? "Saving…" : "Save"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field full">
            <label>Model id (API)</label>
            <input
              value={mId}
              onChange={(e) => {
                setMId(e.target.value);
                if (!slugTouched) setMSlug(slugify(e.target.value));
                if (!mName) setMName(e.target.value);
              }}
              placeholder="gpt-4o / my-custom-id"
            />
          </div>
          <div className="field">
            <label>Display name</label>
            <input
              value={mName}
              onChange={(e) => setMName(e.target.value)}
            />
          </div>
          <div className="field">
            <label>Slug</label>
            <input
              value={mSlug}
              onChange={(e) => {
                setSlugTouched(true);
                setMSlug(e.target.value);
              }}
              placeholder="auto"
              className="mono"
            />
            <span className="field-hint">Config key</span>
          </div>
          <div className="field">
            <label>Context window</label>
            <input
              value={mCtx}
              onChange={(e) => setMCtx(e.target.value)}
              placeholder="optional · overrides provider"
              inputMode="numeric"
            />
          </div>
          <div className="field">
            <label>Temperature</label>
            <input
              value={mTemp}
              onChange={(e) => setMTemp(e.target.value)}
              placeholder="optional · overrides provider"
              inputMode="decimal"
            />
          </div>
        </div>
      </Modal>

      {/* First sync confirmation */}
      <Modal
        open={firstSyncOpen}
        onClose={() => setFirstSyncOpen(false)}
        title="Apply to Grok?"
        description="Enabled models will be written to Grok config. A backup is created first."
        size="md"
        footer={
          <>
            <button
              className="btn btn-ghost"
              type="button"
              onClick={() => setFirstSyncOpen(false)}
            >
              Later
            </button>
            <button
              type="button"
              className={`btn btn-primary ${busy === "first-sync" ? "is-busy" : ""}`}
              disabled={busy === "first-sync"}
              onClick={confirmFirstSync}
            >
              {busy === "first-sync" && <Spinner size={13} />}
              {busy === "first-sync" ? "Applying…" : "Apply"}
            </button>
          </>
        }
      >
        <div style={{ fontSize: 12, lineHeight: 1.5 }}>
          <p style={{ marginTop: 0, marginBottom: 0 }}>
            {state?.sync?.db_enabled_count ?? 0} enabled ·{" "}
            {state?.sync?.config_model_count ?? 0} currently in config
            {!!state?.sync?.only_in_db?.length &&
              ` · +${state.sync.only_in_db.length} new`}
            {!!state?.sync?.only_in_config?.length &&
              ` · −${state.sync.only_in_config.length} removed`}
          </p>
        </div>
      </Modal>
    </div>
  );
}
