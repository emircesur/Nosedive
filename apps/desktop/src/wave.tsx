import { useEffect, useRef, type RefObject } from "react";
import mark from "./mark.svg";
import {
  Mic,
  Square,
  Volume2,
  AudioLines,
  Shapes,
  Smartphone,
  SlidersHorizontal,
} from "lucide-react";

export type Level = RefObject<number>;
export function measure(stream: MediaStream, level: Level) {
  const ctx = new AudioContext(),
    source = ctx.createMediaStreamSource(stream),
    meter = ctx.createAnalyser();
  source.connect(meter);
  meter.fftSize = 1024;
  const samples = new Float32Array(1024);
  const timer = setInterval(() => {
    meter.getFloatTimeDomainData(samples);
    let power = 0;
    for (const x of samples) power += x * x;
    level.current = Math.min(1, Math.sqrt(power / samples.length) * 7);
  }, 32);
  return () => {
    clearInterval(timer);
    level.current = 0;
    void ctx.close();
  };
}
export function Wave({
  level,
  active = false,
  still = false,
}: {
  level: Level;
  active?: boolean;
  still?: boolean;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const canvas = ref.current!,
      c = canvas.getContext("2d")!;
    let id = 0,
      last = 0,
      v = 0;
    function paint(t: number) {
      if (active && !still) id = requestAnimationFrame(paint);
      if (t > 0 && t - last < 28) return;
      last = t;
      v = v * 0.72 + level.current * 0.28;
      const time = active && !still ? t * 0.0017 : 0;
      c.clearRect(0, 0, 1100, 340);
      for (let family = 0; family < 2; family++) {
        const ink = c.createLinearGradient(0, 0, 1100, 0);
        ink.addColorStop(0, "#00aa7b00");
        ink.addColorStop(0.22, family ? "#04b6ae" : "#14ce78");
        ink.addColorStop(0.52, "#00b879");
        ink.addColorStop(0.79, family ? "#49d982" : "#00a799");
        ink.addColorStop(1, "#2ad39500");
        c.strokeStyle = ink;
        for (let k = 0; k < 29; k++) {
          const u = k / 28;
          c.globalAlpha = k === 0 ? 0.7 : 0.09 + Math.pow(1 - u, 3) * 0.18;
          c.lineWidth = k === 0 ? 2.4 : 1.35;
          c.beginPath();
          for (let x = 0; x <= 1100; x += 4) {
            const a = x / 1100,
              b = a - 0.5;
            const swell =
              (0.22 + 0.78 * Math.sin(Math.PI * a) ** 1.4) *
              (active ? 55 + v * 104 : 83);
            const phase = family ? 3.7 + u * 0.94 : 1.3 - u * 1.46;
            const y =
              170 +
              swell *
                ((1.08 - u * 0.5) *
                  Math.sin(16 * b + phase + time) *
                  Math.cos(4 * b + phase * 0.42 - time * 0.7) +
                  0.36 *
                    Math.sin(b * 29 + phase * 1.7 - time) *
                    Math.cos(u * 2.8 + 2 * b));
            c.lineTo(x, y);
          }
          c.stroke();
        }
      }
    }
    paint(0);
    return () => cancelAnimationFrame(id);
  }, [level, active, still]);
  return <canvas aria-hidden="true" width="1100" height="340" ref={ref} />;
}
export function Orb({
  level,
  listen = false,
  talk = false,
  still = false,
  onClick,
  label,
  waiting = false,
}: {
  level: Level;
  listen?: boolean;
  talk?: boolean;
  still?: boolean;
  onClick: () => void;
  label: string;
  waiting?: boolean;
}) {
  return (
    <div className={"soundstage" + (listen ? " listening" : "")}>
      <Wave level={level} active={listen || talk} still={still} />
      <button
        className="orb"
        aria-label={label}
        title={label}
        onClick={onClick}
      >
        {waiting || listen ? (
          <Square fill="currentColor" size={21} />
        ) : talk ? (
          <Volume2 size={33} />
        ) : (
          <Mic strokeWidth={1.85} size={34} />
        )}
      </button>
    </div>
  );
}
export function Brand() {
  return (
    <>
      <img className="dash" src={mark} alt="" draggable={false} />
      <b>Nosedive</b>
    </>
  );
}
export function Dock({
  tr,
  tab,
  go,
  phone = false,
}: {
  tr: boolean;
  tab: number;
  go: (n: number) => void;
  phone?: boolean;
}) {
  return (
    <nav className="dock">
      {[AudioLines, Shapes, Smartphone, SlidersHorizontal].map((I, i) => (
        <button key={i} onClick={() => go(i)} aria-pressed={tab === i}>
          <I size={phone ? 22 : 18} />
          {
            (tr
              ? ["Asistan", "Nose", "Cihazlar", "Ayarlar"]
              : ["Assistant", "Nose", "Devices", "Settings"])[i]
          }
        </button>
      ))}
    </nav>
  );
}
export const roles = ["dash", "pip", "sage"] as const;
export type Role = (typeof roles)[number];
export function Faces({
  tr,
  role,
  choose,
}: {
  tr: boolean;
  role: Role;
  choose: (v: Role) => void;
}) {
  return (
    <div className="faces">
      {roles.map((id, i) => (
        <button key={id} aria-pressed={id === role} onClick={() => choose(id)}>
          <Avatar role={id} />
          <strong>{["Dash", "Pip", "Sage"][i]}</strong>
          <small>
            {
              (tr
                ? ["Yardımcı", "Kısa yanıt", "Öğretmen"]
                : ["Helpful", "Brief", "Teacher"])[i]
            }
          </small>
        </button>
      ))}
    </div>
  );
}
export function Avatar({
  role,
  state = "idle",
}: {
  role: Role;
  state?: string;
}) {
  return <span aria-hidden className={"mascot " + role + " " + state} />;
}
