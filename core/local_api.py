"""Secure localhost HTTP API for browser extension communication.

Security controls:
- Binds strictly to 127.0.0.1 (loopback only).
- Validates Host header to prevent DNS rebinding attacks.
- Rejects cross-origin requests from arbitrary websites (allows only extension origins or no Origin).
- Enforces payload size limits, message sanitization, and rate limiting on POST /event.
- Optional shared token check via DOPA_SERO_API_TOKEN env var.
"""

from __future__ import annotations

from collections import deque
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import logging
import os
import re
import threading
import time
from typing import Any, Callable

logger = logging.getLogger("dopa_sero_gaki.local_api")

DEFAULT_HOST = "127.0.0.1"
DEFAULT_PORT = 18429
MAX_BODY_BYTES = 4096
MAX_MESSAGE_LEN = 120
EVENT_MIN_INTERVAL_SEC = 0.5
HEX_COLOR_RE = re.compile(r"^#[0-9a-fA-F]{6}$")
CONTROL_CHARS_RE = re.compile(r"[\x00-\x1f\x7f]")


def sanitize_message(raw: Any) -> str:
    text = str(raw or "")
    text = CONTROL_CHARS_RE.sub(" ", text).strip()
    return text[:MAX_MESSAGE_LEN]


def sanitize_color(raw: Any, default: str = "#EC4899") -> str:
    val = str(raw or "").strip()
    return val if HEX_COLOR_RE.match(val) else default


class LocalStatusServer:
    """Thread-safe localhost HTTP API with DNS-rebinding, Origin, and rate-limit protection."""

    def __init__(
        self,
        get_payload: Callable[[], dict[str, Any]],
        on_event: Callable[[dict[str, Any]], None] | None = None,
        *,
        host: str = DEFAULT_HOST,
        port: int = DEFAULT_PORT,
        api_token: str | None = None,
    ) -> None:
        self.get_payload = get_payload
        self.on_event = on_event
        self.host = host
        self.port = port
        self.api_token = api_token if api_token is not None else os.environ.get("DOPA_SERO_API_TOKEN", "").strip()
        self.server: ThreadingHTTPServer | None = None
        self.thread: threading.Thread | None = None
        self._last_event_ts = 0.0
        self._event_lock = threading.Lock()
        self._recent_events: deque[float] = deque(maxlen=20)

    def _is_allowed_host(self, host_header: str | None) -> bool:
        if not host_header:
            return False
        h = host_header.strip().lower()
        return h in (
            f"127.0.0.1:{self.port}",
            f"localhost:{self.port}",
            "127.0.0.1",
            "localhost",
        )

    @staticmethod
    def _is_allowed_origin(origin_header: str | None) -> bool:
        if not origin_header:
            return True
        o = origin_header.strip().lower()
        return o.startswith("chrome-extension://") or o.startswith("moz-extension://")

    def _check_token(self, token_header: str | None) -> bool:
        if not self.api_token:
            return True
        return (token_header or "").strip() == self.api_token

    def start(self) -> bool:
        parent = self

        class Handler(BaseHTTPRequestHandler):
            def _write_json(self, status: int, payload: dict[str, Any], origin: str | None = None) -> None:
                body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
                self.send_response(status)
                self.send_header("Content-Type", "application/json; charset=utf-8")
                self.send_header("Cache-Control", "no-store")
                self.send_header("X-Content-Type-Options", "nosniff")
                if origin and parent._is_allowed_origin(origin):
                    self.send_header("Access-Control-Allow-Origin", origin)
                    self.send_header("Vary", "Origin")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def _guard_request(self) -> tuple[bool, str | None]:
                origin = self.headers.get("Origin")
                if not parent._is_allowed_host(self.headers.get("Host")):
                    self._write_json(403, {"error": "forbidden_host"})
                    return False, origin
                if not parent._is_allowed_origin(origin):
                    self._write_json(403, {"error": "forbidden_origin"})
                    return False, origin
                if not parent._check_token(self.headers.get("X-API-Token")):
                    self._write_json(401, {"error": "unauthorized"}, origin)
                    return False, origin
                return True, origin

            def do_GET(self) -> None:
                ok, origin = self._guard_request()
                if not ok:
                    return
                if self.path.split("?")[0] != "/status":
                    self._write_json(404, {"error": "not_found"}, origin)
                    return
                try:
                    self._write_json(200, parent.get_payload(), origin)
                except Exception:
                    logger.exception("Failed to serve /status")
                    self._write_json(500, {"error": "internal_error"}, origin)

            def do_POST(self) -> None:
                ok, origin = self._guard_request()
                if not ok:
                    return
                if self.path.split("?")[0] != "/event":
                    self._write_json(404, {"error": "not_found"}, origin)
                    return

                now = time.monotonic()
                with parent._event_lock:
                    if now - parent._last_event_ts < EVENT_MIN_INTERVAL_SEC:
                        self._write_json(429, {"error": "rate_limited"}, origin)
                        return
                    parent._last_event_ts = now
                    parent._recent_events.append(now)

                try:
                    length = int(self.headers.get("Content-Length", "0"))
                except ValueError:
                    self._write_json(400, {"error": "invalid_content_length"}, origin)
                    return
                if length <= 0 or length > MAX_BODY_BYTES:
                    self._write_json(400, {"error": "invalid_body_size"}, origin)
                    return

                try:
                    raw = self.rfile.read(length)
                    data = json.loads(raw.decode("utf-8"))
                except Exception:
                    self._write_json(400, {"error": "invalid_json"}, origin)
                    return

                if not isinstance(data, dict):
                    self._write_json(400, {"error": "invalid_payload"}, origin)
                    return

                clean_msg = sanitize_message(data.get("message"))
                if not clean_msg:
                    self._write_json(400, {"error": "empty_message"}, origin)
                    return

                clean_event = {
                    "message": clean_msg,
                    "accent": sanitize_color(data.get("accent")),
                }
                if parent.on_event:
                    try:
                        parent.on_event(clean_event)
                    except Exception:
                        logger.exception("Failed handling /event")
                self._write_json(200, {"ok": True}, origin)

            def do_OPTIONS(self) -> None:
                origin = self.headers.get("Origin")
                if not parent._is_allowed_host(self.headers.get("Host")) or not parent._is_allowed_origin(origin):
                    self.send_response(403)
                    self.end_headers()
                    return
                self.send_response(204)
                if origin:
                    self.send_header("Access-Control-Allow-Origin", origin)
                    self.send_header("Vary", "Origin")
                self.send_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
                self.send_header("Access-Control-Allow-Headers", "Content-Type, X-API-Token")
                self.end_headers()

            def log_message(self, format: str, *args) -> None:
                return

        try:
            self.server = ThreadingHTTPServer((self.host, self.port), Handler)
            self.server.daemon_threads = True
            self.port = self.server.server_address[1]
            self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
            self.thread.start()
            logger.info("LocalStatusServer started on %s:%s", self.host, self.port)
            return True
        except OSError as exc:
            logger.warning("Could not start LocalStatusServer on %s:%s (%s)", self.host, self.port, exc)
            self.server = None
            return False

    def stop(self) -> None:
        if self.server is not None:
            try:
                self.server.shutdown()
                self.server.server_close()
            except Exception:
                pass
            self.server = None
