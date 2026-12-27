//! Tiến trình trợ lý trên Windows (resources/helper.ps1): PowerShell + C# P/Invoke.
//! Sống suốt phiên chạy; mỗi yêu cầu là một dòng JSON, mỗi trả lời là một dòng JSON.
//! Khi Anh 7 thoát hoặc bị tắt đột ngột, stdin đóng lại và trợ lý tự hiện lại thanh tác vụ.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;

const SCRIPT: &str = include_str!("../resources/helper.ps1");

struct Proc {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

#[derive(Default)]
pub struct Helper(Mutex<Option<Proc>>);

/// JSON chỉ gồm ký tự ASCII (ký tự khác thành \uXXXX) để không phụ thuộc bảng mã của console.
fn ascii_json(v: &Value) -> String {
    let mut out = String::new();
    for ch in v.to_string().chars() {
        if ch.is_ascii() {
            out.push(ch);
        } else {
            let mut buf = [0u16; 2];
            for unit in ch.encode_utf16(&mut buf) {
                out.push_str(&format!("\\u{:04x}", unit));
            }
        }
    }
    out
}

fn spawn() -> Result<Proc, String> {
    let dir = crate::settings::dir();
    let script = dir.join("helper.ps1");
    std::fs::write(&script, SCRIPT).map_err(|e| format!("Không ghi được helper.ps1: {e}"))?;
    let log = std::fs::File::create(dir.join("helper.log"))
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null());

    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NoLogo", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg(std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().map_err(|e| format!("Không chạy được PowerShell: {e}"))?;
    let stdin = child.stdin.take().ok_or("Không mở được stdin của trợ lý")?;
    let stdout = child.stdout.take().ok_or("Không mở được stdout của trợ lý")?;
    Ok(Proc { child, stdin, stdout: BufReader::new(stdout) })
}

fn exchange(p: &mut Proc, req: &Value) -> Result<Value, String> {
    writeln!(p.stdin, "{}", ascii_json(req)).map_err(|e| e.to_string())?;
    p.stdin.flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    let n = p.stdout.read_line(&mut line).map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("Trợ lý Windows đã dừng (xem helper.log trong thư mục cấu hình anh7)".into());
    }
    let v: Value = serde_json::from_str(line.trim()).map_err(|e| format!("Trả lời không hợp lệ: {e}"))?;
    if v.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(v.get("data").cloned().unwrap_or(Value::Null))
    } else {
        Err(v.get("error").and_then(Value::as_str).unwrap_or("lỗi không rõ").to_string())
    }
}

impl Helper {
    pub fn call(&self, req: Value) -> Result<Value, String> {
        if !cfg!(target_os = "windows") {
            return Err("Chỉ dùng trên Windows".into());
        }
        let mut guard = self.0.lock().map_err(|_| "Trợ lý đang bị khoá".to_string())?;
        if guard.is_none() {
            *guard = Some(spawn()?);
        }
        let result = exchange(guard.as_mut().expect("vừa khởi tạo"), &req);
        if result.as_ref().is_err_and(|e| e.starts_with("Trợ lý Windows đã dừng")) {
            *guard = None; // lần gọi sau sẽ khởi động lại
        }
        result
    }

    /// Gọi khi thoát: trợ lý hiện lại thanh tác vụ rồi tự kết thúc.
    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.0.lock() {
            if let Some(mut p) = guard.take() {
                let _ = exchange(&mut p, &json!({ "cmd": "quit" }));
                drop(p.stdin);
                let _ = p.child.wait();
            }
        }
    }
}
