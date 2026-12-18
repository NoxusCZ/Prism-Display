import { Activity, Cable, Network } from "lucide-react";
import { useTelemetry } from "../hooks/useTelemetry";
export function TelemetryPill({ wired }: { wired: boolean }) {
  const s = useTelemetry();
  return (
    <div
      className="pill flex items-center"
      title={
        s
          ? "Estimated latency including encode, network, buffering and decode · " +
            s.packet_loss_pct.toFixed(1) +
            "% packet loss"
          : "Waiting for statistics"
      }
    >
      <i className={s && s.packet_loss_pct > 3 ? "dot warn" : "dot"} />
      {wired ? <Cable /> : <Network />}
      {wired ? "Bridge" : "LAN"}
      <b />
      <Activity />
      {s ? "~" + Math.round(s.total_latency_ms) : "–"} ms
      <b />
      {s ? Math.round(s.fps) : "–"} FPS
      <b />
      {s ? s.bitrate_mbps.toFixed(1) : "–"} Mbps
    </div>
  );
}
