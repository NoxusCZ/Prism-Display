import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type { TelemetryStats } from "../types/ipc";
export function useTelemetry() {
  const [stats, set] = useState<TelemetryStats>();
  useEffect(() => {
    const stop = listen<TelemetryStats>("telemetry-update", (e) =>
      set(e.payload),
    );
    return () => {
      void stop.then((fn) => fn());
    };
  }, []);
  return stats;
}
