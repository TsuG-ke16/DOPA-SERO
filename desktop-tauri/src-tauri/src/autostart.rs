//! 「パソコンを起動したら開く」の設定。
//!
//! Windows の「ログインしたら動かすアプリ」の一覧（HKCU\...\Run）に、このアプリの exe を書く・消す。
//! 自分のユーザーの場所（HKCU）だけをさわり、管理者の権限はいらない。
//! 設定画面のスイッチを押したときだけ呼ぶ（勝手には書かない）。

/// 一覧に書くときの名前
#[cfg(windows)]
const VALUE_NAME: &str = "DOPA-SERO";
#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// reg.exe を、黒い画面（コンソール）を出さずに動かす
#[cfg(windows)]
fn reg(args: &[&str]) -> std::io::Result<std::process::Output> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg.exe").args(args).creation_flags(CREATE_NO_WINDOW).output()
}

/// いま「起動したら開く」になっているか
#[cfg(windows)]
pub fn is_enabled() -> bool {
    reg(&["query", RUN_KEY, "/v", VALUE_NAME]).map(|o| o.status.success()).unwrap_or(false)
}

/// オン・オフを切りかえる。うまくいったら、切りかえたあとの状態を返す
#[cfg(windows)]
pub fn set_enabled(enabled: bool) -> Result<bool, String> {
    let out = if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("アプリの場所が分かりませんでした: {e}"))?;
        // 空白を含む場所でも動くように、exe の場所を "" でくくって書く
        let data = format!("\"{}\"", exe.display());
        reg(&["add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &data, "/f"])
    } else {
        if !is_enabled() {
            return Ok(false);
        }
        reg(&["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
    }
    .map_err(|e| format!("設定を変えられませんでした: {e}"))?;
    if !out.status.success() {
        return Err("設定を変えられませんでした".into());
    }
    Ok(is_enabled())
}

#[cfg(not(windows))]
pub fn is_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_enabled(_enabled: bool) -> Result<bool, String> {
    Err("この設定は Windows だけで使えます".into())
}
