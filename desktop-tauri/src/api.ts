import type { PetStatus } from "./types";

export const API_BASE = "http://127.0.0.1:18429";

export async function fetchStatus(): Promise<PetStatus | null> {
  try {
    const res = await fetch(`${API_BASE}/status`, { cache: "no-store" });
    if (!res.ok) return null;
    return (await res.json()) as PetStatus;
  } catch {
    return null;
  }
}

export async function sendAction(
  action: string,
  extra: Record<string, unknown> = {}
): Promise<Record<string, unknown> | null> {
  try {
    const res = await fetch(`${API_BASE}/action`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action, ...extra }),
    });
    if (!res.ok) return null;
    return (await res.json()) as Record<string, unknown>;
  } catch {
    return null;
  }
}

export function spriteUrl(formId: string, frame = 0): string {
  return `/sprites/${formId}_${frame % 2}.png`;
}

export function formatDuration(seconds: number): string {
  const sec = Math.max(0, Math.floor(seconds));
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  if (h > 0) return `${h}時間${String(m).padStart(2, "0")}分`;
  if (m > 0) return `${m}分${String(s).padStart(2, "0")}秒`;
  return `${s}秒`;
}
