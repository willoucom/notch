# Design system

The design system is a reference: it gives the name, the appearance and the use of each element of the interface. The specs name its elements; they do not describe their appearance.

It is aligned with the [Windows app design guidelines](https://learn.microsoft.com/en-us/windows/apps/design/), written on gpui-base (gpui-kit) and shown in its showcase.

This document covers the foundations (color, typography, layout and icons), the controls, the island, the panel and the elements that Windows draws.

## Principles

- **Themes.** Two themes: light and dark. The application follows the light or dark mode of Windows.
- **Accent.** The accent color is the one the user chose in the personalization settings of Windows, with its variants `SystemAccentColorLight1` to `Light3` and `SystemAccentColorDark1` to `Dark3`, read from the system.
- **Test bench.** The test bench sets the theme and the variants of the accent, in place of those of Windows.
- **No animation.** No element is animated.
- **No translation.**
- **Unit.** Sizes are in epx (effective pixels).

## Color

The values are those of the WinUI theme resources. A value of eight digits is in the `#AARRGGBB` format: the first two digits give the opacity.

### Rules

- Backgrounds of lesser importance are darker; important surfaces are lighter.
- The accent is used sparingly: it marks the important elements and the state of an interactive element.
- A single color marks the interactive elements.
- Color is never the only way to tell two elements apart; red and green are never the only difference.
- Each element keeps a sufficient contrast with its background, whatever the theme and the accent.

### Accent

| Element | Light | Dark |
| --- | --- | --- |
| `AccentFillColorDefault` | `SystemAccentColorDark1` | `SystemAccentColorLight2` |
| `AccentFillColorSecondary` | `SystemAccentColorDark1`, opacity 0.9 | `SystemAccentColorLight2`, opacity 0.9 |
| `AccentFillColorTertiary` | `SystemAccentColorDark1`, opacity 0.8 | `SystemAccentColorLight2`, opacity 0.8 |
| `AccentFillColorDisabled` | `#37000000` | `#28FFFFFF` |
| `AccentTextFillColorPrimary` | `SystemAccentColorDark2` | `SystemAccentColorLight3` |
| `AccentTextFillColorSecondary` | `SystemAccentColorDark3` | `SystemAccentColorLight3` |
| `AccentTextFillColorTertiary` | `SystemAccentColorDark1` | `SystemAccentColorLight2` |
| `AccentTextFillColorDisabled` | `#5C000000` | `#5DFFFFFF` |

### Text

| Element | Light | Dark |
| --- | --- | --- |
| `TextFillColorPrimary` | `#E4000000` | `#FFFFFF` |
| `TextFillColorSecondary` | `#9E000000` | `#C5FFFFFF` |
| `TextFillColorTertiary` | `#72000000` | `#87FFFFFF` |
| `TextFillColorDisabled` | `#5C000000` | `#5DFFFFFF` |
| `TextFillColorInverse` | `#FFFFFF` | `#E4000000` |
| `TextOnAccentFillColorPrimary` | `#FFFFFF` | `#000000` |
| `TextOnAccentFillColorSecondary` | `#B3FFFFFF` | `#80000000` |
| `TextOnAccentFillColorDisabled` | `#FFFFFF` | `#87FFFFFF` |
| `TextOnAccentFillColorSelectedText` | `#FFFFFF` | `#FFFFFF` |

### Control fill

| Element | Light | Dark |
| --- | --- | --- |
| `ControlFillColorDefault` | `#B3FFFFFF` | `#0FFFFFFF` |
| `ControlFillColorSecondary` | `#80F9F9F9` | `#15FFFFFF` |
| `ControlFillColorTertiary` | `#4DF9F9F9` | `#08FFFFFF` |
| `ControlFillColorQuarternary` | `#C2F3F3F3` | `#0FFFFFFF` |
| `ControlFillColorDisabled` | `#4DF9F9F9` | `#0BFFFFFF` |
| `ControlFillColorTransparent` | `#00FFFFFF` | `#00FFFFFF` |
| `ControlFillColorInputActive` | `#FFFFFF` | `#B31E1E1E` |
| `ControlStrongFillColorDefault` | `#72000000` | `#8BFFFFFF` |
| `ControlStrongFillColorDisabled` | `#51000000` | `#3FFFFFFF` |
| `SubtleFillColorTransparent` | `#00FFFFFF` | `#00FFFFFF` |
| `SubtleFillColorSecondary` | `#09000000` | `#0FFFFFFF` |
| `SubtleFillColorTertiary` | `#06000000` | `#0AFFFFFF` |
| `SubtleFillColorDisabled` | `#00FFFFFF` | `#00FFFFFF` |
| `ControlAltFillColorTransparent` | `#00FFFFFF` | `#00FFFFFF` |
| `ControlAltFillColorSecondary` | `#06000000` | `#19000000` |
| `ControlAltFillColorTertiary` | `#0F000000` | `#0BFFFFFF` |
| `ControlAltFillColorQuarternary` | `#18000000` | `#12FFFFFF` |
| `ControlAltFillColorDisabled` | `#00FFFFFF` | `#00FFFFFF` |
| `ControlOnImageFillColorDefault` | `#C9FFFFFF` | `#B31C1C1C` |
| `ControlOnImageFillColorSecondary` | `#F3F3F3` | `#1A1A1A` |
| `ControlOnImageFillColorTertiary` | `#EBEBEB` | `#131313` |
| `ControlOnImageFillColorDisabled` | `#00FFFFFF` | `#1E1E1E` |

### Strokes

| Element | Light | Dark |
| --- | --- | --- |
| `ControlStrokeColorDefault` | `#0F000000` | `#12FFFFFF` |
| `ControlStrokeColorSecondary` | `#29000000` | `#18FFFFFF` |
| `ControlStrokeColorOnAccentDefault` | `#14FFFFFF` | `#14FFFFFF` |
| `ControlStrokeColorOnAccentSecondary` | `#66000000` | `#23000000` |
| `ControlStrokeColorOnAccentTertiary` | `#37000000` | `#37000000` |
| `ControlStrokeColorOnAccentDisabled` | `#0F000000` | `#33000000` |
| `ControlStrokeColorForStrongFillWhenOnImage` | `#59FFFFFF` | `#6B000000` |
| `ControlStrongStrokeColorDefault` | `#72000000` | `#8BFFFFFF` |
| `ControlStrongStrokeColorDisabled` | `#37000000` | `#28FFFFFF` |
| `CardStrokeColorDefault` | `#0F000000` | `#19000000` |
| `CardStrokeColorDefaultSolid` | `#EBEBEB` | `#1C1C1C` |
| `SurfaceStrokeColorDefault` | `#66757575` | `#66757575` |
| `SurfaceStrokeColorFlyout` | `#0F000000` | `#33000000` |
| `SurfaceStrokeColorInverse` | `#15FFFFFF` | `#0F000000` |
| `DividerStrokeColorDefault` | `#0F000000` | `#15FFFFFF` |
| `FocusStrokeColorOuter` | `#E4000000` | `#FFFFFF` |
| `FocusStrokeColorInner` | `#B3FFFFFF` | `#B3000000` |

### Backgrounds

| Element | Light | Dark |
| --- | --- | --- |
| `CardBackgroundFillColorDefault` | `#B3FFFFFF` | `#0DFFFFFF` |
| `CardBackgroundFillColorSecondary` | `#80F6F6F6` | `#08FFFFFF` |
| `CardBackgroundFillColorTertiary` | `#FFFFFF` | `#12FFFFFF` |
| `CardBackgroundFillColorOnThinAcrylicDefault` | `#E6F6F6F6` | `#A6000000` |
| `CardBackgroundFillColorOnThinAcrylicSecondary` | `#F9F9F9` | `#86000000` |
| `SmokeFillColorDefault` | `#4D000000` | `#4D000000` |
| `LayerFillColorDefault` | `#80FFFFFF` | `#4C3A3A3A` |
| `LayerFillColorAlt` | `#FFFFFF` | `#0DFFFFFF` |
| `LayerOnMicaBaseAltFillColorDefault` | `#B3FFFFFF` | `#733A3A3A` |
| `LayerOnMicaBaseAltFillColorSecondary` | `#0A000000` | `#0FFFFFFF` |
| `LayerOnMicaBaseAltFillColorTertiary` | `#F9F9F9` | `#2C2C2C` |
| `LayerOnMicaBaseAltFillColorTransparent` | `#00000000` | `#00FFFFFF` |
| `SolidBackgroundFillColorBase` | `#F3F3F3` | `#202020` |
| `SolidBackgroundFillColorBaseAlt` | `#DADADA` | `#0A0A0A` |
| `SolidBackgroundFillColorSecondary` | `#EEEEEE` | `#1C1C1C` |
| `SolidBackgroundFillColorTertiary` | `#F9F9F9` | `#282828` |
| `SolidBackgroundFillColorQuarternary` | `#FFFFFF` | `#2C2C2C` |
| `SolidBackgroundFillColorQuinary` | `#FDFDFD` | `#333333` |
| `SolidBackgroundFillColorSenary` | `#FFFFFF` | `#373737` |
| `SolidBackgroundFillColorTransparent` | `#00F3F3F3` | `#00202020` |

### System colors

| Element | Light | Dark |
| --- | --- | --- |
| `SystemFillColorSuccess` | `#0F7B0F` | `#6CCB5F` |
| `SystemFillColorCaution` | `#9D5D00` | `#FCE100` |
| `SystemFillColorCritical` | `#C42B1C` | `#FF99A4` |
| `SystemFillColorNeutral` | `#72000000` | `#8BFFFFFF` |
| `SystemFillColorSolidNeutral` | `#8A8A8A` | `#9D9D9D` |
| `SystemFillColorAttentionBackground` | `#80F6F6F6` | `#08FFFFFF` |
| `SystemFillColorSuccessBackground` | `#DFF6DD` | `#393D1B` |
| `SystemFillColorCautionBackground` | `#FFF4CE` | `#433519` |
| `SystemFillColorCriticalBackground` | `#FDE7E9` | `#442726` |
| `SystemFillColorNeutralBackground` | `#06000000` | `#08FFFFFF` |
| `SystemFillColorSolidAttentionBackground` | `#F7F7F7` | `#2E2E2E` |
| `SystemFillColorSolidNeutralBackground` | `#F3F3F3` | `#2E2E2E` |

## Typography

The font is Segoe UI Variable, in its optical sizes Small, Text and Display. A single font in the whole interface.

### Type ramp

| Style | Font | Weight | Size / line height |
| --- | --- | --- | --- |
| Caption | Segoe UI Variable Small | Regular | 12 / 16 epx |
| Body | Segoe UI Variable Text | Regular | 14 / 20 epx |
| Body strong | Segoe UI Variable Text | Semibold | 14 / 20 epx |
| Body large | Segoe UI Variable Text | Regular | 18 / 24 epx |
| Body large strong | Segoe UI Variable Text | Semibold | 18 / 24 epx |
| Subtitle | Segoe UI Variable Display | Semibold | 20 / 28 epx |
| Title | Segoe UI Variable Display | Semibold | 28 / 36 epx |
| Title large | Segoe UI Variable Display | Semibold | 40 / 52 epx |
| Display | Segoe UI Variable Display | Semibold | 68 / 92 epx |

### Typography rules

- Regular for running text, Semibold for titles.
- Neither bold nor italic: emphasis uses Semibold.
- Minimum size: 12 epx in Regular, 14 epx in Semibold.
- Left alignment. Centering is reserved for the text placed under an icon and for the text alone in the island.
- Sentence case, titles included.
- A text that is too long is truncated with an ellipsis.
- A line of text has at most 50 to 60 characters.
- Caption is for very tight spaces, such as command buttons.

## Layout

### Grid

The size, the margins and the position of each element are multiples of 4 epx, except the position of a centered element.

### Spacing

| Between | Spacing |
| --- | --- |
| two buttons | 8 epx |
| a button and its flyout | 8 epx |
| a control and its header | 8 epx |
| a control and its label | 12 epx |
| two content areas | 12 epx |
| the edge of a surface and its text | 16 epx |
| a control and the button of an expander | 16 epx |
| the edge of an expander and the controls it contains (indent) | 48 epx |

### Radii

| Element | Radius |
| --- | --- |
| `OverlayCornerRadius`: top-level containers (window, flyout, dialog) | 8 epx |
| `ControlCornerRadius`: elements in the page (button, checkbox, drop-down list, text field, list, background of a list item, tooltip, progress bar, scroll bar, slider) | 4 epx |
| Straight edge that touches another straight edge | 0 |
| Snapped or maximized window | 0 |

### Window sizes

| Class | Window width |
| --- | --- |
| Small | up to 640 epx |
| Medium | from 641 to 1007 epx |
| Large | 1008 epx and more |

## Icons

The icons of the interface come from the Segoe Fluent Icons font, provided with Windows 11.

- Sizes: 16, 20, 24, 32, 40, 48 and 64 epx. An icon of 16 epx occupies a square of 16 × 16 epx.
- The icons are line icons (monoline), with a stroke of 1 epx.
- They are used in command bars, in navigation and as status indicators.
- An icon is never placed in a line of text.
- The state of an icon (active, selected) is obtained by layering two glyphs.
- The glyphs whose code starts with E0 to E5 are obsolete and are not used.

## Controls

The controls are the components of gpui-kit. Their appearance is the one gpui-kit gives them, except the following colors:

| Part of the control | Color |
| --- | --- |
| Background of a checked checkbox | `AccentFillColorDefault` |
| Check mark of a checked checkbox | `TextOnAccentFillColorPrimary` |
| Outline of a control that has the focus | `AccentFillColorDefault` |
| Background of the selected text in a text field | `AccentFillColorDefault`, with the opacity that gpui-kit gives to the selection |

| Control | gpui-kit component | Settings |
| --- | --- | --- |
| Checkbox | `Checkbox` | a label; default size; checked, unchecked and disabled states |
| Button | `Button` | default variant; a label; default size; disabled state |
| Icon button | `Button` | ghost variant; an icon of 16 epx, color `TextFillColorPrimary`, centered; no label; 24 × 24 epx |
| Text field | `Input` | one line; default size; disabled state |

- A checkbox is used for a binary choice.
- A text field has a single line.

## Island

The island is the surface displayed at the top of the main screen. Its shape is fixed.

### Island shape

| Property | Value |
| --- | --- |
| Width | 200 epx |
| Height | 32 epx |
| Radius of the top corners | 0 |
| Radius of the bottom corners | 8 epx |
| Background | `SolidBackgroundFillColorBase` |

The top corners follow the rule of the straight edge that touches another straight edge. The bottom corners have the `OverlayCornerRadius` radius.

## Panel

The panel is the surface displayed behind the island. Its width is fixed. Its height is the one of the table, and increases only when its content needs more.

### Panel shape

| Property | Value |
| --- | --- |
| Width | 400 epx |
| Height | 96 epx |
| Radius of the top corners | 0 |
| Radius of the bottom corners | 8 epx |
| Background | `SolidBackgroundFillColorBase` |

The corners follow the same rules as those of the island.

### Panel layout

- The icon button of the panel is in its top right corner, 4 epx from the top edge and 4 epx from the right edge.
- The content of the panel starts 12 epx below the island, 16 epx from the left edge. It ends at least 16 epx from the right edge and from the bottom edge.

## Elements drawn by Windows

Windows gives these elements their appearance, in both themes.

| Element | Use | Content |
| --- | --- | --- |
| Menu | The context menu of Windows: the actions available on an element that the user right-clicks | one text per item |
| Notification icon | The icon of the application in the notification area of the taskbar | `assets/notch.ico` |
| Message box | A question or a message outside the interface of the application | a text; a button per answer, one of them the default |

## Showcase

The showcase shows each element of this document, except those that Windows draws, with its name and its value:

- each color, on its background, in the displayed theme;
- each style of the type ramp;
- each spacing, each radius and each window size class;
- each icon size;
- each control, in each of its states;
- the island;
- the panel.

A toggle switches the showcase from the light theme to the dark theme. The displayed accent is the one of Windows.

To open it, from the root of the repository:

```powershell
cargo run --manifest-path design-system/Cargo.toml
```

## Code

The design system is the `design-system` crate, in this folder, built on gpui-base through gpui-kit:

- the library contains each element of this document, except those that Windows draws; the application uses it for its appearance;
- the showcase is the `showcase` binary of the crate.

The tests of the crate check that the library has the same names and the same values as the tables of this document. To run them, from the root of the repository:

```powershell
cargo test --manifest-path design-system/Cargo.toml
```

## Sources

- [Color](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/color)
- [WinUI theme resources, `Common_themeresources_any.xaml`](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/CommonStyles/Common_themeresources_any.xaml)
- [Typography](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography)
- [Content layout and spacing](https://learn.microsoft.com/en-us/windows/apps/design/basics/content-basics)
- [Geometry](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry)
- [Screen sizes and breakpoints](https://learn.microsoft.com/en-us/windows/apps/design/layout/screen-sizes-and-breakpoints-for-responsive-design)
- [Iconography](https://learn.microsoft.com/en-us/windows/apps/design/iconography/)
- [Segoe Fluent Icons](https://learn.microsoft.com/en-us/windows/apps/design/style/segoe-fluent-icons-font)
- [gpui-base](https://docs.rs/gpui-base)
- [gpui-kit components](https://gpui-kit.com/component/)
