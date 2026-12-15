use design_system::{Accent, Theme};
use gpui_kit::{Hsla, TestAppContext, black, component::ActiveTheme, rgb, white};

#[gpui_kit::test]
fn the_controls_take_the_given_accent(cx: &mut TestAppContext) {
    let accent = Accent {
        light1: rgb(0x111111),
        light2: rgb(0x22AAFF),
        light3: rgb(0x333333),
        dark1: rgb(0x004488),
        dark2: rgb(0x555555),
        dark3: rgb(0x666666),
    };
    cx.update(|cx| {
        design_system::init(cx);
        for (theme, fill, text) in [
            (Theme::Light, accent.dark1, white()),
            (Theme::Dark, accent.light2, black()),
        ] {
            let fill = Hsla::from(fill);
            theme.apply(&accent, cx);

            let colors = cx.theme().colors;
            assert_eq!(colors.primary, fill);
            assert_eq!(cx.theme().tokens.primary.color, fill);
            assert_eq!(colors.primary_foreground, text);
            assert_eq!(colors.ring, fill);
            assert_eq!(colors.selection.alpha(1.), fill);
            assert!(colors.selection.a < 1.);
        }
    });
}
