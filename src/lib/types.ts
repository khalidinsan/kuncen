export type ToolInfo = {
  id: string;
  name: string;
  description: string;
  home_dir: string;
  config_path: string;
  available: boolean;
};

// ── Catalog (SQLite) ────────────────────────────────────────────────

export type ProviderRow = {
  id: string;
  tool: string;
  name: string;
  slug: string | null;
  group_name: string | null;
  kind: string;
  color: string | null;
  icon: string;
  sort_order: number;
  is_favorite: boolean;
  base_url: string;
  api_backend: string;
  has_api_key: boolean;
  api_key: string | null;
  env_key: string | null;
  notes: string | null;
  default_context_window: number | null;
  default_temperature: number | null;
  website: string | null;
  extra_headers_json: string | null;
  last_tested_at: string | null;
  last_test_ok: boolean | null;
  last_test_msg: string | null;
  last_fetched_at: string | null;
  model_count: number;
  enabled_count: number;
  created_at: string;
  updated_at: string;
};

export type ModelRow = {
  id: string;
  provider_id: string;
  tool: string;
  slug: string;
  model_id: string;
  display_name: string | null;
  description: string | null;
  context_window: number | null;
  temperature: number | null;
  is_custom: boolean;
  enabled: boolean;
  source: string;
  created_at: string;
  updated_at: string;
  provider_name: string | null;
  provider_base_url: string | null;
};

export type SyncStatus = {
  state: "synced" | "drift" | "pending_first_sync" | "error" | string;
  in_sync: boolean;
  needs_first_confirm: boolean;
  sync_acknowledged: boolean;
  db_enabled_count: number;
  config_model_count: number;
  only_in_db: string[];
  only_in_config: string[];
  field_mismatches: string[];
  summary: string;
};

export type CatalogState = {
  providers: ProviderRow[];
  models: ModelRow[];
  db_path: string;
  config_path: string;
  default_model: string | null;
  default_reasoning_effort: string | null;
  sync: SyncStatus;
};

export type ToggleResult = {
  model: ModelRow;
  config_synced: boolean;
  needs_first_confirm: boolean;
  message: string;
  catalog: CatalogState;
};

export type BulkToggleResult = {
  changed: number;
  enabled: boolean;
  config_synced: boolean;
  needs_first_confirm: boolean;
  message: string;
  catalog: CatalogState;
};

export type SyncWriteResult = {
  wrote: boolean;
  needs_first_confirm: boolean;
  message: string;
  catalog: CatalogState;
};

export type ProviderInput = {
  id?: string | null;
  tool?: string | null;
  name: string;
  slug?: string | null;
  group_name?: string | null;
  kind?: string | null;
  color?: string | null;
  icon?: string | null;
  sort_order?: number | null;
  is_favorite?: boolean | null;
  base_url: string;
  api_backend?: string | null;
  api_key?: string | null;
  env_key?: string | null;
  notes?: string | null;
  default_context_window?: number | null;
  default_temperature?: number | null;
  website?: string | null;
  extra_headers_json?: string | null;
};

export type ModelInput = {
  id?: string | null;
  provider_id: string;
  tool?: string | null;
  slug: string;
  model_id: string;
  display_name?: string | null;
  description?: string | null;
  context_window?: number | null;
  temperature?: number | null;
  is_custom?: boolean | null;
  source?: string | null;
};

export type RemoteModel = {
  id: string;
  owned_by?: string | null;
  created?: number | null;
};

export type RemoteModelsResult = {
  models: RemoteModel[];
  error?: string | null;
  base_url: string;
  count: number;
};

export type ConnectionTestResult = {
  ok: boolean;
  latency_ms: number;
  status_code: number | null;
  model_count: number | null;
  message: string;
  base_url: string;
};

// ── MCP / UI / Instructions (unchanged surface) ─────────────────────

export type McpServer = {
  name: string;
  transport: string;
  command: string | null;
  args: string[];
  url: string | null;
  enabled: boolean;
  config_enabled: boolean | null;
  in_disabled_list: boolean;
  startup_timeout_sec: number | null;
  tool_timeout_sec: number | null;
  env: Record<string, string>;
  headers: Record<string, string>;
  source: string;
  source_path: string | null;
  editable: boolean;
  status: string;
  status_detail: string | null;
};

export type McpState = {
  servers: McpServer[];
  disabled: string[];
  config_path: string;
  sources_note: string;
};

export type McpUpsert = {
  name: string;
  transport: string;
  command?: string | null;
  args?: string[] | null;
  url?: string | null;
  enabled?: boolean | null;
  startup_timeout_sec?: number | null;
  tool_timeout_sec?: number | null;
  env?: Record<string, string> | null;
  headers?: Record<string, string> | null;
};

export type UiPrefs = {
  theme: string | null;
  yolo: boolean | null;
  compact_mode: boolean | null;
  permission_mode: string | null;
  simple_mode: boolean | null;
  vim_mode: boolean | null;
  screen_mode: string | null;
  max_thoughts_width: number | null;
  show_thinking_blocks: boolean | null;
  config_path: string;
};

export type InstructionFile = {
  path: string;
  name: string;
  scope: string;
  exists: boolean;
  size_bytes: number;
  content: string | null;
};

export type InstructionsState = {
  global_rules_dir: string;
  global: InstructionFile[];
  project_cwd: string | null;
  project: InstructionFile[];
};

export type GrokOverview = {
  home_dir: string;
  config_path: string;
  config_exists: boolean;
  default_model: string | null;
  model_count: number;
  mcp_count: number;
  mcp_enabled_count: number;
  ui_permission_mode: string | null;
  ui_yolo: boolean | null;
  global_rules_count: number;
  inspect_text: string | null;
  inspect_error: string | null;
  grok_version: string | null;
};

export type GrokTab =
  | "overview"
  | "models"
  | "mcp"
  | "instructions"
  | "ui"
  | "raw";
