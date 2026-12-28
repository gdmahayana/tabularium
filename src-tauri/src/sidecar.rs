// SPDX-License-Identifier: AGPL-3.0-only
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use serde_json::{json, Value};

pub struct Sidecar {
    _child: Child,
    stdin:  Mutex<ChildStdin>,
    stdout: Mutex<BufReader<ChildStdout>>,
    next_id: Mutex<u64>,
}

/// Letak program sidecar. Pemasang menaruhnya di folder `sidecar` di antara resource aplikasi;
/// saat pengembangan, program atau skrip pembungkusnya ada di sebelah aplikasi.
pub fn cari_program(resource_dir: Option<&Path>, exe_dir: Option<&Path>) -> PathBuf {
    let nama = format!("tabularium-sidecar{}", std::env::consts::EXE_SUFFIX);
    [resource_dir.map(|d| d.join("sidecar")), exe_dir.map(Path::to_path_buf)]
        .into_iter()
        .flatten()
        .map(|d| d.join(&nama))
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(nama))
}

impl Sidecar {
    pub fn spawn(exe: &Path) -> Result<Self, String> {
        let mut perintah = Command::new(exe);
        // Tanpa ini Windows membuka jendela konsol hitam di samping aplikasi (CREATE_NO_WINDOW).
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut perintah, 0x0800_0000);
        let mut child = perintah
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("Gagal menjalankan sidecar: {e}"))?;
        let stdin  = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Ok(Self {
            _child:  child,
            stdin:   Mutex::new(stdin),
            stdout:  Mutex::new(stdout),
            next_id: Mutex::new(1),
        })
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = {
            let mut n = self.next_id.lock().unwrap();
            let id = *n;
            *n += 1;
            id
        };
        let req = json!({"id": id, "method": method, "params": params});
        let mut line = serde_json::to_string(&req).unwrap();
        line.push("
".chars().next().unwrap());
        self.stdin.lock().unwrap().write_all(line.as_bytes())
            .map_err(|e| format!("Gagal kirim ke sidecar: {e}"))?;
        let mut resp_line = String::new();
        self.stdout.lock().unwrap().read_line(&mut resp_line)
            .map_err(|e| format!("Gagal baca dari sidecar: {e}"))?;
        let resp: Value = serde_json::from_str(resp_line.trim())
            .map_err(|e| format!("Respons sidecar tidak valid: {e}"))?;
        if let Some(err) = resp.get("error") {
            return Err(err["message"].as_str().unwrap_or("Error sidecar").to_string());
        }
        Ok(resp["result"].clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_dari_pemasang_didahulukan() {
        let akar = tempfile::tempdir().unwrap();
        let (res, exe) = (akar.path().join("res"), akar.path().join("bin"));
        std::fs::create_dir_all(res.join("sidecar")).unwrap();
        std::fs::create_dir_all(&exe).unwrap();
        let nama = format!("tabularium-sidecar{}", std::env::consts::EXE_SUFFIX);

        assert_eq!(cari_program(Some(&res), Some(&exe)), PathBuf::from(&nama));
        std::fs::write(exe.join(&nama), b"").unwrap();
        assert_eq!(cari_program(Some(&res), Some(&exe)), exe.join(&nama));
        std::fs::write(res.join("sidecar").join(&nama), b"").unwrap();
        assert_eq!(cari_program(Some(&res), Some(&exe)), res.join("sidecar").join(&nama));
    }
}
