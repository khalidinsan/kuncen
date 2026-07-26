/** Wait for the browser to paint pending React updates (spinner, disabled buttons). */
export function yieldToPaint(): Promise<void> {
  return new Promise((resolve) => {
    requestAnimationFrame(() => {
      requestAnimationFrame(() => resolve());
    });
  });
}

/** Run work after UI has painted busy state. */
export async function withPaintedBusy<T>(work: () => Promise<T>): Promise<T> {
  await yieldToPaint();
  return work();
}
