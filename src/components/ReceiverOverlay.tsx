import { useEffect, useRef, useState } from "react";
import { Pin, PinOff, Unplug } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { MousePointer2 } from "lucide-react";
import { resolutions, type Session, type HidEvent } from "../types/ipc";
import { TelemetryPill } from "./TelemetryPill";
export function ReceiverOverlay({
  session,
  stop,
}: {
  session: Session;
  stop: () => void;
}) {
  const { config: c, control, game_mode: game } = session.settings!;
  const [visible, show] = useState(true),
    [pin, lock] = useState(false),
    [requested, request] = useState(false);
  const timer = useRef<number>(0);
  const buttons = useRef(
    new Map<number, { button: number; x: number; y: number }>(),
  );
  const [cursor, move] = useState([-1, -1]);
  const scale = Math.min(innerWidth / c.width, innerHeight / c.height);
  function wake() {
    show(true);
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => show(false), 2800);
  }
  function send(event: HidEvent) {
    if (control) void invoke("hid", { event });
  }
  function releaseButton(pointerId: number, completed = false) {
    const pressed = buttons.current.get(pointerId);
    if (!pressed) return;
    buttons.current.delete(pointerId);
    // A background click is committed only on a real in-frame release.
    if (game && !completed) return;
    send({ type: "MouseButton", ...pressed, down: false });
  }
  useEffect(() => {
    wake();
    const unlisten = listen<number[]>("desktop-pointer", (e) =>
      move(e.payload),
    );
    const keys = new Set<string>();
    const handle = (e: KeyboardEvent) => {
      if (
        game ||
        (e.target instanceof HTMLSelectElement && !keys.has(e.code)) ||
        !control ||
        (e.code === "KeyD" && e.shiftKey && (e.ctrlKey || e.metaKey))
      )
        return;
      e.preventDefault();
      const down = e.type === "keydown";
      if (down) keys.add(e.code);
      else if (!keys.delete(e.code)) return;
      send({ type: "KeyEvent", code: e.code, down });
    };
    const release = () => {
      for (const id of buttons.current.keys()) releaseButton(id);
      for (const code of keys) send({ type: "KeyEvent", code, down: false });
      keys.clear();
    };
    window.addEventListener("keydown", handle);
    window.addEventListener("keyup", handle);
    window.addEventListener("blur", release);
    return () => {
      void unlisten.then((f) => f());
      clearTimeout(timer.current);
      release();
      window.removeEventListener("keydown", handle);
      window.removeEventListener("keyup", handle);
      window.removeEventListener("blur", release);
    };
  }, [control, game]);
  function position(e: React.MouseEvent) {
    const scale = Math.min(innerWidth / c.width, innerHeight / c.height);
    const x =
        (e.clientX - (innerWidth - c.width * scale) / 2) / (c.width * scale),
      y =
        (e.clientY - (innerHeight - c.height * scale) / 2) / (c.height * scale);
    return { x, y, outside: x < 0 || y < 0 || x > 1 || y > 1 };
  }
  function pointer(e: React.PointerEvent, down?: boolean) {
    if (e.clientY <= 8) wake();
    if (!control || (game && down !== undefined && e.button !== 0)) return;
    const { x, y, outside } = position(e);
    if (down !== false && outside) return;
    if (down) {
      e.currentTarget.setPointerCapture(e.pointerId);
      buttons.current.set(e.pointerId, { button: e.button, x, y });
    } else {
      const pressed = buttons.current.get(e.pointerId);
      if (pressed) Object.assign(pressed, { x, y });
      if (down === false) {
        releaseButton(e.pointerId, !outside);
        return;
      }
    }
    if (game && down === undefined) return;
    send(
      down === undefined
        ? { type: "MouseMove", x, y }
        : { type: "MouseButton", button: e.button, down, x, y },
    );
  }
  function change(cfg: Partial<typeof c>) {
    void invoke("change", { config: { ...c, ...cfg } });
    request(true);
    setTimeout(() => request(false), 3000);
  }
  return (
    <div className="receiver">
      {!game && cursor[0] >= 0 && cursor[1] >= 0 && (
        <MousePointer2
          className="absolute pointer-events-none"
          size={20}
          fill="#111"
          style={{
            left:
              (innerWidth - c.width * scale) / 2 +
              cursor[0] * c.width * scale -
              3,
            top:
              (innerHeight - c.height * scale) / 2 +
              cursor[1] * c.height * scale -
              3,
          }}
        />
      )}
      <div
        className="surface"
        onContextMenu={(e) => e.preventDefault()}
        onPointerMove={(e) => pointer(e)}
        onPointerDown={(e) => pointer(e, true)}
        onPointerUp={(e) => pointer(e, false)}
        onPointerCancel={(e) => releaseButton(e.pointerId)}
        onLostPointerCapture={(e) => releaseButton(e.pointerId)}
        onWheel={(e) => {
          const { x, y, outside } = position(e);
          if (outside || (game && e.ctrlKey)) return;
          send(
            e.ctrlKey
              ? { type: "GestureZoom", scale: Math.exp(-e.deltaY / 100) }
              : { type: "Scroll", dx: e.deltaX, dy: e.deltaY, at: [x, y] },
          );
        }}
      />
      {(visible || pin) && (
        <div
          className="hud"
          onMouseEnter={() => clearTimeout(timer.current)}
          onMouseLeave={wake}
        >
          <TelemetryPill wired={session.wired} awake={session.awake} />
          <span
            className="small"
            title={
              game
                ? "Background clicks and scrolling only. Some apps may take focus."
                : control
                  ? "Trackpad and keyboard enabled"
                  : "Enable Allow remote input on the sender before connecting."
            }
          >
            {game ? "Game mode" : control ? "Remote control" : "View only"}
          </span>
          <select
            title="Request a mode change"
            value={c.mode}
            onChange={(e) => change({ mode: e.target.value as typeof c.mode })}
          >
            <option>Mirror</option>
            <option>Extend</option>
          </select>
          <select
            title="Request resolution"
            value={c.width}
            onChange={(e) => {
              const [width, height] = resolutions.find(
                ([w]) => w === Number(e.target.value),
              )!;
              change({ width, height });
            }}
          >
            {!resolutions.some(([w]) => w === c.width) && (
              <option value={c.width}>{c.height}p</option>
            )}
            {resolutions.map(([w, h]) => (
              <option value={w} key={w}>
                {h}p
              </option>
            ))}
          </select>
          <button
            title={pin ? "Unpin" : "Pin controls"}
            className="icon"
            onClick={() => lock(!pin)}
          >
            {pin ? <PinOff /> : <Pin />}
          </button>
          <button className="danger" onClick={stop}>
            <Unplug />
            Disconnect
          </button>
        </div>
      )}
      {requested && <div className="notice">Change requested on the host</div>}
    </div>
  );
}
