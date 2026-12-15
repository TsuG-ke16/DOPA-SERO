"""Entry point for Dopa-Sero-Gaki Taskbar Pet."""

from __future__ import annotations

import argparse
import ctypes

from core.env_loader import load_dotenv
from core.logging_setup import setup_logging
from ui.app_controller import DopaSeroApp
from ui.win32_utils import enable_dpi_awareness

ERROR_ALREADY_EXISTS = 183
kernel32 = ctypes.windll.kernel32


def main() -> None:
    load_dotenv()
    logger = setup_logging()
    enable_dpi_awareness()

    parser = argparse.ArgumentParser(description="ドパガキ＆セロガキ育成 タスクバー常駐ソフト")
    parser.add_argument(
        "--window",
        action="store_true",
        help="起動時に詳細育成ウィンドウも一緒に開く",
    )
    args = parser.parse_args()

    mutex = kernel32.CreateMutexW(None, False, "Global\\DopaSeroGakiAppMutex")
    if kernel32.GetLastError() == ERROR_ALREADY_EXISTS:
        logger.info("Another instance is already running; exiting.")
        return

    try:
        logger.info("Starting Dopa-Sero-Gaki (show_detail=%s)", args.window)
        app = DopaSeroApp(show_detail_on_start=args.window)
        app.run()
    except Exception:
        logger.exception("Unhandled fatal error in main()")
        raise
    finally:
        if mutex:
            kernel32.CloseHandle(mutex)


if __name__ == "__main__":
    main()
