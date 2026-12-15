"""Unit and security tests for Dopa-Sero-Gaki core & local API."""

from __future__ import annotations

import http.client
import json
from pathlib import Path
import tempfile
import unittest

from core.frenemy import decide_frenemy_plan
from core.local_api import LocalStatusServer, sanitize_color, sanitize_message
from core.monitor import WindowInfo, classify_window
from core.pet_state import FORMS, PetState
from core.pixel_art import render_sprite, render_tray_icon
from integrations.adaption_client import derive_local_persona, parse_adaption_json


class MonitorTests(unittest.TestCase):
    def test_classification_rules(self) -> None:
        cases = [
            (WindowInfo("Code.exe", "main.py - Visual Studio Code", 1.0), "sero"),
            (WindowInfo("chrome.exe", "Python docs - Google 検索 - Google Chrome", 1.0), "sero"),
            (WindowInfo("chrome.exe", "面白い動画 - YouTube - Google Chrome", 1.0), "dopa"),
            (WindowInfo("steam.exe", "Steam", 1.0), "dopa"),
            (WindowInfo("VALORANT-Win64-Shipping.exe", "VALORANT", 1.0), "dopa"),
            (WindowInfo("Code.exe", "main.py", 120.0), "idle"),
            (WindowInfo("pythonw.exe", "ドパガキ＆セロガキ育成", 1.0), "neutral"),
        ]
        for info, expected in cases:
            self.assertEqual(classify_window(info).activity, expected, msg=str(info))


class PetStateTests(unittest.TestCase):
    def test_evolution_paths_and_persistence(self) -> None:
        st_sero = PetState()
        for _ in range(1000):
            st_sero.apply_activity("sero", 4.0, "Code.exe", "test")
        self.assertEqual(st_sero.get_form().form_id, "final_sero")

        st_dopa = PetState()
        for _ in range(1000):
            st_dopa.apply_activity("dopa", 4.0, "chrome.exe", "youtube")
        self.assertEqual(st_dopa.get_form().form_id, "final_dopa")

        with tempfile.TemporaryDirectory() as td:
            save_path = Path(td) / "save_data.json"
            st_dopa.save(save_path)
            loaded = PetState.load(save_path)
            self.assertEqual(loaded.get_form().form_id, "final_dopa")

    def test_load_clamps_corrupted_values(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            save_path = Path(td) / "save_data.json"
            save_path.write_text(
                json.dumps({"balance": 9999, "total_xp": -50, "dock_mode": "invalid"}),
                encoding="utf-8",
            )
            loaded = PetState.load(save_path)
            self.assertEqual(loaded.balance, 100.0)
            self.assertEqual(loaded.total_xp, 0.0)
            self.assertEqual(loaded.dock_mode, "above")


class FrenemyAndSpriteTests(unittest.TestCase):
    def test_frenemy_safety_constraints(self) -> None:
        p1 = decide_frenemy_plan(alignment="sero", activity="dopa", process_name="chrome.exe", target_hwnd=123)
        self.assertIsNotNone(p1)
        self.assertIn(p1.action_type, ("close_tab", "yt_sero_calm", "breathing_break", "open_google"))

        # Never close tabs on non-browser apps (e.g. games or editors)
        p2 = decide_frenemy_plan(alignment="sero", activity="dopa", process_name="steam.exe", target_hwnd=123)
        self.assertIsNotNone(p2)
        self.assertIn(p2.action_type, ("minimize", "breathing_break"))

        p3 = decide_frenemy_plan(alignment="dopa", activity="sero", process_name="Code.exe", target_hwnd=123)
        self.assertIsNotNone(p3)
        self.assertIn(p3.action_type, ("open_youtube", "minimize"))

    def test_all_sprites_render(self) -> None:
        for fid in FORMS:
            self.assertEqual(render_sprite(fid, 0, 4, flip_x=False).size, (64, 64))
            self.assertEqual(render_sprite(fid, 1, 4, flip_x=True).size, (64, 64))
            self.assertEqual(render_tray_icon(fid, "dopa", False, 64).size, (64, 64))


class LocalApiSecurityTests(unittest.TestCase):
    def setUp(self) -> None:
        self.received_events: list[dict] = []
        self.server = LocalStatusServer(
            lambda: {"form_id": "teen_dopa", "alignment": "dopa"},
            on_event=self.received_events.append,
            port=0,  # ephemeral port
            api_token="",
        )
        self.assertTrue(self.server.start())

    def tearDown(self) -> None:
        self.server.stop()

    def _request(self, method: str, path: str, headers: dict[str, str], body: bytes = b"") -> tuple[int, dict]:
        conn = http.client.HTTPConnection("127.0.0.1", self.server.port, timeout=3)
        try:
            conn.request(method, path, body=body, headers=headers)
            resp = conn.getresponse()
            raw = resp.read()
            data = json.loads(raw.decode("utf-8")) if raw else {}
            return resp.status, data
        finally:
            conn.close()

    def test_valid_status_and_event(self) -> None:
        status, data = self._request("GET", "/status", {"Host": f"127.0.0.1:{self.server.port}"})
        self.assertEqual(status, 200)
        self.assertEqual(data["alignment"], "dopa")

        payload = json.dumps({"message": "2倍速にしたぜ！\x00\n", "accent": "not-a-color"}).encode("utf-8")
        status, _ = self._request(
            "POST",
            "/event",
            {
                "Host": f"127.0.0.1:{self.server.port}",
                "Origin": "chrome-extension://abcdefghijklmnop",
                "Content-Type": "application/json",
            },
            payload,
        )
        self.assertEqual(status, 200)
        self.assertEqual(len(self.received_events), 1)
        self.assertEqual(self.received_events[0]["message"], "2倍速にしたぜ！")
        self.assertEqual(self.received_events[0]["accent"], "#EC4899")

    def test_blocks_dns_rebinding_host(self) -> None:
        status, _ = self._request("GET", "/status", {"Host": "evil.example.com"})
        self.assertEqual(status, 403)

    def test_blocks_arbitrary_web_origin(self) -> None:
        status, _ = self._request(
            "POST",
            "/event",
            {
                "Host": f"127.0.0.1:{self.server.port}",
                "Origin": "https://evil.example.com",
                "Content-Type": "application/json",
            },
            b'{"message":"hijack"}',
        )
        self.assertEqual(status, 403)

    def test_sanitizers(self) -> None:
        self.assertEqual(sanitize_message("a\x00b\nc" * 100)[:5], "a b c")
        self.assertLessEqual(len(sanitize_message("x" * 500)), 120)
        self.assertEqual(sanitize_color("#10B981"), "#10B981")
        self.assertEqual(sanitize_color("javascript:alert(1)"), "#EC4899")


class AdaptionTests(unittest.TestCase):
    def test_parse_adaption_json(self) -> None:
        raw = '''```json
        {
          "persona_title": "深夜のランク沼ドパガキ",
          "hobbies": ["#FPS", "YouTube"],
          "dialogue": "エイム温まってきたっしょ！あと1戦！！",
          "frenemy_line": "作業やめてYouTube開くぜ！",
          "frenemy_cooldown_sec": 60
        }
        ```'''
        advice = parse_adaption_json(raw)
        self.assertIsNotNone(advice)
        self.assertEqual(advice.persona_title, "深夜のランク沼ドパガキ")
        self.assertEqual(advice.hobbies, ["FPS", "YouTube"])
        self.assertEqual(advice.frenemy_cooldown_sec, 60.0)

    def test_derive_local_persona_and_safe_app_label(self) -> None:
        st = PetState()
        st.apply_activity("dopa", 30.0, "chrome.exe", "誘惑キーワード検知 (youtube)")
        st.apply_activity("dopa", 60.0, "VALORANT-Win64-Shipping.exe", "ゲーム/娯楽アプリ (VALORANT-Win64-Shipping.exe)")
        top = st.get_top_apps()
        self.assertEqual(top[0][0], "VALORANT-Win64-Shipping.exe")
        self.assertEqual(top[1][0], "youtube")
        advice = derive_local_persona(top, "dopa")
        self.assertIn("FPS", advice.hobbies)
        self.assertIn("ドパガキ", advice.persona_title)


if __name__ == "__main__":
    unittest.main()
