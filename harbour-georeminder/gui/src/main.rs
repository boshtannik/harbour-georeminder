//! `harbour-georeminder` — гео-напоминания для Sailfish OS.
//!
//! Тонкий QML/Silica фронтенд: вся логика — в `georeminder-core` и
//! `harbour-georeminder-service`, здесь только мост в QML и событийный цикл.

mod bridge;

use std::cell::RefCell;
use std::ffi::CStr;

use qmetaobject::{qml_register_type, QObjectPinned};
use sailors::sailfishapp::QmlApp;

use bridge::AppBridge;

/// Единственный QML-файл приложения (`/usr/share/harbour-georeminder/qml`).
const MAIN_QML: &str = "qml/harbour-georeminder.qml";
/// Имя приложения: задаёт каталог данных и argv[0].
const APP_NAME: &str = "harbour-georeminder";

/// Логгер пишет и в stderr, и в `~/.cache/harbour-georeminder/app.log`:
/// при запуске через booster stdout теряется.
struct Tee(std::fs::File);

impl std::io::Write for Tee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buf);
        self.0.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let _ = std::io::stderr().flush();
        self.0.flush()
    }
}

fn init_logging() {
    let mut builder =
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
    if let Some(home) = std::env::var_os("HOME") {
        let dir = std::path::PathBuf::from(home).join(".cache/harbour-georeminder");
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("app.log"))
        {
            builder.target(env_logger::Target::Pipe(Box::new(Tee(file))));
        }
    }
    let _ = builder.try_init();
    log::info!("--- harbour-georeminder starting (pid={}) ---", std::process::id());
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_logging();

    // QML ←→ Rust мост.
    qml_register_type::<AppBridge>(
        CStr::from_bytes_with_nul(b"HarbourGeoreminder\0")?,
        1,
        0,
        CStr::from_bytes_with_nul(b"AppBridge\0")?,
    );
    let bridge = RefCell::new(AppBridge::default());
    bridge.borrow_mut().init();
    let bridge_pinned = unsafe { QObjectPinned::new(&bridge) };

    let mut app = QmlApp::application(APP_NAME.to_string());
    app.set_object_property("bridge".into(), bridge_pinned);
    app.set_source(QmlApp::path_to(MAIN_QML.into()));
    app.show_full_screen();
    app.exec();

    log::info!("QML closed, exiting");
    Ok(())
}
