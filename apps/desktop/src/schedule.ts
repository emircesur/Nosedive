export type Repeat = "once" | "daily" | "weekly";
export type Job = {
  id: string;
  role: string;
  title: string;
  detail: string;
  action: string;
  at: number;
  repeat: Repeat;
  done?: boolean;
};
export function slots(data: string): Job[] {
  try {
    const rows: unknown = JSON.parse(data);
    return Array.isArray(rows)
      ? rows.filter(
          (x) =>
            x &&
            typeof x.id === "string" &&
            typeof x.role === "string" &&
            typeof x.title === "string" &&
            typeof x.action === "string" &&
            typeof x.detail === "string" &&
            Number.isFinite(x.at) &&
            // Dates outside this range cannot be shown by the picker.
            x.at > 0 &&
            x.at < 4102444800000 &&
            ["once", "daily", "weekly"].includes(x.repeat),
        )
      : [];
  } catch {
    return [];
  }
}
export function due(rows: Job[], now: number) {
  return rows.filter((x) => !x.done && x.at <= now).sort((a, b) => a.at - b.at);
}
export function advance(job: Job, now: number): Job {
  if (job.repeat === "once") return { ...job, done: true };
  const d = new Date(job.at);
  const days = job.repeat === "weekly" ? 7 : 1;
  do {
    d.setDate(d.getDate() + days);
  } while (d.getTime() <= now);
  return { ...job, at: d.getTime() };
}
export function stamp(d: Date) {
  return new Date(d.getTime() - d.getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16);
}
