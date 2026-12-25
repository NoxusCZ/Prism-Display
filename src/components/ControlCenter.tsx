import { useState } from "react";
import {
  Monitor,
  MonitorUp,
  MonitorSmartphone,
  Copy,
  Check,
  Plus,
  RefreshCw,
  Radio,
  SlidersHorizontal,
  ArrowRight,
  Laptop,
  Cable,
  Network,
  Apple,
  PanelsTopLeft,
} from "lucide-react";
import { Displays } from "./Displays";
import { TelemetryPill } from "./TelemetryPill";
import type { DeviceInfo, Settings, Snapshot } from "../types/ipc";
export function ModeSelect({
  value,
  onChange,
}: {
  value: Settings["config"]["mode"];
  onChange: (m: Settings["config"]["mode"]) => void;
}) {
  return (
    <div className="modes flex">
      {(["Extend", "Mirror"] as const).map((m) => (
        <button
          type="button"
          aria-pressed={m === value}
          key={m}
          onClick={() => onChange(m)}
        >
          {m === "Extend" ? <MonitorSmartphone /> : <PanelsTopLeft />}
          {m}
        </button>
      ))}
    </div>
  );
}
interface Props {
  setControl: (enabled: boolean) => void;
  data: Snapshot;
  settings: Settings;
  update: (s: Settings) => void;
  drawer: () => void;
  manual: () => void;
  connect: (peer: DeviceInfo) => void;
  stop: () => void;
  refresh: () => void;
}
export function ControlCenter({
  setControl,
  data,
  settings,
  update,
  drawer,
  manual,
  connect,
  stop,
  refresh,
}: Props) {
  const { me, devices, session } = data;
  const active = session.state === "active";
  const cfg = active ? session.settings!.config : settings.config;
  const mirror = cfg.mode === "Mirror";
  const [copied, copy] = useState(false),
    [busy, spin] = useState(false);
  return (
    <>
      <main className="grow">
        <section className="hero">
          <div className="gridArt" />
          <Displays mirror={mirror} />
          <div className="heroCopy">
            <h1>
              {active
                ? mirror
                  ? "Mirroring screen"
                  : "Extending desktop"
                : "Share your screen"}
            </h1>
            <p>
              {active
                ? session.peer
                : mirror
                  ? "Show the same screen on another device."
                  : "Use another device as a second monitor."}
            </p>
            {active ? (
              <button className="danger" onClick={stop}>
                Disconnect
              </button>
            ) : (
              <ModeSelect
                value={cfg.mode}
                onChange={(mode) =>
                  update({ ...settings, config: { ...cfg, mode } })
                }
              />
            )}
            <button className="specs" disabled={active} onClick={drawer}>
              <SlidersHorizontal />
              {settings.native ? "Native" : cfg.width + " × " + cfg.height}
              <span /> {cfg.refresh_rate} Hz
            </button>
          </div>
        </section>
        {active ? (
          <section className="active center">
            <MonitorUp size={36} />
            <h2>Connected to {session.peer.split(" · ")[0]}</h2>
            <TelemetryPill wired={session.wired} awake={session.awake} />
            <div className="flex items-center justify-center gap-4 flex-wrap">
              <p>
                {!session.settings?.control
                  ? "View only"
                  : session.settings.game_mode
                    ? "Game mode · Click and scroll"
                    : "Keyboard and mouse control enabled"}
              </p>
              {session.live_control ? (
                <button
                  className="secondary"
                  onClick={() => setControl(!session.settings?.control)}
                >
                  {session.settings?.control
                    ? "Stop remote input"
                    : session.settings?.game_mode
                      ? "Resume Game mode"
                      : "Allow remote input"}
                </button>
              ) : (
                <p className="small">
                  Update both devices to change control while connected.
                </p>
              )}
            </div>
          </section>
        ) : (
          <>
            <div className="sectionTitle flex items-center">
              <h2>Nearby devices</h2>
              <button
                className="icon"
                title="Refresh discovery"
                onClick={() => {
                  refresh();
                  spin(true);
                  setTimeout(() => spin(false), 900);
                }}
              >
                <RefreshCw className={busy ? "animate-spin" : ""} />
              </button>
              <button className="primary ml-auto" onClick={manual}>
                <Plus />
                Connect by IP
              </button>
            </div>
            {devices.length === 0 ? (
              <section className="empty center">
                <div className="radar">
                  <Radio />
                </div>
                <h3>
                  {data.discoverable
                    ? "Searching for devices…"
                    : "Discovery unavailable"}
                </h3>
                <p>
                  {data.discoverable
                    ? "Open PrismDisplay on both computers. On Mac, allow Local Network in Privacy & Security."
                    : "Bonjour is unavailable. Checking the local network directly."}
                </p>
              </section>
            ) : (
              <section className="deviceList">
                {devices.map((d) => (
                  <div className="device flex items-center" key={d.id}>
                    <div className="pc">
                      {d.os === "macOS" ? <Laptop /> : <Monitor />}
                    </div>
                    <div className="min-w-0">
                      <h3 className="truncate">{d.name}</h3>
                      <p className="flex items-center gap-2">
                        {d.os === "macOS" ? <Apple /> : <Windows />}
                        {d.os} · {d.ip}
                      </p>
                    </div>
                    <span className="badge ml-auto">
                      {d.connection_type === "UsbBridge" ? (
                        <>
                          <Cable />
                          USB bridge
                        </>
                      ) : (
                        <>
                          <Network />
                          {d.connection_type === "Wifi6E" ? "Wi-Fi 6E" : "LAN"}
                        </>
                      )}
                    </span>
                    <button className="secondary" onClick={() => connect(d)}>
                      Connect
                      <ArrowRight />
                    </button>
                  </div>
                ))}
              </section>
            )}
          </>
        )}
      </main>
      <footer className="flex items-center">
        <div className="pc">{me.os === "macOS" ? <Apple /> : <Windows />}</div>
        <div className="min-w-0">
          <h4 className="truncate">
            {me.name} <span>· This device</span>
          </h4>
          <button
            className="ip"
            title="Copy IP address"
            onClick={async () => {
              await navigator.clipboard.writeText(me.ip);
              copy(true);
              setTimeout(() => copy(false), 1800);
            }}
          >
            {me.ip}
            {copied ? <Check /> : <Copy />}
          </button>
        </div>
        <div className="ml-auto flex items-center gap-2">
          <i className={"dot " + (data.discoverable ? "" : "warn")} />
          {active ? "Connected" : data.discoverable ? "Listening" : "LAN only"}
        </div>
      </footer>
    </>
  );
}
function Windows() {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor">
      <path d="M2 4.5 10 3.4V11H2Zm9.5-1.3L22 1.7V11H11.5ZM2 12.5h8v7.9L2 19.3Zm9.5 0H22v9.8l-10.5-1.6Z" />
    </svg>
  );
}
