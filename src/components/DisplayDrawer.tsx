import { useState } from "react";
import { X, Monitor, Move, SlidersHorizontal } from "lucide-react";
import { inputSettings, resolutions, type Settings } from "../types/ipc";
import { ModeSelect } from "./ControlCenter";
function Switch({
  checked,
  change,
  label,
}: {
  checked: boolean;
  change: () => void;
  label: string;
}) {
  return (
    <button
      type="button"
      className="switch"
      role="switch"
      aria-label={label}
      aria-checked={checked}
      onClick={change}
    >
      <i />
    </button>
  );
}
export function DisplayDrawer({
  value,
  save,
  close,
  mac,
}: {
  value: Settings;
  save: (s: Settings) => void;
  close: () => void;
  mac: boolean;
}) {
  const [draft, set] = useState(value);
  const c = draft.config,
    extend = c.mode === "Extend";
  function patch(change: Partial<typeof c>) {
    set(inputSettings({ ...draft, config: { ...c, ...change } }));
  }
  function align(e: React.PointerEvent<HTMLDivElement>) {
    const r = e.currentTarget.getBoundingClientRect(),
      dx = e.clientX - r.left - r.width / 2,
      dy = e.clientY - r.top - r.height / 2;
    if (Math.abs(dx) < 32 && Math.abs(dy) < 20) return;
    patch({
      position:
        Math.abs(dx) > Math.abs(dy)
          ? { x: Math.sign(dx), y: 0 }
          : { x: 0, y: Math.sign(dy) || 1 },
    });
  }
  return (
    <aside role="dialog" aria-modal aria-label="Display settings">
      <header>
        <SlidersHorizontal />
        <h2>Display settings</h2>
        <button className="icon ml-auto" onClick={close} title="Close">
          <X />
        </button>
      </header>
      <div className="options grow">
        <label>Display mode</label>
        <ModeSelect value={c.mode} onChange={(mode) => patch({ mode })} />
        {extend && !mac && (
          <p className="small">
            Extend requires the Parsec Virtual Display Driver on this PC. Choose
            a mode supported by the driver.
          </p>
        )}
        <label htmlFor="size">Resolution</label>
        <select
          id="size"
          value={draft.native ? "native" : c.width}
          onChange={(e) => {
            const [width, height] = resolutions.find(
              ([w]) => w === Number(e.target.value),
            ) ?? [1920, 1080];
            set({
              ...draft,
              native: e.target.value === "native",
              config: { ...c, width, height },
            });
          }}
        >
          {resolutions.map(([w, h]) => (
            <option key={w} value={w}>
              {w} × {h}
            </option>
          ))}
          <option value="native">Match receiver</option>
        </select>
        <label>Refresh rate</label>
        <div className="modes flex">
          {([60, 120] as const).map((h) => (
            <button
              key={h}
              aria-pressed={c.refresh_rate === h}
              onClick={() => patch({ refresh_rate: h })}
            >
              {h} Hz
            </button>
          ))}
        </div>
        {extend && mac && (
          <div className="row">
            HiDPI
            <Switch
              label="HiDPI"
              checked={c.hidpi}
              change={() => patch({ hidpi: !c.hidpi })}
            />
          </div>
        )}
        {extend && (
          <>
            <label className="flex items-center gap-2">
              <Move size={14} />
              Display arrangement
            </label>
            <div
              className="arrange"
              onPointerDown={(e) => {
                e.currentTarget.setPointerCapture(e.pointerId);
                align(e);
              }}
              onPointerMove={(e) => {
                if (e.currentTarget.hasPointerCapture(e.pointerId)) align(e);
              }}
            >
              <div>
                <Monitor />1
              </div>
              <div
                style={{
                  transform:
                    "translate(" +
                    c.position.x * 87 +
                    "px," +
                    c.position.y * 53 +
                    "px)",
                }}
              >
                <Monitor />2
              </div>
            </div>
            <div
              className="placement"
              role="group"
              aria-label="Position of display 2"
            >
              {(
                [
                  ["Left", -1, 0],
                  ["Above", 0, -1],
                  ["Below", 0, 1],
                  ["Right", 1, 0],
                ] as const
              ).map(([label, x, y]) => (
                <button
                  key={label}
                  type="button"
                  aria-pressed={c.position.x === x && c.position.y === y}
                  onClick={() => patch({ position: { x, y } })}
                >
                  {label}
                </button>
              ))}
            </div>
            <p className="small">
              Drag display 2 or choose its position. Save before connecting.
            </p>
          </>
        )}
        <div className="row">
          Allow remote input
          <Switch
            label="Allow remote input"
            checked={draft.control}
            change={() =>
              set({ ...draft, control: !draft.control, game_mode: false })
            }
          />
        </div>
        <p className="small">
          {draft.game_mode ? (
            "Click a Chrome text field on the extended screen before typing."
          ) : (
            <>
              Use the other computer’s trackpad to click, drag and scroll
              {mac ? " with Accessibility permission" : ""}. Typing goes to the
              focused app.
            </>
          )}
        </p>
        {!mac && extend && draft.control && (
          <>
            <div className="row">
              Game mode · Experimental
              <Switch
                label="Game mode"
                checked={!!draft.game_mode}
                change={() => set({ ...draft, game_mode: !draft.game_mode })}
              />
            </div>
            <p className="small">
              Keep the PC cursor in place. Try typing, clicking and scrolling in
              background Chrome windows. Some apps may ignore input or take
              focus.
            </p>
          </>
        )}
      </div>
      <div className="drawerFoot">
        <button className="primary w-full" onClick={() => save(draft)}>
          Save settings
        </button>
      </div>
    </aside>
  );
}
