//! The library holds the elements of `README.md`, with the same names and the
//! same values.

use design_system::{COLOR_GROUPS, ICON_SIZES, Theme, island, layout, panel, typography};
use gpui_kit::{FontWeight, Pixels};

const README: &str = include_str!("../README.md");

/// The rows of the table in the section `title`, without the backticks.
fn table(title: &str) -> Vec<Vec<String>> {
    let heading = format!("### {title}");
    README
        .lines()
        .skip_while(|line| *line != heading)
        .skip(1)
        .take_while(|line| !line.starts_with('#'))
        .filter(|line| line.starts_with('|'))
        .skip(2)
        .map(|line| {
            line.trim_matches('|')
                .split('|')
                .map(|cell| cell.replace('`', "").trim().to_string())
                .collect()
        })
        .collect()
}

fn epx(size: Pixels) -> String {
    match f32::from(size) {
        0. => "0".to_string(),
        size => format!("{size} epx"),
    }
}

#[test]
fn colors() {
    for group in COLOR_GROUPS {
        let colors: Vec<_> = group
            .colors
            .iter()
            .map(|color| {
                vec![
                    color.name().to_string(),
                    color.value(Theme::Light).to_string(),
                    color.value(Theme::Dark).to_string(),
                ]
            })
            .collect();
        assert_eq!(colors, table(group.title));
    }
}

#[test]
fn type_ramp() {
    let ramp: Vec<_> = typography::RAMP
        .iter()
        .map(|style| {
            let weight = match style.weight {
                FontWeight::NORMAL => "Regular",
                FontWeight::SEMIBOLD => "Semibold",
                weight => panic!("{weight:?} is not a weight of the ramp"),
            };
            let size = f32::from(style.size);
            let line_height = f32::from(style.line_height);
            vec![
                style.name.to_string(),
                style.family.to_string(),
                weight.to_string(),
                format!("{size} / {line_height} epx"),
            ]
        })
        .collect();
    assert_eq!(ramp, table("Type ramp"));
}

#[test]
fn spacings() {
    let spacings: Vec<_> = layout::SPACINGS
        .iter()
        .map(|spacing| vec![spacing.between.to_string(), epx(spacing.size)])
        .collect();
    assert_eq!(spacings, table("Spacing"));
}

#[test]
fn radii() {
    let radii: Vec<_> = layout::RADII
        .iter()
        .map(|radius| vec![radius.element.to_string(), epx(radius.size)])
        .collect();
    assert_eq!(radii, table("Radii"));
}

#[test]
fn window_classes() {
    let classes: Vec<_> = layout::WindowClass::ALL
        .iter()
        .map(|class| vec![class.name().to_string(), class.range().to_string()])
        .collect();
    assert_eq!(classes, table("Window sizes"));
}

#[test]
fn island_shape() {
    let shape = [
        ("Width", epx(island::WIDTH)),
        ("Height", epx(island::HEIGHT)),
        ("Radius of the top corners", epx(island::TOP_RADIUS.size)),
        (
            "Radius of the bottom corners",
            epx(island::BOTTOM_RADIUS.size),
        ),
        ("Background", island::BACKGROUND.name().to_string()),
    ]
    .map(|(property, value)| vec![property.to_string(), value]);
    assert_eq!(shape.to_vec(), table("Island shape"));
}

#[test]
fn panel_shape() {
    let shape = [
        ("Width", epx(panel::WIDTH)),
        ("Height", epx(panel::HEIGHT)),
        ("Radius of the top corners", epx(panel::TOP_RADIUS.size)),
        (
            "Radius of the bottom corners",
            epx(panel::BOTTOM_RADIUS.size),
        ),
        ("Background", panel::BACKGROUND.name().to_string()),
    ]
    .map(|(property, value)| vec![property.to_string(), value]);
    assert_eq!(shape.to_vec(), table("Panel shape"));
}

#[test]
fn icon_sizes() {
    let sizes = ICON_SIZES.map(|size| f32::from(size).to_string());
    let (last, others) = sizes.split_last().expect("there are icon sizes");
    let line = format!("- Sizes: {} and {last} epx.", others.join(", "));
    assert!(README.contains(&line), "{line}");
}
