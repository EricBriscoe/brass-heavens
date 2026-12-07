/** A frame loop that survives an exception in one frame: it reports it and keeps going. */
export function safeLoop(
  frame: (now: number) => void,
  schedule: (cb: (now: number) => void) => void = (cb) => void requestAnimationFrame(cb),
  onError: (e: unknown) => void = (e) => console.error(e),
): void {
  const tick = (now: number) => {
    try {
      frame(now);
    } catch (e) {
      onError(e);
    }
    schedule(tick);
  };
  schedule(tick);
}
