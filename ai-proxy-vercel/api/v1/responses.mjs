const ADAPTION_ENDPOINT = "https://api.prod.adaptionlabs.ai/api/v1/responses";
const MAX_INSTRUCTIONS_LEN = 2200;
const MAX_INPUT_LEN = 2200;
const MAX_OUTPUT_TOKENS = 512;
const WINDOW_MS = 10 * 60 * 1000;
const MAX_REQ_PER_WINDOW = 30;

const ipHits = new Map();

function isRateLimited(ip, now) {
  const prev = ipHits.get(ip) ?? [];
  const recent = prev.filter((t) => now - t < WINDOW_MS);
  if (recent.length >= MAX_REQ_PER_WINDOW) {
    ipHits.set(ip, recent);
    return true;
  }
  recent.push(now);
  ipHits.set(ip, recent);
  if (ipHits.size > 2000) {
    for (const [k, arr] of ipHits) {
      if (arr.length === 0 || now - arr[arr.length - 1] >= WINDOW_MS) ipHits.delete(k);
    }
  }
  return false;
}

export default async function handler(req, res) {
  if (req.method !== "POST") {
    return res.status(405).json({ error: "method_not_allowed" });
  }

  if (req.headers["x-dopa-sero-client"] !== "desktop-v1") {
    return res.status(403).json({ error: "forbidden_client" });
  }

  const rawKey = (process.env.ADAPTION_API_KEY || "")
    .trim()
    .replace(/^ADAPTION_API_KEY=/i, "")
    .trim()
    .replace(/^["']|["']$/g, "");
  if (!rawKey) {
    return res.status(503).json({ error: "proxy_not_configured" });
  }

  const xff = req.headers["x-forwarded-for"];
  const ip = typeof xff === "string" ? xff.split(",")[0].trim() : "unknown";
  if (isRateLimited(ip, Date.now())) {
    return res.status(429).json({ error: "rate_limited" });
  }

  const payload = req.body && typeof req.body === "object" ? req.body : null;
  if (!payload) {
    return res.status(400).json({ error: "invalid_json" });
  }

  const instructions = typeof payload.instructions === "string" ? payload.instructions.trim() : "";
  const input = typeof payload.input === "string" ? payload.input.trim() : "";
  if (!input || instructions.length > MAX_INSTRUCTIONS_LEN || input.length > MAX_INPUT_LEN) {
    return res.status(400).json({ error: "invalid_payload_size" });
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

  const model = process.env.ADAPTION_MODEL || "stack/gemma-4-26b-a4b-it-1";
  const isStack = model.startsWith("stack/") || model.startsWith("stack:");

  const upstreamBody = {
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
      Authorization: `Bearer ${rawKey}`,
      "Content-Type": "application/json",
      Accept: "application/json",
    },
    body: JSON.stringify(upstreamBody),
  });

  const text = await upstream.text();
  res.setHeader("Content-Type", "application/json; charset=utf-8");
  return res.status(upstream.status).send(text);
}
