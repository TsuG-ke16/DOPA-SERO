export default function handler(req, res) {
  const rawKey = (process.env.ADAPTION_API_KEY || "")
    .trim()
    .replace(/^ADAPTION_API_KEY=/i, "")
    .trim()
    .replace(/^["']|["']$/g, "");
  res.status(200).json({
    ok: true,
    service: "dopa-sero-ai-proxy-vercel",
    model: process.env.ADAPTION_MODEL || "stack/gemma-4-26b-a4b-it-1",
    configured: Boolean(rawKey),
  });
}
