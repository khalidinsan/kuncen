import { useCallback, useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  CheckCircle2,
  Download,
  ExternalLink,
  Info,
  RefreshCw,
} from "lucide-react";
import kuncenIcon from "../assets/kuncen-icon.png";
import { Spinner } from "../components/Spinner";
import {
  checkForAppUpdate,
  downloadAndInstallUpdate,
  type AppUpdateInfo,
  type UpdateProgress,
} from "../lib/updater";

const REPO_URL = "https://github.com/khalidinsan/kuncen";
const APP_VERSION_FALLBACK = "0.1.0";

type CheckState =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "up-to-date" }
  | { kind: "available"; update: AppUpdateInfo }
  | { kind: "downloading"; update: AppUpdateInfo; progress: UpdateProgress }
  | { kind: "installing"; update: AppUpdateInfo }
  | { kind: "error"; message: string };

export function AboutPage() {
  const [version, setVersion] = useState(APP_VERSION_FALLBACK);
  const [check, setCheck] = useState<CheckState>({ kind: "idle" });

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => setVersion(APP_VERSION_FALLBACK));
  }, []);

  const runCheck = useCallback(async () => {
    setCheck({ kind: "checking" });
    try {
      const update = await checkForAppUpdate();
      if (!update) {
        setCheck({ kind: "up-to-date" });
        return;
      }
      setCheck({ kind: "available", update });
    } catch (e) {
      setCheck({
        kind: "error",
        message: e instanceof Error ? e.message : String(e),
      });
    }
  }, []);

  const runInstall = useCallback(async (update: AppUpdateInfo) => {
    setCheck({
      kind: "downloading",
      update,
      progress: { downloaded: 0, total: null, percent: null },
    });
    try {
      await downloadAndInstallUpdate(update, (progress) => {
        setCheck({ kind: "downloading", update, progress });
      });
      setCheck({ kind: "installing", update });
      // relaunch happens inside downloadAndInstallUpdate
    } catch (e) {
      setCheck({
        kind: "error",
        message: e instanceof Error ? e.message : String(e),
      });
    }
  }, []);

  const busy =
    check.kind === "checking" ||
    check.kind === "downloading" ||
    check.kind === "installing";

  const progressPct =
    check.kind === "downloading" ? check.progress.percent : null;

  return (
    <div className="main">
      <header className="main-header">
        <div className="main-title">
          <Info size={16} strokeWidth={1.75} aria-hidden />
          <div>
            <h1>About</h1>
            <p>App info &amp; updates</p>
          </div>
        </div>
      </header>

      <div className="content about-content">
        <section className="about-hero about-card">
          <div className="about-hero-icon" aria-hidden>
            <img src={kuncenIcon} alt="" width={72} height={72} draggable={false} />
          </div>
          <div className="about-hero-text">
            <h2 className="about-name">kuncén</h2>
            <p className="about-tagline">
              <em>juru kunci</em> — Sundanese for the keeper of the keys
            </p>
            <p className="about-desc">
              Desktop hub for AI coding CLIs. Models, MCP, instructions, and UI
              prefs in one place. Grok first; multi-tool ready.
            </p>
            <div className="about-meta-row">
              <span className="badge mono">v{version}</span>
              <span className="about-meta-sep" aria-hidden>
                ·
              </span>
              <span className="about-meta-muted">com.khalid.kuncen</span>
            </div>
          </div>
        </section>

        <section className="about-grid">
          <div className="about-card">
            <h3>Updates</h3>
            <p className="about-card-desc">
              Checks GitHub Releases for a newer signed build, then downloads and
              installs it.
            </p>

            {check.kind === "idle" && (
              <p className="about-status muted">Not checked yet.</p>
            )}
            {check.kind === "checking" && (
              <p className="about-status">
                <Spinner size={14} /> Checking for updates…
              </p>
            )}
            {check.kind === "up-to-date" && (
              <p className="about-status ok">
                <CheckCircle2 size={14} strokeWidth={2} />
                You&apos;re on the latest version.
              </p>
            )}
            {check.kind === "available" && (
              <div className="about-update-box">
                <p className="about-status available">
                  <Download size={14} strokeWidth={2} />
                  Version <strong>{check.update.version}</strong> is available
                  {check.update.currentVersion
                    ? ` (you have ${check.update.currentVersion})`
                    : ""}
                  .
                </p>
                {check.update.body ? (
                  <pre className="about-release-notes">{check.update.body}</pre>
                ) : null}
              </div>
            )}
            {check.kind === "downloading" && (
              <div className="about-progress-wrap">
                <p className="about-status">
                  <Spinner size={14} /> Downloading{" "}
                  <strong>{check.update.version}</strong>…
                </p>
                <div className="about-progress" role="progressbar" aria-valuenow={progressPct ?? 0} aria-valuemin={0} aria-valuemax={100}>
                  <div
                    className="about-progress-bar"
                    style={{
                      width:
                        progressPct != null
                          ? `${Math.min(100, Math.max(0, progressPct))}%`
                          : "30%",
                      opacity: progressPct == null ? 0.5 : 1,
                    }}
                  />
                </div>
                <p className="about-progress-label mono">
                  {progressPct != null
                    ? `${progressPct.toFixed(0)}%`
                    : formatBytes(check.progress.downloaded)}
                </p>
              </div>
            )}
            {check.kind === "installing" && (
              <p className="about-status">
                <Spinner size={14} /> Installing &amp; restarting…
              </p>
            )}
            {check.kind === "error" && (
              <p className="about-status err" role="alert">
                {check.message}
              </p>
            )}

            <div className="about-actions">
              {check.kind === "available" ? (
                <>
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={busy}
                    onClick={() => runInstall(check.update)}
                  >
                    <Download size={14} strokeWidth={2} />
                    Download &amp; install
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    disabled={busy}
                    onClick={runCheck}
                  >
                    <RefreshCw size={14} strokeWidth={2} />
                    Recheck
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={busy}
                  onClick={runCheck}
                >
                  {busy ? (
                    <Spinner size={14} />
                  ) : (
                    <RefreshCw size={14} strokeWidth={2} />
                  )}
                  Check for updates
                </button>
              )}
            </div>
          </div>

          <div className="about-card">
            <h3>Links</h3>
            <p className="about-card-desc">Source, issues, and releases.</p>
            <div className="about-actions col">
              <button
                type="button"
                className="btn btn-ghost about-link-btn"
                onClick={() => void openUrl(REPO_URL)}
              >
                <ExternalLink size={14} strokeWidth={2} />
                github.com/khalidinsan/kuncen
                <ExternalLink size={12} strokeWidth={2} className="about-ext" />
              </button>
              <button
                type="button"
                className="btn btn-ghost about-link-btn"
                onClick={() => void openUrl(`${REPO_URL}/releases`)}
              >
                <Download size={14} strokeWidth={2} />
                Releases
                <ExternalLink size={12} strokeWidth={2} className="about-ext" />
              </button>
            </div>
          </div>
        </section>

        <section className="about-card about-footnote">
          <p>
            <strong>kuncén</strong> is written with the acute accent to match
            Sundanese pronunciation — soft final <em>-én</em>, not a hard
            English “-en”.
          </p>
          <p className="muted">
            Built with Tauri 2 · React · TypeScript. Config writes are
            format-preserving with timestamped backups.
          </p>
        </section>
      </div>
    </div>
  );
}

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}
