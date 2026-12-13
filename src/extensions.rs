use std::io::Read;
use std::path::{Path, PathBuf};

use bezel::{
    gpui::{div, prelude::*, px, App, Div, Window},
    icons::glyph,
    theme::{TextStyle, Theme, Typeset},
    ui::widgets::{Button, ButtonStyle, Scaffolding},
};

pub struct Extension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
}

pub fn dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("Nitcode")
        .join("vscodium")
        .join("extensions")
}

pub fn load() -> Vec<Extension> {
    let mut extensions = Vec::new();
    let Ok(read) = std::fs::read_dir(dir()) else {
        return extensions;
    };
    for entry in read.flatten() {
        let manifest = entry.path().join("package.json");
        let Ok(text) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        let name = value
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let publisher = value
            .get("publisher")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let version = value
            .get("version")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let display = value
            .get("displayName")
            .and_then(|value| value.as_str())
            .unwrap_or(&name)
            .to_string();
        let description = value
            .get("description")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        extensions.push(Extension {
            id: match publisher.is_empty() {
                true => name.clone(),
                false => format!("{publisher}.{name}"),
            },
            name: display,
            version,
            description,
        });
    }
    extensions.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    extensions
}

pub fn install(path: &Path) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    let mut manifest = String::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        let name = entry.name().replace('\\', "/");
        if name == "extension/package.json" {
            entry
                .read_to_string(&mut manifest)
                .map_err(|error| error.to_string())?;
            break;
        }
    }
    if manifest.is_empty() {
        return Err("Invalid extension package.".to_string());
    }
    let value: serde_json::Value = serde_json::from_str(manifest.trim_start_matches('\u{feff}'))
        .map_err(|error| error.to_string())?;
    let name = value
        .get("name")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();
    let publisher = value
        .get("publisher")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();
    let version = value
        .get("version")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();
    if name.is_empty() {
        return Err("Invalid extension package.".to_string());
    }
    let folder = match publisher.is_empty() {
        true => format!("{name}-{version}"),
        false => format!("{publisher}.{name}-{version}"),
    };
    let target = dir().join(&folder);
    if target.exists() {
        return Ok(folder);
    }
    std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let Some(inner) = relative.strip_prefix("extension").ok() else {
            continue;
        };
        if inner.as_os_str().is_empty() {
            continue;
        }
        let out = target.join(inner);
        if entry.is_dir() {
            let _ = std::fs::create_dir_all(&out);
            continue;
        }
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut content = Vec::new();
        entry
            .read_to_end(&mut content)
            .map_err(|error| error.to_string())?;
        std::fs::write(&out, content).map_err(|error| error.to_string())?;
    }
    Ok(folder)
}

pub fn view(
    theme: &Theme,
    extensions: &[Extension],
    status: &str,
    on_back: impl Fn(&(), &mut Window, &mut App) + 'static,
    on_install: impl Fn(&(), &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex_1()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px(px(32.0))
        .child(
            div()
                .w(px(560.0))
                .flex()
                .flex_col()
                .child(theme.page_header("Extensions", None))
                .child(theme.page_subtitle(
                    "Install local VSIX packages shared with the built-in editor.",
                ))
                .child(
                    div().mt(px(24.0)).child(
                        theme
                            .group_box()
                            .children(extensions.iter().map(|extension| {
                                theme
                                    .card_row(false)
                                    .child(theme.row_icon(glyph::Package))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(theme.row_title(extension.name.clone()))
                                            .child(
                                                div()
                                                    .mt(px(2.0))
                                                    .text_style(TextStyle::Caption)
                                                    .text_color(theme.text_muted)
                                                    .child(format!(
                                                        "{} · v{}",
                                                        extension.id, extension.version
                                                    )),
                                            ),
                                    )
                                    .child(div().flex_1())
                                    .child(
                                        div()
                                            .max_w(px(240.0))
                                            .truncate()
                                            .text_style(TextStyle::Caption)
                                            .text_color(theme.text_faint)
                                            .child(extension.description.clone()),
                                    )
                            }))
                            .when(extensions.is_empty(), |box_| {
                                box_.child(theme.card_row(false).child(
                                    div()
                                        .text_style(TextStyle::Body)
                                        .text_color(theme.text_muted)
                                        .child("No extensions installed."),
                                ))
                            }),
                    ),
                )
                .child(
                    div()
                        .mt(px(10.0))
                        .text_style(TextStyle::Caption)
                        .text_color(theme.text_muted)
                        .child(status.to_owned()),
                )
                .child(
                    div()
                        .mt(px(16.0))
                        .w_full()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            Button::new("ext-back", "Back")
                                .button_style(ButtonStyle::Secondary)
                                .on_press(on_back),
                        )
                        .child(
                            Button::new("ext-install", "Install from VSIX...")
                                .button_style(ButtonStyle::Prominent)
                                .on_press(on_install),
                        ),
                ),
        )
}
