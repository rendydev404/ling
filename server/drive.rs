//! Google Drive private proxy, zero-OAuth link mode (port of `src/lib/google-drive.ts`).
//!
//! The admin shares a PDF as "Anyone with the link (Viewer)" and pastes the link. Members never
//! see the Drive link or file id: PDF bytes stream through `/api/reader/{id}` (HTTP Range) and
//! cover thumbnails through `/api/ebooks/{id}/cover`.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use regex::Regex;
use reqwest::header::{
    CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, HeaderMap, RANGE,
};
use reqwest::{Client, Response};

use crate::error::ApiError;

const DOWNLOAD_URL: &str = "https://drive.usercontent.google.com/download";
const THUMBNAIL_URL: &str = "https://drive.google.com/thumbnail";
const USER_AGENT: &str = "Mozilla/5.0 (compatible; LingStorefrontReader/1.0)";
const CONFIRM_TTL: Duration = Duration::from_secs(10 * 60);

static FILE_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{10,120}$").unwrap());
static FOLDER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)/folders/[A-Za-z0-9_-]+").unwrap());
static DOCS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)docs\.google\.com/(document|spreadsheets|presentation)/").unwrap()
});
static PATH_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)/(?:file/)?d/([A-Za-z0-9_-]{10,120})(?:[/?#]|$)").unwrap());
static LOGIN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)accounts\.google\.com|ServiceLogin").unwrap());
static DOWNLOAD_FORM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)download-form|name=["']uuid["']"#).unwrap());
static INPUT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<input\b[^>]*>").unwrap());
static NAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bname=["']([^"']+)["']"#).unwrap());
static VALUE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bvalue=["']([^"']*)["']"#).unwrap());
static CD_UTF8_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)filename\*\s*=\s*UTF-8''([^;\r\n]+)").unwrap());
static CD_QUOTED_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)filename\s*=\s*"([^"]+)""#).unwrap());
static CD_PLAIN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)filename\s*=\s*([^;\r\n]+)").unwrap());
static RANGE_TOTAL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/(\d+)\s*$").unwrap());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveError {
    pub message: String,
    pub status: u16,
}

impl DriveError {
    fn new(message: impl Into<String>, status: u16) -> Self {
        Self {
            message: message.into(),
            status,
        }
    }
}

impl std::fmt::Display for DriveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<DriveError> for ApiError {
    fn from(e: DriveError) -> Self {
        let status = if e.status >= 400 { e.status } else { 502 };
        ApiError::new(
            StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY),
            e.message,
        )
    }
}

pub type DriveResult<T> = Result<T, DriveError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedDrivePdf {
    pub file_id: String,
    pub file_name: Option<String>,
    pub file_size_bytes: Option<u64>,
    pub mime_type: &'static str,
}

/// Dedicated client: no total timeout (a full PDF stream can take longer than the shared
/// client's 20 s), but bounded connect/read stalls. Redirects are followed (default policy).
fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(8))
            .read_timeout(Duration::from_secs(30))
            .pool_idle_timeout(Duration::from_secs(55))
            .build()
            .expect("drive http client")
    })
}

type Params = Vec<(String, String)>;

/// Virus-scan confirmation parameters (large PDFs) cached 10 minutes so PDF.js Range requests
/// stay single-hop.
fn confirm_cache() -> &'static Mutex<HashMap<String, (Instant, Params)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, Params)>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Extracts a clean Google Drive file id from a share URL or raw id.
pub fn parse_drive_file_id(raw: &str) -> DriveResult<String> {
    let input = raw.trim();
    if input.is_empty() {
        return Err(DriveError::new(
            "Masukkan link file PDF Google Drive terlebih dahulu.",
            400,
        ));
    }
    if FOLDER_RE.is_match(input) {
        return Err(DriveError::new(
            "Link tersebut adalah Folder Google Drive. Klik kanan file PDF-nya langsung lalu pilih Bagikan > Salin link.",
            400,
        ));
    }
    if DOCS_RE.is_match(input) {
        return Err(DriveError::new(
            "Link tersebut adalah dokumen Google Docs/Sheets/Slides. Ekspor sebagai file PDF lalu unggah ke Google Drive.",
            400,
        ));
    }
    if FILE_ID_RE.is_match(input) && input.len() >= 15 {
        return Ok(input.to_string());
    }
    if let Some(m) = PATH_ID_RE.captures(input).and_then(|c| c.get(1)) {
        return Ok(m.as_str().to_string());
    }
    if let Ok(parsed) = url::Url::parse(input)
        && let Some((_, id)) = parsed.query_pairs().find(|(k, _)| k == "id")
        && FILE_ID_RE.is_match(id.trim())
    {
        return Ok(id.trim().to_string());
    }
    Err(DriveError::new(
        "Format link Google Drive tidak dikenali. Gunakan link seperti https://drive.google.com/file/d/.../view",
        400,
    ))
}

pub fn build_drive_view_url(file_id: &str) -> String {
    format!(
        "https://drive.google.com/file/d/{}/view",
        urlencoding::encode(file_id)
    )
}

/// Hidden inputs of Drive's "can't scan for viruses" confirmation form, in document order.
pub fn extract_confirm_form_params(html: &str) -> Option<Params> {
    if !DOWNLOAD_FORM_RE.is_match(html) {
        return None;
    }
    let mut params: Params = Vec::new();
    for tag in INPUT_RE.find_iter(html).map(|m| m.as_str()) {
        let name = NAME_RE
            .captures(tag)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string());
        let value = VALUE_RE
            .captures(tag)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string());
        if let (Some(name), Some(value)) = (name, value) {
            set_param(&mut params, &name, value);
        }
    }
    let has = |k: &str| params.iter().any(|(n, v)| n == k && !v.is_empty());
    (has("uuid") || has("confirm")).then_some(params)
}

/// Object-assignment semantics: an existing key keeps its position and takes the new value.
fn set_param(params: &mut Params, name: &str, value: String) {
    match params.iter_mut().find(|(n, _)| n == name) {
        Some(existing) => existing.1 = value,
        None => params.push((name.to_string(), value)),
    }
}

fn strip_quotes(s: &str) -> &str {
    let s = s.strip_prefix(['"', '\'']).unwrap_or(s);
    s.strip_suffix(['"', '\'']).unwrap_or(s)
}

pub fn parse_content_disposition_filename(header: Option<&str>) -> Option<String> {
    let header = header?;
    if let Some(m) = CD_UTF8_RE.captures(header).and_then(|c| c.get(1))
        && let Ok(decoded) = urlencoding::decode(strip_quotes(m.as_str().trim()))
    {
        return Some(decoded.into_owned());
    }
    if let Some(m) = CD_QUOTED_RE.captures(header).and_then(|c| c.get(1)) {
        return Some(m.as_str().trim().to_string());
    }
    if let Some(m) = CD_PLAIN_RE.captures(header).and_then(|c| c.get(1)) {
        return Some(strip_quotes(m.as_str().trim()).to_string());
    }
    None
}

pub fn parse_total_bytes(headers: &HeaderMap, status: u16) -> Option<u64> {
    if let Some(cr) = headers.get(CONTENT_RANGE).and_then(|v| v.to_str().ok())
        && let Some(total) = RANGE_TOTAL_RE
            .captures(cr)
            .and_then(|c| c[1].parse::<u64>().ok())
        && total > 0
    {
        return Some(total);
    }
    if status == 200 {
        let len = headers
            .get(CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok());
        if let Some(len) = len.filter(|l| *l > 0) {
            return Some(len);
        }
    }
    None
}

fn download_url(base: &str, file_id: &str, extra: Option<&Params>) -> String {
    let mut params: Params = vec![
        ("id".into(), file_id.into()),
        ("export".into(), "download".into()),
        ("confirm".into(), "t".into()),
    ];
    for (k, v) in extra.into_iter().flatten() {
        set_param(&mut params, k, v.clone());
    }
    let mut url = url::Url::parse(base).expect("drive base url");
    url.query_pairs_mut()
        .extend_pairs(params.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    url.to_string()
}

fn is_login_redirect(url: &str, html: Option<&str>) -> bool {
    LOGIN_RE.is_match(url) || html.is_some_and(|h| LOGIN_RE.is_match(h))
}

fn restricted_error() -> DriveError {
    DriveError::new(
        "File Google Drive masih dikunci (Restricted). Buka Bagikan di Google Drive lalu ubah akses umum menjadi 'Siapa saja yang memiliki link (Pelihat)'.",
        403,
    )
}

fn content_type(res: &Response) -> String {
    res.headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn net_error(e: reqwest::Error) -> DriveError {
    DriveError::new(format!("Google Drive tidak dapat dihubungi: {e}"), 502)
}

async fn get(url: &str, range: Option<&str>) -> DriveResult<Response> {
    let mut req = client().get(url);
    if let Some(r) = range {
        req = req.header(RANGE, r);
    }
    req.send().await.map_err(net_error)
}

/// Reads at most `limit` bytes of the body, then drops the connection.
async fn read_prefix(mut res: Response, limit: usize) -> Vec<u8> {
    let mut buf = Vec::new();
    while buf.len() < limit {
        match res.chunk().await {
            Ok(Some(chunk)) => buf.extend_from_slice(&chunk),
            _ => break,
        }
    }
    buf.truncate(limit);
    buf
}

/// Streams file bytes from Google Drive, forwarding an optional HTTP Range. The returned
/// response is 200/206 with the file body (never an HTML page).
pub async fn fetch_drive_media(file_id: &str, range: Option<&str>) -> DriveResult<Response> {
    fetch_media_from(DOWNLOAD_URL, file_id, range).await
}

async fn fetch_media_from(base: &str, file_id: &str, range: Option<&str>) -> DriveResult<Response> {
    if !FILE_ID_RE.is_match(file_id) {
        return Err(DriveError::new("ID file Google Drive tidak valid.", 400));
    }
    let cached = {
        let map = confirm_cache().lock().ok();
        map.and_then(|m| {
            m.get(file_id)
                .filter(|(exp, _)| *exp > Instant::now())
                .map(|(_, p)| p.clone())
        })
    };

    let mut res = get(&download_url(base, file_id, cached.as_ref()), range).await?;
    match res.status().as_u16() {
        404 => {
            return Err(DriveError::new(
                "File tidak ditemukan di Google Drive. Pastikan link benar dan file belum dihapus.",
                404,
            ));
        }
        401 | 403 => return Err(restricted_error()),
        416 => return Err(DriveError::new("Range halaman tidak valid.", 416)),
        _ => {}
    }
    if is_login_redirect(res.url().as_str(), None) {
        return Err(restricted_error());
    }

    if content_type(&res).starts_with("text/html") {
        let final_url = res.url().to_string();
        let html = String::from_utf8_lossy(&read_prefix(res, 128_000).await).into_owned();
        if is_login_redirect(&final_url, Some(&html)) {
            return Err(restricted_error());
        }
        let Some(params) = extract_confirm_form_params(&html) else {
            return Err(DriveError::new(
                "Google Drive mengembalikan halaman HTML, bukan file PDF. Pastikan akses file sudah 'Siapa saja yang memiliki link' dan berformat PDF.",
                403,
            ));
        };
        if let Ok(mut map) = confirm_cache().lock() {
            if map.len() > 300 {
                map.clear();
            }
            map.insert(
                file_id.to_string(),
                (Instant::now() + CONFIRM_TTL, params.clone()),
            );
        }
        res = get(&download_url(base, file_id, Some(&params)), range).await?;
        if is_login_redirect(res.url().as_str(), None)
            || content_type(&res).starts_with("text/html")
        {
            return Err(restricted_error());
        }
    }

    let status = res.status();
    if !status.is_success() {
        return Err(DriveError::new(
            format!(
                "Gagal mengambil file dari Google Drive (HTTP {}).",
                status.as_u16()
            ),
            status.as_u16(),
        ));
    }
    Ok(res)
}

/// Probes only the first 1 KB of a Drive file: confirms access, the `%PDF-` signature, the
/// total size and the original filename without downloading the whole document.
pub async fn probe_drive_pdf(raw: &str) -> DriveResult<ProbedDrivePdf> {
    probe_from(DOWNLOAD_URL, raw).await
}

async fn probe_from(base: &str, raw: &str) -> DriveResult<ProbedDrivePdf> {
    let file_id = parse_drive_file_id(raw)?;
    let res = fetch_media_from(base, &file_id, Some("bytes=0-1023")).await?;
    let file_size_bytes = parse_total_bytes(res.headers(), res.status().as_u16());
    let file_name = parse_content_disposition_filename(
        res.headers()
            .get(CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok()),
    );
    // Read up to 1024 bytes even if upstream ignored Range and returned 200.
    let sample = read_prefix(res, 1024).await;
    if !sample.windows(5).any(|w| w == b"%PDF-") {
        return Err(DriveError::new(
            "File pada link tersebut bukan dokumen PDF yang valid. Pastikan file yang dibagikan berformat .pdf.",
            400,
        ));
    }
    Ok(ProbedDrivePdf {
        file_id,
        file_name,
        file_size_bytes,
        mime_type: "application/pdf",
    })
}

/// Streams an upstream body to the client without buffering it.
pub fn body_of(res: Response) -> axum::body::Body {
    axum::body::Body::from_stream(res.bytes_stream())
}

/// Drive's auto-generated first-page thumbnail, fetched server-side so the id stays hidden.
pub async fn fetch_drive_thumbnail(file_id: &str) -> DriveResult<Response> {
    fetch_thumbnail_from(THUMBNAIL_URL, file_id).await
}

async fn fetch_thumbnail_from(base: &str, file_id: &str) -> DriveResult<Response> {
    if !FILE_ID_RE.is_match(file_id) {
        return Err(DriveError::new("ID file cover tidak valid.", 400));
    }
    let url = format!("{base}?id={}&sz=w600", urlencoding::encode(file_id));
    let res = get(&url, None)
        .await
        .map_err(|_| DriveError::new("Thumbnail cover belum tersedia.", 404))?;
    if !res.status().is_success() || !content_type(&res).starts_with("image/") {
        return Err(DriveError::new("Thumbnail cover belum tersedia.", 404));
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::http::header;
    use axum::response::IntoResponse;
    use axum::routing::get as get_route;

    const ID: &str = "1AbCdEfGhIjKlMnOpQrStUvWxYz_012";

    #[test]
    fn extracts_file_ids_from_standard_share_links() {
        let cases = [
            "https://drive.google.com/file/d/1AbCdEfGhIjKlMnOpQrStUvWxYz_012/view?usp=sharing",
            "https://drive.google.com/open?id=1AbCdEfGhIjKlMnOpQrStUvWxYz_012",
            "https://drive.usercontent.google.com/download?id=1AbCdEfGhIjKlMnOpQrStUvWxYz_012&export=download",
            "1AbCdEfGhIjKlMnOpQrStUvWxYz_012",
        ];
        for c in cases {
            assert_eq!(parse_drive_file_id(c).unwrap(), ID, "{c}");
        }
        assert_eq!(
            build_drive_view_url(ID),
            "https://drive.google.com/file/d/1AbCdEfGhIjKlMnOpQrStUvWxYz_012/view"
        );
    }

    #[test]
    fn rejects_folder_links_and_docs_editor_links() {
        let folder = parse_drive_file_id(
            "https://drive.google.com/drive/folders/1AbCdEfGhIjKlMnOpQrStUvWxYz_012?usp=sharing",
        );
        assert!(folder.unwrap_err().message.contains("Folder Google Drive"));
        let docs = parse_drive_file_id(
            "https://docs.google.com/document/d/1AbCdEfGhIjKlMnOpQrStUvWxYz_012/edit",
        );
        assert!(docs.unwrap_err().message.contains("Google Docs"));
        assert_eq!(parse_drive_file_id("   ").unwrap_err().status, 400);
        assert!(parse_drive_file_id("https://example.com/nothing").is_err());
    }

    #[test]
    fn parses_filenames_and_byte_sizes_from_upstream_headers() {
        assert_eq!(
            parse_content_disposition_filename(Some(
                "attachment; filename=\"fallback.pdf\"; filename*=UTF-8''Panduan%20Bisnis%202026.pdf"
            ))
            .as_deref(),
            Some("Panduan Bisnis 2026.pdf")
        );
        assert_eq!(
            parse_content_disposition_filename(Some("attachment; filename=\"Ebook-Gratis.pdf\""))
                .as_deref(),
            Some("Ebook-Gratis.pdf")
        );
        assert_eq!(
            parse_content_disposition_filename(Some("attachment; filename=plain.pdf")).as_deref(),
            Some("plain.pdf")
        );
        assert_eq!(parse_content_disposition_filename(None), None);

        let mut h = HeaderMap::new();
        h.insert(CONTENT_RANGE, "bytes 0-1023/9437184".parse().unwrap());
        assert_eq!(parse_total_bytes(&h, 206), Some(9437184));
        let mut h = HeaderMap::new();
        h.insert(CONTENT_LENGTH, "2048".parse().unwrap());
        assert_eq!(parse_total_bytes(&h, 200), Some(2048));
        assert_eq!(parse_total_bytes(&h, 206), None);
    }

    #[test]
    fn parses_virus_scan_confirmation_form_inputs() {
        let html = r#"
          <form id="download-form" action="https://drive.usercontent.google.com/download" method="get">
            <input type="hidden" name="id" value="1LargePdfFileId_00001">
            <input type="hidden" name="export" value="download">
            <input type="hidden" name="confirm" value="t">
            <input type="hidden" name="uuid" value="c8a2-uuid-991">
          </form>
        "#;
        let expected: Params = [
            ("id", "1LargePdfFileId_00001"),
            ("export", "download"),
            ("confirm", "t"),
            ("uuid", "c8a2-uuid-991"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        assert_eq!(extract_confirm_form_params(html), Some(expected));
        assert_eq!(extract_confirm_form_params("<html>nothing</html>"), None);
    }

    #[test]
    fn download_url_merges_confirm_params() {
        let extra: Params = vec![
            ("uuid".into(), "u-1".into()),
            ("confirm".into(), "t".into()),
        ];
        let url = download_url(DOWNLOAD_URL, ID, Some(&extra));
        assert_eq!(
            url,
            format!("{DOWNLOAD_URL}?id={ID}&export=download&confirm=t&uuid=u-1")
        );
    }

    async fn serve(router: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        format!("http://{addr}/download")
    }

    #[tokio::test]
    async fn detects_restricted_files_that_redirect_to_google_login() {
        let base = serve(Router::new().route(
            "/download",
            get_route(|| async {
                (
                    [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                    "<html>ServiceLogin accounts.google.com</html>",
                )
            }),
        ))
        .await;
        let err = fetch_media_from(&base, "1RestrictedPdfFileId_00001", None)
            .await
            .unwrap_err();
        assert_eq!(err.status, 403);
        assert!(err.message.contains("Restricted"));
    }

    #[tokio::test]
    async fn probes_a_valid_pdf_link_and_extracts_metadata() {
        let base = serve(Router::new().route(
            "/download",
            get_route(|| async {
                (
                    axum::http::StatusCode::PARTIAL_CONTENT,
                    [
                        (header::CONTENT_TYPE, "application/pdf"),
                        (header::CONTENT_RANGE, "bytes 0-28/2097152"),
                        (
                            header::CONTENT_DISPOSITION,
                            "attachment; filename=\"Strategi-Digital.pdf\"",
                        ),
                    ],
                    "%PDF-1.7\n1 0 obj\n<<>>\nendobj\n",
                )
                    .into_response()
            }),
        ))
        .await;
        let info = probe_from(
            &base,
            "https://drive.google.com/file/d/1ValidPdfFileId_0000001/view?usp=sharing",
        )
        .await
        .unwrap();
        assert_eq!(
            info,
            ProbedDrivePdf {
                file_id: "1ValidPdfFileId_0000001".into(),
                file_name: Some("Strategi-Digital.pdf".into()),
                file_size_bytes: Some(2097152),
                mime_type: "application/pdf",
            }
        );
    }

    #[tokio::test]
    async fn retries_with_virus_scan_confirmation_and_rejects_non_pdf() {
        use axum::extract::RawQuery;
        let base = serve(Router::new().route(
            "/download",
            get_route(|RawQuery(q): RawQuery| async move {
                if q.unwrap_or_default().contains("uuid=abc") {
                    ([(header::CONTENT_TYPE, "application/octet-stream")], "not a pdf at all").into_response()
                } else {
                    (
                        [(header::CONTENT_TYPE, "text/html")],
                        r#"<form id="download-form"><input name="confirm" value="t"><input name="uuid" value="abc"></form>"#,
                    )
                        .into_response()
                }
            }),
        ))
        .await;
        let err = probe_from(&base, "1LargeScannedFileId_000001")
            .await
            .unwrap_err();
        assert_eq!(err.status, 400);
        assert!(err.message.contains("bukan dokumen PDF"));
    }

    #[tokio::test]
    async fn rejects_invalid_ids_without_network() {
        assert_eq!(
            fetch_drive_media("bad id!", None).await.unwrap_err().status,
            400
        );
        assert_eq!(fetch_drive_thumbnail("x").await.unwrap_err().status, 400);
    }
}
