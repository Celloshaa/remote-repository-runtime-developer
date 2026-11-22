// Connectivity can change without a configuration/owner event. Reuse the Agent
// Tunnel supervisor's 2–60 second recovery bounds, with a one-minute healthy check.
// Schedule after completion so a slow network never creates overlapping probes.
export function observeConnectionHealth(
  refresh: () => Promise<unknown>,
  healthy: () => boolean,
): () => void {
  let stopped = false;
  let delay = 2_000;
  let timer: ReturnType<typeof setTimeout>;
  const probe = async (): Promise<void> => {
    try {
      await refresh();
    } finally {
      if (!stopped) {
        delay = healthy() ? 60_000 : Math.min(delay * 2, 60_000);
        timer = setTimeout(() => { void probe(); }, delay);
      }
    }
  };
  timer = setTimeout(() => { void probe(); }, delay);
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
}
