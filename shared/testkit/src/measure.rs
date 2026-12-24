//! Medição de memória para os testes grandes.

use std::io;

/// Maior quantidade de memória que este processo já ocupou, em bytes.
///
/// O valor vem de fora do processo, porque pedi-lo direto ao Windows exigiria
/// `unsafe`. A consulta demora, então não serve para medir a todo momento.
///
/// # Errors
///
/// Falha se o sistema não informar o valor.
pub fn peak_memory() -> io::Result<u64> {
    let text = peak_text()?;
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.parse().map_err(io::Error::other)
}

#[cfg(windows)]
fn peak_text() -> io::Result<String> {
    let query = format!("(Get-Process -Id {}).PeakWorkingSet64", std::process::id());
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &query])
        .output()?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(target_os = "linux")]
fn peak_text() -> io::Result<String> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let line = status.lines().find(|line| line.starts_with("VmHWM:"));
    // O sistema informa em KiB.
    let kib: String = line
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    let kib: u64 = kib.parse().map_err(io::Error::other)?;
    Ok((kib * 1024).to_string())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn peak_text() -> io::Result<String> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn the_peak_follows_the_use() {
        const EXTRA: usize = 200 << 20;
        let before = super::peak_memory().unwrap();
        let block = std::hint::black_box(vec![1_u8; EXTRA]);
        let after = super::peak_memory().unwrap();
        drop(block);
        assert!(
            before > 0 && after >= before + EXTRA as u64 / 2,
            "{before} {after}"
        );
    }
}
