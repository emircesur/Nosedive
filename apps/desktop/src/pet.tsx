import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { type Role, roles, Avatar } from "./characters";

let display = Promise.resolve();
function edge(visible: boolean) {
  display = display
    .then(() => invoke<void>("edge_pet", { visible }))
    .catch(() => {
      if (visible) window.dispatchEvent(new Event("pet-error"));
    });
}
export function usePet(role: Role, phase: string, tr: boolean) {
  const [failed, setFailed] = useState(false);
  const enabled = localStorage.edgePet === "1";
  useEffect(() => {
    if (!enabled) return;
    const error = () => setFailed(true);
    window.addEventListener("pet-error", error);
    edge(true);
    return () => {
      window.removeEventListener("pet-error", error);
      edge(false);
    };
  }, [enabled]);
  useEffect(() => {
    if (enabled) localStorage.petSignal = JSON.stringify({ role, phase, tr });
  }, [enabled, role, phase, tr]);
  return failed;
}
export function Pet() {
  const read = () => {
    try {
      return JSON.parse(localStorage.petSignal || "{}");
    } catch {
      return {};
    }
  };
  const [msg, set] = useState(read);
  useEffect(() => {
    const update = () => set(read());
    window.addEventListener("storage", update);
    return () => window.removeEventListener("storage", update);
  }, []);
  const role = roles.find((id) => id === msg.role) || "nose";
  const states: Record<string, string[]> = {
    idle: ["Hazır", "Ready"],
    picking: ["Hedef seç", "Pick target"],
    review: ["Onay bekliyor", "Review"],
    verify: ["Kontrol", "Checking"],
    planning: ["Düşünüyor", "Thinking"],
    observing: ["İnceliyor", "Reading"],
    error: ["Durdu", "Stopped"],
    marked: ["Gösterildi", "Shown"],
    mark: ["Hedef", "Target"],
    input: ["İletildi", "Submitted"],
    verified: ["Doğrulandı", "Verified"],
    submitted: ["İletildi", "Submitted"],
    ended: ["Kontrol et", "Check result"],
    limit: ["Sınır", "Limit"],
  };
  const phase = Object.hasOwn(states, msg.phase) ? msg.phase : "idle";
  return (
    <div className="edgePet" data-reduce={localStorage.reduced === "1"}>
      <Avatar role={role} state={phase} />
      <span>{states[phase][msg.tr ? 0 : 1]}</span>
    </div>
  );
}
