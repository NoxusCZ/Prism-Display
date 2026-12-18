import { memo } from "react";
function Wallpaper({ id, flip }: { id: string; flip: boolean }) {
  return (
    <g clipPath={"url(#" + id + ")"}>
      <rect width="540" height="270" fill="url(#sky)" />
      <g transform={flip ? "translate(530 0) scale(-1 1)" : ""}>
        <path
          d="M-20 175 C107 92 116 245 295 118 S402 58 550 41 V270 H-20Z"
          fill="url(#silk)"
        />
        <path
          d="M-20 182 C102 98 144 246 300 119 S438 52 550 39"
          stroke="url(#edge)"
          strokeWidth="17"
          filter="url(#blur)"
          fill="none"
        />
        {Array.from({ length: 42 }, (_, i) => (
          <path
            key={i}
            d={`M-20 ${177 + i * 1.35} C110 ${98 - i * 1.7} 132 ${246 + i * 2.7} 299 ${117 + i * 1.8} S432 ${55 + i * 0.4} 550 ${38 + i * 2.7}`}
            fill="none"
            stroke="url(#edge)"
            strokeOpacity={0.78 - i * 0.017}
            strokeWidth={i === 0 ? 2 : 0.65}
          />
        ))}
        <path
          d="M-20 208 C126 201 165 113 296 152 S457 116 550 81 V270H0Z"
          fill="url(#front)"
        />
        <path
          d="M-20 208 C126 201 165 113 296 152 S457 116 550 81"
          stroke="url(#edge)"
          strokeWidth="10"
          filter="url(#blur)"
          fill="none"
        />
        {Array.from({ length: 28 }, (_, i) => (
          <path
            key={i}
            d={`M-20 ${208 + i} C126 ${201 + 3 * i} 165 ${113 + i} 296 ${152 + i * 1.8} S457 ${116 - i} 550 ${81 + i}`}
            fill="none"
            stroke="url(#edge)"
            strokeOpacity={0.82 - i * 0.029}
            strokeWidth={i === 0 ? 1.6 : 0.6}
          />
        ))}
      </g>
    </g>
  );
}
export const Displays = memo(function Displays({
  mirror,
}: {
  mirror: boolean;
}) {
  return (
    <svg
      viewBox="0 0 540 270"
      className="displays"
      role="img"
      aria-label="Laptop linked to a desktop monitor"
    >
      <defs>
        <linearGradient id="frame" x2="0.22" y2="1">
          <stop stopColor="#d2d3e2" />
          <stop offset=".13" stopColor="#767687" />
          <stop offset=".55" stopColor="#383745" />
          <stop offset="1" stopColor="#888695" />
        </linearGradient>
        <linearGradient id="metal">
          <stop stopColor="#595a6a" />
          <stop offset=".04" stopColor="#dadbe4" />
          <stop offset=".18" stopColor="#7d7e8d" />
          <stop offset=".7" stopColor="#9999a8" />
          <stop offset=".98" stopColor="#e9e9f4" />
          <stop offset="1" stopColor="#656470" />
        </linearGradient>
        <linearGradient id="sky" x2="1" y2=".3">
          <stop stopColor="#0d173e" />
          <stop offset=".32" stopColor="#272477" />
          <stop offset=".54" stopColor="#201652" />
          <stop offset=".8" stopColor="#4a207a" />
          <stop offset="1" stopColor="#942f81" />
        </linearGradient>
        <linearGradient id="silk" x2=".95" y2=".28">
          <stop stopColor="#02a4fb" />
          <stop offset=".35" stopColor="#4733df" />
          <stop offset=".65" stopColor="#9968ff" />
          <stop offset="1" stopColor="#e86bca" />
        </linearGradient>
        <linearGradient id="front" x2="0.7" y2=".3">
          <stop stopColor="#2044bd" />
          <stop offset=".28" stopColor="#4022bb" />
          <stop offset=".76" stopColor="#25146e" />
          <stop offset="1" stopColor="#110e43" />
        </linearGradient>
        <linearGradient id="edge">
          <stop stopColor="#2bcdff" />
          <stop offset=".2" stopColor="#75eaff" />
          <stop offset=".45" stopColor="#abaaff" />
          <stop offset=".73" stopColor="#ff8ef6" />
          <stop offset="1" stopColor="#ffb5a3" />
        </linearGradient>
        <linearGradient id="stand" x2="0" y2="1">
          <stop stopColor="#22222b" />
          <stop offset="1" stopColor="#9494a2" />
        </linearGradient>
        <filter id="blur" x="-60%" y="-60%" width="220%" height="220%">
          <feGaussianBlur stdDeviation="6" />
        </filter>
        <clipPath id="monitor">
          <rect x="258" y="46" width="247" height="144" rx="4" />
        </clipPath>
        <clipPath id="laptop">
          <rect x="34" y="95" width="177" height="119" rx="4" />
        </clipPath>
      </defs>
      <ellipse
        cx="273"
        cy="228"
        rx="242"
        ry="7"
        filter="url(#blur)"
        fill="#03030c"
      />
      <path d="M359 191h46l4 28 25 5H329l25-5Z" fill="url(#stand)" />
      <rect
        x="328"
        y="223"
        width="108"
        height="3"
        rx="1.5"
        fill="url(#metal)"
      />
      <rect
        x="250"
        y="38"
        width="263"
        height="161"
        rx="10"
        fill="#060610"
        stroke="url(#frame)"
        strokeWidth="2"
      />
      <Wallpaper id="monitor" flip={false} />
      <rect
        x="28"
        y="88"
        width="189"
        height="136"
        rx="9"
        stroke="url(#frame)"
        strokeWidth="2"
        fill="#080812"
      />
      <Wallpaper id="laptop" flip={mirror} />
      <circle cx="122" cy="92" r="1" fill="#636478" />
      <path d="M7 221H238Q237 229 225 229H20Q9 229 7 221Z" fill="url(#metal)" />
      <path d="M101 221H144L140 224H105Z" fill="#4a4957" />
      <g fill="#b9acff">
        {[224, 233, 242].map((x, i) => (
          <circle
            className="linkDot"
            key={x}
            cx={x}
            cy="148"
            r="2"
            style={{ animationDelay: i * 0.22 + "s" }}
          />
        ))}
      </g>
    </svg>
  );
});
