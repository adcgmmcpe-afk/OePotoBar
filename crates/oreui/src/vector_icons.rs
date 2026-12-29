//! Smooth icons drawn as cached antialiased geometry, so they stay sharp at every size.

use std::{f32::consts::TAU, sync::Arc, sync::OnceLock};

use super::{images, plate, theme::Rgba};
use ui_engine::engine::{VectorShape, vector_mesh};

type Points = Vec<[f32; 2]>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Symbol {
    Player,
    Players,
    Globe,
    Shirt,
    Mail,
    Gear,
    Grid,
    Play,
    Cross,
    Down,
    Record,
    Back,
    Search,
    Pencil,
    Check,
    Filter,
    Lock,
    Trash,
    Sun,
    Off,
    Reload,
    Info,
    Pin,
    PinLine,
    Star,
    StarLine,
    Pause,
    SkipBack,
    SkipForward,
    Left,
    Right,
    Up,
    Plus,
    Link,
    Keyboard,
    Gamepad,
    Phone,
    Screen,
    Sound,
    Storage,
    Code,
    Image,
    Access,
    Flask,
    Layers,
    Heart,
    Clock,
    Trophy,
    Bars,
    Server,
    News,
    Bubble,
    Cube,
    Sword,
}

impl Symbol {
    #[cfg(test)]
    const ALL: [Self; COUNT] = [
        Self::Player,
        Self::Players,
        Self::Globe,
        Self::Shirt,
        Self::Mail,
        Self::Gear,
        Self::Grid,
        Self::Play,
        Self::Cross,
        Self::Down,
        Self::Record,
        Self::Back,
        Self::Search,
        Self::Pencil,
        Self::Check,
        Self::Filter,
        Self::Lock,
        Self::Trash,
        Self::Sun,
        Self::Off,
        Self::Reload,
        Self::Info,
        Self::Pin,
        Self::PinLine,
        Self::Star,
        Self::StarLine,
        Self::Pause,
        Self::SkipBack,
        Self::SkipForward,
        Self::Left,
        Self::Right,
        Self::Up,
        Self::Plus,
        Self::Link,
        Self::Keyboard,
        Self::Gamepad,
        Self::Phone,
        Self::Screen,
        Self::Sound,
        Self::Storage,
        Self::Code,
        Self::Image,
        Self::Access,
        Self::Flask,
        Self::Layers,
        Self::Heart,
        Self::Clock,
        Self::Trophy,
        Self::Bars,
        Self::Server,
        Self::News,
        Self::Bubble,
        Self::Cube,
        Self::Sword,
    ];

    /// A chevron after turning clockwise to the nearest quarter; other symbols stay upright.
    pub(super) fn turned(self, radians: f32) -> Self {
        const TURN: [Symbol; 4] = [Symbol::Down, Symbol::Left, Symbol::Up, Symbol::Right];
        match TURN.iter().position(|symbol| *symbol == self) {
            Some(start) => {
                let quarters = (radians * 4.0 / TAU).round() as i32;
                TURN[(start as i32 + quarters).rem_euclid(4) as usize]
            }
            None => self,
        }
    }

    /// The side it fills in a sprite's bounds; flat chevron art still gets a square.
    pub(super) fn side(self, b: [f32; 4]) -> f32 {
        let [width, height] = [b[2] - b[0], b[3] - b[1]];
        match self {
            Self::Left | Self::Right | Self::Up | Self::Down => width.max(height) * 1.2,
            _ => width.min(height),
        }
    }

    /// The smooth icon standing in for a shipped pixel sprite, with its own colour if it has one.
    pub(super) fn of_image(key: &str) -> Option<(Self, Option<Rgba>)> {
        let key = key.strip_prefix("@mask/").unwrap_or(key);
        let plain = |keys: &[&str], symbols: &[Self]| {
            let index = keys.iter().position(|name| *name == key)?;
            symbols.get(index).copied()
        };
        const GREEN: Rgba = [96, 211, 142, 255];
        const YELLOW: Rgba = [246, 200, 92, 255];
        if let Some(index) = images::SERVER_PING_IMAGES
            .iter()
            .position(|name| *name == key)
        {
            let color = [GREEN, YELLOW, plate::RED, plate::DIM][index];
            return Some((Self::Bars, Some(color)));
        }
        let symbol = plain(
            &images::ACTION_ICONS,
            &[
                Self::Back,
                Self::Cross,
                Self::Search,
                Self::Player,
                Self::Pencil,
                Self::Check,
                Self::Filter,
            ],
        )
        .or_else(|| {
            plain(
                &images::SETTINGS_ICONS,
                &[
                    Self::Access,
                    Self::Keyboard,
                    Self::Gamepad,
                    Self::Phone,
                    Self::Gear,
                    Self::Screen,
                    Self::Sound,
                    Self::Player,
                    Self::Layers,
                    Self::Storage,
                    Self::Globe,
                    Self::Code,
                ],
            )
        })
        .or_else(|| {
            plain(
                &images::WORLD_CATEGORY_ICONS,
                &[
                    Self::Gear,
                    Self::Filter,
                    Self::Players,
                    Self::Code,
                    Self::Image,
                    Self::Layers,
                    Self::Flask,
                ],
            )
        })
        .or_else(|| {
            plain(
                &images::PLAY_TAB_ICONS,
                &[Self::Globe, Self::Players, Self::Server],
            )
        })
        .or_else(|| plain(&images::INBOX_ICONS, INBOX))
        .or_else(|| plain(&images::INBOX_EMPTY_IMAGES, INBOX))
        .or_else(|| {
            plain(
                &images::PROFILE_STAT_ICONS,
                &[Self::Clock, Self::Cube, Self::Sword, Self::Globe],
            )
        })
        .or_else(|| {
            plain(
                &images::PROFILE_SUMMARY_ICONS,
                &[Self::Players, Self::Player, Self::Image, Self::Trophy],
            )
        })
        .or_else(|| {
            plain(
                &images::PROFILE_ERRORS,
                &[Self::Search, Self::Info, Self::Off],
            )
        })
        .or_else(|| {
            plain(
                &[
                    images::CHEVRON_LEFT_IMAGE,
                    images::CHEVRON_UP_IMAGE,
                    images::CHEVRON_DOWN_IMAGE,
                    images::HARDCORE_ICON,
                    images::SERVER_PLAYERS_IMAGE,
                    images::SERVER_ADD_IMAGE,
                    images::PROFILE_GAMERSCORE,
                    images::EXTERNAL_LINK_ICON,
                    images::RESET_ICON,
                ],
                &[
                    Self::Left,
                    Self::Up,
                    Self::Down,
                    Self::Heart,
                    Self::Player,
                    Self::Plus,
                    Self::Trophy,
                    Self::Link,
                    Self::Reload,
                ],
            )
        })?;
        Some((symbol, None))
    }
}

/// The inbox categories, in sidebar order.
const INBOX: &[Symbol] = &[Symbol::News, Symbol::Server, Symbol::Mail, Symbol::Bubble];
const COUNT: usize = Symbol::Sword as usize + 1;

/// `symbol` filling a square of `side` logical pixels.
pub(super) fn mesh(
    symbol: Symbol,
    side: f32,
    dpi: f32,
    page: u16,
    color: Rgba,
) -> Option<Arc<ui::UiMesh>> {
    static SHAPES: [OnceLock<Option<VectorShape>>; COUNT] = [const { OnceLock::new() }; COUNT];
    let shape = SHAPES[symbol as usize]
        .get_or_init(|| shape(symbol))
        .as_ref()?;
    vector_mesh(shape, [side; 2], dpi, page, color)
}

/// An ellipse around `middle`.
fn ellipse(middle: [f32; 2], radius: [f32; 2]) -> Points {
    (0..32)
        .map(|step| step as f32 / 32.0 * TAU)
        .map(|angle| {
            [
                middle[0] + angle.cos() * radius[0],
                middle[1] + angle.sin() * radius[1],
            ]
        })
        .collect()
}

fn circle(middle: [f32; 2], radius: f32) -> Points {
    ellipse(middle, [radius; 2])
}

/// A box with round corners.
fn boxed([left, top, right, bottom]: [f32; 4], radius: f32) -> Points {
    [
        [right - radius, bottom - radius],
        [left + radius, bottom - radius],
        [left + radius, top + radius],
        [right - radius, top + radius],
    ]
    .into_iter()
    .enumerate()
    .flat_map(|(corner, [x, y])| {
        (0..=5).map(move |step| {
            let angle = (corner as f32 + step as f32 / 5.0) * TAU / 4.0;
            [x + angle.cos() * radius, y + angle.sin() * radius]
        })
    })
    .collect()
}

/// `points` as an outline a stroke closes.
fn closed(mut points: Points) -> Points {
    points.extend_from_within(..1);
    points
}

/// Part of a circle between two angles in turns.
fn arc(middle: [f32; 2], radius: f32, from: f32, to: f32) -> Points {
    (0..=24)
        .map(|step| (from + (to - from) * step as f32 / 24.0) * TAU)
        .map(|angle| {
            [
                middle[0] + angle.cos() * radius,
                middle[1] + angle.sin() * radius,
            ]
        })
        .collect()
}

fn star() -> Points {
    (0..10)
        .map(|point| {
            let radius = if point % 2 == 0 { 0.46 } else { 0.2 };
            let angle = (point as f32 / 10.0 - 0.25) * TAU;
            [angle.cos() * radius, angle.sin() * radius + 0.03]
        })
        .collect()
}

fn pin() -> Points {
    vec![
        [-0.22, -0.42],
        [0.22, -0.42],
        [0.15, -0.32],
        [0.15, -0.06],
        [0.3, 0.08],
        [0.3, 0.15],
        [0.04, 0.15],
        [0.0, 0.46],
        [-0.04, 0.15],
        [-0.3, 0.15],
        [-0.3, 0.08],
        [-0.15, -0.06],
        [-0.15, -0.32],
    ]
}

fn heart() -> Points {
    (0..40)
        .map(|step| step as f32 / 40.0 * TAU)
        .map(|t| {
            let y =
                13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            [t.sin().powi(3) * 0.43, -(y + 2.5) * 0.027]
        })
        .collect()
}

/// Eight teeth around a wheel, as one outline.
fn wheel() -> Points {
    (0..8)
        .flat_map(|tooth| {
            let middle = tooth as f32 * TAU / 8.0;
            [(-0.27, 0.33), (-0.18, 0.46), (0.18, 0.46), (0.27, 0.33)].map(
                |(turn, radius): (f32, f32)| {
                    let angle = middle + turn;
                    [angle.cos() * radius, angle.sin() * radius]
                },
            )
        })
        .collect()
}

/// The even-odd outlines or the strokes of `symbol`, in a unit square around the origin.
fn shape(symbol: Symbol) -> Option<VectorShape> {
    let fill = |paths: Vec<Points>| VectorShape::new(&paths, None);
    let line = |width: f32, paths: Vec<Points>| VectorShape::new(&paths, Some(width));
    match symbol {
        Symbol::Back => line(
            0.1,
            vec![
                vec![[0.36, 0.0], [-0.34, 0.0]],
                vec![[-0.06, -0.3], [-0.36, 0.0], [-0.06, 0.3]],
            ],
        ),
        Symbol::Search => line(
            0.1,
            vec![
                closed(circle([-0.08, -0.08], 0.28)),
                vec![[0.13, 0.13], [0.4, 0.4]],
            ],
        ),
        Symbol::Pencil => line(
            0.08,
            vec![closed(vec![
                [-0.38, 0.38],
                [-0.31, 0.12],
                [0.18, -0.37],
                [0.37, -0.18],
                [-0.12, 0.31],
            ])],
        ),
        Symbol::Check => line(0.12, vec![vec![[-0.34, 0.02], [-0.1, 0.26], [0.36, -0.25]]]),
        Symbol::Filter => line(
            0.1,
            vec![
                vec![[-0.4, -0.26], [0.4, -0.26]],
                vec![[-0.25, 0.0], [0.25, 0.0]],
                vec![[-0.1, 0.26], [0.1, 0.26]],
            ],
        ),
        Symbol::Lock => line(
            0.09,
            vec![
                closed(boxed([-0.33, -0.04, 0.33, 0.4], 0.08)),
                vec![
                    [-0.2, -0.04],
                    [-0.2, -0.2],
                    [-0.12, -0.36],
                    [0.0, -0.4],
                    [0.12, -0.36],
                    [0.2, -0.2],
                    [0.2, -0.04],
                ],
            ],
        ),
        Symbol::Trash => line(
            0.08,
            vec![
                vec![[-0.38, -0.26], [0.38, -0.26]],
                vec![[-0.14, -0.26], [-0.14, -0.4], [0.14, -0.4], [0.14, -0.26]],
                vec![[-0.28, -0.26], [-0.23, 0.41], [0.23, 0.41], [0.28, -0.26]],
            ],
        ),
        Symbol::Sun => line(0.08, {
            let mut paths = vec![closed(circle([0.0; 2], 0.17))];
            paths.extend((0..8).map(|ray| {
                let (sin, cos) = (ray as f32 / 8.0 * TAU).sin_cos();
                vec![[cos * 0.31, sin * 0.31], [cos * 0.42, sin * 0.42]]
            }));
            paths
        }),
        Symbol::Off => line(
            0.09,
            vec![
                closed(circle([0.0; 2], 0.38)),
                vec![[-0.25, -0.25], [0.25, 0.25]],
            ],
        ),
        Symbol::Reload => line(
            0.09,
            vec![
                arc([0.0; 2], 0.34, 0.0, 0.85),
                vec![[0.03, -0.29], [0.24, -0.27], [0.27, -0.47]],
            ],
        ),
        Symbol::Info => line(
            0.09,
            vec![
                closed(circle([0.0; 2], 0.4)),
                vec![[0.0, -0.02], [0.0, 0.2]],
                vec![[0.0, -0.2], [0.0, -0.17]],
            ],
        ),
        Symbol::Pin => fill(vec![pin()]),
        Symbol::PinLine => line(0.07, vec![closed(pin())]),
        Symbol::Star => fill(vec![star()]),
        Symbol::StarLine => line(0.07, vec![closed(star())]),
        Symbol::Pause => fill(vec![
            boxed([-0.3, -0.36, -0.08, 0.36], 0.04),
            boxed([0.08, -0.36, 0.3, 0.36], 0.04),
        ]),
        Symbol::SkipBack => fill(vec![
            boxed([-0.4, -0.34, -0.28, 0.34], 0.03),
            vec![[0.4, -0.34], [0.4, 0.34], [-0.22, 0.0]],
        ]),
        Symbol::SkipForward => fill(vec![
            boxed([0.28, -0.34, 0.4, 0.34], 0.03),
            vec![[-0.4, -0.34], [-0.4, 0.34], [0.22, 0.0]],
        ]),
        Symbol::Left => line(0.12, vec![vec![[0.12, -0.27], [-0.14, 0.0], [0.12, 0.27]]]),
        Symbol::Right => line(0.12, vec![vec![[-0.12, -0.27], [0.14, 0.0], [-0.12, 0.27]]]),
        Symbol::Up => line(0.12, vec![vec![[-0.25, 0.12], [0.0, -0.13], [0.25, 0.12]]]),
        Symbol::Plus => line(
            0.11,
            vec![
                vec![[-0.32, 0.0], [0.32, 0.0]],
                vec![[0.0, -0.32], [0.0, 0.32]],
            ],
        ),
        Symbol::Link => line(
            0.09,
            vec![
                vec![
                    [-0.02, -0.3],
                    [-0.36, -0.3],
                    [-0.36, 0.36],
                    [0.3, 0.36],
                    [0.3, 0.04],
                ],
                vec![[-0.04, 0.04], [0.38, -0.38]],
                vec![[0.14, -0.38], [0.38, -0.38], [0.38, -0.14]],
            ],
        ),
        Symbol::Keyboard => line(
            0.07,
            vec![
                closed(boxed([-0.45, -0.28, 0.45, 0.28], 0.08)),
                vec![[-0.28, -0.1], [-0.22, -0.1]],
                vec![[-0.03, -0.1], [0.03, -0.1]],
                vec![[0.22, -0.1], [0.28, -0.1]],
                vec![[-0.2, 0.11], [0.2, 0.11]],
            ],
        ),
        Symbol::Gamepad => fill(vec![
            boxed([-0.47, -0.27, 0.47, 0.29], 0.25),
            boxed([-0.33, -0.04, -0.09, 0.04], 0.02),
            boxed([-0.25, -0.12, -0.17, -0.04], 0.02),
            boxed([-0.25, 0.04, -0.17, 0.12], 0.02),
            circle([0.14, 0.06], 0.055),
            circle([0.28, -0.06], 0.055),
        ]),
        Symbol::Phone => line(
            0.08,
            vec![
                closed(boxed([-0.24, -0.43, 0.24, 0.43], 0.08)),
                vec![[-0.06, 0.29], [0.06, 0.29]],
            ],
        ),
        Symbol::Screen => line(
            0.08,
            vec![
                closed(boxed([-0.43, -0.36, 0.43, 0.2], 0.07)),
                vec![[0.0, 0.2], [0.0, 0.38]],
                vec![[-0.2, 0.38], [0.2, 0.38]],
            ],
        ),
        Symbol::Sound => line(
            0.08,
            vec![
                closed(vec![
                    [-0.42, -0.13],
                    [-0.24, -0.13],
                    [-0.02, -0.33],
                    [-0.02, 0.33],
                    [-0.24, 0.13],
                    [-0.42, 0.13],
                ]),
                arc([0.0; 2], 0.2, -0.12, 0.12),
                arc([0.0; 2], 0.38, -0.12, 0.12),
            ],
        ),
        Symbol::Storage => line(
            0.08,
            vec![
                closed(boxed([-0.42, -0.36, 0.42, -0.12], 0.05)),
                vec![[-0.35, -0.12], [-0.35, 0.36], [0.35, 0.36], [0.35, -0.12]],
                vec![[-0.1, 0.07], [0.1, 0.07]],
            ],
        ),
        Symbol::Code => line(
            0.08,
            vec![
                closed(boxed([-0.44, -0.36, 0.44, 0.36], 0.08)),
                vec![[-0.24, -0.13], [-0.09, 0.01], [-0.24, 0.15]],
                vec![[0.02, 0.15], [0.22, 0.15]],
            ],
        ),
        Symbol::Image => line(
            0.08,
            vec![
                closed(boxed([-0.43, -0.36, 0.43, 0.36], 0.08)),
                closed(circle([-0.18, -0.12], 0.07)),
                vec![
                    [-0.4, 0.26],
                    [-0.12, 0.04],
                    [0.04, 0.17],
                    [0.2, -0.02],
                    [0.41, 0.2],
                ],
            ],
        ),
        Symbol::Access => line(
            0.09,
            vec![
                closed(circle([0.0, -0.34], 0.07)),
                vec![[-0.36, -0.14], [0.0, -0.08], [0.36, -0.14]],
                vec![[0.0, -0.08], [0.0, 0.1]],
                vec![[-0.2, 0.43], [0.0, 0.1], [0.2, 0.43]],
            ],
        ),
        Symbol::Flask => line(
            0.08,
            vec![
                vec![[-0.17, -0.41], [0.17, -0.41]],
                closed(vec![
                    [-0.1, -0.41],
                    [0.1, -0.41],
                    [0.1, -0.12],
                    [0.36, 0.33],
                    [0.29, 0.41],
                    [-0.29, 0.41],
                    [-0.36, 0.33],
                    [-0.1, -0.12],
                ]),
                vec![[-0.22, 0.14], [0.22, 0.14]],
            ],
        ),
        Symbol::Layers => line(
            0.08,
            vec![
                closed(vec![
                    [0.0, -0.4],
                    [0.42, -0.17],
                    [0.0, 0.06],
                    [-0.42, -0.17],
                ]),
                vec![[-0.42, 0.02], [0.0, 0.25], [0.42, 0.02]],
                vec![[-0.42, 0.2], [0.0, 0.43], [0.42, 0.2]],
            ],
        ),
        Symbol::Heart => fill(vec![heart()]),
        Symbol::Clock => line(
            0.08,
            vec![
                closed(circle([0.0; 2], 0.4)),
                vec![[0.0, -0.22], [0.0, 0.02], [0.16, 0.12]],
            ],
        ),
        Symbol::Trophy => line(
            0.08,
            vec![
                closed(vec![
                    [-0.24, -0.4],
                    [0.24, -0.4],
                    [0.22, -0.08],
                    [0.1, 0.1],
                    [-0.1, 0.1],
                    [-0.22, -0.08],
                ]),
                vec![[-0.24, -0.3], [-0.42, -0.3], [-0.38, -0.08], [-0.2, -0.04]],
                vec![[0.24, -0.3], [0.42, -0.3], [0.38, -0.08], [0.2, -0.04]],
                vec![[0.0, 0.1], [0.0, 0.38]],
                vec![[-0.2, 0.4], [0.2, 0.4]],
            ],
        ),
        Symbol::Bars => fill(vec![
            boxed([-0.4, 0.1, -0.2, 0.38], 0.04),
            boxed([-0.1, -0.12, 0.1, 0.38], 0.04),
            boxed([0.2, -0.36, 0.4, 0.38], 0.04),
        ]),
        Symbol::Server => line(
            0.08,
            vec![
                closed(boxed([-0.41, -0.38, 0.41, -0.04], 0.07)),
                closed(boxed([-0.41, 0.04, 0.41, 0.38], 0.07)),
                vec![[-0.23, -0.21], [-0.19, -0.21]],
                vec![[-0.23, 0.21], [-0.19, 0.21]],
            ],
        ),
        Symbol::News => line(
            0.08,
            vec![
                closed(boxed([-0.38, -0.42, 0.38, 0.42], 0.08)),
                vec![[-0.18, -0.19], [0.18, -0.19]],
                vec![[-0.18, 0.01], [0.18, 0.01]],
                vec![[-0.18, 0.2], [0.04, 0.2]],
            ],
        ),
        Symbol::Bubble => line(
            0.08,
            vec![closed(vec![
                [-0.42, -0.36],
                [0.42, -0.36],
                [0.42, 0.19],
                [0.0, 0.19],
                [-0.2, 0.41],
                [-0.2, 0.19],
                [-0.42, 0.19],
            ])],
        ),
        Symbol::Cube => line(
            0.08,
            vec![
                closed(vec![
                    [0.0, -0.44],
                    [0.38, -0.22],
                    [0.38, 0.22],
                    [0.0, 0.44],
                    [-0.38, 0.22],
                    [-0.38, -0.22],
                ]),
                vec![[-0.38, -0.22], [0.0, 0.0], [0.38, -0.22]],
                vec![[0.0, 0.0], [0.0, 0.44]],
            ],
        ),
        Symbol::Sword => line(
            0.09,
            vec![
                vec![[-0.2, 0.2], [0.4, -0.4]],
                vec![[-0.32, 0.04], [-0.04, 0.32]],
                vec![[-0.2, 0.2], [-0.4, 0.4]],
            ],
        ),
        Symbol::Player => fill(vec![
            circle([0.0, -0.22], 0.21),
            boxed([-0.36, 0.08, 0.36, 0.44], 0.17),
        ]),
        Symbol::Players => fill(vec![
            circle([-0.36, -0.2], 0.13),
            circle([0.36, -0.2], 0.13),
            boxed([-0.5, -0.02, -0.31, 0.36], 0.08),
            boxed([0.31, -0.02, 0.5, 0.36], 0.08),
            circle([0.0, -0.14], 0.18),
            boxed([-0.26, 0.12, 0.26, 0.44], 0.15),
        ]),
        Symbol::Globe => fill(vec![circle([0.0; 2], 0.44), ellipse([0.0; 2], [0.2, 0.43])]),
        Symbol::Shirt => fill(vec![vec![
            [-0.17, -0.38],
            [-0.48, -0.2],
            [-0.37, 0.06],
            [-0.25, 0.0],
            [-0.25, 0.4],
            [0.25, 0.4],
            [0.25, 0.0],
            [0.37, 0.06],
            [0.48, -0.2],
            [0.17, -0.38],
            [0.0, -0.24],
        ]]),
        Symbol::Mail => fill(vec![
            boxed([-0.44, -0.32, 0.44, 0.32], 0.08),
            vec![
                [-0.4, -0.27],
                [0.0, 0.05],
                [0.4, -0.27],
                [0.4, -0.16],
                [0.0, 0.16],
                [-0.4, -0.16],
            ],
        ]),
        Symbol::Gear => fill(vec![wheel(), circle([0.0; 2], 0.14)]),
        Symbol::Grid => fill(
            [-0.23, 0.23]
                .into_iter()
                .flat_map(|x| [-0.23, 0.23].map(|y| [x, y]))
                .map(|[x, y]| boxed([x - 0.18, y - 0.18, x + 0.18, y + 0.18], 0.05))
                .collect(),
        ),
        Symbol::Play => fill(vec![vec![[-0.25, -0.38], [0.4, 0.0], [-0.25, 0.38]]]),
        Symbol::Record => fill(vec![
            circle([0.0; 2], 0.44),
            circle([0.0; 2], 0.33),
            circle([0.0; 2], 0.2),
        ]),
        Symbol::Cross => VectorShape::new(
            &[
                vec![[-0.27, -0.27], [0.27, 0.27]],
                vec![[-0.27, 0.27], [0.27, -0.27]],
            ],
            Some(0.11),
        ),
        Symbol::Down => VectorShape::new(
            &[vec![[-0.25, -0.12], [0.0, 0.13], [0.25, -0.12]]],
            Some(0.12),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_symbol_draws_at_icon_sizes() {
        for symbol in Symbol::ALL {
            for side in [8.0, 19.0, 42.0, 80.0] {
                assert!(
                    mesh(symbol, side, 1.0, 0, [255; 4]).is_some(),
                    "{symbol:?} {side}"
                );
            }
        }
    }
}
