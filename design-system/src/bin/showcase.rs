//! Shows each element of the design system with its name and its value.

use design_system::{
    Accent, COLOR_GROUPS, Color, ICON_SIZES, Theme,
    controls::{Button, Checkbox, Disableable, Input, InputState},
    icon,
    island::{self, island},
    layout::{self, RADII, SPACINGS, WindowClass},
    panel::{self, panel},
    typography::{self, RAMP, TextStyle},
};
use gpui_kit::{component::scroll::ScrollableElement, prelude::FluentBuilder, *};

const SETTINGS_GLYPH: char = '\u{E713}';

struct Showcase {
    theme: Theme,
    accent: Accent,
    input: Entity<InputState>,
    disabled_input: Entity<InputState>,
}

impl Showcase {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = Theme::from_windows(cx);
        let accent = windows_accent();
        theme.apply(&accent, cx);
        cx.observe_window_activation(window, |this, _, cx| {
            this.accent = windows_accent();
            this.theme.apply(&this.accent, cx);
            cx.notify();
        })
        .detach();
        Self {
            theme,
            accent,
            input: cx.new(|cx| InputState::new(window, cx).default_value("Enabled")),
            disabled_input: cx.new(|cx| InputState::new(window, cx).default_value("Disabled")),
        }
    }

    fn color(&self, color: Color) -> Rgba {
        color.resolve(self.theme, &self.accent)
    }

    fn header(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .p(layout::SURFACE_EDGE_AND_TEXT.size)
            .border_b_1()
            .border_color(self.color(Color::DividerStrokeColorDefault))
            .child(typography::TITLE.apply(div()).child("Design system"))
            .child(
                Checkbox::new("dark-theme")
                    .label("Dark theme")
                    .checked(self.theme == Theme::Dark)
                    .on_change(cx.listener(|this, dark: &bool, _, cx| {
                        this.theme = if *dark { Theme::Dark } else { Theme::Light };
                        this.theme.apply(&this.accent, cx);
                        cx.notify();
                    })),
            )
    }

    /// The name of an element above its value.
    fn caption(&self, name: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .child(div().child(name.into()))
            .child(
                div()
                    .text_color(self.color(Color::TextFillColorSecondary))
                    .child(value.into()),
            )
    }

    /// A sample of an element next to its name and its value.
    fn entry(
        &self,
        sample: Div,
        name: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap(layout::CONTROL_AND_LABEL.size)
            .child(sample.flex_none())
            .child(self.caption(name, value))
    }

    fn color_background(&self, color: Color) -> Rgba {
        let name = color.name();
        if name.contains("OnAccent") && name.ends_with("Disabled") {
            self.color(Color::AccentFillColorDisabled)
        } else if name.contains("OnAccent") {
            self.color(Color::AccentFillColorDefault)
        } else if name.ends_with("Inverse") {
            let inverse = match self.theme {
                Theme::Light => Theme::Dark,
                Theme::Dark => Theme::Light,
            };
            Color::SolidBackgroundFillColorBase.resolve(inverse, &self.accent)
        } else {
            self.color(Color::SolidBackgroundFillColorBase)
        }
    }

    fn color_entry(&self, color: Color) -> Div {
        let name = color.name();
        let value = self.color(color);
        let is_text = name.contains("TextFillColor") || name.starts_with("TextOnAccent");
        let is_stroke = name.contains("StrokeColor");
        let sample = div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .rounded(layout::CONTROL_CORNER_RADIUS.size)
            .map(|sample| {
                if is_text {
                    sample.text_color(value).child("Text")
                } else if is_stroke {
                    sample.border_1().border_color(value)
                } else {
                    sample.bg(value)
                }
            });
        let framed = div()
            .w(px(80.))
            .h(px(48.))
            .p(px(8.))
            .rounded(layout::CONTROL_CORNER_RADIUS.size)
            .border_1()
            .border_color(self.color(Color::ControlStrongStrokeColorDefault))
            .bg(self.color_background(color))
            .child(sample);
        self.entry(framed, name, color.value(self.theme).to_string())
            .w(px(400.))
    }

    fn colors(&self) -> Div {
        section("Color").children(COLOR_GROUPS.iter().map(|group| {
            subsection(group.title).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(layout::CONTENT_AREAS.size)
                    .children(group.colors.iter().map(|color| self.color_entry(*color))),
            )
        }))
    }

    fn text_style(&self, style: &TextStyle) -> Div {
        let weight = if style.weight == FontWeight::SEMIBOLD {
            "Semibold"
        } else {
            "Regular"
        };
        let size = f32::from(style.size);
        let line_height = f32::from(style.line_height);
        div().child(style.apply(div()).child(style.name)).child(
            div()
                .text_color(self.color(Color::TextFillColorSecondary))
                .child(format!(
                    "{}, {weight}, {size} / {line_height} epx",
                    style.family
                )),
        )
    }

    fn typography(&self) -> Div {
        section("Typography").child(
            subsection("Type ramp").children(RAMP.iter().map(|style| self.text_style(style))),
        )
    }

    fn layout(&self) -> Div {
        let accent = self.color(Color::AccentFillColorDefault);
        let block = || div().size(px(24.)).bg(accent);
        section("Layout")
            .child(
                subsection("Spacing").children(SPACINGS.iter().map(|spacing| {
                    let sample = div()
                        .flex()
                        .w(px(96.))
                        .gap(spacing.size)
                        .child(block())
                        .child(block());
                    self.entry(
                        sample,
                        format!("Between {}", spacing.between),
                        epx(spacing.size),
                    )
                })),
            )
            .child(subsection("Radii").children(RADII.iter().map(|radius| {
                let sample = div().w(px(96.)).h(px(48.)).rounded(radius.size).bg(accent);
                self.entry(sample, radius.element, epx(radius.size))
            })))
            .child(
                subsection("Window sizes").children(
                    WindowClass::ALL.map(|class| self.caption(class.name(), class.range())),
                ),
            )
    }

    fn icons(&self) -> Div {
        section("Icons").child(
            div()
                .flex()
                .items_end()
                .gap(layout::EXPANDER_INDENT.size)
                .children(ICON_SIZES.map(|size| {
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(layout::CONTROL_AND_HEADER.size)
                        .child(icon(SETTINGS_GLYPH, size))
                        .child(epx(size))
                })),
        )
    }

    fn controls(&self) -> Div {
        let states = || div().flex().items_center().gap(layout::CONTENT_AREAS.size);
        section("Controls")
            .child(
                subsection("Checkbox").child("Checkbox").child(
                    states()
                        .child(Checkbox::new("checked").label("Checked").checked(true))
                        .child(Checkbox::new("unchecked").label("Unchecked"))
                        .child(
                            Checkbox::new("disabled-checkbox")
                                .label("Disabled")
                                .disabled(true),
                        ),
                ),
            )
            .child(
                subsection("Button").child("Button").child(
                    states()
                        .child(Button::new("button").label("Enabled"))
                        .child(
                            Button::new("disabled-button")
                                .label("Disabled")
                                .disabled(true),
                        ),
                ),
            )
            .child(
                subsection("Text field").child("Input").child(
                    states()
                        .child(div().w(px(240.)).child(Input::new(&self.input)))
                        .child(
                            div()
                                .w(px(240.))
                                .child(Input::new(&self.disabled_input).disabled(true)),
                        ),
                ),
            )
    }

    fn island(&self) -> Div {
        let on_screen = div()
            .px(layout::SURFACE_EDGE_AND_TEXT.size)
            .pb(layout::SURFACE_EDGE_AND_TEXT.size)
            .bg(self.color(Color::SolidBackgroundFillColorBaseAlt))
            .child(island(self.theme, &self.accent));
        let value = format!(
            "{} × {}, top corners {}, bottom corners {}, background {}",
            epx(island::WIDTH),
            epx(island::HEIGHT),
            epx(island::TOP_RADIUS.size),
            epx(island::BOTTOM_RADIUS.size),
            island::BACKGROUND.name(),
        );
        section("Island")
            .child(subsection("Island shape").child(self.entry(on_screen, "Island", value)))
    }

    fn panel(&self) -> Div {
        let on_screen = div()
            .px(layout::SURFACE_EDGE_AND_TEXT.size)
            .pb(layout::SURFACE_EDGE_AND_TEXT.size)
            .bg(self.color(Color::SolidBackgroundFillColorBaseAlt))
            .child(panel(self.theme, &self.accent));
        let value = format!(
            "{} × {}, top corners {}, bottom corners {}, background {}",
            epx(panel::WIDTH),
            epx(panel::HEIGHT),
            epx(panel::TOP_RADIUS.size),
            epx(panel::BOTTOM_RADIUS.size),
            panel::BACKGROUND.name(),
        );
        section("Panel")
            .child(subsection("Panel shape").child(self.entry(on_screen, "Panel", value)))
    }
}

impl Render for Showcase {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        typography::BODY
            .apply(div())
            .flex()
            .flex_col()
            .size_full()
            .bg(self.color(Color::SolidBackgroundFillColorBase))
            .text_color(self.color(Color::TextFillColorPrimary))
            .child(self.header(cx))
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .flex()
                        .flex_col()
                        .size_full()
                        .gap(px(48.))
                        .p(layout::SURFACE_EDGE_AND_TEXT.size)
                        .child(self.colors())
                        .child(self.typography())
                        .child(self.layout())
                        .child(self.icons())
                        .child(self.controls())
                        .child(self.island())
                        .child(self.panel())
                        .overflow_y_scrollbar(),
                ),
            )
    }
}

fn windows_accent() -> Accent {
    Accent::from_windows().expect("Windows gives its accent color")
}

fn epx(size: Pixels) -> String {
    format!("{} epx", f32::from(size))
}

fn section(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(24.))
        .child(typography::TITLE.apply(div()).child(title))
}

fn subsection(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(layout::CONTENT_AREAS.size)
        .child(typography::SUBTITLE.apply(div()).child(title))
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            design_system::init(cx);
            gpui_kit::open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some("Design system".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Showcase::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
mod tests {
    use gpui_kit::{TestAppContext, component::ActiveTheme, test::TestWindowExt};

    use super::{Showcase, Theme};

    #[gpui_kit::test]
    fn the_checkbox_switches_the_theme(cx: &mut TestAppContext) {
        cx.update(design_system::init);
        let (showcase, cx) = cx.add_window_view(Showcase::new);

        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(showcase.read(cx).theme, Theme::Light);

            window.click("dark-theme", cx);
            assert_eq!(showcase.read(cx).theme, Theme::Dark);
            assert!(cx.theme().is_dark());

            window.click("dark-theme", cx);
            assert_eq!(showcase.read(cx).theme, Theme::Light);
            assert!(!cx.theme().is_dark());
        });
    }
}
