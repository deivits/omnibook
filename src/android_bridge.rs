use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use crate::formats::TempDirGuard;
use crate::model::{BookError, PageImage};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
const PICK_TIMEOUT: Duration = Duration::from_secs(180);
const POLL_TIMEOUT: Duration = Duration::from_secs(2);
const PDF_META_TIMEOUT: Duration = Duration::from_secs(10);
const PDF_RENDER_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidBridgeConfig {
    pub port: u16,
    pub token: String,
}

impl AndroidBridgeConfig {
    pub fn from_env() -> Option<Self> {
        let port = std::env::var("OMNIBOOK_BRIDGE_PORT")
            .ok()?
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|&p| p > 0)?;
        let token = std::env::var("OMNIBOOK_BRIDGE_TOKEN")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())?;
        Some(Self { port, token })
    }
}

#[derive(Debug, Deserialize)]
struct BridgeResponse {
    ok: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    pages: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct AndroidBridgeClient {
    config: AndroidBridgeConfig,
}

impl AndroidBridgeClient {
    pub fn new(config: AndroidBridgeConfig) -> Self {
        Self { config }
    }

    pub fn from_env() -> Option<Self> {
        AndroidBridgeConfig::from_env().map(Self::new)
    }

    fn send(
        &self,
        payload: serde_json::Value,
        read_timeout: Duration,
    ) -> Result<BridgeResponse, String> {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.config.port));
        let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT)
            .map_err(|err| format!("No se pudo conectar con el puente Android: {err}"))?;
        let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
        let _ = stream.set_read_timeout(Some(read_timeout));

        let mut line = serde_json::to_string(&payload)
            .map_err(|err| format!("Error serializando petición Android: {err}"))?;
        line.push('\n');
        stream
            .write_all(line.as_bytes())
            .and_then(|()| stream.flush())
            .map_err(|err| format!("Error enviando petición Android: {err}"))?;

        let mut resp_line = String::new();
        let mut reader = BufReader::new(stream);
        reader
            .read_line(&mut resp_line)
            .map_err(|err| format!("Error leyendo respuesta Android: {err}"))?;
        if resp_line.trim().is_empty() {
            return Err("El puente Android cerró la conexión sin respuesta.".to_owned());
        }
        let resp: BridgeResponse = serde_json::from_str(resp_line.trim())
            .map_err(|err| format!("Respuesta inválida del puente Android: {err}"))?;
        if !resp.ok {
            return Err(resp
                .error
                .unwrap_or_else(|| "Error desconocido en el puente Android.".to_owned()));
        }
        Ok(resp)
    }

    pub fn pick_books(&self, multiple: bool) -> Result<Vec<PathBuf>, String> {
        let resp = self.send(
            json!({
                "op": "pick_books",
                "token": self.config.token,
                "multiple": multiple,
            }),
            PICK_TIMEOUT,
        )?;
        Ok(resp.paths.into_iter().map(PathBuf::from).collect())
    }

    pub fn poll_incoming_books(&self) -> Result<Vec<PathBuf>, String> {
        let resp = self.send(
            json!({
                "op": "poll_incoming",
                "token": self.config.token,
            }),
            POLL_TIMEOUT,
        )?;
        Ok(resp.paths.into_iter().map(PathBuf::from).collect())
    }

    pub fn set_system_bars(&self, dark_mode: bool) {
        let _ = self.send(
            json!({
                "op": "set_system_bars",
                "token": self.config.token,
                "dark_mode": dark_mode,
            }),
            POLL_TIMEOUT,
        );
    }

    pub fn pdf_page_count(&self, path: &Path) -> Option<usize> {
        let resp = self
            .send(
                json!({
                    "op": "pdf_page_count",
                    "token": self.config.token,
                    "path": path.to_string_lossy(),
                }),
                PDF_META_TIMEOUT,
            )
            .ok()?;
        resp.pages.filter(|&n| n > 0)
    }

    pub fn render_pdf_page(
        &self,
        path: &Path,
        page_number: usize,
        dpi: u16,
    ) -> Result<PageImage, BookError> {
        let temp = TempDirGuard::new("omnibook_android_pdf")?;
        let out_png = temp.path().join("page.png");
        self.send(
            json!({
                "op": "render_pdf_page",
                "token": self.config.token,
                "path": path.to_string_lossy(),
                "page": page_number,
                "dpi": dpi.max(36),
                "out_png": out_png.to_string_lossy(),
            }),
            PDF_RENDER_TIMEOUT,
        )
        .map_err(|detail| BookError::ParseFailure {
            format: "PDF",
            detail,
        })?;

        let bytes = std::fs::read(&out_png).map_err(|source| BookError::Io {
            path: out_png,
            source,
        })?;
        let img = image::load_from_memory(&bytes)
            .map_err(|err| BookError::ParseFailure {
                format: "PDF",
                detail: format!("PNG inválido desde PdfRenderer: {err}"),
            })?
            .to_rgba8();
        let (width, height) = (img.width(), img.height());
        if width == 0 || height == 0 {
            return Err(BookError::ParseFailure {
                format: "PDF",
                detail: "PdfRenderer devolvió una página vacía".to_owned(),
            });
        }
        Ok(PageImage {
            width,
            height,
            rgba: img.into_raw(),
        })
    }
}

pub fn default_state_path_from_env(
    data_dir: Option<&Path>,
    xdg: Option<&Path>,
    home: Option<&Path>,
) -> PathBuf {
    if let Some(dir) = data_dir.or(xdg).filter(|p| !p.as_os_str().is_empty()) {
        return dir.join("omnibook").join("state.json");
    }
    home.filter(|p| !p.as_os_str().is_empty()).map_or_else(
        || PathBuf::from("omnibook").join("state.json"),
        |h| h.join(".local/share/omnibook/state.json"),
    )
}

pub fn is_available() -> bool {
    AndroidBridgeConfig::from_env().is_some()
}

pub fn pick_books(multiple: bool) -> Result<Vec<PathBuf>, String> {
    let client = AndroidBridgeClient::from_env()
        .ok_or_else(|| "Puente Android no disponible.".to_owned())?;
    client.pick_books(multiple)
}

pub fn poll_incoming_books() -> Result<Vec<PathBuf>, String> {
    let Some(client) = AndroidBridgeClient::from_env() else {
        return Ok(Vec::new());
    };
    client.poll_incoming_books()
}

pub fn set_system_bars(dark_mode: bool) {
    if let Some(client) = AndroidBridgeClient::from_env() {
        client.set_system_bars(dark_mode);
    }
}

pub fn pdf_page_count(path: &Path) -> Option<usize> {
    AndroidBridgeClient::from_env()?.pdf_page_count(path)
}

pub fn render_pdf_page(path: &Path, page_number: usize, dpi: u16) -> Result<PageImage, BookError> {
    let client = AndroidBridgeClient::from_env().ok_or(BookError::MissingExternalTool {
        format: "PDF",
        tool: "pdftoppm",
    })?;
    client.render_pdf_page(path, page_number, dpi)
}

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: android_activity::AndroidApp) {
    let options = eframe::NativeOptions {
        android_app: Some(app),
        renderer: eframe::Renderer::Glow,
        vsync: true,
        ..Default::default()
    };
    let _ = eframe::run_native(
        "OmniBook",
        options,
        Box::new(|cc| Ok(Box::new(crate::ui::OmniBookApp::new(cc, None)))),
    );
}
