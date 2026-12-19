import { Activity, Cable, Network } from "lucide-react";
import { useTelemetry } from "../hooks/useTelemetry";
export function TelemetryPill({
  wired,
  awake,
}: {
  wired: boolean;
  awake?: boolean | null;
}) {
  const s = useTelemetry();
  return (
    <div
      className="pill flex items-center"
      title={
        s
          ? [
              Math.round(s.source_fps) + " fresh captures/s",
              s.queue_ms.toFixed(1) + " ms in queues and reassembly",
              s.packet_loss_pct.toFixed(1) + "% missing fragments",
              s.skipped + " skipped frames",
              s.retransmits + " retransmitted fragments",
              s.target_mbps.toFixed(1) + " Mbps encoder target",
              "Latency estimate excludes capture wait and display scanout",
            ].join("\n")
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
      {awake != null && (
        <>
          <b />
          <span
            title={
              awake
                ? "This computer accepted the display sleep prevention request"
                : "This computer may sleep. Retrying automatically."
            }
          >
            {awake ? "Keep awake on" : "Keep awake retrying"}
          </span>
        </>
      )}
    </div>
  );
}
