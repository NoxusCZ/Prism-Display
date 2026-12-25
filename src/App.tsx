import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  CircleHelp,
  Settings2,
  X,
  Minus,
  Square,
  ShieldCheck,
  Network,
  ArrowRight,
  LoaderCircle,
} from "lucide-react";
import { ControlCenter } from "./components/ControlCenter";
import { ReceiverOverlay } from "./components/ReceiverOverlay";
import { inputSettings } from "./types/ipc";
import { DisplayDrawer } from "./components/DisplayDrawer";
import {
  initial,
  shortcut,
  type Snapshot,
  type Settings,
  type DeviceInfo,
  type DisplayConfig,
} from "./types/ipc";
const native = isTauri();
const win = native ? getCurrentWindow() : null;
const preview: Snapshot = {
  me: {
    name: "This computer",
    os: navigator.userAgent.includes("Macintosh") ? "macOS" : "Windows",
    id: "",
    ip: "Desktop app required",
    port: 48972,
    latency_ms: null,
    connection_type: "Lan",
  },
  devices: [],
  discoverable: false,
  warning: "Open the desktop app to find and connect displays.",
  session: {
    state: "idle",
    host: false,
    peer: "",
    settings: null,
    code: "",
    error: "",
    wired: false,
  },
};
export default function App() {
  const [data, set] = useState<Snapshot>(preview);
  const [settings, save] = useState<Settings>(() => {
    try {
      return {
        ...(JSON.parse(localStorage.getItem("display") || "null") ?? initial),
        control: false,
        game_mode: false,
      };
    } catch {
      return initial;
    }
  });
  const [panel, open] = useState<"manual" | "help" | "drawer" | null>(null);
  const [address, ip] = useState(""),
    [error, fail] = useState(""),
    [change, request] = useState<DisplayConfig>();
  const s = data.session;
  const attempt = useRef<{
    ip: string;
    start: number;
    manual: boolean;
    started: boolean;
  } | null>(null);
  const [pending, setPending] = useState("");
  const busy = !!pending || (s.state !== "idle" && s.state !== "active");
  function finishAttempt() {
    attempt.current = null;
    setPending("");
  }
  const stop = () => {
    finishAttempt();
    void invoke("disconnect").catch((e) => fail(String(e)));
  };
  function update(value: Settings) {
    save(inputSettings(value));
    localStorage.setItem(
      "display",
      JSON.stringify({ ...value, control: false, game_mode: false }),
    );
  }
  useEffect(() => {
    if (!native) return;
    let last = "",
      alive = true;
    const poll = async () => {
      try {
        const next = await invoke<Snapshot>("snapshot");
        if (!alive) return;
        const request = attempt.current;
        if (request && next.session.state === "idle") {
          if (request.started || performance.now() - request.start > 1700) {
            finishAttempt();
            if (request.manual) open("manual");
            last = next.session.error;
            fail(
              last ||
                "Connection ended. Check that the other computer is ready and try again.",
            );
          }
        } else if (request) {
          request.started = true;
          if (next.session.state !== "calling") finishAttempt();
          last = "";
        } else if (next.session.error !== last) {
          last = next.session.error;
          fail(last);
        }
        set(next);
      } catch (e) {
        fail(String(e));
      }
    };
    void poll();
    const t = setInterval(poll, 260);
    const unlisten = listen<DisplayConfig>("display-request", (e) =>
      request(e.payload),
    );
    return () => {
      alive = false;
      clearInterval(t);
      void unlisten.then((f) => f());
    };
  }, []);
  useEffect(() => {
    if (busy) {
      open(null);
      fail("");
    }
    if (s.state !== "active") request(undefined);
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (busy) stop();
        else open(null);
      }
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [s.state, busy]);
  async function connect(device: DeviceInfo, value = settings) {
    if (!native) {
      fail(preview.warning);
      return;
    }
    if (attempt.current) return;
    fail("");
    attempt.current = {
      ip: device.ip,
      start: performance.now(),
      manual: panel === "manual",
      started: false,
    };
    setPending(device.ip);
    try {
      await invoke("connect", { device, settings: inputSettings(value) });
      open(null);
    } catch (e) {
      if (panel === "manual") open("manual");
      finishAttempt();
      fail(String(e));
    }
  }
  function manual() {
    const v = address.trim();
    if (
      !/^(?:\d{1,3}\.){3}\d{1,3}$/.test(v) ||
      v.split(".").some((n) => Number(n) > 255)
    ) {
      fail("Enter a valid IPv4 address.");
      return;
    }
    const ipAddress = v.split(".").map(Number).join(".");
    if (ipAddress === data.me.ip || data.addresses?.includes(ipAddress)) {
      fail("That is this computer. Enter the receiver’s IP address.");
      return;
    }
    void connect({ ...data.me, name: ipAddress, ip: ipAddress, id: ipAddress });
  }
  if (s.state === "active" && !s.host)
    return (
      <ReceiverOverlay
        key={s.code}
        session={s}
        mac={data.me.os === "macOS"}
        stop={stop}
      />
    );
  return (
    <div className="shell flex flex-col">
      <header className="bar flex items-center" data-tauri-drag-region>
        <img src="/prism.svg" alt="" width={28} />
        <strong>PrismDisplay</strong>
        <button
          className="icon ml-auto"
          title="Connection guide"
          onClick={() => open("help")}
        >
          <CircleHelp />
        </button>
        <button
          className="icon"
          disabled={s.state === "active"}
          title="Display settings"
          onClick={() => open("drawer")}
        >
          <Settings2 />
        </button>
        <div className="divider" />
        <button
          className="icon window"
          title="Minimize"
          onClick={() => win?.minimize()}
        >
          <Minus />
        </button>
        <button
          className="icon window"
          title="Maximize"
          onClick={() => win?.toggleMaximize()}
        >
          <Square size={13} />
        </button>
        <button
          className="icon window exit"
          title="Close"
          onClick={() => win?.close()}
        >
          <X />
        </button>
      </header>
      <ControlCenter
        setControl={(enabled) => {
          if (!enabled)
            update({ ...settings, control: false, game_mode: false });
          void invoke("set_control", { code: s.code, enabled }).catch((e) =>
            fail(String(e)),
          );
        }}
        data={data}
        settings={settings}
        update={update}
        drawer={() => open("drawer")}
        manual={() => {
          fail("");
          open("manual");
        }}
        connect={connect}
        stop={stop}
        refresh={() => {
          if (native) void invoke("refresh").catch((e) => fail(String(e)));
        }}
      />
      {(panel || busy || change) && (
        <div
          className="veil"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) open(null);
          }}
        >
          {panel === "drawer" ? (
            <DisplayDrawer
              mac={data.me.os === "macOS"}
              value={settings}
              save={(d) => {
                update(d);
                open(null);
              }}
              close={() => open(null)}
            />
          ) : (
            <section className="modal" role="dialog" aria-modal>
              {!busy && !change && (
                <button
                  className="icon corner"
                  title="Close"
                  onClick={() => open(null)}
                >
                  <X />
                </button>
              )}
              {busy ? (
                <>
                  <ShieldCheck />
                  <h2>
                    {pending || s.state === "calling"
                      ? "Connecting…"
                      : s.host
                        ? "Verify this display"
                        : "Incoming screen share"}
                  </h2>
                  <p>{pending || s.peer}</p>
                  {(pending || s.state === "calling") && (
                    <p role="status">
                      Waiting for the receiver. Leave PrismDisplay open on both
                      computers. If UDP is unavailable, the app will try TCP.
                    </p>
                  )}
                  {s.code && (
                    <>
                      <div className="digits">
                        {s.code.slice(0, 4)} {s.code.slice(4)}
                      </div>
                      <p>
                        {s.state === "waiting"
                          ? "Waiting for the other computer…"
                          : "Check that both screens show the same code."}
                      </p>
                      <p>
                        {s.settings?.config.mode} · {s.settings?.config.width} ×{" "}
                        {s.settings?.config.height} ·{" "}
                        {s.settings?.control
                          ? s.settings.game_mode
                            ? "Game mode · Click and scroll"
                            : "Remote input allowed"
                          : "View only"}
                      </p>
                    </>
                  )}
                  <div className="actions">
                    <button className="secondary" onClick={stop}>
                      Cancel
                    </button>
                    {s.state === "pair" ? (
                      <button
                        className="primary"
                        onClick={() =>
                          void invoke("confirm").catch((e) => fail(String(e)))
                        }
                      >
                        Codes match
                      </button>
                    ) : (
                      <LoaderCircle className="animate-spin" />
                    )}
                  </div>
                </>
              ) : change ? (
                <>
                  <h2>Change display settings?</h2>
                  <p>
                    The receiver requested {change.mode} at {change.width} ×{" "}
                    {change.height}. Reconnect and verify the new pairing code
                    to apply.
                  </p>
                  <div className="actions">
                    <button
                      className="secondary"
                      onClick={() => request(undefined)}
                    >
                      Decline
                    </button>
                    <button
                      className="primary"
                      onClick={() => {
                        const peer = s.peer.split(" · ").at(-1)!;
                        const value = {
                          ...settings,
                          config: change,
                          native: false,
                        };
                        update(value);
                        stop();
                        request(undefined);
                        setTimeout(
                          () => void connect({ ...data.me, ip: peer }, value),
                          800,
                        );
                      }}
                    >
                      Reconnect
                    </button>
                  </div>
                </>
              ) : panel === "manual" ? (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    manual();
                  }}
                >
                  <Network />
                  <h2>Connect by IP</h2>
                  <p>
                    Enter the IP shown at the bottom of PrismDisplay on the
                    other computer.
                  </p>
                  <p className="small">
                    This computer · {data.addresses?.join(" · ") || data.me.ip}
                  </p>
                  {error && <p role="alert">{error}</p>}
                  <label htmlFor="ip">Receiver IP address</label>
                  <input
                    id="ip"
                    autoFocus
                    autoComplete="off"
                    placeholder="192.168.1.24"
                    value={address}
                    onChange={(e) => {
                      ip(e.target.value);
                      fail("");
                    }}
                  />
                  <button className="primary w-full" disabled={!address.trim()}>
                    Connect
                    <ArrowRight />
                  </button>
                </form>
              ) : (
                <>
                  <CircleHelp />
                  <h2>Connect a display</h2>
                  <p>
                    <b>1. Open PrismDisplay on both computers.</b>
                    <br />
                    Use the same local network or a USB or Thunderbolt network
                    bridge.
                  </p>
                  <p>
                    <b>2. Choose a mode on the sending computer.</b>
                    <br />
                    Mirror shares your main screen. Extend adds another desktop
                    and requires Parsec VDD on Windows.
                  </p>
                  <p>
                    <b>3. Select the receiving computer.</b>
                    <br />
                    If it doesn’t appear, try Connect by IP. Confirm the
                    matching code on both screens.
                  </p>
                  <p>
                    Move to the top edge to show controls. Disconnect anytime
                    with <kbd>{shortcut}</kbd>.
                  </p>
                </>
              )}
            </section>
          )}
        </div>
      )}
      {(error || data.warning) && !(panel === "manual" && error) && (
        <div role="alert" className="notice">
          {error || data.warning}
          {error && (
            <button className="icon" title="Dismiss" onClick={() => fail("")}>
              <X />
            </button>
          )}
        </div>
      )}
    </div>
  );
}
