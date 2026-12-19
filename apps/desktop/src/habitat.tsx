import { memo, useId, useState } from "react";
import { Avatar, type Role } from "./wave";

const colors = {
  dash: [
    "#9ed4ee",
    "#fff8ca",
    "#fffada",
    "#98c5bd",
    "#579f91",
    "#285e57",
    "#acd493",
    "#225b45",
    "#083f3e",
    "#a3dfda",
    "#f6c95b",
  ],
  pip: [
    "#ffc49d",
    "#ffedba",
    "#fff6cd",
    "#e9aa82",
    "#d77552",
    "#93484a",
    "#efb15c",
    "#985847",
    "#58343d",
    "#ffc899",
    "#fffcdb",
  ],
  poppy: [
    "#ffa8c3",
    "#fff2ce",
    "#fff9cc",
    "#efadba",
    "#c77c9c",
    "#974c75",
    "#f7a5b1",
    "#9b4a76",
    "#602c56",
    "#ffd2da",
    "#ffbb55",
  ],
  echo: [
    "#5197dd",
    "#e1f6ef",
    "#fffacd",
    "#92bbce",
    "#537faf",
    "#354e87",
    "#75c8bb",
    "#2f6390",
    "#193658",
    "#90dbf6",
    "#ffcf77",
  ],
  sage: [
    "#786bb8",
    "#ffd5cc",
    "#fffbd7",
    "#a68cc2",
    "#6c64a0",
    "#444879",
    "#a48bb5",
    "#5c507b",
    "#302f5e",
    "#b8afef",
    "#fdbcb1",
  ],
};
import { names, template, type Preset } from "./characters";
export function motto(role: Role, tr: boolean) {
  if (role.startsWith("bot-"))
    return tr ? "İlk olarak ne yapalım?" : "Where shall we start?";
  return tr
    ? {
        poppy: "Aklında bir fikir mi var? Birlikte geliştirelim.",
        echo: "Bugün ilk sıraya neyi alalım?",
        dash: "Bugün neyi birlikte halledelim?",
        pip: "Hızlıca çözelim. Ne lazım?",
        sage: "Neyi adım adım inceleyelim?",
      }[template(role)]
    : {
        poppy: "Have an idea? Let’s build on it.",
        echo: "What should we put first today?",
        dash: "What shall we tackle today?",
        pip: "Let's keep it short. What do you need?",
        sage: "What shall we explore step by step?",
      }[template(role)];
}

// A panorama with a fixed horizon. Only the edges crop on narrow displays.
const Panorama = memo(function Panorama({ role }: { role: Preset }) {
  const [top, bottom, light, far, mid, pine, grass, shrub, ink, water, petal] =
    colors[role];
  const id = useId().replace(/[^a-z0-9]/gi, "");
  const ref = (key: string) => "url(#" + id + key + ")";
  const range = (n: number) => Array.from({ length: n }, (_, i) => i);
  const night = role === "sage";
  return (
    <svg
      className="panorama"
      viewBox="0 0 720 248"
      preserveAspectRatio="xMidYMax slice"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={id + "sky"} x2="0" y2="1">
          <stop stopColor={top} />
          <stop offset=".67" stopColor={bottom} />
        </linearGradient>
        <linearGradient id={id + "lake"} x2="0" y2="1">
          <stop stopColor={bottom} />
          <stop offset=".45" stopColor={water} />
          <stop offset="1" stopColor={mid} />
        </linearGradient>
        <linearGradient id={id + "ground"} x2="0" y2="1">
          <stop stopColor={grass} />
          <stop offset="1" stopColor={shrub} />
        </linearGradient>
        <path
          id={id + "fir"}
          d="M0 0 -6 17 -3 16 -10 29 -6 28 -13 43 -9 42 -16 55 -10 54 -19 67 -3 65 -2 76 2 76 3 65 19 67 12 54 16 55 8 41 12 43 5 27 9 29 3 15 6 16Z"
        />
        <path
          id={id + "cloud"}
          d="M0 23q4-7 19-6Q24 4 37 9Q54-12 71 9q14-2 20 8 22 0 28 6z"
        />
        <path id={id + "star"} d="M0-6Q1 0 5 0Q0 1 0 6Q-1 0-5 0Q0-1 0-6" />
        <g id={id + "flower"}>
          <path
            d="M0 0Q-3-8 1-17M0-3q-1-8-8-8 2 6 8 8M-1-6q2-6 7-6Q5-7-1-6"
            fill={shrub}
            stroke={shrub}
            strokeWidth="1.5"
          />
          <path
            d="M1-19c-4-6-9 1-4 3 -1 5 4 6 5 2 5 3 7-4 3-5 3-4-4-6-4 0"
            fill="currentColor"
          />
          <circle cx="1" cy="-17" r="1.9" fill="#edaa46" />
        </g>
      </defs>
      <path fill={ref("sky")} d="M0 0h720v248H0z" />
      <g fill={light}>
        {night ? (
          <path d="M487 23a25 25 0 1 0 27 37 26 26 0 0 1-27-37" />
        ) : (
          <>
            <circle cx="493" cy="72" r="47" opacity=".26" />
            <circle cx="493" cy="72" r="34" />
          </>
        )}
        <g className="clouds" opacity={night ? ".3" : ".78"}>
          <use
            href={"#" + id + "cloud"}
            transform="translate(85 35) scale(1.3)"
          />
          <use
            href={"#" + id + "cloud"}
            transform="translate(178 58) scale(.72)"
          />
          <use
            href={"#" + id + "cloud"}
            transform="translate(458 74) scale(.68)"
          />
          <use
            href={"#" + id + "cloud"}
            transform="translate(552 40) scale(1.25)"
          />
        </g>
        {night &&
          range(45).map((i) => (
            <circle
              key={i}
              cx={(i * 153.19) % 720}
              cy={((i * i * 3.5) % 82) + 8}
              r={0.6 + (i % 5) * 0.2}
            />
          ))}
        {[
          [285, 53],
          [212, 103],
          [423, 34],
          [534, 73],
          [568, 26],
          [262, 69],
        ].map(([x, y], i) => (
          <use
            key={x}
            className="glint"
            style={{ animationDelay: -i * 0.4 + "s" }}
            href={"#" + id + "star"}
            x={x}
            y={y}
          />
        ))}
      </g>
      <path
        fill={far}
        d="M0 91Q52 94 90 115L142 85 163 99 173 97 237 129 298 113 412 128 441 122 474 130 563 86 592 106 673 66 720 93V170H0Z"
      />
      <path
        fill={mid}
        d="M0 102Q46 96 105 121T218 137Q251 132 309 156L378 156Q446 146 502 111L537 124Q609 77 720 116V179H0Z"
      />
      <path fill={ref("lake")} d="M0 158H720V248H0Z" />
      <g fill={light} opacity=".74" className="ripples">
        {range(30).map((i) => (
          <rect
            key={i}
            x={((i * 57.09) % 540) + 70}
            y={161 + ((i * 9.2) % 41)}
            width={5 + (i % 7) * 3}
            height={1.8}
            rx="1"
          />
        ))}
      </g>
      <g fill={pine}>
        <path d="M0 121Q94 129 179 149Q195 155 264 160L206 164 242 167 0 201ZM720 120Q650 117 592 141T448 161L580 179 720 164Z" />
        {range(42).map((i) => (
          <use
            key={i}
            href={"#" + id + "fir"}
            transform={
              "translate(" +
              i * 4.9 +
              " " +
              (127 + i * 0.79) +
              ") scale(" +
              (1 - i / 50) * (0.5 + ((i * 3) % 7) * 0.074) +
              ") translate(0 -65)"
            }
          />
        ))}
        {range(36).map((i) => (
          <use
            key={i}
            href={"#" + id + "fir"}
            transform={
              "translate(" +
              (720 - i * 5) +
              " " +
              (125 + i * 0.9) +
              ") scale(" +
              (1 - i / 48) * (0.45 + ((i * 4) % 7) * 0.11) +
              ") translate(0 -65)"
            }
          />
        ))}
      </g>
      <g transform="translate(523 124)">
        <path d="M0 15 14 0 28 15V32H0Z" fill="#ffe4b7" />
        <path d="M28 15H51V32H28Z" fill="#bb7b62" />
        <path d="M-4 16 13-2H39L55 16H27L14 3 1 16Z" fill={ink} />
        <path d="M33-7h5V5h-5z" fill={ink} />
        <path d="M31 21h8v7h-8zm10 0h6v7h-6z" fill="#fff5a0" />
        <path d="M9 19h8v13H9Z" fill={pine} />
      </g>
      <path
        d="M0 196Q132 216 230 190Q363 164 513 194Q632 202 720 175V248H0"
        fill={ref("ground")}
      />
      <ellipse cx="360" cy="192" rx="64" ry="7" fill={ink} opacity=".16" />
      {range(45).map((i) => (
        <path
          key={i}
          fill={light}
          opacity=".45"
          d={
            "M" +
            (133 + ((i * 194.4) % 430)) +
            " " +
            (199 + ((i * 19) % 48)) +
            "l6 -1 -1 2 -7 1z"
          }
        />
      ))}
      {[0, 1].map((side) => (
        <g key={side} transform={side ? "translate(720 0) scale(-1 1)" : ""}>
          <g fill={shrub}>
            <use
              href={"#" + id + "fir"}
              transform="translate(107 90) scale(1.45)"
            />
            <use
              href={"#" + id + "fir"}
              transform="translate(144 120) scale(1.14)"
            />
            <path d="M0 166Q85 145 179 208Q241 223 279 248H0Z" />
          </g>
          <g fill={ink}>
            <use
              href={"#" + id + "fir"}
              transform="translate(50 29) scale(2.58)"
            />
            <path d="M0 194Q53 160 86 194Q119 179 138 211Q173 205 185 231Q216 221 239 248H0Z" />
          </g>
          {range(12).map((i) => (
            <use
              key={i}
              href={"#" + id + "flower"}
              color={i % 3 ? light : petal}
              transform={
                "translate(" +
                (92 + i * 16) +
                " " +
                (209 + ((i * 5) % 24) + i * 1.8) +
                ") rotate(" +
                ((i % 3) * 17 - 15) +
                ") scale(" +
                ((i % 4) * 0.17 + 0.56) +
                ")"
              }
            />
          ))}
        </g>
      ))}
    </svg>
  );
});

export function Habitat({
  role,
  state,
  tr,
}: {
  role: Role;
  state: string;
  tr: boolean;
}) {
  const [jump, bounce] = useState(0);
  return (
    <div className={"habitat land-" + role}>
      <Panorama role={template(role)} />
      <button
        className="greet"
        aria-label={(tr ? "Selam ver · " : "Say hello · ") + names[role]}
        onClick={() => bounce(jump + 1)}
      >
        <span key={role + jump} className="arrival">
          <Avatar role={role} state={state} />
        </span>
      </button>
    </div>
  );
}
