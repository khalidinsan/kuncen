import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Boxes,
  ChevronDown,
  ChevronRight,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Server,
  Trash2,
} from "lucide-react";
import { Badge } from "../components/Badge";
import { IconButton } from "../components/IconButton";
import { Modal } from "../components/Modal";
import { Spinner } from "../components/Spinner";
import { Toast } from "../components/Toast";
import type {
  GlobalModel,
  GlobalModelInput,
  GlobalModelsState,
  GlobalProvider,
  GlobalProviderInput,
} from "../lib/types";

type ProviderForm = {
  name: string;
  slug: string;
  group_name: string;
  kind: string;
  endpoint: string;
  api_backend: string;
  api_key: string;
  env_key: string;
  auth_mode: string;
  default_context_window: string;
  default_temperature: string;
  website: string;
  notes: string;
};

type ModelForm = {
  model_id: string;
  display_name: string;
  description: string;
  context_window: string;
  max_tokens: string;
  temperature: string;
  reasoning: "" | "true" | "false";
  input_modes: string;
  thinking: string;
};

type Editor =
  | { kind: "closed" }
  | { kind: "provider"; provider: GlobalProvider | null }
  | { kind: "model"; provider: GlobalProvider; model: GlobalModel | null };

const EMPTY_PROVIDER: ProviderForm = {
  name: "",
  slug: "",
  group_name: "Default",
  kind: "openai_compatible",
  endpoint: "",
  api_backend: "chat_completions",
  api_key: "",
  env_key: "",
  auth_mode: "",
  default_context_window: "",
  default_temperature: "",
  website: "",
  notes: "",
};

const EMPTY_MODEL: ModelForm = {
  model_id: "",
  display_name: "",
  description: "",
  context_window: "",
  max_tokens: "",
  temperature: "",
  reasoning: "",
  input_modes: "",
  thinking: "",
};

function optionalNumber(value: string, label: string): number | null {
  if (!value.trim()) return null;
  const number = Number(value);
  if (!Number.isFinite(number) || number < 0) {
    throw new Error(`${label} must be a non-negative number`);
  }
  return number;
}

function listForEditor(value: string | null): string {
  if (!value) return "";
  try {
    const parsed: unknown = JSON.parse(value);
    return Array.isArray(parsed) && parsed.every((item) => typeof item === "string")
      ? parsed.join(", ")
      : value;
  } catch {
    return value;
  }
}

function listForSave(value: string): string | null {
  const items = value
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
  return items.length ? JSON.stringify(items) : null;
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

function modelSummary(model: GlobalModel): string {
  const values = [model.model_id];
  if (model.context_window) values.push(`ctx ${model.context_window.toLocaleString()}`);
  if (model.max_tokens) values.push(`max ${model.max_tokens.toLocaleString()}`);
  if (model.reasoning === true) values.push("reasoning");
  return values.join(" · ");
}

export function ModelsPage() {
  const [state, setState] = useState<GlobalModelsState | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [editor, setEditor] = useState<Editor>({ kind: "closed" });
  const [providerForm, setProviderForm] = useState<ProviderForm>(EMPTY_PROVIDER);
  const [modelForm, setModelForm] = useState<ModelForm>(EMPTY_MODEL);

  async function load(quiet = false) {
    if (!quiet) setLoading(true);
    setError(null);
    try {
      const next = await invoke<GlobalModelsState>("global_models_load", {
        profile: null,
      });
      setState(next);
    } catch (reason) {
      setError(String(reason));
    } finally {
      if (!quiet) setLoading(false);
    }
  }

  useEffect(() => {
    void load();
  }, []);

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

  function closeEditor() {
    if (mutationPending) return;
    setEditor({ kind: "closed" });
    setProviderForm(EMPTY_PROVIDER);
    setModelForm(EMPTY_MODEL);
  }

  function openProvider(provider: GlobalProvider | null) {
    setProviderForm(
      provider
        ? {
            name: provider.name,
            slug: provider.slug,
            group_name: provider.group_name ?? "Default",
            kind: provider.kind,
            endpoint: provider.base_url ?? "",
            api_backend: provider.api_backend ?? "chat_completions",
            api_key: "",
            env_key: provider.env_key ?? "",
            auth_mode: provider.auth_mode ?? "",
            default_context_window: provider.default_context_window?.toString() ?? "",
            default_temperature: provider.default_temperature?.toString() ?? "",
            website: provider.website ?? "",
            notes: provider.notes ?? "",
          }
        : EMPTY_PROVIDER,
    );
    setEditor({ kind: "provider", provider });
  }

  function openModel(provider: GlobalProvider, model: GlobalModel | null) {
    setModelForm(
      model
        ? {
            model_id: model.model_id,
            display_name: model.display_name ?? "",
            description: model.description ?? "",
            context_window: model.context_window?.toString() ?? "",
            max_tokens: model.max_tokens?.toString() ?? "",
            temperature: model.temperature?.toString() ?? "",
            reasoning:
              model.reasoning == null ? "" : model.reasoning ? "true" : "false",
            input_modes: listForEditor(model.input_modes),
            thinking: listForEditor(model.thinking),
          }
        : EMPTY_MODEL,
    );
    setEditor({ kind: "model", provider, model });
  }

  async function saveProvider() {
    if (editor.kind !== "provider" || !providerForm.name.trim()) return;
    setBusy("save-provider");
    setError(null);
    setOk(null);
    try {
      const input: GlobalProviderInput = {
        id: editor.provider?.id,
        name: providerForm.name.trim(),
        slug: providerForm.slug.trim() || null,
        group_name: providerForm.group_name.trim() || null,
        kind: providerForm.kind,
        icon: editor.provider?.icon ?? "server",
        color: editor.provider?.color ?? null,
        sort_order: editor.provider?.sort_order ?? 0,
        is_favorite: editor.provider?.is_favorite ?? false,
        base_url: providerForm.endpoint.trim() || null,
        api_backend: providerForm.api_backend.trim() || null,
        env_key: providerForm.env_key.trim() || null,
        auth_mode: providerForm.auth_mode.trim() || null,
        notes: providerForm.notes.trim() || null,
        default_context_window: optionalNumber(
          providerForm.default_context_window,
          "Default context window",
        ),
        default_temperature: optionalNumber(
          providerForm.default_temperature,
          "Default temperature",
        ),
        website: providerForm.website.trim() || null,
        extra_headers_json: editor.provider?.extra_headers_json ?? null,
        extra_json: editor.provider?.extra_json ?? null,
      };
      if (providerForm.api_key) input.api_key = providerForm.api_key;
      const next = await invoke<GlobalModelsState>("global_models_save_provider", {
        input,
      });
      setState(next);
      setEditor({ kind: "closed" });
      setProviderForm(EMPTY_PROVIDER);
      setOk(editor.provider ? `Updated ${providerForm.name}` : `Added ${providerForm.name}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function saveModel() {
    if (editor.kind !== "model" || !modelForm.model_id.trim()) return;
    setBusy("save-model");
    setError(null);
    setOk(null);
    try {
      const input: GlobalModelInput = {
        id: editor.model?.id,
        provider_id: editor.provider.id,
        model_id: modelForm.model_id.trim(),
        display_name: modelForm.display_name.trim() || null,
        description: modelForm.description.trim() || null,
        context_window: optionalNumber(modelForm.context_window, "Context window"),
        max_tokens: optionalNumber(modelForm.max_tokens, "Maximum output tokens"),
        temperature: optionalNumber(modelForm.temperature, "Temperature"),
        reasoning:
          modelForm.reasoning === "" ? null : modelForm.reasoning === "true",
        input_modes: listForSave(modelForm.input_modes),
        thinking: listForSave(modelForm.thinking),
        is_custom: editor.model?.is_custom ?? true,
        source: editor.model?.source ?? "catalog",
        extra_json: editor.model?.extra_json ?? null,
      };
      const next = await invoke<GlobalModelsState>("global_models_save_model", {
        input,
      });
      setState(next);
      setEditor({ kind: "closed" });
      setModelForm(EMPTY_MODEL);
      setOk(editor.model ? `Updated ${modelForm.model_id}` : `Added ${modelForm.model_id}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function deleteProvider(provider: GlobalProvider) {
    if (!confirm(`Remove “${provider.name}” and its models from the global catalog?`)) {
      return;
    }
    setBusy(`delete-provider:${provider.id}`);
    setError(null);
    setOk(null);
    try {
      const next = await invoke<GlobalModelsState>("global_models_delete_provider", {
        id: provider.id,
      });
      setState(next);
      setOk(`Removed ${provider.name}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  async function deleteModel(model: GlobalModel) {
    if (!confirm(`Remove “${model.display_name || model.model_id}” from the global catalog?`)) {
      return;
    }
    setBusy(`delete-model:${model.id}`);
    setError(null);
    setOk(null);
    try {
      const next = await invoke<GlobalModelsState>("global_models_delete_model", {
        id: model.id,
      });
      setState(next);
      setOk(`Removed ${model.display_name || model.model_id}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="main">
      <header className="main-header">
        <div className="main-title">
          <Boxes size={16} strokeWidth={1.75} aria-hidden />
          <div>
            <h1>Models</h1>
            <p>Shared catalog — manage definitions here. Enable per CLI in each tool.</p>
          </div>
        </div>
        <div className="btn-row">
          <button
            className="btn btn-sm"
            type="button"
            onClick={() => void load()}
            disabled={loading || mutationPending}
          >
            {loading ? <Spinner size={13} label="Refreshing models" /> : <RefreshCw />}
            {loading ? "Refreshing…" : "Refresh"}
          </button>
        </div>
      </header>

      <div className="content">
        <div className="toast-stack">
          <Toast message={error} onClose={() => setError(null)} />
          <Toast message={ok} kind="success" onClose={() => setOk(null)} />
        </div>

        {state?.errors.length ? (
          <div className="error-banner" role="alert" style={{ marginBottom: 12 }}>
            Some sources could not be refreshed: {state.errors.join(" · ")}
          </div>
        ) : null}

        <section className="panel" aria-labelledby="model-catalog-heading">
          <div className="panel-header">
            <div>
              <h2 id="model-catalog-heading">Providers</h2>
              <div className="hint">
                {state ? `${state.providers.length} providers · ${state.models.length} models` : "Loading sources…"}
                {" — enable models per CLI from each tool's Models tab."}
              </div>
            </div>
            <button
              className="btn btn-primary btn-sm"
              type="button"
              onClick={() => openProvider(null)}
              disabled={mutationPending || loading}
            >
              <Plus />
              Add provider
            </button>
          </div>
          <div className="field">
            <label className="sr-only" htmlFor="models-search">Search models</label>
            <div style={{ position: "relative" }}>
              <Search
                size={14}
                strokeWidth={2}
                aria-hidden
                style={{ position: "absolute", left: 10, top: 10, color: "var(--text-dim)" }}
              />
              <input
                id="models-search"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                placeholder="Search provider, model, or endpoint…"
                style={{ paddingLeft: 32 }}
              />
            </div>
          </div>
        </section>

        {loading && !state ? (
          <div className="empty" aria-live="polite">
            <Spinner label="Loading global model catalog" />
            <div className="empty-title">Loading model catalog…</div>
          </div>
        ) : !state ? (
          <div className="empty">
            <div className="empty-icon"><Server /></div>
            <div className="empty-title">Catalog unavailable</div>
            <div className="empty-desc">Fix the error above, then refresh the catalog.</div>
            <button className="btn" type="button" onClick={() => void load()}>
              <RefreshCw /> Retry
            </button>
          </div>
        ) : !visibleProviders.length ? (
          <div className="empty">
            <div className="empty-icon"><Search /></div>
            <div className="empty-title">No matching models</div>
            <div className="empty-desc">Try a provider name, model ID, or clear the search.</div>
          </div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            {visibleProviders.map(({ provider, models }) => {
              const isCollapsed = !search.trim() && !!collapsed[provider.id];
              return (
                <section className="provider-card" key={provider.id} aria-labelledby={`provider-${provider.id}`}>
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
                        <div className="provider-card-title" id={`provider-${provider.id}`}>
                          {provider.name} <Badge>{provider.kind.replace(/_/g, " ")}</Badge>
                        </div>
                        <div className="provider-card-meta" title={provider.base_url ?? undefined}>
                          {provider.base_url || provider.slug}
                          {provider.api_backend ? ` · ${provider.api_backend}` : ""}
                          {provider.env_key ? ` · env:${provider.env_key}` : ""}
                          {` · ${models.length} model${models.length === 1 ? "" : "s"}`}
                        </div>
                        {provider.has_api_key ? <Badge variant="ok">key configured</Badge> : null}
                      </div>
                    </div>
                    <div className="row-actions">
                      <IconButton
                        label={`Edit ${provider.name}`}
                        size="sm"
                        icon={<Pencil />}
                        onClick={() => openProvider(provider)}
                        disabled={mutationPending}
                      />
                      <button
                        className="btn btn-primary btn-sm"
                        type="button"
                        onClick={() => openModel(provider, null)}
                        disabled={mutationPending}
                      >
                        <Plus /> Model
                      </button>
                      <IconButton
                        label={`Delete ${provider.name}`}
                        size="sm"
                        variant="danger"
                        icon={<Trash2 />}
                        onClick={() => void deleteProvider(provider)}
                        disabled={mutationPending}
                      />
                    </div>
                  </div>

                  {!isCollapsed ? (
                    <div className="provider-card-body">
                      {!models.length ? (
                        <div className="muted" style={{ padding: 8 }}>
                          {search.trim()
                            ? "No models under this provider match the search."
                            : "No models yet. Add one to make it available to CLI adapters."}
                        </div>
                      ) : (
                        models.map((model) => (
                          <div className="list-row" key={model.id}>
                            <div className="list-main">
                              <strong>{model.display_name || model.model_id}</strong>{" "}
                              {model.reasoning === true ? <Badge>reasoning</Badge> : null}{" "}
                              {model.is_custom ? <Badge>custom</Badge> : null}
                              <div className="sub mono" title={modelSummary(model)}>
                                {modelSummary(model)}
                              </div>
                            </div>
                            <div className="row-actions">
                              <IconButton
                                label={`Edit ${model.display_name || model.model_id}`}
                                size="sm"
                                icon={<Pencil />}
                                onClick={() => openModel(provider, model)}
                                disabled={mutationPending}
                              />
                              <IconButton
                                label={`Delete ${model.display_name || model.model_id}`}
                                size="sm"
                                variant="danger"
                                icon={<Trash2 />}
                                onClick={() => void deleteModel(model)}
                                disabled={mutationPending}
                              />
                            </div>
                          </div>
                        ))
                      )}
                    </div>
                  ) : null}
                </section>
              );
            })}
          </div>
        )}
      </div>

      <Modal
        open={editor.kind === "provider"}
        onClose={closeEditor}
        title={editor.kind === "provider" && editor.provider ? `Edit ${editor.provider.name}` : "Add provider"}
        description="Canonical provider details shared by both CLI adapters."
        size="lg"
        closeOnBackdrop={!mutationPending}
        closeOnEscape={!mutationPending}
        footer={
          <>
            <button className="btn btn-ghost" type="button" onClick={closeEditor} disabled={mutationPending}>
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={() => void saveProvider()}
              disabled={mutationPending || !providerForm.name.trim()}
            >
              {busy === "save-provider" ? <Spinner size={13} label="Saving provider" /> : null}
              {busy === "save-provider" ? "Saving…" : "Save provider"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field">
            <label htmlFor="models-provider-name">Name</label>
            <input
              id="models-provider-name"
              value={providerForm.name}
              onChange={(event) => setProviderForm({ ...providerForm, name: event.target.value })}
              placeholder="Provider name"
            />
          </div>
          <div className="field">
            <label htmlFor="models-provider-slug">Slug</label>
            <input
              id="models-provider-slug"
              className="mono"
              value={providerForm.slug}
              onChange={(event) => setProviderForm({ ...providerForm, slug: event.target.value })}
              placeholder="provider-slug"
            />
          </div>
          <div className="field">
            <label htmlFor="models-provider-group">Group</label>
            <input
              id="models-provider-group"
              value={providerForm.group_name}
              onChange={(event) => setProviderForm({ ...providerForm, group_name: event.target.value })}
              placeholder="Default"
            />
          </div>
          <div className="field">
            <label htmlFor="models-provider-kind">Kind</label>
            <select
              id="models-provider-kind"
              value={providerForm.kind}
              onChange={(event) => setProviderForm({ ...providerForm, kind: event.target.value })}
            >
              <option value="openai_compatible">OpenAI compatible</option>
              <option value="anthropic">Anthropic</option>
              <option value="local">Local</option>
              <option value="proxy">Proxy / gateway</option>
              <option value="custom">Custom</option>
            </select>
          </div>
          <div className="field full">
            <label htmlFor="models-provider-endpoint">Endpoint</label>
            <input
              id="models-provider-endpoint"
              className="mono"
              type="url"
              value={providerForm.endpoint}
              onChange={(event) => setProviderForm({ ...providerForm, endpoint: event.target.value })}
              placeholder="https://api.example.com/v1"
            />
          </div>
          <div className="field">
            <label htmlFor="models-provider-backend">API backend</label>
            <select
              id="models-provider-backend"
              value={providerForm.api_backend}
              onChange={(event) => setProviderForm({ ...providerForm, api_backend: event.target.value })}
            >
              <option value="chat_completions">chat_completions</option>
              <option value="responses">responses</option>
              <option value="messages">messages</option>
            </select>
          </div>
          <div className="field">
            <label htmlFor="models-provider-auth-mode">Authentication</label>
            <select
              id="models-provider-auth-mode"
              value={providerForm.auth_mode}
              onChange={(event) => setProviderForm({ ...providerForm, auth_mode: event.target.value })}
            >
              <option value="">Adapter default</option>
              <option value="api_key">API key</option>
              <option value="bearer">Bearer token</option>
              <option value="none">None</option>
            </select>
          </div>
          <div className="field">
            <label htmlFor="models-provider-env-key">Environment key</label>
            <input
              id="models-provider-env-key"
              className="mono"
              value={providerForm.env_key}
              onChange={(event) => setProviderForm({ ...providerForm, env_key: event.target.value })}
              placeholder="PROVIDER_API_KEY"
            />
          </div>
          <div className="field">
            <label htmlFor="models-provider-api-key">
              {editor.kind === "provider" && editor.provider?.has_api_key
                ? "Replace configured API key"
                : "API key (optional)"}
            </label>
            <input
              id="models-provider-api-key"
              className="mono"
              type="password"
              autoComplete="new-password"
              value={providerForm.api_key}
              onChange={(event) => setProviderForm({ ...providerForm, api_key: event.target.value })}
              placeholder={
                editor.kind === "provider" && editor.provider?.has_api_key
                  ? "Configured — leave blank to keep"
                  : "Not configured"
              }
            />
            <span className="field-hint">Existing secrets are never displayed.</span>
          </div>
          <div className="field">
            <label htmlFor="models-provider-context">Default context window</label>
            <input
              id="models-provider-context"
              inputMode="numeric"
              value={providerForm.default_context_window}
              onChange={(event) => setProviderForm({ ...providerForm, default_context_window: event.target.value })}
              placeholder="128000"
            />
          </div>
          <div className="field">
            <label htmlFor="models-provider-temperature">Default temperature</label>
            <input
              id="models-provider-temperature"
              inputMode="decimal"
              value={providerForm.default_temperature}
              onChange={(event) => setProviderForm({ ...providerForm, default_temperature: event.target.value })}
              placeholder="0.7"
            />
          </div>
          <div className="field full">
            <label htmlFor="models-provider-website">Website</label>
            <input
              id="models-provider-website"
              type="url"
              value={providerForm.website}
              onChange={(event) => setProviderForm({ ...providerForm, website: event.target.value })}
              placeholder="https://example.com"
            />
          </div>
          <div className="field full">
            <label htmlFor="models-provider-notes">Notes</label>
            <textarea
              id="models-provider-notes"
              value={providerForm.notes}
              onChange={(event) => setProviderForm({ ...providerForm, notes: event.target.value })}
              placeholder="Optional catalog notes"
            />
          </div>
        </div>
      </Modal>

      <Modal
        open={editor.kind === "model"}
        onClose={closeEditor}
        title={editor.kind === "model" && editor.model ? `Edit ${editor.model.display_name || editor.model.model_id}` : "Add model"}
        description={editor.kind === "model" ? `Provider: ${editor.provider.name}` : undefined}
        size="lg"
        closeOnBackdrop={!mutationPending}
        closeOnEscape={!mutationPending}
        footer={
          <>
            <button className="btn btn-ghost" type="button" onClick={closeEditor} disabled={mutationPending}>
              Cancel
            </button>
            <button
              className="btn btn-primary"
              type="button"
              onClick={() => void saveModel()}
              disabled={mutationPending || !modelForm.model_id.trim()}
            >
              {busy === "save-model" ? <Spinner size={13} label="Saving model" /> : null}
              {busy === "save-model" ? "Saving…" : "Save model"}
            </button>
          </>
        }
      >
        <div className="form-grid">
          <div className="field">
            <label htmlFor="models-model-id">Model ID</label>
            <input
              id="models-model-id"
              className="mono"
              value={modelForm.model_id}
              onChange={(event) => setModelForm({ ...modelForm, model_id: event.target.value })}
              placeholder="model-id"
            />
          </div>
          <div className="field">
            <label htmlFor="models-model-name">Display name</label>
            <input
              id="models-model-name"
              value={modelForm.display_name}
              onChange={(event) => setModelForm({ ...modelForm, display_name: event.target.value })}
              placeholder="Model name"
            />
          </div>
          <div className="field full">
            <label htmlFor="models-model-description">Description</label>
            <textarea
              id="models-model-description"
              value={modelForm.description}
              onChange={(event) => setModelForm({ ...modelForm, description: event.target.value })}
              placeholder="What this model is best suited for"
            />
          </div>
          <div className="field">
            <label htmlFor="models-model-context">Context window</label>
            <input
              id="models-model-context"
              inputMode="numeric"
              value={modelForm.context_window}
              onChange={(event) => setModelForm({ ...modelForm, context_window: event.target.value })}
              placeholder="128000"
            />
          </div>
          <div className="field">
            <label htmlFor="models-model-max-tokens">Maximum output tokens</label>
            <input
              id="models-model-max-tokens"
              inputMode="numeric"
              value={modelForm.max_tokens}
              onChange={(event) => setModelForm({ ...modelForm, max_tokens: event.target.value })}
              placeholder="8192"
            />
          </div>
          <div className="field">
            <label htmlFor="models-model-temperature">Temperature</label>
            <input
              id="models-model-temperature"
              inputMode="decimal"
              value={modelForm.temperature}
              onChange={(event) => setModelForm({ ...modelForm, temperature: event.target.value })}
              placeholder="Adapter default"
            />
          </div>
          <div className="field">
            <label htmlFor="models-model-reasoning">Reasoning</label>
            <select
              id="models-model-reasoning"
              value={modelForm.reasoning}
              onChange={(event) =>
                setModelForm({
                  ...modelForm,
                  reasoning: event.target.value as ModelForm["reasoning"],
                })
              }
            >
              <option value="">Unspecified</option>
              <option value="true">Supported</option>
              <option value="false">Not supported</option>
            </select>
          </div>
          <div className="field full">
            <label htmlFor="models-model-input">Input modes</label>
            <input
              id="models-model-input"
              value={modelForm.input_modes}
              onChange={(event) => setModelForm({ ...modelForm, input_modes: event.target.value })}
              placeholder="text, image"
            />
            <span className="field-hint">Comma-separated values.</span>
          </div>
          <div className="field full">
            <label htmlFor="models-model-thinking">Thinking modes</label>
            <input
              id="models-model-thinking"
              value={modelForm.thinking}
              onChange={(event) => setModelForm({ ...modelForm, thinking: event.target.value })}
              placeholder="low, medium, high"
            />
            <span className="field-hint">Comma-separated values.</span>
          </div>
        </div>
      </Modal>
    </div>
  );
}
