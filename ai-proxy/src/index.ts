interface Env {
  ADAPTION_API_KEY: string;
  ADAPTION_MODEL: string;
}

const ADAPTION_ENDPOINT = "https://api.prod.adaptionlabs.ai/api/v1/responses";
const MAX_INSTRUCTIONS_LEN = 2200;
const MAX_INPUT_LEN = 2200;
const MAX_OUTPUT_TOKENS = 512;
const WINDOW_MS = 10 * 60 * 1000;
const MAX_REQ_PER_WINDOW = 30;

// Isolate-local sliding-window rate limiter per client IP
const ipHits = new Map<string, number[]>();

function isRateLimited(ip: string, now: number): boolean {
  const prev = ipHits.get(ip) ?? [];
  const recent = prev.filter((t) => now - t < WINDOW_MS);
  if (recent.length >= MAX_REQ_PER_WINDOW) {
    ipHits.set(ip, recent);
    return true;
  }
  recent.push(now);
  ipHits.set(ip, recent);
  if (ipHits.size > 2000) {
    // Periodic cleanup of stale IP entries
    for (const [k, arr] of ipHits) {
      if (arr.length === 0 || now - arr[arr.length - 1] >= WINDOW_MS) {
        ipHits.delete(k);
      }
    }
  }
  return false;
}

function jsonResp(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8" },
  });
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    if (request.method === "GET" && url.pathname === "/health") {
      return jsonResp({
        ok: true,
        service: "dopa-sero-ai-proxy",
        model: env.ADAPTION_MODEL,
        configured: Boolean(env.ADAPTION_API_KEY),
      });
    }

    if (request.method !== "POST" || url.pathname !== "/v1/responses") {
      return jsonResp({ error: "not_found" }, 404);
    }

    if (request.headers.get("X-Dopa-Sero-Client") !== "desktop-v1") {
      return jsonResp({ error: "forbidden_client" }, 403);
    }

    if (!env.ADAPTION_API_KEY) {
      return jsonResp({ error: "proxy_not_configured" }, 503);
    }

    const ip = request.headers.get("CF-Connecting-IP") ?? "unknown";
    if (isRateLimited(ip, Date.now())) {
      return jsonResp({ error: "rate_limited" }, 429);
    }

    let payload: {
      instructions?: unknown;
      input?: unknown;
      max_output_tokens?: unknown;
      temperature?: unknown;
    };
    try {
      payload = await request.json();
    } catch {
      return jsonResp({ error: "invalid_json" }, 400);
    }

    const instructions = typeof payload.instructions === "string" ? payload.instructions.trim() : "";
    const input = typeof payload.input === "string" ? payload.input.trim() : "";
    if (!input || instructions.length > MAX_INSTRUCTIONS_LEN || input.length > MAX_INPUT_LEN) {
      return jsonResp({ error: "invalid_payload_size" }, 400);
    }

    const requestedTokens =
      typeof payload.max_output_tokens === "number" && Number.isFinite(payload.max_output_tokens)
        ? Math.floor(payload.max_output_tokens)
        : MAX_OUTPUT_TOKENS;
    const maxOutputTokens = Math.min(Math.max(64, requestedTokens), MAX_OUTPUT_TOKENS);

    const requestedTemp =
      typeof payload.temperature === "number" && Number.isFinite(payload.temperature)
        ? payload.temperature
        : 0.9;
    const temperature = Math.min(Math.max(0.1, requestedTemp), 1.2);

    const model = env.ADAPTION_MODEL || "stack/gemma-4-26b-a4b-it-1";
    const isStack = model.startsWith("stack/") || model.startsWith("stack:");

    const upstreamBody: Record<string, unknown> = {
      model,
      instructions,
      input,
      max_output_tokens: maxOutputTokens,
      temperature,
    };
    if (isStack) {
      upstreamBody.agentic_memory = true;
      upstreamBody.self_improvement = true;
    }

    const upstream = await fetch(ADAPTION_ENDPOINT, {
      method: "POST",
      headers: {
        Authorization: `Bearer ${env.ADAPTION_API_KEY}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(upstreamBody),
    });

    const text = await upstream.text();
    return new Response(text, {
      status: upstream.status,
      headers: { "Content-Type": "application/json; charset=utf-8" },
    });
  },
};
