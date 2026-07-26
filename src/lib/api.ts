import { invoke } from "@tauri-apps/api/core";
import type {
  BulkToggleResult,
  CatalogState,
  ConnectionTestResult,
  GrokOverview,
  InstructionsState,
  InstructionFile,
  McpState,
  McpUpsert,
  ModelInput,
  ProviderInput,
  RemoteModelsResult,
  SyncWriteResult,
  ToggleResult,
  ToolInfo,
  UiPrefs,
} from "./types";

export const api = {
  listTools: () => invoke<ToolInfo[]>("list_tools"),

  grokOverview: (runInspect = false) =>
    invoke<GrokOverview>("grok_overview", { runInspect }),

  grokReadRaw: () => invoke<string>("grok_read_raw_config"),
  grokWriteRaw: (content: string) =>
    invoke<void>("grok_write_raw_config", { content }),

  // Catalog (SQLite)
  grokLoadCatalog: () => invoke<CatalogState>("grok_load_catalog"),
  grokAddProvider: (input: ProviderInput) =>
    invoke<CatalogState>("grok_add_provider", { input }),
  grokUpdateProvider: (input: ProviderInput) =>
    invoke<CatalogState>("grok_update_provider_db", { input }),
  grokDeleteProvider: (id: string) =>
    invoke<CatalogState>("grok_delete_provider", { id }),
  grokAddCustomModel: (input: ModelInput) =>
    invoke<CatalogState>("grok_add_custom_model", { input }),
  grokUpdateModel: (input: ModelInput) =>
    invoke<CatalogState>("grok_update_model_db", { input }),
  grokDeleteModel: (id: string) =>
    invoke<CatalogState>("grok_delete_model_db", { id }),
  grokToggleModel: (id: string, enabled: boolean) =>
    invoke<ToggleResult>("grok_toggle_model", { id, enabled }),
  grokBulkToggleModels: (ids: string[], enabled: boolean) =>
    invoke<BulkToggleResult>("grok_bulk_toggle_models", { ids, enabled }),
  grokConfirmFirstSync: () =>
    invoke<SyncWriteResult>("grok_confirm_first_sync"),
  grokForceSyncToConfig: () =>
    invoke<SyncWriteResult>("grok_force_sync_to_config"),
  grokFetchProviderCatalog: (providerId: string) =>
    invoke<RemoteModelsResult>("grok_fetch_provider_catalog", { providerId }),
  grokTestProvider: (providerId: string) =>
    invoke<ConnectionTestResult>("grok_test_provider", { providerId }),
  grokClearProviderTest: (providerId: string) =>
    invoke<CatalogState>("grok_clear_provider_test", { providerId }),
  grokSetCatalogDefaults: (defaultModel?: string | null, effort?: string | null) =>
    invoke<CatalogState>("grok_set_catalog_defaults", {
      default: defaultModel ?? null,
      effort: effort ?? null,
    }),
  grokToggleProviderFavorite: (id: string, favorite: boolean) =>
    invoke<CatalogState>("grok_toggle_provider_favorite", { id, favorite }),
  grokTestConnection: (baseUrl: string, apiKey?: string | null) =>
    invoke<ConnectionTestResult>("grok_test_connection", {
      baseUrl,
      apiKey: apiKey ?? null,
    }),
  grokFetchRemoteModels: (baseUrl: string, apiKey?: string | null) =>
    invoke<RemoteModelsResult>("grok_fetch_remote_models", {
      baseUrl,
      apiKey: apiKey ?? null,
    }),

  // MCP
  grokLoadMcp: () => invoke<McpState>("grok_load_mcp"),
  grokUpsertMcp: (input: McpUpsert) =>
    invoke<McpState>("grok_upsert_mcp", { input }),
  grokDeleteMcp: (name: string) =>
    invoke<McpState>("grok_delete_mcp", { name }),
  grokSetMcpEnabled: (name: string, enabled: boolean) =>
    invoke<McpState>("grok_set_mcp_enabled", { name, enabled }),
  grokImportMcp: (name: string) =>
    invoke<McpState>("grok_import_mcp", { name }),

  // UI
  grokLoadUi: () => invoke<UiPrefs>("grok_load_ui"),
  grokSaveUi: (update: Partial<UiPrefs>) =>
    invoke<UiPrefs>("grok_save_ui", { update }),

  // Instructions
  grokLoadInstructions: (projectCwd?: string | null, includeContent = false) =>
    invoke<InstructionsState>("grok_load_instructions", {
      projectCwd: projectCwd ?? null,
      includeContent,
    }),
  grokReadInstruction: (path: string) =>
    invoke<InstructionFile>("grok_read_instruction", { path }),
  grokWriteInstruction: (path: string, content: string) =>
    invoke<InstructionFile>("grok_write_instruction", { path, content }),
  grokCreateGlobalRule: (name: string, content: string) =>
    invoke<InstructionFile>("grok_create_global_rule", { name, content }),
};
