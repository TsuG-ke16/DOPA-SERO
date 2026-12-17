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

/// 一覧に名前が書いてあるか（書いてある場所が今の exe かどうかは見ない）
#[cfg(windows)]
fn value_exists() -> bool {
    reg(&["query", RUN_KEY, "/v", VALUE_NAME]).map(|o| o.status.success()).unwrap_or(false)
}

/// いま「起動したら開く」になっているか。
/// アプリを別の場所に動かしたあとは、古い場所が書いてあっても「オフ」として見せる
/// （オンにし直すと、今の場所で書きなおす）
#[cfg(windows)]
pub fn is_enabled() -> bool {
    let Ok(out) = reg(&["query", RUN_KEY, "/v", VALUE_NAME]) else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return true;
    };
    let exe = exe.display().to_string();
    // reg.exe の出力はコンソールの文字コード（日本語の Windows なら Shift_JIS）なので、
    // 日本語などが入った場所はうまく読み比べられない。英数字だけの場所のときだけ比べる
    if !exe.is_ascii() {
        return true;
    }
    String::from_utf8_lossy(&out.stdout).to_lowercase().contains(&exe.to_lowercase())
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
        if !value_exists() {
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
