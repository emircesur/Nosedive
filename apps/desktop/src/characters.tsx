import { memo, useId, useSyncExternalStore } from "react";
import { parsed } from "./store.ts";
import "./characters.css";

const presets = ["dash", "pip", "sage", "poppy", "echo"] as const;
export type Preset = (typeof presets)[number];
export type Role = Preset | "nose" | `bot-${string}`;
export const roles: Role[] = ["nose", ...presets];
export function team() {
  const ids = (localStorage.noseRoster || "").split(",");
  return roles.filter(
    (id) =>
      id === "nose" ||
      ids.includes(id) ||
      localStorage.role === id ||
      id.startsWith("bot-"),
  );
}
export function enlist(id: Role) {
  localStorage.noseRoster = [...new Set([...team(), id])].join(",");
  changed();
}
export const names: Record<string, string> = {
  nose: "Nose",
  dash: "Dash",
  pip: "Pip",
  sage: "Sage",
  poppy: "Poppy",
  echo: "Echo",
};
export const styleFor: Record<string, string> = {
  nose: "Be friendly, practical and direct.",
  dash: "Give practical answers.",
  pip: "Be brief.",
  sage: "Explain step by step.",
  poppy: "Suggest imaginative alternatives and a simple first step.",
  echo: "Organize the request into a clear, prioritized plan.",
};
export const swatches = [
  "#8f6459",
  "#f6425d",
  "#ff8b20",
  "#ffbd23",
  "#10b977",
  "#009d9b",
  "#2784f6",
  "#9161eb",
  "#fc5e9c",
  "#525467",
];
export const shapes = [
  "M72 18a54 54 0 1 1 0 108 54 54 0 1 1 0-108",
  "M20 80Q21 38 55 25T117 49Q147 123 77 126Q13 129 20 80",
  "M45 21H99Q124 21 124 49V99Q124 125 94 125H46Q20 125 20 96V48Q20 21 45 21Z",
  "M45 33H99A40 40 0 0 1 99 113H45A40 40 0 0 1 45 33Z",
  "M53 30Q72 0 91 30L128 95Q143 125 106 125H37Q0 125 16 95Z",
  "M56 18Q72 9 88 18L113 33Q124 40 124 53V93Q124 106 112 113L85 129Q72 136 59 129L31 113Q20 106 20 92V52Q20 40 32 33Z",
  "M39 49Q45 15 73 17Q98 15 105 49Q129 48 126 73Q148 97 122 115Q108 131 87 120Q71 138 52 122Q16 130 12 98Q6 80 21 69Q16 50 39 49Z",
  "M59 22Q72 4 85 22L114 60C145 106 96 144 58 128C22 122 12 89 30 62Z",
];
type Custom = {
  id: Role;
  name: string;
  color: number;
  shape: number;
  base: Preset;
};
const custom = new Map<Role, Custom>();
let revision = 0;
const watchers = new Set<() => void>();
function changed() {
  revision++;
  watchers.forEach((notify) => notify());
}
/** Re-render when a bot is renamed, restyled, added or removed. */
export function useTeam() {
  return useSyncExternalStore(
    (notify) => {
      watchers.add(notify);
      return () => watchers.delete(notify);
    },
    () => revision,
  );
}
function register(row: Custom) {
  if (
    !row ||
    !/^bot-[0-9a-f]{32}$/.test(row.id) ||
    typeof row.name !== "string" ||
    !row.name.trim() ||
    row.name.length > 24 ||
    !presets.includes(row.base) ||
    !Number.isInteger(row.color) ||
    !Number.isInteger(row.shape) ||
    !shapes[row.shape] ||
    !swatches[row.color] ||
    roles.includes(row.id)
  )
    return;
  roles.push(row.id);
  custom.set(row.id, row);
  names[row.id] = row.name;
  styleFor[row.id] =
    "Follow the role and preferences explicitly supplied by the user.";
}
if (typeof localStorage !== "undefined") {
  // Damaged rows are skipped. Existing profiles are left on disk.
  const rows = parsed<unknown>(localStorage.noseTeam, []);
  if (Array.isArray(rows)) rows.forEach(register);
}
const bases: Preset[] = [
  "dash",
  "poppy",
  "pip",
  "pip",
  "dash",
  "dash",
  "echo",
  "sage",
  "poppy",
  "sage",
];
export type Look = { name: string; shape: number; color: number };
export function lookOf(id: Role): Look | undefined {
  return custom.get(id);
}
export function restyle(id: Role, { name, shape, color }: Look) {
  const row = custom.get(id);
  if (!row || !name.trim()) return;
  const next = { ...row, name: name.trim(), shape, color, base: bases[color] };
  localStorage.noseTeam = JSON.stringify(
    [...custom.values()].map((x) => (x.id === id ? next : x)),
  );
  custom.set(id, next);
  names[id] = next.name;
  changed();
}
/** Hide a built-in companion. Its notes, tasks and schedule stay on this device. */
export function dismiss(id: Role) {
  localStorage.noseRoster = team()
    .filter((x) => x !== id && !x.startsWith("bot-"))
    .join(",");
  changed();
}
/** Delete a custom bot after its profile folder is gone. */
export async function removeBot(id: Role, erase: (id: Role) => Promise<void>) {
  if (!custom.has(id)) return;
  await erase(id);
  localStorage.noseTeam = JSON.stringify(
    [...custom.values()].filter((x) => x.id !== id),
  );
  localStorage.noseRoster = team()
    .filter((x) => x !== id)
    .join(",");
  for (const key of ["sound-", "route-", "recipes-"])
    localStorage.removeItem(key + id);
  custom.delete(id);
  roles.splice(roles.indexOf(id), 1);
  delete names[id];
  delete styleFor[id];
  changed();
}
export async function createBot(
  name: string,
  shape: number,
  color: number,
  persist: (id: Role) => Promise<void>,
) {
  const id: Role = `bot-${Array.from(crypto.getRandomValues(new Uint8Array(16)), (x) => x.toString(16).padStart(2, "0")).join("")}`;
  const base = bases[color];
  await persist(id);
  const row = { id, name: name.trim(), shape, color, base };
  localStorage.noseTeam = JSON.stringify([...custom.values(), row]);
  register(row);
  changed();
  return id;
}
export function template(id: Role): Preset {
  return (
    custom.get(id)?.base ??
    (presets.includes(id as Preset) ? (id as Preset) : "dash")
  );
}
export function CustomFace({ shape, color }: { shape: number; color: number }) {
  return (
    <svg viewBox="0 0 144 144" aria-hidden="true">
      <path d={shapes[shape]} fill={swatches[color]} />
      <g className="gaze">
        <g className="blink" fill={color === 3 ? "#352b28" : "white"}>
          <rect x="51" y="61" width="12" height="23" rx="6" />
          <rect x="81" y="61" width="12" height="23" rx="6" />
        </g>
        <path
          className="happyEyes"
          d="M50 74q7-12 14 0m16 0q7-12 14 0"
          fill="none"
          stroke="white"
          strokeWidth="5"
          strokeLinecap="round"
        />
      </g>
    </svg>
  );
}
export function specialty(id: Role, tr: boolean) {
  if (id.startsWith("bot-")) return tr ? "Özel bot" : "Custom bot";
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
  )[template(id)];
}

const ink = "#161523";
const designs = {
  nose: {
    body: "M15 95Q13 79 32 69L51 29C61 8 84 8 94 31L112 69Q132 77 130 97C129 115 110 124 95 117C83 132 62 132 49 117C29 123 16 112 15 95Z",
    shade: ["#8df5b9", "#26d399", "#02a783"],
    eyes: 77,
  },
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
  useTeam();
  const uid = "nose" + useId().replace(/[^a-z0-9]/gi, "");
  const fill = (id: string) => "url(#" + uid + id + ")";
  const bot = custom.get(role);
  if (bot)
    return (
      <span className={"mascot custom " + state} aria-hidden="true">
        <CustomFace {...bot} />
      </span>
    );
  const { body, shade, eyes } =
    designs[role === "nose" ? "nose" : template(role)];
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
        {role === "nose" && (
          <g>
            <ellipse
              cx="40"
              cy="102"
              rx="8"
              ry="4.5"
              fill="#097353"
              opacity=".44"
              transform="rotate(-14 40 102)"
            />
            <ellipse
              cx="105"
              cy="102"
              rx="8"
              ry="4.5"
              fill="#097353"
              opacity=".44"
              transform="rotate(14 105 102)"
            />
            <path
              d="M60 37Q64 26 75 27"
              fill="none"
              stroke="#fff"
              strokeOpacity=".55"
              strokeWidth="6"
              strokeLinecap="round"
            />
          </g>
        )}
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
