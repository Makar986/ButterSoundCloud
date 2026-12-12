//! Material 3 (тёмная) тема для десктопа — те же цвета, что в android/…/ui/Theme.kt,
//! плюс стили виджетов iced под M3: таблетки-кнопки, карточки, nav rail, меню, диалоги.

use iced::border::{self, Radius};
use iced::widget::{button, checkbox, container, overlay::menu, pick_list, scrollable, slider, text, text_input};
use iced::{Background, Color, Font, Shadow, Theme, Vector};

// ---------------------------------------------------------------- палитра (как на Android)

const fn hex(rgb: u32) -> Color {
    Color {
        r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

pub const PRIMARY: Color = hex(0xF6C945); // Butter
pub const ON_PRIMARY: Color = hex(0x231A00);
pub const PRIMARY_CONTAINER: Color = hex(0x4A3B00);
pub const ON_PRIMARY_CONTAINER: Color = hex(0xFFE08A);
pub const SECONDARY: Color = hex(0xFF7A1A); // SoundCloud orange
pub const BACKGROUND: Color = hex(0x121212);
pub const ON_SURFACE: Color = hex(0xEDEDED);
pub const ON_SURFACE_VARIANT: Color = hex(0xB5B5B5);
pub const SURFACE_CONTAINER_LOW: Color = hex(0x181818);
pub const SURFACE_CONTAINER: Color = hex(0x1C1C1C);
pub const SURFACE_CONTAINER_HIGH: Color = hex(0x242424);
pub const SURFACE_CONTAINER_HIGHEST: Color = hex(0x2C2C2C);
pub const OUTLINE: Color = hex(0x555555);
pub const OUTLINE_VARIANT: Color = hex(0x333333);
pub const ERROR: Color = hex(0xF2B8B5);
pub const SUCCESS: Color = hex(0x7DD99A);

pub fn app_theme() -> Theme {
    Theme::custom(
        "Butter Material 3",
        iced::theme::Palette {
            background: BACKGROUND,
            text: ON_SURFACE,
            primary: PRIMARY,
            success: SUCCESS,
            warning: SECONDARY,
            danger: ERROR,
        },
    )
}

// ---------------------------------------------------------------- иконки (Material Icons Round)

pub const ICON_FONT_BYTES: &[u8] = include_bytes!("../assets/MaterialIconsRound-Regular.otf");
pub const ICON_FONT: Font = Font::with_name("Material Icons Round");

pub mod icons {
    pub const SEARCH: char = '\u{e8b6}';
    pub const LIBRARY_MUSIC: char = '\u{e030}';
    pub const FAVORITE: char = '\u{e87d}';
    pub const FAVORITE_BORDER: char = '\u{e87e}';
    pub const PERSON: char = '\u{e7fd}';
    pub const ACCOUNT_CIRCLE: char = '\u{e853}';
    pub const SETTINGS: char = '\u{e8b8}';
    pub const PLAY: char = '\u{e037}';
    pub const PAUSE: char = '\u{e034}';
    pub const SKIP_NEXT: char = '\u{e044}';
    pub const SKIP_PREV: char = '\u{e045}';
    pub const SHUFFLE: char = '\u{e043}';
    pub const REPEAT: char = '\u{e040}';
    pub const REPEAT_ONE: char = '\u{e041}';
    pub const LYRICS: char = '\u{ec0b}';
    pub const VOLUME_UP: char = '\u{e050}';
    pub const VOLUME_DOWN: char = '\u{e04d}';
    pub const VOLUME_OFF: char = '\u{e04f}';
    pub const MORE_VERT: char = '\u{e5d4}';
    pub const CLOSE: char = '\u{e5cd}';
    pub const REFRESH: char = '\u{e5d5}';
    pub const SYNC: char = '\u{e627}';
    pub const DELETE: char = '\u{e872}';
    pub const OPEN_IN_NEW: char = '\u{e89e}';
    pub const PLAYLIST_ADD: char = '\u{e03b}';
    pub const QUEUE_MUSIC: char = '\u{e03d}';
    pub const UPLOAD_FILE: char = '\u{e9fc}';
    pub const FOLDER_OPEN: char = '\u{e2c8}';
    pub const ARROW_BACK: char = '\u{e5c4}';
    pub const ARROW_UP: char = '\u{e316}';
    pub const ARROW_DOWN: char = '\u{e313}';
    pub const MUSIC_NOTE: char = '\u{e405}';
    pub const GRAPHIC_EQ: char = '\u{e1b8}';
    pub const SAVE: char = '\u{e161}';
    pub const HOURGLASS: char = '\u{e88b}';
    pub const AUTO_AWESOME: char = '\u{e65f}';
    pub const CHECK: char = '\u{e5ca}';
    pub const RADIO_ON: char = '\u{e837}';
    pub const RADIO_OFF: char = '\u{e836}';
    pub const TUNE: char = '\u{e429}';
    pub const SWAP_VERT: char = '\u{e8d5}';
    pub const RESTART: char = '\u{f053}';
    pub const ERROR_OUTLINE: char = '\u{e001}';
    pub const BADGE: char = '\u{ea67}';
}

/// Глиф Material Icons нужного размера.
pub fn icon<'a>(glyph: char, size: f32) -> text::Text<'a> {
    text(glyph.to_string())
        .font(ICON_FONT)
        .size(size)
        .line_height(1.0)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
}

// ---------------------------------------------------------------- утилиты

fn mix(base: Color, over: Color, amount: f32) -> Color {
    Color {
        r: base.r + (over.r - base.r) * amount,
        g: base.g + (over.g - base.g) * amount,
        b: base.b + (over.b - base.b) * amount,
        a: base.a + (over.a - base.a) * amount,
    }
}

/// M3 state layer: hover = 8%, pressed = 12% цвета контента поверх фона.
fn state_layer(bg: Color, content: Color, status: button::Status) -> Color {
    match status {
        button::Status::Hovered => mix(bg, Color { a: 1.0, ..content }, 0.08),
        button::Status::Pressed => mix(bg, Color { a: 1.0, ..content }, 0.12),
        _ => bg,
    }
}

/// Прозрачный фон + state layer (для text/icon/nav кнопок).
fn transparent_layer(content: Color, status: button::Status) -> Option<Background> {
    let a = match status {
        button::Status::Hovered => 0.08,
        button::Status::Pressed => 0.12,
        _ => return None,
    };
    Some(Background::Color(Color { a, ..content }))
}

const PILL: f32 = 999.0;

fn btn(bg: Option<Background>, fg: Color, radius: impl Into<Radius>) -> button::Style {
    button::Style {
        background: bg,
        text_color: fg,
        border: border::rounded(radius),
        shadow: Shadow::default(),
        snap: true,
    }
}

fn disabled(mut s: button::Style) -> button::Style {
    s.text_color = Color { a: 0.38, ..ON_SURFACE };
    if s.background.is_some() {
        s.background = Some(Background::Color(Color { a: 0.12, ..ON_SURFACE }));
    }
    s.border.color = Color { a: 0.12, ..ON_SURFACE };
    s
}

fn finish(s: button::Style, status: button::Status) -> button::Style {
    if status == button::Status::Disabled { disabled(s) } else { s }
}

// ---------------------------------------------------------------- кнопки

/// Filled button — главное действие (жёлтая таблетка).
pub fn filled(_: &Theme, status: button::Status) -> button::Style {
    let mut s = btn(Some(state_layer(PRIMARY, ON_PRIMARY, status).into()), ON_PRIMARY, PILL);
    if status == button::Status::Hovered {
        s.shadow = Shadow { color: Color::BLACK.scale_alpha(0.3), offset: Vector::new(0.0, 1.0), blur_radius: 3.0 };
    }
    finish(s, status)
}

/// Filled tonal button — второстепенное действие.
pub fn tonal(_: &Theme, status: button::Status) -> button::Style {
    let s = btn(
        Some(state_layer(PRIMARY_CONTAINER, ON_PRIMARY_CONTAINER, status).into()),
        ON_PRIMARY_CONTAINER,
        PILL,
    );
    finish(s, status)
}

/// Outlined button.
pub fn outlined(_: &Theme, status: button::Status) -> button::Style {
    let mut s = btn(transparent_layer(PRIMARY, status), PRIMARY, PILL);
    s.border = s.border.width(1).color(OUTLINE);
    finish(s, status)
}

/// Стандартная круглая icon button.
pub fn icon_button(_: &Theme, status: button::Status) -> button::Style {
    finish(btn(transparent_layer(ON_SURFACE_VARIANT, status), ON_SURFACE_VARIANT, PILL), status)
}

/// Icon button-переключатель (shuffle, repeat, lyrics…): выбранная — tonal-подложка.
pub fn icon_toggle(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let s = if selected {
            btn(
                Some(state_layer(PRIMARY_CONTAINER, PRIMARY, status).into()),
                PRIMARY,
                PILL,
            )
        } else {
            btn(transparent_layer(ON_SURFACE_VARIANT, status), ON_SURFACE_VARIANT, PILL)
        };
        finish(s, status)
    }
}

/// Сердечко: лайкнутое — оранжевое, как на мобилке.
pub fn like_button(liked: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let fg = if liked { SECONDARY } else { ON_SURFACE_VARIANT };
        finish(btn(transparent_layer(fg, status), fg, PILL), status)
    }
}

/// Большая круглая кнопка Play (FilledIconButton).
pub fn play_fab(_: &Theme, status: button::Status) -> button::Style {
    let mut s = btn(Some(state_layer(PRIMARY, ON_PRIMARY, status).into()), ON_PRIMARY, PILL);
    s.shadow = Shadow {
        color: Color::BLACK.scale_alpha(0.35),
        offset: Vector::new(0.0, 2.0),
        blur_radius: if status == button::Status::Hovered { 8.0 } else { 4.0 },
    };
    finish(s, status)
}

/// Пункт navigation rail / drawer: активный — таблетка secondaryContainer.
pub fn nav_item(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        if active {
            btn(
                Some(state_layer(PRIMARY_CONTAINER, ON_PRIMARY_CONTAINER, status).into()),
                ON_PRIMARY_CONTAINER,
                PILL,
            )
        } else {
            btn(transparent_layer(ON_SURFACE, status), ON_SURFACE_VARIANT, PILL)
        }
    }
}

/// Строка списка (трек, вариант текста). Текущая — с жёлтым оттенком.
pub fn list_item(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let base = if selected { mix(BACKGROUND, PRIMARY, 0.10) } else { Color::TRANSPARENT };
        let bg = match status {
            button::Status::Hovered => mix(base, Color { a: 1.0, ..ON_SURFACE }, 0.06).with_min_alpha(0.06),
            button::Status::Pressed => mix(base, Color { a: 1.0, ..ON_SURFACE }, 0.10).with_min_alpha(0.10),
            _ => base,
        };
        btn(Some(bg.into()), ON_SURFACE, 12.0)
    }
}

/// Текст-ссылка (имя автора в плеере).
pub fn link(_: &Theme, status: button::Status) -> button::Style {
    let fg = match status {
        button::Status::Hovered | button::Status::Pressed => PRIMARY,
        _ => ON_SURFACE_VARIANT,
    };
    btn(None, fg, 0.0)
}

/// Пункт выпадающего меню.
pub fn menu_item(_: &Theme, status: button::Status) -> button::Style {
    finish(btn(transparent_layer(ON_SURFACE, status), ON_SURFACE, 8.0), status)
}

pub fn menu_item_danger(_: &Theme, status: button::Status) -> button::Style {
    finish(btn(transparent_layer(ERROR, status), ERROR, 8.0), status)
}

trait MinAlpha {
    fn with_min_alpha(self, a: f32) -> Self;
}
impl MinAlpha for Color {
    fn with_min_alpha(self, a: f32) -> Self {
        Color { a: self.a.max(a), ..self }
    }
}

// ---------------------------------------------------------------- контейнеры

fn surface(bg: Color, radius: f32) -> container::Style {
    container::Style {
        text_color: Some(ON_SURFACE),
        background: Some(bg.into()),
        border: border::rounded(radius),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn app_background(_: &Theme) -> container::Style {
    surface(BACKGROUND, 0.0)
}

/// Navigation drawer / rail слева.
pub fn nav_rail(_: &Theme) -> container::Style {
    surface(SURFACE_CONTAINER_LOW, 0.0)
}

/// Карточка (filled card).
pub fn card(_: &Theme) -> container::Style {
    surface(SURFACE_CONTAINER, 16.0)
}

/// Плейсхолдер обложки.
pub fn artwork(_: &Theme) -> container::Style {
    let mut s = surface(SURFACE_CONTAINER_HIGHEST, 8.0);
    s.text_color = Some(ON_SURFACE_VARIANT);
    s
}

/// Плеер внизу — как мини-плеер на мобилке.
pub fn player_bar(_: &Theme) -> container::Style {
    let mut s = surface(SURFACE_CONTAINER_HIGH, 24.0);
    s.shadow = Shadow { color: Color::BLACK.scale_alpha(0.4), offset: Vector::new(0.0, 2.0), blur_radius: 12.0 };
    s
}

/// Контекстное меню.
pub fn menu_surface(_: &Theme) -> container::Style {
    let mut s = surface(SURFACE_CONTAINER_HIGH, 16.0);
    s.shadow = Shadow { color: Color::BLACK.scale_alpha(0.5), offset: Vector::new(0.0, 4.0), blur_radius: 16.0 };
    s
}

/// Диалог (radius 28 по M3).
pub fn dialog(_: &Theme) -> container::Style {
    let mut s = surface(SURFACE_CONTAINER_HIGH, 28.0);
    s.shadow = Shadow { color: Color::BLACK.scale_alpha(0.5), offset: Vector::new(0.0, 8.0), blur_radius: 24.0 };
    s
}

/// Затемнение поверх обложки текущего трека.
pub fn cover_scrim(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::BLACK.scale_alpha(0.55).into()),
        border: border::rounded(8),
        ..container::Style::default()
    }
}

pub fn scrim(_: &Theme) -> container::Style {
    container::Style { background: Some(Color::BLACK.scale_alpha(0.6).into()), ..container::Style::default() }
}

/// Подсвеченная активная строка текста песни.
pub fn lyric_active(_: &Theme) -> container::Style {
    let mut s = surface(PRIMARY_CONTAINER, 12.0);
    s.text_color = Some(ON_PRIMARY_CONTAINER);
    s
}

/// Маленький бейдж (LRC / TXT / Preview).
pub fn badge(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(color),
        background: Some(Color { a: 0.14, ..color }.into()),
        border: border::rounded(6),
        ..container::Style::default()
    }
}

pub fn divider(_: &Theme) -> container::Style {
    surface(OUTLINE_VARIANT, 0.0)
}

// ---------------------------------------------------------------- поля ввода и прочее

/// Filled text field в стиле M3 search bar (таблетка).
pub fn search_field(_: &Theme, status: text_input::Status) -> text_input::Style {
    let mut s = field_base(SURFACE_CONTAINER_HIGH, PILL);
    match status {
        text_input::Status::Hovered => s.background = mix(SURFACE_CONTAINER_HIGH, ON_SURFACE, 0.06).into(),
        text_input::Status::Focused { .. } => s.border = s.border.width(2).color(PRIMARY),
        _ => {}
    }
    s
}

/// Outlined text field.
pub fn field(_: &Theme, status: text_input::Status) -> text_input::Style {
    let mut s = field_base(SURFACE_CONTAINER, 12.0);
    s.border = s.border.width(1).color(OUTLINE);
    match status {
        text_input::Status::Hovered => s.border.color = ON_SURFACE_VARIANT,
        text_input::Status::Focused { .. } => s.border = s.border.width(2).color(PRIMARY),
        text_input::Status::Disabled => s.value = Color { a: 0.38, ..ON_SURFACE },
        _ => {}
    }
    s
}

fn field_base(bg: Color, radius: f32) -> text_input::Style {
    text_input::Style {
        background: bg.into(),
        border: border::rounded(radius),
        icon: ON_SURFACE_VARIANT,
        placeholder: ON_SURFACE_VARIANT.scale_alpha(0.8),
        value: ON_SURFACE,
        selection: PRIMARY.scale_alpha(0.35),
    }
}

/// M3 slider: толстая активная дорожка + круглая ручка.
pub fn m3_slider(_: &Theme, status: slider::Status) -> slider::Style {
    let handle_r = match status {
        slider::Status::Active => 7.0,
        _ => 9.0,
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (PRIMARY.into(), SURFACE_CONTAINER_HIGHEST.into()),
            width: 4.0,
            border: border::rounded(2),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: handle_r },
            background: PRIMARY.into(),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}

/// Тонкий скроллбар, проявляющийся при наведении.
pub fn m3_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut s = scrollable::default(theme, status);
    let (v_hover, h_hover) = match status {
        scrollable::Status::Hovered { is_vertical_scrollbar_hovered, is_horizontal_scrollbar_hovered, .. } => {
            (is_vertical_scrollbar_hovered, is_horizontal_scrollbar_hovered)
        }
        scrollable::Status::Dragged { is_vertical_scrollbar_dragged, is_horizontal_scrollbar_dragged, .. } => {
            (is_vertical_scrollbar_dragged, is_horizontal_scrollbar_dragged)
        }
        _ => (false, false),
    };
    let rail = |hot: bool| scrollable::Rail {
        background: None,
        border: border::rounded(PILL),
        scroller: scrollable::Scroller {
            background: (if hot { ON_SURFACE_VARIANT } else { OUTLINE }).into(),
            border: border::rounded(PILL),
        },
    };
    s.vertical_rail = rail(v_hover);
    s.horizontal_rail = rail(h_hover);
    s
}

pub fn m3_pick_list(_: &Theme, status: pick_list::Status) -> pick_list::Style {
    let mut border = border::rounded(12).width(1).color(OUTLINE);
    if matches!(status, pick_list::Status::Hovered) {
        border.color = ON_SURFACE_VARIANT;
    }
    if matches!(status, pick_list::Status::Opened { .. }) {
        border = border.width(2).color(PRIMARY);
    }
    pick_list::Style {
        text_color: ON_SURFACE,
        placeholder_color: ON_SURFACE_VARIANT,
        handle_color: ON_SURFACE_VARIANT,
        background: SURFACE_CONTAINER.into(),
        border,
    }
}

pub fn m3_menu(_: &Theme) -> menu::Style {
    menu::Style {
        background: SURFACE_CONTAINER_HIGH.into(),
        border: border::rounded(12),
        text_color: ON_SURFACE,
        selected_text_color: ON_PRIMARY_CONTAINER,
        selected_background: PRIMARY_CONTAINER.into(),
        shadow: Shadow { color: Color::BLACK.scale_alpha(0.5), offset: Vector::new(0.0, 4.0), blur_radius: 12.0 },
    }
}

/// M3 switch-подобный чекбокс (квадрат со скруглением, жёлтый когда включён).
pub fn m3_checkbox(_: &Theme, status: checkbox::Status) -> checkbox::Style {
    let (checked, hovered, is_disabled) = match status {
        checkbox::Status::Active { is_checked } => (is_checked, false, false),
        checkbox::Status::Hovered { is_checked } => (is_checked, true, false),
        checkbox::Status::Disabled { is_checked } => (is_checked, false, true),
    };
    let mut bg = if checked { PRIMARY } else { Color::TRANSPARENT };
    if hovered {
        bg = if checked { mix(PRIMARY, ON_PRIMARY, 0.08) } else { ON_SURFACE.scale_alpha(0.08) };
    }
    let mut style = checkbox::Style {
        background: bg.into(),
        icon_color: ON_PRIMARY,
        border: border::rounded(4).width(2).color(if checked { PRIMARY } else { ON_SURFACE_VARIANT }),
        text_color: Some(ON_SURFACE),
    };
    if is_disabled {
        style.border.color = ON_SURFACE.scale_alpha(0.38);
    }
    style
}

// ---------------------------------------------------------------- текст
