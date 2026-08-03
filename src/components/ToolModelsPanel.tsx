import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, ChevronRight, RefreshCw, Search } from "lucide-react";
import { Badge, type BadgeVariant } from "./Badge";
import { IconButton } from "./IconButton";
import { Spinner } from "./Spinner";
import { Toast } from "./Toast";
import type {
  CatalogToolId,
  GlobalModel,
  GlobalModelBinding,
  GlobalModelsState,
} from "../lib/types";
import type { OmpOverview } from "../adapters/omp/OverviewTab";

function statusPresentation(status: string | null | undefined): {
  label: string;
  variant: BadgeVariant;
} {
  switch (status?.toLowerCase()) {
    case "synced":
      return { label: "Synced", variant: "ok" };
    case "drift":
      return { label: "Drift", variant: "warn" };
    case "unavailable":
      return { label: "Unavailable", variant: "danger" };
    default:
      return {
        label: status ? status.replace(/_/g, " ") : "Unavailable",
        variant: status ? "warn" : "off",
      };
  }
}

function StatusBadge({ status }: { status: string | null | undefined }) {
  const presentation = statusPresentation(status);
  return <Badge variant={presentation.variant}>{presentation.label}</Badge>;
}

function bindingFor(
  model: GlobalModel,
  tool: CatalogToolId,
): GlobalModelBinding | null {
  return model.bindings.find((binding) => binding.tool === tool) ?? null;
}

function modelSearchText(model: GlobalModel): string {
  return [
    model.model_id,
    model.display_name,
    model.description,
    model.provider_name,
    model.provider_slug,
  ]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
}

type Props = {
  tool: CatalogToolId;
};

export function ToolModelsPanel({ tool }: Props) {
  const toolLabel = tool === "grok" ? "Grok" : "OMP";
  const [state, setState] = useState<GlobalModelsState | null>(null);
  const [overview, setOverview] = useState<OmpOverview | null>(null);
  const [profile, setProfile] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});

  async function load(selectedProfile: string | null, quiet = false) {
    if (!quiet) setLoading(true);
    setError(null);
    try {
      const next = await invoke<GlobalModelsState>("global_models_load", {
        profile: selectedProfile,
      });
      setState(next);
    } catch (reason) {
      setError(String(reason));
    } finally {
      if (!quiet) setLoading(false);
    }
  }

  useEffect(() => {
    let cancelled = false;
    async function start() {
      let initialProfile: string | null = null;
      if (tool === "omp") {
        try {
          const nextOverview = await invoke<OmpOverview>("omp_overview", {
            profile: null,
          });
          if (cancelled) return;
          setOverview(nextOverview);
          initialProfile =
            nextOverview.active_profile || nextOverview.profiles[0] || null;
          setProfile(initialProfile);
        } catch (reason) {
          if (!cancelled) {
            setError(`OMP profiles could not be loaded: ${String(reason)}`);
          }
        }
      }
      if (!cancelled) await load(initialProfile);
    }
    void start();
    return () => {
      cancelled = true;
    };
  }, [tool]);

  const modelsByProvider = useMemo(() => {
    const grouped = new Map<string, GlobalModel[]>();
    for (const model of state?.models ?? []) {
      const models = grouped.get(model.provider_id) ?? [];
      models.push(model);
      grouped.set(model.provider_id, models);
    }
    return grouped;
  }, [state?.models]);

  const visibleProviders = useMemo(() => {
    const query = search.trim().toLowerCase();
    return (state?.providers ?? [])
      .map((provider) => {
        const models = modelsByProvider.get(provider.id) ?? [];
        if (!query) return { provider, models };
        const providerMatches = [
          provider.name,
          provider.slug,
          provider.base_url,
          provider.api_backend,
        ]
          .filter(Boolean)
          .join(" ")
          .toLowerCase()
          .includes(query);
        return {
          provider,
          models: providerMatches
            ? models
            : models.filter((model) => modelSearchText(model).includes(query)),
        };
      })
      .filter(({ models, provider }) => {
        if (!query) return true;
        return (
          models.length > 0 ||
          [provider.name, provider.slug]
            .filter(Boolean)
            .join(" ")
            .toLowerCase()
            .includes(query)
        );
      });
  }, [modelsByProvider, search, state?.providers]);

  const mutationPending = busy !== null;
  const enabledCount = (state?.models ?? []).filter(
    (model) => bindingFor(model, tool)?.enabled,
  ).length;

  async function toggle(model: GlobalModel, enabled: boolean) {
    setBusy(`toggle:${model.id}`);
    setError(null);
    setOk(null);
    try {
      const next = await invoke<GlobalModelsState>("global_models_set_tool_enabled", {
        modelId: model.id,
        tool,
        enabled,
        profile,
      });
      setState(next);
      setOk(`${enabled ? "Enabled" : "Disabled"} ${model.model_id} for ${toolLabel}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function setDefault(modelId: string) {
    setBusy("default");
    setError(null);
    setOk(null);
    try {
      const next = await invoke<GlobalModelsState>("global_models_set_default", {
        modelId: modelId || null,
        tool,
        profile,
      });
      setState(next);
      setOk(`${toolLabel} default updated`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function sync() {
    setBusy("sync");
    setError(null);
    setOk(null);
    try {
      const next = await invoke<GlobalModelsState>("global_models_sync_tool", {
        tool,
        profile,
      });
      setState(next);
      setOk(`${toolLabel} adapter synchronized`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function changeProfile(nextProfile: string) {
    setProfile(nextProfile);
    await load(nextProfile);
  }

  const configuredDefault = state?.defaults[tool] ?? null;
  const defaultModel = (state?.models ?? []).find((model) => {
    const binding = bindingFor(model, tool);
    return (
      binding?.is_default ||
      (configuredDefault != null &&
        binding?.external_selector === configuredDefault)
    );
  });
  const defaultValue = defaultModel?.id ?? "";
  const choices = (state?.models ?? []).filter(
    (model) => bindingFor(model, tool)?.enabled || model.id === defaultValue,
  );

  return (
    <div className="content">
      <div className="toast-stack">
        <Toast message={error} onClose={() => setError(null)} />
        <Toast message={ok} kind="success" onClose={() => setOk(null)} />
      </div>

      <section className="panel" aria-labelledby="tool-models-heading">
        <div className="panel-header">
          <div>
            <h2 id="tool-models-heading">Models for {toolLabel}</h2>
            <div className="hint">
              Enable catalog models for {toolLabel} here, then sync its adapter.
            </div>
          </div>
          <button
            className="btn btn-sm"
            type="button"
            onClick={() => void sync()}
            disabled={mutationPending || loading || !state}
          >
            {busy === "sync" ? (
              <Spinner size={12} label={`Syncing ${toolLabel}`} />
            ) : (
              <RefreshCw />
            )}
            {busy === "sync" ? "Syncing…" : `Sync ${toolLabel}`}
          </button>
        </div>
        <div className="split">
          {tool === "omp" ? (
            <div className="field inline">
              <label htmlFor="tool-models-omp-profile">OMP profile</label>
              <select
                id="tool-models-omp-profile"
                className="select"
                value={profile ?? ""}
                onChange={(event) => void changeProfile(event.target.value)}
                disabled={loading || mutationPending}
                aria-label="OMP profile for model bindings"
              >
                {!overview?.profiles.length && <option value="">Default profile</option>}
                {overview?.profiles.map((item) => (
                  <option key={item} value={item}>
                    {item}
                  </option>
                ))}
              </select>
            </div>
          ) : null}
          <div className="field">
            <label htmlFor={`tool-models-default-${tool}`}>Default model</label>
            <select
              id={`tool-models-default-${tool}`}
              value={defaultValue}
              onChange={(event) => void setDefault(event.target.value)}
              disabled={mutationPending || loading || !state}
            >
              <option value="">No default</option>
              {choices.map((model) => (
                <option key={model.id} value={model.id}>
                  {model.provider_slug}/{model.display_name || model.model_id}
                </option>
              ))}
            </select>
            {!choices.length ? (
              <span className="field-hint">Enable a model for {toolLabel} first.</span>
            ) : null}
          </div>
        </div>
        <div className="provider-card-meta">
          {enabledCount} of {state?.models.length ?? 0} catalog models enabled for{" "}
          {toolLabel}
        </div>
      </section>

      <div className="field">
        <label className="sr-only" htmlFor={`tool-models-search-${tool}`}>
          Search models
        </label>
        <div style={{ position: "relative" }}>
          <Search
            size={14}
            strokeWidth={2}
            aria-hidden
            style={{ position: "absolute", left: 10, top: 10, color: "var(--text-dim)" }}
          />
          <input
            id={`tool-models-search-${tool}`}
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Search provider or model…"
            style={{ paddingLeft: 32 }}
          />
        </div>
      </div>

      {loading && !state ? (
        <div className="empty" aria-live="polite">
          <Spinner label={`Loading models for ${toolLabel}`} />
          <div className="empty-title">Loading models…</div>
        </div>
      ) : !state ? (
        <div className="empty">
          <div className="empty-title">Catalog unavailable</div>
          <div className="empty-desc">Fix the error above, then refresh.</div>
          <button className="btn" type="button" onClick={() => void load(profile)}>
            <RefreshCw /> Retry
          </button>
        </div>
      ) : !visibleProviders.length ? (
        <div className="empty">
          <div className="empty-title">
            {search.trim() ? "No matching models" : "No models in the catalog"}
          </div>
          <div className="empty-desc">
            {search.trim()
              ? "Try a provider name or model ID."
              : "Add models from the Catalog page first."}
          </div>
        </div>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          {visibleProviders.map(({ provider, models }) => {
            const isCollapsed = !search.trim() && !!collapsed[provider.id];
            const enabledInCard = models.filter(
              (model) => bindingFor(model, tool)?.enabled,
            ).length;
            return (
              <section
                className="provider-card"
                key={provider.id}
                aria-labelledby={`tool-models-provider-${provider.id}`}
              >
                <div className="provider-card-header">
                  <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
                    <IconButton
                      label={`${isCollapsed ? "Expand" : "Collapse"} ${provider.name}`}
                      size="sm"
                      aria-expanded={!isCollapsed}
                      icon={isCollapsed ? <ChevronRight /> : <ChevronDown />}
                      onClick={() =>
                        setCollapsed((current) => ({
                          ...current,
                          [provider.id]: !current[provider.id],
                        }))
                      }
                    />
                    <div style={{ minWidth: 0 }}>
                      <div
                        className="provider-card-title"
                        id={`tool-models-provider-${provider.id}`}
                      >
                        {provider.name} <Badge>{provider.kind.replace(/_/g, " ")}</Badge>
                      </div>
                      <div
                        className="provider-card-meta"
                        title={provider.base_url ?? undefined}
                      >
                        {provider.base_url || provider.slug}
                        {` · ${models.length} model${models.length === 1 ? "" : "s"}`}
                        {` · ${enabledInCard} enabled for ${toolLabel}`}
                      </div>
                    </div>
                  </div>
                </div>
                {!isCollapsed ? (
                  <div className="provider-card-body">
                    {!models.length ? (
                      <div className="muted" style={{ padding: 8 }}>
                        {search.trim()
                          ? "No models under this provider match the search."
                          : "No models yet. Add one from the Catalog page, then enable it here."}
                      </div>
                    ) : (
                      models.map((model) => {
                        const binding = bindingFor(model, tool);
                        const enabled = binding?.enabled ?? false;
                        const pendingKey = `toggle:${model.id}`;
                        return (
                          <div className="list-row" key={model.id}>
                            <div className="list-main">
                              <strong>{model.display_name || model.model_id}</strong>{" "}
                              {model.reasoning === true ? <Badge>reasoning</Badge> : null}{" "}
                              {model.is_custom ? <Badge>custom</Badge> : null}
                              {binding?.is_default ? (
                                <Badge variant="accent">Default</Badge>
                              ) : null}
                              <div className="sub mono" title={model.model_id}>
                                {model.model_id}
                                {model.context_window
                                  ? ` · ctx ${model.context_window.toLocaleString()}`
                                  : ""}
                                {model.max_tokens
                                  ? ` · max ${model.max_tokens.toLocaleString()}`
                                  : ""}
                              </div>
                            </div>
                            <div className="row-actions">
                              <span title={binding?.last_sync_error ?? undefined}>
                                <StatusBadge status={binding?.status} />
                              </span>
                              <button
                                className={`toggle ${enabled ? "on" : ""} ${busy === pendingKey ? "is-busy" : ""}`}
                                type="button"
                                role="switch"
                                aria-checked={enabled}
                                aria-label={`${enabled ? "Disable" : "Enable"} ${model.display_name || model.model_id} for ${toolLabel}`}
                                title={`${enabled ? "Disable" : "Enable"} for ${toolLabel}`}
                                onClick={() => void toggle(model, !enabled)}
                                disabled={mutationPending || loading}
                              />
                            </div>
                          </div>
                        );
                      })
                    )}
                  </div>
                ) : null}
              </section>
            );
          })}
        </div>
      )}
    </div>
  );
}
