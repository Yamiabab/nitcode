use bezel::{
    gpui::{div, prelude::*, px, App, ClickEvent, Div, Entity, SharedString, Window},
    icons::glyph,
    theme::{TextStyle, Theme, Typeset},
    ui::{
        combobox::Combobox,
        input::TextField,
        widgets::{Button, ButtonStyle, Scaffolding},
    },
};

pub fn view(
    theme: &Theme,
    name_input: &Entity<TextField>,
    field_width: f32,
    folder: Option<&str>,
    kind_select: &Entity<Combobox>,
    on_choose_folder: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_back: impl Fn(&(), &mut Window, &mut App) + 'static,
    on_create: impl Fn(&(), &mut Window, &mut App) + 'static,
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
                .w(px(420.0))
                .flex()
                .flex_col()
                .child(theme.page_header("New Project", None))
                .child(theme.page_subtitle("Create a record in your local project list."))
                .child(
                    div().mt(px(24.0)).child(
                        theme
                            .group_box()
                            .child(
                                theme
                                    .card_row(true)
                                    .child(theme.row_icon(glyph::Folder))
                                    .child(theme.row_title("Name"))
                                    .child(div().flex_1())
                                    .child(div().w(px(field_width)).child(name_input.clone())),
                            )
                            .child(
                                theme
                                    .card_row(false)
                                    .child(theme.row_icon(glyph::FolderOpen))
                                    .child(theme.row_title("Folder"))
                                    .child(div().flex_1())
                                    .child(
                                        div()
                                            .id("choose-folder")
                                            .max_w(px(220.0))
                                            .truncate()
                                            .text_style(TextStyle::Body)
                                            .text_color(match folder.is_some() {
                                                true => theme.text_muted,
                                                false => theme.text_faint,
                                            })
                                            .cursor_pointer()
                                            .hover(|style| style.underline())
                                            .on_click(on_choose_folder)
                                            .child(SharedString::from(
                                                folder.unwrap_or("Choose folder…").to_owned(),
                                            )),
                                    ),
                            )
                            .child(
                                theme
                                    .card_row(false)
                                    .child(theme.row_icon(glyph::Braces))
                                    .child(theme.row_title("Type"))
                                    .child(div().flex_1())
                                    .child(div().w(px(200.0)).child(kind_select.clone())),
                            ),
                    ),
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
                            Button::new("back", "Back")
                                .button_style(ButtonStyle::Secondary)
                                .on_press(on_back),
                        )
                        .child(
                            Button::new("create", "Create")
                                .button_style(ButtonStyle::Prominent)
                                .on_press(on_create),
                        ),
                ),
        )
}
