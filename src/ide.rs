use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use bezel::{
    gpui::{
        actions, div, prelude::*, px, rgb, AnyWindowHandle, App, ClipboardItem, Context, Div,
        FocusHandle, FontWeight, KeyBinding, KeyDownEvent, Render, SharedString, Window,
    },
    icons::{self, glyph},
    theme::{TextStyle, Theme, Typeset},
    ui::{
        self, focus,
        titlebar,
        widgets::{Button, ButtonStyle, Controls, Scaffolding},
    },
};
use gpui_editor::{Editor, EditorElement};
use serde_json::{Map, Value};

use crate::{caption_cluster, ui_font_family};

const EDITOR_CONTEXT: &str = "nitcode-editor";
const EDITOR_ID: &str = "nitcode-editor-view";
const EDITOR_THEME: &str = "base16-ocean.dark";

const BG: u32 = 0x1e1e20;
const PANEL: u32 = 0x18181a;
const BORDER_COLOR: u32 = 0x2a2a2e;
const TEXT_COLOR: u32 = 0xd4d4d6;
const MUTED: u32 = 0x8b8b90;
const FAINT: u32 = 0x5f5f66;
const HOVER: u32 = 0x26262a;
const SELECTED: u32 = 0x2a3340;

actions!(
    nitcode_editor,
    [
        EdMoveUp,
        EdMoveDown,
        EdMoveLeft,
        EdMoveRight,
        EdMoveUpWithShift,
        EdMoveDownWithShift,
        EdMoveLeftWithShift,
        EdMoveRightWithShift,
        EdBackspace,
        EdDelete,
        EdInsertNewline,
        EdSelectAll,
        EdEscape,
        EdCopy,
        EdCut,
        EdPaste,
        EdSave
    ]
);

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", EdMoveUp, Some(EDITOR_CONTEXT)),
        KeyBinding::new("down", EdMoveDown, Some(EDITOR_CONTEXT)),
        KeyBinding::new("left", EdMoveLeft, Some(EDITOR_CONTEXT)),
        KeyBinding::new("right", EdMoveRight, Some(EDITOR_CONTEXT)),
        KeyBinding::new("shift-up", EdMoveUpWithShift, Some(EDITOR_CONTEXT)),
        KeyBinding::new("shift-down", EdMoveDownWithShift, Some(EDITOR_CONTEXT)),
        KeyBinding::new("shift-left", EdMoveLeftWithShift, Some(EDITOR_CONTEXT)),
        KeyBinding::new("shift-right", EdMoveRightWithShift, Some(EDITOR_CONTEXT)),
        KeyBinding::new("backspace", EdBackspace, Some(EDITOR_CONTEXT)),
        KeyBinding::new("delete", EdDelete, Some(EDITOR_CONTEXT)),
        KeyBinding::new("enter", EdInsertNewline, Some(EDITOR_CONTEXT)),
        KeyBinding::new("ctrl-a", EdSelectAll, Some(EDITOR_CONTEXT)),
        KeyBinding::new("escape", EdEscape, Some(EDITOR_CONTEXT)),
        KeyBinding::new("ctrl-c", EdCopy, Some(EDITOR_CONTEXT)),
        KeyBinding::new("ctrl-x", EdCut, Some(EDITOR_CONTEXT)),
        KeyBinding::new("ctrl-v", EdPaste, Some(EDITOR_CONTEXT)),
        KeyBinding::new("ctrl-s", EdSave, Some(EDITOR_CONTEXT)),
    ]);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Setup,
    Workspace,
}

#[derive(Clone)]
struct Entry {
    path: PathBuf,
    name: String,
    is_dir: bool,
}

pub struct Ide {
    project: SharedString,
    dir: PathBuf,
    total: usize,
    done: usize,
    status: SharedString,
    tips: Vec<SharedString>,
    errors: Vec<SharedString>,
    logs: Vec<SharedString>,
    show_log: bool,
    drag: titlebar::DragState,
    phase: Phase,
    cwd: PathBuf,
    entries: Vec<Entry>,
    selected: Option<PathBuf>,
    editor: Option<Editor>,
    focus_handle: FocusHandle,
    window: AnyWindowHandle,
    on_success: Option<Arc<dyn Fn(&mut App)>>,
}

impl Ide {
    pub fn open(
        project: String,
        dir: PathBuf,
        window: AnyWindowHandle,
        cx: &mut Context<Self>,
    ) -> Self {
        let entries = read_entries(&dir);
        let mut view = Self {
            project: project.into(),
            dir: dir.clone(),
            total: 0,
            done: 0,
            status: "Ready".into(),
            tips: Vec::new(),
            errors: Vec::new(),
            logs: Vec::new(),
            show_log: false,
            drag: titlebar::DragState::default(),
            phase: Phase::Workspace,
            cwd: dir.clone(),
            entries,
            selected: None,
            editor: None,
            focus_handle: cx.focus_handle(),
            window,
            on_success: None,
        };
        if !dir.is_dir() {
            view.status = "Project folder not found.".into();
            view.errors.push(dir.display().to_string().into());
        }
        view
    }

    pub fn new(
        project: String,
        dir: PathBuf,
        commands: Vec<String>,
        tools: Map<String, Value>,
        setup_error: Option<String>,
        window: AnyWindowHandle,
        on_success: Option<Arc<dyn Fn(&mut App)>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let total = tools.len() + commands.len();
        let mut view = Self {
            project: project.into(),
            dir: dir.clone(),
            total,
            done: 0,
            status: "Preparing…".into(),
            tips: Vec::new(),
            errors: Vec::new(),
            logs: Vec::new(),
            show_log: false,
            drag: titlebar::DragState::default(),
            phase: Phase::Setup,
            cwd: dir.clone(),
            entries: Vec::new(),
            selected: None,
            editor: None,
            focus_handle: cx.focus_handle(),
            window,
            on_success,
        };
        match setup_error {
            Some(error) => {
                view.errors.push(error.into());
                view.status = "Could not create the project folder.".into();
                view.done = total;
            }
            None => view.start(dir, commands, tools, cx),
        }
        view
    }

    fn start(
        &self,
        dir: PathBuf,
        commands: Vec<String>,
        tools: Map<String, Value>,
        cx: &mut Context<Self>,
    ) {
        let window = self.window;
        cx.spawn(async move |this, cx| {
            let os = os_key();
            for (tool, spec) in tools {
                let status = format!("Checking {tool}…");
                this.update(cx, |view, cx| {
                    view.status = status.into();
                    cx.notify();
                })
                .ok();
                let name = tool.clone();
                let exists = cx
                    .background_executor()
                    .spawn(async move { tool_exists(&name) })
                    .await;
                if !exists {
                    match install_action(&spec, os) {
                        Action::Command(command) => {
                            let status = format!("Installing {tool}…");
                            this.update(cx, |view, cx| {
                                view.status = status.into();
                                cx.notify();
                            })
                            .ok();
                            let work = dir.clone();
                            let log_command = command.clone();
                            let (ok, output) = cx
                                .background_executor()
                                .spawn(async move { run_command(&work, &command) })
                                .await;
                            let message = format!("Failed to install {tool}.");
                            this.update(cx, |view, cx| {
                                view.logs.push(format!("$ {log_command}").into());
                                if !output.trim().is_empty() {
                                    view.logs.push(output.trim_end().to_string().into());
                                }
                                if !ok {
                                    view.errors.push(message.into());
                                    view.show_log = true;
                                }
                                cx.notify();
                            })
                            .ok();
                        }
                        Action::Tip(tip) => {
                            this.update(cx, |view, cx| {
                                view.tips.push(tip.into());
                                cx.notify();
                            })
                            .ok();
                        }
                        Action::Nothing => {}
                    }
                }
                this.update(cx, |view, cx| {
                    view.done += 1;
                    cx.notify();
                })
                .ok();
            }
            for command in commands {
                let status = format!("Running {command}…");
                this.update(cx, |view, cx| {
                    view.status = status.into();
                    cx.notify();
                })
                .ok();
                let work = dir.clone();
                let run = command.clone();
                let log_command = command.clone();
                let (ok, output) = cx
                    .background_executor()
                    .spawn(async move { run_command(&work, &run) })
                    .await;
                let message = format!("Command failed: {command}");
                this.update(cx, |view, cx| {
                    view.logs.push(format!("$ {log_command}").into());
                    if !output.trim().is_empty() {
                        view.logs.push(output.trim_end().to_string().into());
                    }
                    if !ok {
                        view.errors.push(message.into());
                        view.show_log = true;
                    }
                    cx.notify();
                })
                .ok();
                this.update(cx, |view, cx| {
                    view.done += 1;
                    cx.notify();
                })
                .ok();
            }
            let ready = this
                .update(cx, |view, cx| {
                    view.status = match view.errors.is_empty() {
                        true => "Ready".into(),
                        false => "Finished with errors".into(),
                    };
                    let ready = view.errors.is_empty();
                    if ready {
                        if let Some(callback) = &view.on_success {
                            callback(cx);
                        }
                    }
                    cx.notify();
                    ready
                })
                .ok()
                .unwrap_or(false);
            if ready && crate::launch_vscode(&dir) {
                window
                    .update(cx, |_, window, _| window.remove_window())
                    .ok();
            } else if ready {
                this.update(cx, |view, cx| {
                    view.status = "VS Code not found. Using the built-in editor.".into();
                    view.phase = Phase::Workspace;
                    view.cwd = view.dir.clone();
                    view.entries = read_entries(&view.cwd);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn go_up(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.cwd.parent() {
            if parent.starts_with(&self.dir) {
                self.cwd = parent.to_path_buf();
                self.entries = read_entries(&self.cwd);
                cx.notify();
            }
        }
    }

    fn open_entry(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get(index).cloned() else {
            return;
        };
        if entry.is_dir {
            self.cwd = entry.path;
            self.entries = read_entries(&self.cwd);
            cx.notify();
            return;
        }
        let bytes = std::fs::read(&entry.path).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes).to_string();
        let lines = text.lines().map(|line| line.to_string()).collect();
        let mut editor = Editor::new(EDITOR_ID, lines);
        editor.set_theme(EDITOR_THEME);
        editor.set_language(language_for(&entry.path).to_string());
        window.focus(&self.focus_handle, cx);
        self.selected = Some(entry.path);
        self.editor = Some(editor);
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let (Some(path), Some(editor)) = (&self.selected, &self.editor) else {
            return;
        };
        let _ = std::fs::write(path, editor.get_buffer().to_string());
        cx.notify();
    }

    fn ed_save(&mut self, _: &EdSave, _: &mut Window, cx: &mut Context<Self>) {
        self.save(cx);
    }

    fn ed_move_up(&mut self, _: &EdMoveUp, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(|editor| editor.move_up(false), cx);
    }

    fn ed_move_down(&mut self, _: &EdMoveDown, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(|editor| editor.move_down(false), cx);
    }

    fn ed_move_left(&mut self, _: &EdMoveLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(|editor| editor.move_left(false), cx);
    }

    fn ed_move_right(&mut self, _: &EdMoveRight, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(|editor| editor.move_right(false), cx);
    }

    fn ed_move_up_with_shift(
        &mut self,
        _: &EdMoveUpWithShift,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(|editor| editor.move_up(true), cx);
    }

    fn ed_move_down_with_shift(
        &mut self,
        _: &EdMoveDownWithShift,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(|editor| editor.move_down(true), cx);
    }

    fn ed_move_left_with_shift(
        &mut self,
        _: &EdMoveLeftWithShift,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(|editor| editor.move_left(true), cx);
    }

    fn ed_move_right_with_shift(
        &mut self,
        _: &EdMoveRightWithShift,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(|editor| editor.move_right(true), cx);
    }

    fn ed_backspace(&mut self, _: &EdBackspace, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(|editor| editor.backspace(), cx);
    }

    fn ed_delete(&mut self, _: &EdDelete, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(|editor| editor.delete(), cx);
    }

    fn ed_insert_newline(
        &mut self,
        _: &EdInsertNewline,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(|editor| editor.insert_newline(), cx);
    }

    fn ed_select_all(&mut self, _: &EdSelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(|editor| editor.select_all(), cx);
    }

    fn ed_escape(&mut self, _: &EdEscape, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(|editor| editor.clear_selection(), cx);
    }

    fn ed_copy(&mut self, _: &EdCopy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &self.editor {
            let selected = editor.get_selected_text();
            if !selected.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(selected));
            }
        }
    }

    fn ed_cut(&mut self, _: &EdCut, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &mut self.editor {
            let selected = editor.get_selected_text();
            if !selected.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(selected));
                editor.delete_selection();
                cx.notify();
            }
        }
    }

    fn ed_paste(&mut self, _: &EdPaste, _: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        if let Some(editor) = &mut self.editor {
            editor.delete_selection();
            for ch in text.chars() {
                match ch {
                    '\n' => editor.insert_newline(),
                    '\r' => {}
                    ch => editor.insert_char(ch),
                }
            }
            cx.notify();
        }
    }

    fn edit(&mut self, f: impl FnOnce(&mut Editor), cx: &mut Context<Self>) {
        if let Some(editor) = &mut self.editor {
            f(editor);
            cx.notify();
        }
    }

    fn setup_page(&self, theme: &Theme, cx: &Context<Self>) -> Div {
        let fraction = match self.total {
            0 => 1.0,
            total => (self.done as f32 / total as f32).clamp(0.0, 1.0),
        };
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
                    .w(px(420.0))
                    .flex()
                    .flex_col()
                    .child(theme.page_header("Setting up project", None))
                    .child(theme.page_subtitle(self.dir.display().to_string()))
                    .child(div().mt(px(24.0)).child(theme.progress_bar(fraction)))
                    .child(
                        div()
                            .mt(px(10.0))
                            .text_style(TextStyle::Body)
                            .text_color(theme.text_muted)
                            .child(self.status.clone()),
                    )
                    .children(self.tips.iter().map(|tip| {
                        div()
                            .mt(px(6.0))
                            .text_style(TextStyle::Caption)
                            .text_color(theme.warning)
                            .child(tip.clone())
                    }))
                    .children(self.errors.iter().map(|error| {
                        div()
                            .mt(px(6.0))
                            .text_style(TextStyle::Caption)
                            .text_color(theme.danger)
                            .child(error.clone())
                    }))
                    .child(
                        div()
                            .mt(px(20.0))
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                Button::new(
                                    "toggle-log",
                                    match self.show_log {
                                        true => "Hide log",
                                        false => "View log",
                                    },
                                )
                                .button_style(ButtonStyle::Secondary)
                                .on_press(cx.listener(|view, _, _, cx| {
                                    view.show_log = !view.show_log;
                                    cx.notify();
                                })),
                            )
                            .child(
                                Button::new("close-ide", "Close")
                                    .button_style(ButtonStyle::Secondary)
                                    .on_press(cx.listener(|_, _, window, _| {
                                        window.remove_window();
                                    })),
                            ),
                    )
                    .when(self.show_log, |page| {
                        page.child(
                            div()
                                .id("setup-log")
                                .mt(px(10.0))
                                .w_full()
                                .h(px(180.0))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .p(px(8.0))
                                .rounded(px(6.0))
                                .bg(rgb(PANEL))
                                .border_1()
                                .border_color(rgb(BORDER_COLOR))
                                .overflow_y_scroll()
                                .children(self.logs.iter().map(|line| {
                                    div()
                                        .w_full()
                                        .text_size(px(11.0))
                                        .text_color(rgb(TEXT_COLOR))
                                        .child(line.clone())
                                })),
                        )
                    }),
            )
    }

    fn sidebar(&self, cx: &Context<Self>) -> Div {
        let up = (self.cwd != self.dir).then(|| {
            div()
                .id("ide-entry-up")
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .h(px(22.0))
                .px(px(10.0))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(HOVER)))
                .on_click(cx.listener(|view, _, _, cx| view.go_up(cx)))
                .child(
                    icons::icon(glyph::CornerLeftUp)
                        .size(px(13.0))
                        .text_color(rgb(FAINT)),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgb(MUTED))
                        .child(".."),
                )
        });
        let rows = self.entries.iter().enumerate().map(|(index, entry)| {
            let selected = self.selected.as_ref() == Some(&entry.path);
            div()
                .id(SharedString::from(format!("ide-entry-{index}")))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .h(px(22.0))
                .px(px(10.0))
                .cursor_pointer()
                .when(selected, |row| row.bg(rgb(SELECTED)))
                .hover(|style| style.bg(rgb(HOVER)))
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.open_entry(index, window, cx);
                }))
                .child(
                    icons::icon(match entry.is_dir {
                        true => glyph::Folder,
                        false => glyph::File,
                    })
                    .size(px(13.0))
                    .text_color(rgb(FAINT)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.5))
                        .text_color(match selected {
                            true => rgb(TEXT_COLOR),
                            false => rgb(MUTED),
                        })
                        .child(entry.name.clone()),
                )
        });

        div()
            .w(px(240.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(PANEL))
            .border_r_1()
            .border_color(rgb(BORDER_COLOR))
            .child(
                div()
                    .h(px(35.0))
                    .flex_none()
                    .px(px(16.0))
                    .flex()
                    .items_center()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(MUTED))
                    .child(self.project.to_uppercase()),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(16.0))
                    .pb(px(6.0))
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(rgb(FAINT))
                    .child(self.cwd.display().to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .py(px(2.0))
                    .children(up)
                    .children(rows),
            )
    }

    fn editor_page(&self, cx: &Context<Self>) -> Div {
        let file_name = self
            .selected
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "No file open".to_owned());
        let body = match &self.editor {
            Some(editor) => div()
                .flex_1()
                .min_h_0()
                .w_full()
                .key_context(EDITOR_CONTEXT)
                .track_focus(&self.focus_handle)
                .on_action(cx.listener(Self::ed_move_up))
                .on_action(cx.listener(Self::ed_move_down))
                .on_action(cx.listener(Self::ed_move_left))
                .on_action(cx.listener(Self::ed_move_right))
                .on_action(cx.listener(Self::ed_move_up_with_shift))
                .on_action(cx.listener(Self::ed_move_down_with_shift))
                .on_action(cx.listener(Self::ed_move_left_with_shift))
                .on_action(cx.listener(Self::ed_move_right_with_shift))
                .on_action(cx.listener(Self::ed_backspace))
                .on_action(cx.listener(Self::ed_delete))
                .on_action(cx.listener(Self::ed_insert_newline))
                .on_action(cx.listener(Self::ed_select_all))
                .on_action(cx.listener(Self::ed_escape))
                .on_action(cx.listener(Self::ed_copy))
                .on_action(cx.listener(Self::ed_cut))
                .on_action(cx.listener(Self::ed_paste))
                .on_action(cx.listener(Self::ed_save))
                .on_key_down(cx.listener(
                    |view: &mut Self, event: &KeyDownEvent, _: &mut Window, cx| {
                        let Some(text) = &event.keystroke.key_char else {
                            return;
                        };
                        if event.keystroke.modifiers.platform
                            || event.keystroke.modifiers.control
                            || event.keystroke.modifiers.function
                        {
                            return;
                        }
                        let Some(editor) = &mut view.editor else {
                            return;
                        };
                        for ch in text.chars() {
                            editor.insert_char(ch);
                        }
                        cx.notify();
                    },
                ))
                .child(EditorElement::new(editor.clone())),
            None => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(BG))
                .text_color(rgb(FAINT))
                .child("Select a file to edit"),
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(34.0))
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .bg(rgb(PANEL))
                    .border_b_1()
                    .border_color(rgb(BORDER_COLOR))
                    .child(
                        div()
                            .h_full()
                            .px(px(14.0))
                            .flex()
                            .items_center()
                            .bg(rgb(BG))
                            .border_r_1()
                            .border_color(rgb(BORDER_COLOR))
                            .text_size(px(12.5))
                            .text_color(rgb(TEXT_COLOR))
                            .child(file_name),
                    )
                    .child(
                        div().pr(px(8.0)).child(
                            Button::new("save-file", "Save")
                                .button_style(ButtonStyle::Secondary)
                                .on_press(cx.listener(|view, _, _, cx| view.save(cx))),
                        ),
                    ),
            )
            .child(body)
    }

    fn status_bar(&self) -> Div {
        let (line, col) = self
            .editor
            .as_ref()
            .map(|editor| {
                let position = editor.cursor_position();
                (position.row + 1, position.col + 1)
            })
            .unwrap_or((1, 1));
        let language = self
            .selected
            .as_ref()
            .map(|path| language_for(path))
            .unwrap_or("Plain Text");
        div()
            .h(px(22.0))
            .w_full()
            .flex_none()
            .px(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(PANEL))
            .border_t_1()
            .border_color(rgb(BORDER_COLOR))
            .text_size(px(11.0))
            .text_color(rgb(MUTED))
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(language)
                    .child(self.status.clone()),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(format!("Ln {line}, Col {col}"))
                    .child("UTF-8"),
            )
    }

    fn workspace_page(&self, cx: &Context<Self>) -> Div {
        div()
            .flex_1()
            .w_full()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(self.sidebar(cx))
                    .child(self.editor_page(cx)),
            )
            .child(self.status_bar())
    }
}

impl Render for Ide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let captions = (!cfg!(target_os = "macos") && !window.is_fullscreen())
            .then(|| caption_cluster(window, cx));
        let content = match self.phase {
            Phase::Setup => self.setup_page(theme, cx),
            Phase::Workspace => self.workspace_page(cx),
        };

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
                    titlebar::titlebar("ide-titlebar", cfg!(target_os = "macos"), window)
                        .pl(px(12.0))
                        .child(
                            div()
                                .text_style(TextStyle::Subheadline)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(self.project.clone()),
                        )
                        .child(titlebar::grip("ide-grip", &self.drag, window))
                        .children(captions),
                )
                .child(focus::traversal(content)),
            window,
            cx,
        )
    }
}

fn read_entries(dir: &Path) -> Vec<Entry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<Entry> = read
        .flatten()
        .map(|entry| {
            let path = entry.path();
            let is_dir = path.is_dir();
            Entry {
                name: entry.file_name().to_string_lossy().to_string(),
                path,
                is_dir,
            }
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

fn language_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
    {
        "rs" => "Rust",
        "py" => "Python",
        "js" | "jsx" => "JavaScript",
        "ts" | "tsx" => "TypeScript",
        "json" => "JSON",
        "toml" => "TOML",
        "md" | "markdown" => "Markdown",
        "yml" | "yaml" => "YAML",
        "html" | "htm" => "HTML",
        "css" => "CSS",
        "c" | "h" => "C",
        "cpp" | "hpp" | "cc" => "C++",
        "sh" | "bash" => "Shell-Unix-Generic",
        _ => "Plain Text",
    }
}

fn os_key() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

enum Action {
    Command(String),
    Tip(String),
    Nothing,
}

fn install_action(spec: &Value, os: &str) -> Action {
    let tip = || {
        spec.get("tip")
            .and_then(Value::as_str)
            .map_or(Action::Nothing, |tip| Action::Tip(tip.to_owned()))
    };
    match spec {
        Value::String(command) => Action::Command(command.clone()),
        Value::Object(object) => match object.get(os) {
            Some(Value::String(command)) if command.trim() == "tip" => tip(),
            Some(Value::String(command)) => Action::Command(command.clone()),
            Some(Value::Object(entry)) => entry
                .get("command")
                .and_then(Value::as_str)
                .map_or_else(tip, |command| Action::Command(command.to_owned())),
            _ => tip(),
        },
        _ => tip(),
    }
}

fn tool_exists(tool: &str) -> bool {
    let mut process = if cfg!(target_os = "windows") {
        let mut process = Command::new("cmd");
        process.args(["/C", &format!("where {tool}")]);
        process
    } else {
        let mut process = Command::new("sh");
        process.args(["-c", &format!("command -v {tool}")]);
        process
    };
    process
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn run_command(dir: &Path, command: &str) -> (bool, String) {
    let mut process = if cfg!(target_os = "windows") {
        let mut process = Command::new("cmd");
        process.args(["/C", command]);
        process
    } else {
        let mut process = Command::new("sh");
        process.args(["-c", command]);
        process
    };
    match process.current_dir(dir).output() {
        Ok(output) => {
            let mut text = String::from_utf8_lossy(&output.stdout).to_string();
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.trim().is_empty() {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&stderr);
            }
            (output.status.success(), text)
        }
        Err(error) => (false, error.to_string()),
    }
}
