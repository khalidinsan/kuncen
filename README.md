# kuncén

**kuncén** (*juru kunci*) — desktop settings hub for AI coding CLIs.

The acute accent marks Sundanese pronunciation: soft final **-én**, not a hard English “-en”. Sibling spirit to **Badami** (diskusi). kuncén holds the keys: models, MCP, instructions, UI prefs.

> Grok first. Architecture is multi-tool ready (Claude / Codex / … later).

[![CI](https://github.com/khalidinsan/kuncen/actions/workflows/ci.yml/badge.svg)](https://github.com/khalidinsan/kuncen/actions/workflows/ci.yml)
[![Release](https://github.com/khalidinsan/kuncen/actions/workflows/release.yml/badge.svg)](https://github.com/khalidinsan/kuncen/actions/workflows/release.yml)

## Stack

- **Tauri 2** + **React** + **TypeScript**
- Rust backend edits `~/.grok/config.toml` with `toml_edit` (format-preserving) + timestamped `.bak` backups
- SQLite catalog (`~/.kuncen/kuncen.db`) as source of truth for providers/models
- Auto-updater via GitHub Releases (`latest.json` + minisign)

## Global catalog + OMP adapter (v0.2)

Models and MCP are top-level **Catalog** pages, shared by every CLI adapter. SQLite is the canonical source of truth; adapter bindings store per-tool selectors, enabled/default state, config fields, and sync status.

| Page / tab | Reads / writes |
|------------|----------------|
| Catalog → Models | CRUD for the shared provider/model catalog (no per-CLI controls) |
| Catalog → MCP | CRUD for the shared MCP server catalog; configurable central MCP directory (`mcp-paths.json` servers auto-import, default `~/Documents/Code/MCP`, overridable in-app, `mcp.central_dir` setting, or `KUNCEN_MCP_HOME`) |
| Grok → Models / MCP | enable catalog entries for Grok, set default model, sync the Grok config |
| OMP → Models / MCP | enable catalog entries for OMP (per profile), set default model, sync OMP config |
| OMP → Overview | binary, version, profile, agent dir, counts |
| OMP → Settings | `omp config list/get/set/reset` bridge (curated + all schema keys) |
| OMP → Tools & Safety | approval mode, per-tool policies, tool toggles, bash rules, limits |
| OMP → Context | `AGENTS.md` / `RULES.md` / `SYSTEM.md` / `APPEND_SYSTEM.md` / `TITLE_SYSTEM.md` |
| OMP → Agents | bundled agents + custom `agents/*.md` editor |
| OMP → Skills | `skills/*/SKILL.md` discovery + editor + ignore toggles |
| OMP → Observability | `omp stats`, `omp usage --redact`, `omp plugin doctor` |

Agent dir: `PI_CODING_AGENT_DIR` else `~/.omp/agent` (default) or `~/.omp/profiles/<name>/agent` (named profile).

Migration is additive and non-destructive: legacy `providers` / `models` rows remain as adapter materialization caches and rollback data. Canonical data lives in `catalog_providers`, `catalog_models`, and `mcp_catalog`; `tool_*_bindings` map that data to Grok / OMP.

## Dev

```bash
git clone https://github.com/khalidinsan/kuncen.git
cd kuncen
npm install
npm run tauri:dev
```

Requirements: Node 20+, Rust stable, platform WebView deps (see [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)).

## Scripts

| Command | What it does |
|---------|----------------|
| `npm run tauri:dev` | Dev app with hot reload |
| `npm run tauri:build` | Production bundle (+ updater artifacts when signing key is set) |
| `npm run build` | Frontend only (`tsc` + Vite) |

## Grok adapter (v0.2)

| Tab | Reads / writes |
|-----|----------------|
| Overview | paths, counts, optional `grok inspect` |
| Models | enable catalog models for Grok, set default; sync `[models]` / `[model.*]` |
| MCP | enable catalog servers for Grok; sync `[mcp_servers.*]` |
| Instructions | `~/.grok/rules/*.md`, project `AGENTS.md` etc. |
| UI | `[ui]` prefs |
| Config | full `config.toml` (validated before save) |

The Catalog pages hold definitions (CRUD); Grok-specific serializers write `[models]` / `[model.*]` and `[mcp_servers.*]` only when the user presses Sync in the Grok panel.

Config root: `$GROK_HOME` or `~/.grok`.

## Layout

```
src-tauri/src/
  core/           # paths, toml IO, shared types
  db/             # SQLite catalog
  adapters/grok/  # Grok-specific loaders & mutators
  lib.rs          # Tauri commands + plugins

src/
  adapters/grok/  # React panels
  pages/          # About, etc.
  lib/api.ts      # invoke wrappers
  lib/updater.ts  # check / download / install
```

## Releases & auto-update

1. **Signing keys** (once): see [`.tauri/README.md`](.tauri/README.md).
2. Add GitHub secrets:
   - `TAURI_SIGNING_PRIVATE_KEY` — contents of `.tauri/kuncen.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — if the key has a password
3. Bump version in `package.json` **and** `src-tauri/tauri.conf.json` **and** `src-tauri/Cargo.toml`.
4. Tag and push:

   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```

5. Workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) builds macOS (arm64 + x64), Linux, Windows, uploads a **draft** release with `latest.json`.
6. Publish the draft when ready. In-app: **About → Check for updates**.

Updater endpoint:

```
https://github.com/khalidinsan/kuncen/releases/latest/download/latest.json
```

## Safety

- Every write creates `config.toml.YYYYMMDD-HHMMSS.bak` next to the file
- Atomic write via temp + rename
- Model list never returns raw `api_key`; edit form only sends key when you type a new one
- Prefer `env_key` over pasting secrets into TOML
- Release artifacts are minisign-signed; the app verifies the public key embedded in `tauri.conf.json`

## License

Private / TBD — see repository settings.
