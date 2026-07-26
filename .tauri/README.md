# Updater signing keys

Private keys in this folder are **gitignored**. Do not commit them.

## Files

| File | Commit? | Purpose |
|------|---------|---------|
| `kuncen.key` | **No** | Private signing key for release artifacts |
| `kuncen.key.pub` | Optional | Public key (already embedded in `src-tauri/tauri.conf.json`) |

## Generate (once)

```bash
npm run tauri signer generate -- -w .tauri/kuncen.key
```

## GitHub Actions secrets

Add these in the repo → **Settings → Secrets and variables → Actions**:

| Secret | Value |
|--------|--------|
| `TAURI_SIGNING_PRIVATE_KEY` | Full contents of `.tauri/kuncen.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Password if you set one (omit/empty if none) |

## Local signed build

```bash
export TAURI_SIGNING_PRIVATE_KEY="$(cat .tauri/kuncen.key)"
# export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="..."
npm run tauri:build
```

If you lose the private key, existing installs cannot verify new updates — generate a new keypair and ship a manual upgrade path.
