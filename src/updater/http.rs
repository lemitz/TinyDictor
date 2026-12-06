//! Минималистичный HTTPS GET клиент без сторонних сетевых крейтов:
//! - Windows: нативный `WinHTTP` (системный TLS, сертификаты и прокси).
//! - macOS / Linux: системный `/usr/bin/curl` с жёстким `--proto =https`.

pub struct HttpResponse {
    pub status: u16,
    pub etag: Option<String>,
    pub body: Vec<u8>,
}

const ALLOWED_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "raw.githubusercontent.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// Разбирает HTTPS URL на `(host, port, path_and_query)`. Запрещает любые схемы кроме `https://`.
pub fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Разрешены только HTTPS-ссылки".to_string())?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err("Некорректный адрес сервера".to_string());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => {
            let port: u16 = p
                .parse()
                .map_err(|_| "Некорректный порт в URL".to_string())?;
            (h, port)
        }
        None => (authority, 443),
    };
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return Err("Некорректное имя хоста".to_string());
    }
    Ok((host.to_ascii_lowercase(), port, path.to_string()))
}

/// Проверяет, что URL относится к доверенным доменам GitHub и использует HTTPS.
pub fn validate_github_url(url: &str) -> Result<(), String> {
    let (host, port, _) = parse_https_url(url)?;
    if port != 443 {
        return Err(format!("Недопустимый порт для GitHub URL: {port}"));
    }
    if ALLOWED_HOSTS.contains(&host.as_str()) {
        Ok(())
    } else {
        Err(format!("Недоверенный хост обновления: {host}"))
    }
}

pub fn user_agent() -> String {
    format!("Dictor/{} (tinyasr-desktop)", env!("CARGO_PKG_VERSION"))
}

#[cfg(target_os = "windows")]
pub fn https_get(
    url: &str,
    if_none_match: Option<&str>,
    accept_header: Option<&str>,
    max_bytes: usize,
    timeout_ms: u32,
) -> Result<HttpResponse, String> {
    validate_github_url(url)?;
    let (host, port, path) = parse_https_url(url)?;
    winhttp_get(
        &host,
        port,
        &path,
        if_none_match,
        accept_header,
        max_bytes,
        timeout_ms,
    )
}

#[cfg(target_os = "windows")]
fn winhttp_get(
    host: &str,
    port: u16,
    path: &str,
    if_none_match: Option<&str>,
    accept_header: Option<&str>,
    max_bytes: usize,
    timeout_ms: u32,
) -> Result<HttpResponse, String> {
    use std::ffi::c_void;
    use windows::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_OPTION_REDIRECT_POLICY,
        WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP, WINHTTP_QUERY_ETAG,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
        WinHttpSetTimeouts,
    };
    use windows::core::{PCWSTR, w};

    struct HandleGuard(*mut c_void);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let ua_w = wide_null(&user_agent());
    let host_w = wide_null(host);
    let path_w = wide_null(path);

    let mut headers = String::new();
    if let Some(accept) = accept_header {
        headers.push_str("Accept: ");
        headers.push_str(accept);
        headers.push_str("\r\n");
    }
    if let Some(etag) = if_none_match
        && !etag.trim().is_empty()
    {
        headers.push_str("If-None-Match: ");
        headers.push_str(etag.trim());
        headers.push_str("\r\n");
    }
    let headers_w: Vec<u16> = headers.encode_utf16().collect();

    unsafe {
        let session_raw = WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session_raw.is_null() {
            return Err("Не удалось инициализировать WinHTTP".to_string());
        }
        let session = HandleGuard(session_raw);

        let t = timeout_ms.min(i32::MAX as u32) as i32;
        let _ = WinHttpSetTimeouts(session.0, t, t, t, t);

        let redirect_policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        let _ = WinHttpSetOption(
            Some(session.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&redirect_policy.to_ne_bytes()),
        );

        let connect_raw = WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), port, 0);
        if connect_raw.is_null() {
            return Err(format!("Не удалось подключиться к {host}"));
        }
        let connect = HandleGuard(connect_raw);

        let request_raw = WinHttpOpenRequest(
            connect.0,
            w!("GET"),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request_raw.is_null() {
            return Err("Не удалось создать HTTPS-запрос".to_string());
        }
        let request = HandleGuard(request_raw);

        let hdr_slice = if headers_w.is_empty() {
            None
        } else {
            Some(headers_w.as_slice())
        };
        WinHttpSendRequest(request.0, hdr_slice, None, 0, 0, 0)
            .map_err(|e| format!("Ошибка отправки запроса к {host}: {e}"))?;

        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("Нет ответа от {host}: {e}"))?;

        let mut status_code: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast::<c_void>()),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("Не удалось прочитать HTTP-статус: {e}"))?;

        let mut etag_buf = [0u16; 256];
        let mut etag_bytes = (etag_buf.len() * 2) as u32;
        let etag = if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_ETAG,
            PCWSTR::null(),
            Some(etag_buf.as_mut_ptr().cast::<c_void>()),
            &mut etag_bytes,
            std::ptr::null_mut(),
        )
        .is_ok()
        {
            let units = (etag_bytes as usize) / 2;
            let s = String::from_utf16_lossy(&etag_buf[..units.min(etag_buf.len())]);
            let trimmed = s.trim_matches('\0').trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        } else {
            None
        };

        let mut body = Vec::new();
        if status_code != 304 {
            let mut chunk = [0u8; 32 * 1024];
            loop {
                let mut avail: u32 = 0;
                WinHttpQueryDataAvailable(request.0, &mut avail)
                    .map_err(|e| format!("Ошибка чтения ответа: {e}"))?;
                if avail == 0 {
                    break;
                }
                let to_read = (avail as usize).min(chunk.len());
                let mut read: u32 = 0;
                WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr().cast::<c_void>(),
                    to_read as u32,
                    &mut read,
                )
                .map_err(|e| format!("Ошибка загрузки данных: {e}"))?;
                if read == 0 {
                    break;
                }
                if body.len().saturating_add(read as usize) > max_bytes {
                    return Err(format!(
                        "Ответ сервера превысил допустимый лимит ({max_bytes} байт)"
                    ));
                }
                body.extend_from_slice(&chunk[..read as usize]);
            }
        }

        Ok(HttpResponse {
            status: status_code as u16,
            etag,
            body,
        })
    }
}

#[cfg(not(target_os = "windows"))]
pub fn https_get(
    url: &str,
    if_none_match: Option<&str>,
    accept_header: Option<&str>,
    max_bytes: usize,
    timeout_ms: u32,
) -> Result<HttpResponse, String> {
    use std::process::Command;

    validate_github_url(url)?;
    let timeout_s = timeout_ms.div_ceil(1000).max(5).to_string();
    let max_size_s = max_bytes.to_string();

    let mut cmd = Command::new("/usr/bin/curl");
    cmd.args([
        "-sS",
        "-L",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-time",
        &timeout_s,
        "--max-filesize",
        &max_size_s,
        "-A",
        &user_agent(),
        "-D",
        "-",
        "-o",
        "-",
    ]);
    if let Some(accept) = accept_header {
        cmd.args(["-H", &format!("Accept: {accept}")]);
    }
    if let Some(etag) = if_none_match
        && !etag.trim().is_empty()
    {
        cmd.args(["-H", &format!("If-None-Match: {}", etag.trim())]);
    }
    cmd.arg(url);

    let output = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить curl: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Ошибка сети: {}", stderr.trim()));
    }

    split_curl_response(&output.stdout, max_bytes)
}

#[cfg(not(target_os = "windows"))]
fn split_curl_response(raw: &[u8], max_bytes: usize) -> Result<HttpResponse, String> {
    let mut cursor = 0usize;
    let mut last_status = 0u16;
    let mut last_etag = None;

    while let Some(rel) = raw[cursor..].windows(4).position(|w| w == b"\r\n\r\n") {
        let header_block = &raw[cursor..cursor + rel];
        let header_text = String::from_utf8_lossy(header_block);
        let first_line = header_text.lines().next().unwrap_or_default();
        if !first_line.starts_with("HTTP/") {
            break;
        }
        last_status = first_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        last_etag = None;
        for line in header_text.lines().skip(1) {
            if let Some((k, v)) = line.split_once(':')
                && k.trim().eq_ignore_ascii_case("etag")
            {
                let trimmed = v.trim();
                if !trimmed.is_empty() {
                    last_etag = Some(trimmed.to_string());
                }
            }
        }
        cursor += rel + 4;
        if !(300..400).contains(&last_status) || last_status == 304 {
            break;
        }
    }

    if last_status == 0 {
        return Err("Некорректный HTTP-ответ".to_string());
    }
    let body = &raw[cursor..];
    if body.len() > max_bytes {
        return Err(format!(
            "Ответ сервера превысил допустимый лимит ({max_bytes} байт)"
        ));
    }
    Ok(HttpResponse {
        status: last_status,
        etag: last_etag,
        body: body.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_allowed_github_urls_and_rejects_downgrades() {
        assert!(validate_github_url("https://api.github.com/repos/dkaraush/tinyasr").is_ok());
        assert!(
            validate_github_url("https://raw.githubusercontent.com/dkaraush/tinyasr/main/a").is_ok()
        );
        assert!(validate_github_url("http://github.com/a/b").is_err());
        assert!(validate_github_url("https://evil.example.com/dictor.exe").is_err());
        assert!(validate_github_url("https://github.com:8443/a/b").is_err());
        assert!(validate_github_url("https://user@github.com/a/b").is_err());
    }
}
