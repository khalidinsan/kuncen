import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export type AppUpdateInfo = {
  version: string;
  currentVersion: string;
  body?: string | null;
  date?: string | null;
  raw: Update;
};

export type UpdateProgress = {
  downloaded: number;
  total: number | null;
  percent: number | null;
};

/** Returns null when already up to date (or no update metadata). */
export async function checkForAppUpdate(): Promise<AppUpdateInfo | null> {
  const update = await check();
  if (!update) return null;
  return {
    version: update.version,
    currentVersion: update.currentVersion,
    body: update.body,
    date: update.date,
    raw: update,
  };
}

export async function downloadAndInstallUpdate(
  info: AppUpdateInfo,
  onProgress?: (p: UpdateProgress) => void,
): Promise<void> {
  let downloaded = 0;
  let total: number | null = null;

  await info.raw.downloadAndInstall((event: DownloadEvent) => {
    if (event.event === "Started") {
      total = event.data.contentLength ?? null;
      downloaded = 0;
      onProgress?.({
        downloaded,
        total,
        percent: total ? 0 : null,
      });
    } else if (event.event === "Progress") {
      downloaded += event.data.chunkLength;
      onProgress?.({
        downloaded,
        total,
        percent: total ? Math.min(100, (downloaded / total) * 100) : null,
      });
    } else if (event.event === "Finished") {
      onProgress?.({
        downloaded: total ?? downloaded,
        total,
        percent: 100,
      });
    }
  });

  await relaunch();
}
