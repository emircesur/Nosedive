import { memo, useId } from "react";
import "./characters.css";

export const roles = ["dash", "pip", "sage", "poppy", "echo"] as const;
export type Role = (typeof roles)[number];
export const names = {
  dash: "Dash",
  pip: "Pip",
  sage: "Sage",
  poppy: "Poppy",
  echo: "Echo",
};
export const styleFor = {
  dash: "Give practical answers.",
  pip: "Be brief.",
  sage: "Explain step by step.",
  poppy: "Suggest imaginative alternatives and a simple first step.",
  echo: "Organize the request into a clear, prioritized plan.",
};
export function specialty(id: Role, tr: boolean) {
  return (
    tr
      ? {
          dash: "Yardımcı",
          pip: "Kısa yanıt",
          sage: "Öğretmen",
          poppy: "Fikir ortağı",
          echo: "Planlayıcı",
        }
      : {
          dash: "Assistant",
          pip: "Quick replies",
          sage: "Teacher",
          poppy: "Ideas",
          echo: "Planner",
        }
  )[id];
}

const ink = "#161523";
const designs = {
  dash: {
    body: "M19 92C19 67 33 43 59 40C81 37 111 44 120 70C125 85 126 108 113 118C98 130 47 130 29 117C21 111 18 102 19 92Z",
    shade: ["#74ec94", "#37dd8a", "#15bb78"],
    eyes: 82,
  },
  pip: {
    body: "M20 97C20 77 33 54 54 48Q72 41 89 48C107 54 125 78 122 99Q119 124 73 124Q19 124 20 97Z",
    shade: ["#ffe361", "#ffc329", "#ff9e23"],
    eyes: 83,
  },
  sage: {
    body: "M15 91Q14 74 24 53Q21 39 25 25Q29 12 40 20L57 32Q72 28 87 33L106 20Q118 12 119 28L119 53Q130 72 128 91C126 117 106 128 72 128S16 115 15 91Z",
    shade: ["#d0afff", "#ab80ff", "#9256ef"],
    eyes: 74,
  },
  poppy: {
    body: "M43 41C47 5 96 7 102 41C136 34 151 78 123 94C142 128 95 147 72 120C49 147 3 128 21 94C-7 77 7 36 43 41Z",
    shade: ["#ff829d", "#ff569b", "#fd3181"],
    eyes: 75,
  },
  echo: {
    body: "M19 88C19 55 40 31 71 31C104 31 125 53 125 90Q125 126 106 126Q93 126 89 117Q74 141 55 118Q49 129 33 125Q19 121 19 88Z",
    shade: ["#6adeff", "#36b2ff", "#1b89f3"],
    eyes: 76,
  },
};

export const Avatar = memo(function Avatar({
  role,
  state = "idle",
}: {
  role: Role;
  state?: string;
}) {
  const uid = "nose" + useId().replace(/[^a-z0-9]/gi, "");
  const fill = (id: string) => "url(#" + uid + id + ")";
  const { body, shade, eyes } = designs[role];
  const [shine, base, deep] = shade;
  const part = (d: string, cls?: string, color = "wool") => (
    <g className={cls}>
      <path d={d} fill={fill(color)} />
    </g>
  );
  return (
    <span className={"mascot " + role + " " + state} aria-hidden="true">
      <svg viewBox="0 0 144 144">
        <defs>
          <radialGradient id={uid + "wool"} cx=".39" cy=".26" r=".8">
            <stop stopColor={shine} />
            <stop offset=".66" stopColor={base} />
            <stop offset="1" stopColor={deep} />
          </radialGradient>
          <radialGradient id={uid + "green"} cx=".33" cy=".32" r=".82">
            <stop stopColor="#95e76f" />
            <stop offset=".6" stopColor="#31ab6c" />
            <stop offset="1" stopColor="#087254" />
          </radialGradient>
          <linearGradient id={uid + "red"} x2="0" y2="1">
            <stop stopColor="#ff7457" />
            <stop offset=".6" stopColor="#fc4338" />
            <stop offset="1" stopColor="#bc242a" />
          </linearGradient>
          <linearGradient id={uid + "audio"} x2="1" y2=".25">
            <stop stopColor="#191633" />
            <stop offset=".43" stopColor="#474066" />
            <stop offset="1" stopColor="#151627" />
          </linearGradient>
        </defs>
        {role === "dash" && (
          <g className="leaves">
            <path
              d="M70 49Q71 23 89 23"
              stroke="#147951"
              strokeWidth="6"
              fill="none"
            />
            {part(
              "M72 36Q42 41 31 17Q30 9 41 8Q69 4 72 36Z",
              undefined,
              "green",
            )}
            {part(
              "M74 33Q86 6 114 15Q119 17 115 23Q103 41 74 33Z",
              undefined,
              "green",
            )}
            <path
              d="M72 36Q64 23 46 17M74 33Q85 24 99 22"
              stroke="#1b8147"
              strokeOpacity=".57"
              strokeWidth="2.6"
              fill="none"
              strokeLinecap="round"
            />
          </g>
        )}
        {role === "pip" && (
          <>
            {part("M44 60C19 24 36 3 51 8Q67 11 61 52Z", "ear")}
            <path d="M50 49Q33 17 48 17Q57 18 54 47" fill="#ff9960" />
            {part(
              "M77 51Q79 19 97 16Q118 13 132 37C137 49 124 56 114 48L99 38 94 57Z",
              "ear floppy",
            )}
            {part(
              "M98 104Q112 92 137 84L132 98 141 103Q125 115 98 110Z",
              "scarf",
              "red",
            )}
          </>
        )}
        {role === "echo" && (
          <path
            d="M18 74C9 0 136 0 126 74"
            fill="none"
            stroke={fill("audio")}
            strokeWidth="9"
            strokeLinecap="round"
          />
        )}
        {(role === "dash" || role === "sage" || role === "pip") &&
          [47, 95].map((x, i) => (
            <ellipse
              key={x}
              fill={fill("wool")}
              cx={x}
              cy={121}
              rx="14"
              ry="11"
              transform={"rotate(" + (i ? 15 : -15) + " " + x + " 121)"}
            />
          ))}
        {part(body)}
        {role === "sage" && (
          <>
            <path
              d="M31 43 31 29Q32 23 36 26L48 36Z M97 36 109 27Q113 24 113 32V44Z"
              fill="#9358b7"
              opacity=".52"
            />
            {part("M26 71Q7 73 6 94Q7 114 20 107Q33 96 26 71", "wing")}
            {part(
              "M118 71Q137 73 138 94Q137 114 124 107Q111 96 118 71",
              "wing other",
            )}
          </>
        )}
        {role === "dash" && (
          <>
            {part("M28 84Q18 77 9 92Q2 110 18 107Q30 102 28 84", "wing")}
            {part(
              "M114 88Q132 71 137 82Q142 99 123 105Q111 106 114 88",
              "hand",
            )}
          </>
        )}
        {role === "pip" && (
          <>
            {part(
              "M23 100C59 115 97 113 119 100L116 115C100 127 44 128 26 114Z",
              undefined,
              "red",
            )}
            {part(
              "M106 111Q125 104 128 113Q130 122 117 124Q106 123 106 111Z",
              undefined,
              "red",
            )}
          </>
        )}
        {role === "poppy" && (
          <g className="pin">
            <path
              d="M32 38Q34 33 37 38L41 46 50 47Q55 48 51 52L44 59 46 67Q46 72 42 70L34 66 26 70Q21 73 22 66L24 58 17 52Q14 48 19 47L28 46Z"
              fill="#ffbd36"
              transform="translate(0 -5)"
            />
            <path
              d="M35 31 40 42 52 44 43 51 45 63 34 57 23 63 25 51 16 44 29 42Z"
              stroke="#ffdf64"
              strokeLinejoin="round"
              strokeWidth="2.6"
              fill="#ffe678"
            />
            <path
              d="M30 47 34 40"
              stroke="white"
              strokeWidth="3"
              strokeLinecap="round"
            />
          </g>
        )}
        {role === "echo" &&
          [0, 1].map((i) => (
            <g key={i} transform={i ? "translate(144 0) scale(-1 1)" : ""}>
              <g className="pad">
                <rect
                  x="5"
                  y="64"
                  width="22"
                  height="36"
                  rx="10"
                  fill={fill("audio")}
                />
                <rect
                  x="15"
                  y="58"
                  width="16"
                  height="48"
                  rx="8"
                  fill={fill("audio")}
                />
                <path
                  d="M10 76V87"
                  stroke="#63eedb"
                  strokeWidth="3"
                  strokeLinecap="round"
                />
              </g>
            </g>
          ))}
        <g className="gaze">
          <g transform={"translate(0 " + eyes + ")"}>
            <g className="blink">
              {[56, 88].map((x) => (
                <g key={x}>
                  <rect
                    x={x - 5.7}
                    y="-10.2"
                    rx="5.7"
                    width="11.4"
                    height="20.4"
                    fill={ink}
                  />
                </g>
              ))}
            </g>
            <path
              className="happyEyes"
              d="M50 1Q56-10 62 1M82 1Q88-10 94 1"
              fill="none"
              stroke={ink}
              strokeWidth="5"
              strokeLinecap="round"
            />
          </g>
        </g>
      </svg>
    </span>
  );
});
