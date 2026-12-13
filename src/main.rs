use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bezel::{
    gpui::{
        div, ease_out_quint, font, img, prelude::*, px, rgb, size, Animation, AnimationExt, App,
        Bounds, Context, Div, Entity, Focusable, FontWeight, Hsla, Image, ImageFormat, Render,
        Role, SharedString, Stateful, Subscription, TextRun, TitlebarOptions, Window,
        WindowBounds, WindowButton, WindowControlArea, WindowOptions,
    },
    icons::{self, glyph},
    theme::{self, TextStyle, Theme, Typeset, appearance::AppearanceMode},
    ui::{
        self, combobox::Combobox,
        focus,
        input::{FieldEvent, TextField},
        popover,
        titlebar,
        widgets::{Button, ButtonStyle, Content, Scaffolding},
    },
};

use serde::{Deserialize, Serialize};

#[path = "main.cproject.rs"]
mod cproject;

mod extensions;

mod ide;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    NewProject,
    Extensions,
}

#[derive(Clone, Serialize, Deserialize)]
struct Project {
    name: String,
    #[serde(default)]
    folder: Option<String>,
    #[serde(default)]
    kind: String,
}

#[derive(Deserialize)]
struct KindConfig {
    id: String,
    #[serde(default)]
    ccommand: Vec<String>,
    #[serde(default)]
    nfiles: Vec<String>,
    #[serde(default)]
    contents: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    tools: serde_json::Map<String, serde_json::Value>,
}

struct Hello {
    drag: titlebar::DragState,
    slogan: usize,
    icon: Arc<Image>,
    projects: Vec<Project>,
    page: Page,
    name_input: Entity<TextField>,
    _name_subscription: Subscription,
    kind_select: Entity<Combobox>,
    kinds: Vec<KindConfig>,
    folder: Option<PathBuf>,
    confirm_delete: Option<usize>,
    extensions: Vec<extensions::Extension>,
    extensions_status: SharedString,
}

impl Hello {
    fn new(cx: &mut Context<Self>) -> Self {
        let name_input = cx.new(|cx| TextField::new(cx).with_frame(false));
        let name_subscription =
            cx.subscribe(&name_input, |_, _, _: &FieldEvent, cx| cx.notify());
        let kinds = load_kinds();
        let kind_items: Vec<SharedString> = match kinds.is_empty() {
            true => PROJECT_KINDS
                .iter()
                .map(|kind| SharedString::from(*kind))
                .collect(),
            false => kinds
                .iter()
                .map(|kind| SharedString::from(kind.id.clone()))
                .collect(),
        };
        let kind_select =
            cx.new(|cx| Combobox::new(kind_items, "Select type", cx).with_selection(0));

        Self {
            drag: titlebar::DragState::default(),
            slogan: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.subsec_nanos() as usize % SLOGANS.len()),
            icon: Arc::new(Image::from_bytes(ImageFormat::Png, ICON_FILE.to_vec())),
            projects: load_projects(),
            page: Page::Home,
            name_input,
            _name_subscription: name_subscription,
            kind_select,
            kinds,
            folder: None,
            confirm_delete: None,
            extensions: Vec::new(),
            extensions_status: "".into(),
        }
    }

    fn remove_project(&mut self, index: usize) {
        if index < self.projects.len() {
            self.projects.remove(index);
            save_projects(&self.projects);
        }
    }

    fn next_project_name(&self) -> String {
        format!("Project {}", self.projects.len() + 1)
    }
}

fn projects_file() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    base.unwrap_or_default()
        .join(APP_NAME)
        .join("projects.json")
}

fn load_projects() -> Vec<Project> {
    std::fs::read_to_string(projects_file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_projects(projects: &[Project]) {
    let path = projects_file();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(projects) {
        let _ = std::fs::write(path, text);
    }
}

const VSCODE_SETTINGS: &str = r#"{
  "workbench.colorTheme": "Default Dark Modern",
  "workbench.iconTheme": "vs-seti",
  "workbench.startupEditor": "none",
  "workbench.tips.enabled": false,
  "workbench.welcomePage.walkthroughs.openOnInstall": false,
  "window.title": "${rootName}",
  "window.titleBarStyle": "custom",
  "window.menuBarVisibility": "compact",
  "window.commandCenter": false,
  "editor.fontFamily": "'Cascadia Code', Consolas, 'Courier New', monospace",
  "editor.fontSize": 13,
  "editor.lineHeight": 20,
  "editor.minimap.enabled": true,
  "editor.renderWhitespace": "selection",
  "telemetry.telemetryLevel": "off",
  "update.mode": "none",
  "extensions.autoCheckUpdates": false,
  "security.workspace.trust.enabled": false,
  "files.exclude": {
    "**/.git": true,
    "**/__pycache__": true
  }
}"#;

fn vscode_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    candidates.push(
        manifest
            .join("vendor")
            .join("vscodium")
            .join("VSCodium.exe"),
    );
    candidates.push(
        manifest
            .join("vendor")
            .join("vscode")
            .join("Code.exe"),
    );
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("vendor").join("vscodium").join("VSCodium.exe"));
            candidates.push(parent.join("vendor").join("vscode").join("Code.exe"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        candidates.push(local.join("Nitcode").join("vscode").join("Code.exe"));
        candidates.push(
            local
                .join("Programs")
                .join("Microsoft VS Code")
                .join("Code.exe"),
        );
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        candidates.push(
            PathBuf::from(program_files)
                .join("Microsoft VS Code")
                .join("Code.exe"),
        );
    }
    candidates
}

fn vscode_profile() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| PathBuf::from(appdata).join("Nitcode").join("vscodium"))
}

fn launch_vscode(dir: &Path) -> bool {
    let Some(code) = vscode_candidates()
        .into_iter()
        .find(|candidate| candidate.is_file())
    else {
        return false;
    };
    let Some(profile) = vscode_profile() else {
        return false;
    };
    let user_data = profile.join("user-data");
    let settings = user_data.join("User").join("settings.json");
    if !settings.exists() {
        let _ = std::fs::create_dir_all(settings.parent().unwrap_or(&user_data));
        let _ = std::fs::write(&settings, VSCODE_SETTINGS);
    }
    std::process::Command::new(code)
        .arg("--user-data-dir")
        .arg(&user_data)
        .arg("--extensions-dir")
        .arg(profile.join("extensions"))
        .arg("--new-window")
        .arg(dir)
        .spawn()
        .is_ok()
}

fn project_dir(project: &Project) -> PathBuf {
    let base = project
        .folder
        .clone()
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    base.join(&project.name)
}

fn load_kind_value(id: &str) -> Option<serde_json::Value> {
    let entries = std::fs::read_dir(kinds_dir()).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) =
            serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        if value.get("id").and_then(|value| value.as_str()) == Some(id) {
            return Some(value);
        }
    }
    None
}

const NC_MAGIC: [u8; 4] = *b"NCP1";
const NC_KEY: &[u8] = b"nitcode";

fn encode_nc(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(4 + text.len());
    bytes.extend_from_slice(&NC_MAGIC);
    for (index, byte) in text.as_bytes().iter().enumerate() {
        bytes.push(byte ^ NC_KEY[index % NC_KEY.len()]);
    }
    bytes
}

fn decode_nc(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 4 || bytes[..4] != NC_MAGIC {
        return None;
    }
    let mut data = Vec::with_capacity(bytes.len() - 4);
    for (index, byte) in bytes[4..].iter().enumerate() {
        data.push(byte ^ NC_KEY[index % NC_KEY.len()]);
    }
    String::from_utf8(data).ok()
}

fn write_project_file(
    target: &Path,
    name: &str,
    kind: &str,
    kind_value: Option<&serde_json::Value>,
    files: &[String],
) -> std::io::Result<()> {
    let data = serde_json::json!({
        "name": name,
        "type": kind,
        "path": target.display().to_string(),
        "files": files,
        "kind": kind_value.cloned().unwrap_or(serde_json::Value::Null),
    });
    let text = serde_json::to_string_pretty(&data)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::Other, error))?;
    std::fs::write(target.join(format!("{name}.nc")), encode_nc(&text))
}

fn import_nc(path: &Path) -> Result<Project, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let text = decode_nc(&bytes)
        .or_else(|| String::from_utf8(bytes).ok())
        .ok_or_else(|| "Invalid project file.".to_string())?;
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|error| error.to_string())?;
    let name = value
        .get("name")
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .or_else(|| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
        })
        .ok_or_else(|| "Missing project name.".to_string())?;
    let kind = value
        .get("type")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();
    let dir = value
        .get("path")
        .and_then(|value| value.as_str())
        .map(PathBuf::from)
        .or_else(|| path.parent().map(Path::to_path_buf))
        .ok_or_else(|| "Missing project path.".to_string())?;
    let folder = dir.parent().map(|parent| parent.display().to_string());
    Ok(Project { name, folder, kind })
}

fn add_imported(projects: &mut Vec<Project>, project: Project) -> bool {
    if projects
        .iter()
        .any(|existing| project_dir(existing) == project_dir(&project))
    {
        return false;
    }
    projects.push(project);
    save_projects(projects);
    true
}

fn kinds_dir() -> PathBuf {
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        let candidate = dir.join(".pconfig");
        if candidate.is_dir() {
            return candidate;
        }
    }
    let local = PathBuf::from(".pconfig");
    if local.is_dir() {
        return local;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".pconfig")
}

fn load_kinds() -> Vec<KindConfig> {
    let mut kinds = Vec::new();
    let Ok(entries) = std::fs::read_dir(kinds_dir()) else {
        return kinds;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(kind) = serde_json::from_str::<KindConfig>(&text) {
            kinds.push(kind);
        }
    }
    kinds.sort_by(|a, b| a.id.cmp(&b.id));
    kinds
}

fn name_input_width(cx: &App, window: &Window, theme: &Theme, text: &str) -> f32 {
    if text.is_empty() {
        return 1.0;
    }
    let mut face = font(ui_font_family(cx));
    face.weight = TextStyle::Body.weight();
    let run = TextRun {
        len: text.len(),
        font: face,
        color: theme.text,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text),
        px(TextStyle::Body.painted()),
        &[run],
        None,
    );
    f32::from(line.width()) + 4.0
}

const APP_NAME: &str = env!("CARGO_PKG_NAME");
const UI_FONT_FILE: &[u8] = include_bytes!("fonts/MontserratAlternates-Light-15.otf");
const ICON_FILE: &[u8] = include_bytes!("../assets/icon.png");
const SLOGANS: [&str; 2] = ["Coding!", "这个项目是Made和Create in China！"];
const PROJECT_KINDS: [&str; 2] = ["python.eproject", "nodejs.electron"];
const UPLOAD_SLOGAN_URL: &str = "https://emmovos.com/";
const CLOSE_RED: u32 = 0xC42B1C;
const CAPTION_WIDTH: f32 = 46.0;
const CAPTION_GLYPH: f32 = 10.0;

fn caption_cluster(window: &Window, cx: &App) -> Div {
    let controls = window.window_controls();
    div()
        .flex()
        .flex_row()
        .items_center()
        .h_full()
        .when(controls.minimize, |row| {
            row.child(caption_button(WindowButton::Minimize, window, cx))
        })
        .when(controls.maximize, |row| {
            row.child(caption_button(WindowButton::Maximize, window, cx))
        })
        .child(caption_button(WindowButton::Close, window, cx))
}

fn ui_font_family(cx: &App) -> SharedString {
    static FAMILY: OnceLock<SharedString> = OnceLock::new();
    FAMILY
        .get_or_init(|| {
            ["Montserrat Alternates", "Montserrat Alternates Light"]
                .into_iter()
                .find(|family| {
                    let text_system = cx.text_system();
                    let id = text_system.resolve_font(&font(*family));
                    text_system
                        .get_font_for_id(id)
                        .is_some_and(|resolved| resolved.family.as_ref() == *family)
                })
                .map_or_else(|| Theme::of(cx).font_sans.clone(), SharedString::from)
        })
        .clone()
}

fn caption_typeface(cx: &App) -> Option<SharedString> {
    static TYPEFACE: OnceLock<Option<SharedString>> = OnceLock::new();
    TYPEFACE
        .get_or_init(|| {
            ["Segoe Fluent Icons", "Segoe MDL2 Assets"]
                .into_iter()
                .find(|family| {
                    let text_system = cx.text_system();
                    let id = text_system.resolve_font(&font(*family));
                    text_system
                        .get_font_for_id(id)
                        .is_some_and(|resolved| resolved.family.as_ref() == *family)
                })
                .map(SharedString::from)
        })
        .clone()
}

fn caption_char(button: WindowButton, maximized: bool) -> &'static str {
    match button {
        WindowButton::Minimize => "\u{E921}",
        WindowButton::Maximize if maximized => "\u{E923}",
        WindowButton::Maximize => "\u{E922}",
        WindowButton::Close => "\u{E8BB}",
    }
}

fn caption_button(button: WindowButton, window: &Window, cx: &App) -> Stateful<Div> {
    let theme = Theme::of(cx);
    let close = button == WindowButton::Close;
    let maximized = window.is_maximized();
    let (area, fallback, label) = match button {
        WindowButton::Minimize => (WindowControlArea::Min, glyph::Minus, "Minimize"),
        WindowButton::Maximize => (
            WindowControlArea::Max,
            match maximized {
                true => glyph::Copy,
                false => glyph::Square,
            },
            "Maximize",
        ),
        WindowButton::Close => (WindowControlArea::Close, glyph::X, "Close"),
    };
    let rest = match window.is_window_active() {
        true => theme.text,
        false => theme.text.opacity(0.45),
    };
    let (hover_bg, hover_glyph, pressed_bg) = match close {
        true => {
            let red: Hsla = rgb(CLOSE_RED).into();
            let white: Hsla = rgb(0xFFFFFF).into();
            (red, white, red.opacity(0.9))
        }
        false => (
            theme.text.opacity(0.06),
            theme.text,
            theme.text.opacity(0.04),
        ),
    };
    let group = SharedString::from(button.id());
    let icon = match caption_typeface(cx) {
        Some(family) => div()
            .font_family(family)
            .text_size(px(CAPTION_GLYPH))
            .text_color(rest)
            .child(caption_char(button, maximized))
            .group_hover(group, move |icon| icon.text_color(hover_glyph))
            .into_any_element(),
        None => icons::icon(fallback)
            .size(px(CAPTION_GLYPH))
            .text_color(rest)
            .group_hover(group, move |icon| icon.text_color(hover_glyph))
            .into_any_element(),
    };

    div()
        .group(SharedString::from(button.id()))
        .id(button.id())
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(CAPTION_WIDTH))
        .h_full()
        .window_control_area(area)
        .hover(|style| style.bg(hover_bg))
        .active(|style| style.bg(pressed_bg))
        .when(!cfg!(target_os = "windows"), |control| {
            control.on_click(move |_, window, _| match area {
                WindowControlArea::Close => window.remove_window(),
                WindowControlArea::Min => window.minimize_window(),
                WindowControlArea::Max => window.zoom_window(),
                WindowControlArea::Drag => {}
            })
        })
        .child(icon)
}

impl Render for Hello {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let captions = (!cfg!(target_os = "macos") && !window.is_fullscreen())
            .then(|| caption_cluster(window, cx));

        ui::window::frame(
            div()
                .size_full()
                .flex()
                .flex_col()
                .bg(theme.window_bg())
                .font_family(ui_font_family(cx))
                .text_style(TextStyle::Body)
                .text_color(theme.text)
                .child(
                    titlebar::titlebar("titlebar", cfg!(target_os = "macos"), window)
                        .pl(px(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(img(self.icon.clone()).size(px(16.0)))
                                .child(
                                    div()
                                        .text_style(TextStyle::Subheadline)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text)
                                        .child(APP_NAME),
                                )
                                .child(theme.badge("2027 Relese")),
                        )
                        .child(titlebar::grip("titlebar-grip", &self.drag, window))
                        .children(captions),
                )
                .child(focus::traversal(match self.page {
                    Page::Home => div()
                        .flex_1()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .px(px(32.0))
                        .child(
                            div()
                                .w(px(420.0))
                                .flex()
                                .flex_col()
                                .child(theme.page_header("Welcome Back!", None))
                                .child(
                                    div()
                                        .mt(px(4.0))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.0))
                                        .text_style(TextStyle::Body)
                                        .child(
                                            div()
                                                .text_color(theme.text_muted)
                                                .child(SLOGANS[self.slogan]),
                                        )
                                        .child(
                                            div()
                                                .id("upload-slogan")
                                                .text_color(theme.accent)
                                                .cursor_pointer()
                                                .hover(|style| style.underline())
                                                .on_click(|_, _, cx| {
                                                    cx.open_url(UPLOAD_SLOGAN_URL);
                                                })
                                                .child("Upload slogan!"),
                                        ),
                                )
                                .child(
                                    div().mt(px(24.0)).child(
                                        theme
                                            .group_box()
                                            .child(
                                                theme
                                                    .card_row(true)
                                                    .child(
                                                        theme.row_icon(glyph::Folder),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .child(theme.row_title("New Projects"))
                                                            .child(
                                                                div()
                                                                    .mt(px(2.0))
                                                                    .text_style(TextStyle::Caption)
                                                                    .text_color(theme.text_muted)
                                                                    .child(
                                                                        "You can \
                                                                         click here to create a new project.",
                                                                    ),
                                                            ),
                                                    )
                                                    .child(div().flex_1())
                                                    .child(
                                                        Button::new("click", "New Projects...")
                                                            .button_style(ButtonStyle::Prominent)
                                                            .on_press(cx.listener(
                                                                |view, _, window, cx| {
                                                                    let name =
                                                                        view.next_project_name();
                                                                    view.name_input.update(
                                                                        cx,
                                                                        |input, cx| {
                                                                            input.set_content(
                                                                                name, cx,
                                                                            )
                                                                        },
                                                                    );
                                                                    view.page =
                                                                        Page::NewProject;
                                                                    view.folder = None;
                                                                    window.focus(
                                                                        &view
                                                                            .name_input
                                                                            .read(cx)
                                                                            .focus_handle(cx),
                                                                        cx,
                                                                    );
                                                                    cx.notify();
                                                                },
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                theme
                                                    .card_row(false)
                                                    .child(theme.row_icon(glyph::Package))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .child(theme.row_title("Extensions"))
                                                            .child(
                                                                div()
                                                                    .mt(px(2.0))
                                                                    .text_style(TextStyle::Caption)
                                                                    .text_color(theme.text_muted)
                                                                    .child(
                                                                        "Install local VSIX \
                                                                         packages shared with the \
                                                                         editor.",
                                                                    ),
                                                            ),
                                                    )
                                                    .child(div().flex_1())
                                                    .child(
                                                        Button::new("extensions", "Extensions...")
                                                            .button_style(ButtonStyle::Secondary)
                                                            .on_press(cx.listener(
                                                                |view, _, _, cx| {
                                                                    view.extensions =
                                                                        extensions::load();
                                                                    view.extensions_status =
                                                                        "".into();
                                                                    view.page = Page::Extensions;
                                                                    cx.notify();
                                                                },
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                theme
                                                    .card_row(false)
                                                    .child(theme.row_icon(glyph::FolderOpen))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .child(theme.row_title("Import Project"))
                                                            .child(
                                                                div()
                                                                    .mt(px(2.0))
                                                                    .text_style(TextStyle::Caption)
                                                                    .text_color(theme.text_muted)
                                                                    .child("Open a .nc project file."),
                                                            ),
                                                    )
                                                    .child(div().flex_1())
                                                    .child(
                                                        Button::new("import-project", "Import .nc...")
                                                            .button_style(ButtonStyle::Secondary)
                                                            .on_press(cx.listener(
                                                                |view, _, _, cx| {
                                                                    let Some(path) =
                                                                        rfd::FileDialog::new()
                                                                            .add_filter(
                                                                                "Nitcode project",
                                                                                &["nc"],
                                                                            )
                                                                            .pick_file()
                                                                    else {
                                                                        return;
                                                                    };
                                                                    if let Ok(project) =
                                                                        import_nc(&path)
                                                                    {
                                                                        add_imported(
                                                                            &mut view.projects,
                                                                            project,
                                                                        );
                                                                        cx.notify();
                                                                    }
                                                                },
                                                            )),
                                                    ),
                                            )
                                            .children(self.projects.iter().enumerate().map(
                                                |(index, project)| {
                                                    theme
                                                        .card_row(false)
                                                        .child(
                                                            div()
                                                                .id(SharedString::from(format!(
                                                                    "open-{index}"
                                                                )))
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(px(8.0))
                                                                .flex_1()
                                                                .cursor_pointer()
                                                                .on_click(cx.listener(
                                                                    move |view, _, _, cx| {
                                                                        let Some(project) =
                                                                            view.projects.get(index)
                                                                        else {
                                                                            return;
                                                                        };
                                                                        let name =
                                                                            project.name.clone();
                                                                        let base = project
                                                                            .folder
                                                                            .clone()
                                                                            .map(PathBuf::from)
                                                                            .unwrap_or_else(
                                                                                || {
                                                                                    std::env::current_dir()
                                                                                        .unwrap_or_else(
                                                                                            |_| {
                                                                                                PathBuf::from(".")
                                                                                            },
                                                                                        )
                                                                                },
                                                                            );
                                                                        let dir = base.join(&name);
                                                                        if crate::launch_vscode(&dir) {
                                                                            return;
                                                                        }
                                                                        let bounds = Bounds::centered(
                                                                            None,
                                                                            size(px(760.0), px(520.0)),
                                                                            cx,
                                                                        );
                                                                        let options = WindowOptions {
                                                                            window_bounds: Some(
                                                                                WindowBounds::Windowed(
                                                                                    bounds,
                                                                                ),
                                                                            ),
                                                                            titlebar: Some(
                                                                                TitlebarOptions {
                                                                                    title: Some(
                                                                                        name.clone()
                                                                                            .into(),
                                                                                    ),
                                                                                    appears_transparent: true,
                                                                                    ..Default::default()
                                                                                },
                                                                            ),
                                                                            ..Theme::of(cx)
                                                                                .window_options()
                                                                        };
                                                                        cx.open_window(
                                                                            options,
                                                                            |window, cx| {
                                                                                theme::appearance::observe_window(
                                                                                    window, cx,
                                                                                )
                                                                                .detach();
                                                                                let window_handle =
                                                                                    window.window_handle();
                                                                                cx.new(|cx| {
                                                                                    ide::Ide::open(
                                                                                        name.clone(),
                                                                                        dir.clone(),
                                                                                        window_handle,
                                                                                        cx,
                                                                                    )
                                                                                })
                                                                            },
                                                                        )
                                                                        .ok();
                                                                    },
                                                                ))
                                                                .child(theme.row_icon(glyph::Folder))
                                                                .child(theme.row_title(
                                                                    project.name.clone(),
                                                                ))
                                                                .child(div().flex_1())
                                                                .child(
                                                                    div()
                                                                        .text_style(
                                                                            TextStyle::Caption,
                                                                        )
                                                                        .text_color(theme.text_faint)
                                                                        .child(format!(
                                                                            "#{}",
                                                                            index + 1
                                                                        )),
                                                                ),
                                                        )
                                                        .child({
                                                            let group = SharedString::from(
                                                                format!("delete-{index}"),
                                                            );
                                                            div()
                                                                .group(group.clone())
                                                                .id(group.clone())
                                                                .p(px(4.0))
                                                                .rounded(px(4.0))
                                                                .cursor_pointer()
                                                                .hover(|style| {
                                                                    style.bg(
                                                                        theme.danger.opacity(0.14),
                                                                    )
                                                                })
                                                                .on_click(cx.listener(
                                                                    move |view, _, _, cx| {
                                                                        view.confirm_delete =
                                                                            Some(index);
                                                                        cx.notify();
                                                                    },
                                                                ))
                                                                .child(
                                                                    icons::icon(glyph::Trash)
                                                                        .size(px(13.0))
                                                                        .text_color(theme.text_faint)
                                                                        .group_hover(group, |icon| {
                                                                            icon.text_color(
                                                                                theme.danger,
                                                                            )
                                                                        }),
                                                                )
                                                        })
                                                },
                                            ))
                                            .when(self.projects.is_empty(), |card| {
                                                card.child(
                                                    theme.card_row(false).child(
                                                        div()
                                                            .text_style(TextStyle::Body)
                                                            .text_color(theme.text_muted)
                                                            .child("No projects yet."),
                                                    ),
                                                )
                                            }),
                                    ),
                                )
                                .child(
                                    div()
                                        .mt(px(16.0))
                                        .w_full()
                                        .flex()
                                        .justify_center()
                                        .text_style(TextStyle::Caption)
                                        .text_color(theme.text_faint)
                                        .child("GPUI · bezel"),
                                ),
                        ),
                    Page::NewProject => {
                        let content = self.name_input.read(cx).content().clone();
                        let width = name_input_width(cx, window, theme, &content);
                        let folder = self
                            .folder
                            .as_ref()
                            .map(|folder| folder.display().to_string());
                        cproject::view(
                            theme,
                            &self.name_input,
                            width,
                            folder.as_deref(),
                            &self.kind_select,
                            cx.listener(|_view, _, _, cx| {
                                cx.spawn(async move |this, cx| {
                                    let picked = cx
                                        .background_executor()
                                        .spawn(async {
                                            rfd::FileDialog::new().pick_folder()
                                        })
                                        .await;
                                    if let Some(folder) = picked {
                                        this.update(cx, |view, cx| {
                                            view.folder = Some(folder);
                                            cx.notify();
                                        })
                                        .ok();
                                    }
                                })
                                .detach();
                            }),
                            cx.listener(|view, _, _, cx| {
                                view.page = Page::Home;
                                cx.notify();
                            }),
                            cx.listener(|view, _, _, cx| {
                                let name = view.name_input.read(cx).content().trim().to_owned();
                                let name = match name.is_empty() {
                                    true => view.next_project_name(),
                                    false => name,
                                };
                                let selection = view.kind_select.read(cx).selection().unwrap_or(0);
                                let kind = view.kinds.get(selection).map_or_else(
                                    || {
                                        PROJECT_KINDS
                                            .get(selection)
                                            .copied()
                                            .unwrap_or("python.eproject")
                                            .to_owned()
                                    },
                                    |kind| kind.id.clone(),
                                );
                                let folder =
                                    view.folder.as_ref().map(|folder| folder.display().to_string());
                                let base = view.folder.clone().unwrap_or_else(|| {
                                    std::env::current_dir()
                                        .unwrap_or_else(|_| PathBuf::from("."))
                                });
                                let target = base.join(&name);
                                let setup_error = std::fs::create_dir_all(&target)
                                    .err()
                                    .map(|error| error.to_string());
                                if setup_error.is_none() {
                                    let files = view
                                        .kinds
                                        .get(selection)
                                        .map(|config| config.nfiles.clone())
                                        .unwrap_or_default();
                                    let contents = view
                                        .kinds
                                        .get(selection)
                                        .map(|config| config.contents.clone())
                                        .unwrap_or_default();
                                    for file in &files {
                                        let path = target.join(file);
                                        if path.exists() {
                                            continue;
                                        }
                                        if let Some(parent) = path.parent() {
                                            let _ = std::fs::create_dir_all(parent);
                                        }
                                        let body = contents
                                            .get(file)
                                            .and_then(|value| value.as_str())
                                            .unwrap_or("");
                                        let _ = std::fs::write(&path, body);
                                    }
                                    let kind_value = load_kind_value(&kind);
                                    let _ = write_project_file(
                                        &target,
                                        &name,
                                        &kind,
                                        kind_value.as_ref(),
                                        &files,
                                    );
                                }
                                let (commands, tools) = match view.kinds.get(selection) {
                                    Some(config) => {
                                        (config.ccommand.clone(), config.tools.clone())
                                    }
                                    None => (Vec::new(), serde_json::Map::new()),
                                };
                                view.page = Page::Home;
                                let project = Project {
                                    name: name.clone(),
                                    folder: folder.clone(),
                                    kind: kind.clone(),
                                };
                                let hello = cx.entity();
                                let on_success: Option<Arc<dyn Fn(&mut App)>> =
                                    Some(Arc::new(move |cx: &mut App| {
                                        hello.update(cx, |hello, cx| {
                                            if !hello.projects.iter().any(|existing| {
                                                existing.name == project.name
                                                    && existing.folder == project.folder
                                            }) {
                                                hello.projects.push(project.clone());
                                                save_projects(&hello.projects);
                                            }
                                            cx.notify();
                                        });
                                    }));
                                let bounds =
                                    Bounds::centered(None, size(px(720.0), px(480.0)), cx);
                                let options = WindowOptions {
                                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                                    titlebar: Some(TitlebarOptions {
                                        title: Some(name.clone().into()),
                                        appears_transparent: true,
                                        ..Default::default()
                                    }),
                                    ..Theme::of(cx).window_options()
                                };
                                cx.open_window(options, |window, cx| {
                                    theme::appearance::observe_window(window, cx).detach();
                                    let window_handle = window.window_handle();
                                    cx.new(|cx| {
                                        ide::Ide::new(
                                            name.clone(),
                                            target.clone(),
                                            commands.clone(),
                                            tools.clone(),
                                            setup_error.clone(),
                                            window_handle,
                                            on_success,
                                            cx,
                                        )
                                    })
                                })
                                .ok();
                                cx.notify();
                            }),
                        )
                    }
                    Page::Extensions => extensions::view(
                        theme,
                        &self.extensions,
                        &self.extensions_status,
                        cx.listener(|view, _, _, cx| {
                            view.page = Page::Home;
                            cx.notify();
                        }),
                        cx.listener(|view, _, _, cx| {
                            let Some(path) = rfd::FileDialog::new()
                                .add_filter("VSIX extension", &["vsix"])
                                .pick_file()
                            else {
                                return;
                            };
                            match extensions::install(&path) {
                                Ok(folder) => {
                                    view.extensions = extensions::load();
                                    view.extensions_status =
                                        format!("Installed {folder}. Restart the editor to load it.")
                                            .into();
                                }
                                Err(error) => {
                                    view.extensions_status = error.into();
                                }
                            }
                            cx.notify();
                        }),
                    ),
                })
                .with_animation(
                    match self.page {
                        Page::Home => "page-home",
                        Page::NewProject => "page-new",
                        Page::Extensions => "page-extensions",
                    },
                    Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                    |page, delta| page.opacity(delta),
                ))
                .when_some(self.confirm_delete, |root, index| {
                    let name = self.projects.get(index).map_or_else(
                        || self.next_project_name(),
                        |project| project.name.clone(),
                    );
                    root.child(popover::modal(
                        "delete-project",
                        window.viewport_size(),
                        popover::dialog_card(theme)
                            .gap(px(12.0))
                            .child(popover::dialog_title(theme, "Delete or remove project?"))
                            .child(popover::dialog_body(
                                theme,
                                format!(
                                    "\"{name}\" — Remove only takes it out of the list. Delete also removes the project folder."
                                ),
                            ))
                            .child(
                                div()
                                    .mt(px(4.0))
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .justify_end()
                                    .gap(px(8.0))
                                    .child(
                                        Button::new("cancel-delete", "Cancel")
                                            .button_style(ButtonStyle::Secondary)
                                            .on_press(cx.listener(|view, _, _, cx| {
                                                view.confirm_delete = None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("remove-project", "Remove")
                                            .button_style(ButtonStyle::Destructive)
                                            .on_press(cx.listener(move |view, _, _, cx| {
                                                view.confirm_delete = None;
                                                view.remove_project(index);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("confirm-delete", "Delete")
                                            .button_style(ButtonStyle::Destructive)
                                            .on_press(cx.listener(move |view, _, _, cx| {
                                                let dir =
                                                    view.projects.get(index).map(project_dir);
                                                view.confirm_delete = None;
                                                view.remove_project(index);
                                                if let Some(dir) = dir {
                                                    let _ = std::fs::remove_dir_all(&dir);
                                                }
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .into_any_element(),
                        cx.listener(|view, _, _, cx| {
                            view.confirm_delete = None;
                            cx.notify();
                        }),
                    ))
                }),
            window,
            cx,
        )
    }
}

fn main() {
    let nc_path = std::env::args()
        .nth(1)
        .filter(|arg| arg.to_ascii_lowercase().ends_with(".nc"));
    gpui_platform::application().run(move |cx: &mut App| {
        let imported = nc_path.as_ref().and_then(|path| {
            let project = import_nc(Path::new(path)).ok()?;
            let mut projects = load_projects();
            add_imported(&mut projects, project.clone());
            Some(project)
        });
        if let Err(err) = ui::init(AppearanceMode::System, cx) {
            eprintln!("font registration failed: {err:?}");
        }
        if let Err(err) = ui::fonts::add(cx, vec![Cow::Borrowed(UI_FONT_FILE)]) {
            eprintln!("custom font registration failed: {err:?}");
        }
        ide::init(cx);

        let bounds = Bounds::centered(None, size(px(640.0), px(460.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(520.0), px(400.0))),
            titlebar: Some(TitlebarOptions {
                title: Some(APP_NAME.into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Theme::of(cx).window_options()
        };

        cx.open_window(options, |window, cx| {
            theme::appearance::observe_window(window, cx).detach();
            cx.new(Hello::new)
        })
        .unwrap();

        if let Some(project) = &imported {
            launch_vscode(&project_dir(project));
        }

        cx.activate(true);
    });
}
