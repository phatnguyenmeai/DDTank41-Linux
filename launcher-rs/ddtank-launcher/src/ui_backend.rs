use crate::events::LauncherEvent;
use egui::{CursorIcon, FontData, FontDefinitions, FontFamily};
use egui_winit::clipboard::Clipboard;
use fontdb::{Database, FaceInfo, Family, Query, Source, Style, Weight};
use ruffle_core::backend::ui::{
    DialogResultFuture, FileFilter, FontDefinition, FullscreenError, LanguageIdentifier,
    MouseCursor, MultiDialogResultFuture, UiBackend,
};
use ruffle_core::font::{FontFileData, FontQuery};
use std::fs::File;
use std::rc::Rc;
use std::sync::Arc;
use url::Url;
use winit::event_loop::EventLoopProxy;
use winit::raw_window_handle::HasDisplayHandle;
use winit::window::Window;

/// System Unicode font families ordered by Vietnamese diacritic coverage & legibility.
const VIETNAMESE_SANS_CANDIDATES: &[&str] = &[
    "Segoe UI",
    "Arial",
    "Tahoma",
    "Noto Sans",
    "DejaVu Sans",
    "Liberation Sans",
    "Ubuntu",
    "Arimo",
    "FreeSans",
];

const VIETNAMESE_SERIF_CANDIDATES: &[&str] = &[
    "Times New Roman",
    "Noto Serif",
    "DejaVu Serif",
    "Liberation Serif",
    "Tinos",
];

const VIETNAMESE_MONO_CANDIDATES: &[&str] = &[
    "Consolas",
    "Courier New",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
];

/// Builds an `egui::FontDefinitions` with a system Vietnamese-capable font inserted as primary
/// proportional font so all Vietnamese launcher labels render cleanly.
pub fn load_egui_vietnamese_fonts(font_db: &Database) -> FontDefinitions {
    let mut defs = FontDefinitions::default();

    for family_name in VIETNAMESE_SANS_CANDIDATES {
        let query = Query {
            families: &[Family::Name(family_name)],
            weight: Weight::NORMAL,
            style: Style::Normal,
            ..Default::default()
        };
        if let Some(id) = font_db.query(&query)
            && let Some(face) = font_db.face(id)
            && let Some(bytes) = read_face_bytes(face)
        {
            tracing::info!("Loaded system font '{family_name}' for launcher UI");
            defs.font_data.insert(
                "vietnamese_ui".to_owned(),
                Arc::new(FontData::from_owned(bytes)),
            );
            if let Some(prop) = defs.families.get_mut(&FontFamily::Proportional) {
                prop.insert(0, "vietnamese_ui".to_owned());
            }
            break;
        }
    }

    defs
}

fn read_face_bytes(face: &FaceInfo) -> Option<Vec<u8>> {
    match &face.source {
        Source::File(path) => std::fs::read(path).ok(),
        Source::Binary(data) => Some(data.as_ref().as_ref().to_vec()),
        Source::SharedFile(path, _) => std::fs::read(path).ok(),
    }
}

fn load_font_definition(name: String, face: &FaceInfo) -> anyhow::Result<FontDefinition<'static>> {
    let is_bold = face.weight > Weight::NORMAL;
    let is_italic = face.style != Style::Normal;
    let index = face.index;

    match &face.source {
        Source::File(path) | Source::SharedFile(path, _) => {
            let file = File::open(path)?;
            // SAFETY: System font files remain immutable while the launcher runs.
            let mmap = unsafe { memmap2::Mmap::map(&file)? };
            Ok(FontDefinition::FontFile {
                name,
                is_bold,
                is_italic,
                data: FontFileData::new(mmap),
                index,
            })
        }
        Source::Binary(data) => Ok(FontDefinition::FontFile {
            name,
            is_bold,
            is_italic,
            data: FontFileData::new(data.as_ref().as_ref().to_vec()),
            index,
        }),
    }
}

pub struct LauncherUiBackend {
    window: Arc<Window>,
    event_loop: EventLoopProxy<LauncherEvent>,
    font_database: Rc<Database>,
    clipboard: Clipboard,
    cursor_visible: bool,
    cursor: CursorIcon,
    language: LanguageIdentifier,
}

impl LauncherUiBackend {
    pub fn new(
        window: Arc<Window>,
        event_loop: EventLoopProxy<LauncherEvent>,
        font_database: Rc<Database>,
    ) -> Self {
        let display_handle = window.display_handle().ok().map(|h| h.as_raw());
        let clipboard = Clipboard::new(display_handle);
        let language = "vi-VN".parse().expect("valid BCP-47 locale");

        Self {
            window,
            event_loop,
            font_database,
            clipboard,
            cursor_visible: true,
            cursor: CursorIcon::Default,
            language,
        }
    }

    pub fn cursor(&self) -> CursorIcon {
        if self.cursor_visible {
            self.cursor
        } else {
            CursorIcon::None
        }
    }

    fn find_font_face(&self, query: &FontQuery) -> Option<&FaceInfo> {
        let weight = if query.is_bold {
            Weight::BOLD
        } else {
            Weight::NORMAL
        };
        let style = if query.is_italic {
            Style::Italic
        } else {
            Style::Normal
        };

        // 1. Exact case-insensitive family match in system font database.
        let canonical = self.font_database.faces().find_map(|face| {
            face.families
                .iter()
                .find(|(fam, _)| fam.to_lowercase() == query.lowercase_name)
                .map(|(fam, _)| fam.clone())
        });
        if let Some(canon) = canonical {
            let id = self.font_database.query(&Query {
                families: &[Family::Name(&canon)],
                weight,
                style,
                ..Default::default()
            });
            if let Some(face) = id.and_then(|i| self.font_database.face(i)) {
                return Some(face);
            }
        }

        // 2. Vietnamese-capable fallback for common Windows/Flash font names on Linux
        //    (e.g. Arial, Tahoma, SimSun, Times New Roman, Verdana).
        let candidates = if query.lowercase_name.contains("serif")
            || query.lowercase_name.contains("times")
            || query.lowercase_name.contains("georgia")
        {
            VIETNAMESE_SERIF_CANDIDATES
        } else if query.lowercase_name.contains("mono")
            || query.lowercase_name.contains("courier")
            || query.lowercase_name.contains("consolas")
        {
            VIETNAMESE_MONO_CANDIDATES
        } else {
            VIETNAMESE_SANS_CANDIDATES
        };

        for candidate in candidates {
            let id = self.font_database.query(&Query {
                families: &[Family::Name(candidate)],
                weight,
                style,
                ..Default::default()
            });
            if let Some(face) = id.and_then(|i| self.font_database.face(i)) {
                return Some(face);
            }
        }

        // 3. Last resort: generic SansSerif from fontdb.
        self.font_database
            .query(&Query {
                families: &[Family::SansSerif],
                weight,
                style,
                ..Default::default()
            })
            .and_then(|i| self.font_database.face(i))
    }
}

impl UiBackend for LauncherUiBackend {
    fn mouse_visible(&self) -> bool {
        self.cursor_visible
    }

    fn set_mouse_visible(&mut self, visible: bool) {
        self.cursor_visible = visible;
        self.window.set_cursor_visible(visible);
    }

    fn set_mouse_cursor(&mut self, cursor: MouseCursor) {
        self.cursor = match cursor {
            MouseCursor::Arrow => CursorIcon::Default,
            MouseCursor::Hand => CursorIcon::PointingHand,
            MouseCursor::IBeam => CursorIcon::Text,
            MouseCursor::Grab => CursorIcon::Grab,
        };
    }

    fn clipboard_content(&mut self) -> String {
        self.clipboard.get().unwrap_or_default()
    }

    fn set_clipboard_content(&mut self, content: String) {
        self.clipboard.set_text(content);
    }

    fn set_fullscreen(&mut self, is_full: bool) -> Result<(), FullscreenError> {
        let ev = if is_full {
            LauncherEvent::EnterFullScreen
        } else {
            LauncherEvent::ExitFullScreen
        };
        let _ = self.event_loop.send_event(ev);
        Ok(())
    }

    fn display_root_movie_download_failed_message(
        &self,
        invalid_swf: bool,
        fetched_error: String,
    ) {
        let msg = if invalid_swf {
            format!("Tệp Loading.swf không hợp lệ: {fetched_error}")
        } else {
            format!("Không tải được Loading.swf: {fetched_error}")
        };
        tracing::error!("{msg}");
        let _ = self.event_loop.send_event(LauncherEvent::SwfLoadFailed(msg));
    }

    fn message(&self, message: &str) {
        tracing::info!("SWF message: {message}");
    }

    fn open_virtual_keyboard(&self) {}

    fn close_virtual_keyboard(&self) {}

    fn language(&self) -> LanguageIdentifier {
        self.language.clone()
    }

    fn display_unsupported_video(&self, url: Url) {
        tracing::warn!("Unsupported video URL: {url}");
    }

    fn load_device_font(&self, query: &FontQuery, register: &mut dyn FnMut(FontDefinition)) {
        if let Some(face) = self.find_font_face(query) {
            match load_font_definition(query.name.to_string(), face) {
                Ok(def) => {
                    tracing::debug!(
                        "Loaded device font '{}' -> '{}' (bold={}, italic={})",
                        query.name,
                        face.post_script_name,
                        query.is_bold,
                        query.is_italic
                    );
                    register(def);
                }
                Err(err) => {
                    tracing::warn!("Failed to load device font '{}': {err}", query.name);
                }
            }
        }
    }

    fn sort_device_fonts(
        &self,
        _query: &FontQuery,
        _register: &mut dyn FnMut(FontDefinition),
    ) -> Vec<FontQuery> {
        Vec::new()
    }

    fn display_file_open_dialog(&mut self, _filters: Vec<FileFilter>) -> Option<DialogResultFuture> {
        None
    }

    fn display_file_open_dialog_multiple(
        &mut self,
        _filters: Vec<FileFilter>,
    ) -> Option<MultiDialogResultFuture> {
        None
    }

    fn display_file_save_dialog(
        &mut self,
        _file_name: String,
        _title: String,
    ) -> Option<DialogResultFuture> {
        None
    }

    fn close_file_dialog(&mut self) {}
}

/// Default font fallback chains configured on `ruffle_core::Player` to guarantee Vietnamese glyphs.
pub fn default_vietnamese_font_chains() -> (Vec<String>, Vec<String>, Vec<String>) {
    let sans = VIETNAMESE_SANS_CANDIDATES
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let serif = VIETNAMESE_SERIF_CANDIDATES
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let mono = VIETNAMESE_MONO_CANDIDATES
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    (sans, serif, mono)
}
