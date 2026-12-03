use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use opentranslate_core::Core;
use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{
    ActiveProviderPatch, AppSettingsPatch, ClearableText, ProviderSettingsPatch, SettingsPatch,
};
use opentranslate_core::types::translation::SourceLanguageSelection;

use crate::bridge::AsyncBridge;
use crate::controller::TranslatorApp;
use crate::smoke_support::{SmokeLog, build_core};

const LANGUAGES_BODY: &str = concat!(
    "[{\"code\":\"en\",\"name\":\"English\",\"targets\":[\"es\",\"pt\",\"de\",\"ru\"]},",
    "{\"code\":\"es\",\"name\":\"Spanish\",\"targets\":[\"en\",\"pt\",\"de\",\"ru\"]},",
    "{\"code\":\"pt\",\"name\":\"Portuguese\",\"targets\":[\"en\",\"es\",\"de\",\"ru\"]},",
    "{\"code\":\"de\",\"name\":\"German\",\"targets\":[\"en\",\"es\",\"pt\",\"ru\"]},",
    "{\"code\":\"ru\",\"name\":\"Russian\",\"targets\":[\"en\",\"es\",\"pt\",\"de\"]}]"
);
const FRONTEND_SETTINGS_BODY: &str = "{\"filesTranslation\":false,\"supportedFilesFormat\":[]}";
const TRANSLATE_BODY: &str = concat!(
    "{\"translatedText\":\"Hola\",",
    "\"detectedLanguage\":{\"language\":\"es\",\"confidence\":0.9}}"
);

#[derive(Default)]
struct FakeCounts {
    translate_calls: AtomicUsize,
    language_calls: AtomicUsize,
}

pub(crate) struct FakeEndpoint {
    origin: String,
    counts: Arc<FakeCounts>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl FakeEndpoint {
    pub(crate) fn start() -> Option<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").ok()?;
        let address = listener.local_addr().ok()?;
        let _ = listener.set_nonblocking(true);
        let counts = Arc::new(FakeCounts::default());
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker_counts = Arc::clone(&counts);
        let worker = std::thread::spawn(move || {
            accept_connections(&listener, &worker_stop, &worker_counts);
        });
        Some(Self {
            origin: format!("http://{address}"),
            counts,
            stop,
            worker: Some(worker),
        })
    }

    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }

    pub(crate) fn translate_calls(&self) -> usize {
        self.counts.translate_calls.load(Ordering::Relaxed)
    }

    pub(crate) fn language_calls(&self) -> usize {
        self.counts.language_calls.load(Ordering::Relaxed)
    }
}

impl Drop for FakeEndpoint {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

type SmokeSession = (FakeEndpoint, Arc<Core>, Rc<TranslatorApp>, Rc<AsyncBridge>);

pub(crate) fn build_session(
    log: &Rc<SmokeLog>,
    data_dir: &Path,
    app: &libadwaita::Application,
) -> Option<SmokeSession> {
    let Some(endpoint) = FakeEndpoint::start() else {
        log.check(false, "smoke fake endpoint could not start");
        return None;
    };
    let core = build_core(log, data_dir)?;
    seed_libretranslate(log, &core, endpoint.origin());
    let bridge = match AsyncBridge::new(&glib::MainContext::default()) {
        Ok(bridge) => Rc::new(bridge),
        Err(message) => {
            log.check(false, &format!("smoke async bridge failed: {message}"));
            return None;
        }
    };
    let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
    translator.boot();
    Some((endpoint, core, translator, bridge))
}

pub(crate) fn seed_libretranslate(log: &Rc<SmokeLog>, core: &Core, origin: &str) {
    let patch = SettingsPatch {
        app: Some(AppSettingsPatch {
            active_provider: Some(ActiveProviderPatch {
                provider_id: ClearableText::set("libretranslate"),
                source_selection: Some(SourceLanguageSelection::Auto),
                target_language: ClearableText::set("ru"),
            }),
            ..AppSettingsPatch::default()
        }),
        providers: HashMap::from([(
            "libretranslate".to_owned(),
            ProviderSettingsPatch {
                values: HashMap::from([
                    ("enabled".to_owned(), ProviderValue::from(true)),
                    ("endpoint".to_owned(), ProviderValue::text(origin)),
                ]),
            },
        )]),
    };
    if core.settings_update(&patch).is_err() {
        log.check(false, "smoke could not seed the libretranslate provider");
    }
}

fn accept_connections(listener: &TcpListener, stop: &AtomicBool, counts: &FakeCounts) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _address)) => serve_connection(stream, counts),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => {
                return;
            }
        }
    }
}

fn serve_connection(mut stream: TcpStream, counts: &FakeCounts) {
    let _ = stream.set_nonblocking(false);
    if let Some((method, path)) = read_request(&mut stream) {
        let (status, body) = route_request(&method, &path, counts);
        let head = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: \
             {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(body.as_bytes()));
        let _ = stream.flush();
    }
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

fn read_request(stream: &mut TcpStream) -> Option<(String, String)> {
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut reader = std::io::BufReader::new(&mut *stream);
    let mut request_line = String::new();
    let mut content_length = 0_usize;
    loop {
        let mut line = Vec::new();
        let read = reader.read_until(b'\n', &mut line).ok()?;
        if read == 0 {
            return None;
        }
        if line == b"\r\n" {
            break;
        }
        let text = String::from_utf8_lossy(&line).trim_end().to_owned();
        if request_line.is_empty() {
            request_line = text;
            continue;
        }
        let lowered = text.to_ascii_lowercase();
        if let Some(value) = lowered.strip_prefix("content-length:") {
            content_length = value.trim().parse().unwrap_or(0);
        }
    }
    if content_length > 0 {
        let mut body = vec![0_u8; content_length];
        reader.read_exact(&mut body).ok()?;
    }
    let mut parts = request_line.split(' ');
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or_default().to_owned();
    Some((method, path))
}

fn route_request(method: &str, path: &str, counts: &FakeCounts) -> (&'static str, &'static str) {
    let route = path.split('?').next().unwrap_or_default();
    if method == "GET" && route == "/languages" {
        counts.language_calls.fetch_add(1, Ordering::Relaxed);
        return ("200 OK", LANGUAGES_BODY);
    }
    if method == "GET" && route == "/frontend/settings" {
        return ("200 OK", FRONTEND_SETTINGS_BODY);
    }
    if method == "POST" && route == "/translate" {
        counts.translate_calls.fetch_add(1, Ordering::Relaxed);
        return ("200 OK", TRANSLATE_BODY);
    }
    ("404 Not Found", "{}")
}
