//! The modules, their options and their default places. The build script lays the menu out from
//! this list and the mod runs from it, so a new module or option is one entry here.

/// How the player edits one option.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Toggle(bool),
    Slider {
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        unit: &'static str,
    },
    /// An index into [`COLORS`]; a click takes the next one.
    Color(usize),
    /// The module's own key.
    Key(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Choice {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: Kind,
}

/// A module drawn on the HUD: its control in the HUD document.
#[derive(Clone, Copy, Debug)]
pub struct Hud {
    pub control: &'static str,
    /// The control's size until the mod measures what it shows.
    pub size: [f32; 2],
    /// Fractions of the free screen width and height.
    pub place: [f32; 2],
    /// For a line of text, its options for the plate behind it and its colour.
    pub tag: Option<[usize; 2]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Module {
    pub id: &'static str,
    pub name: &'static str,
    /// Whether a new player has it on.
    pub on: bool,
    /// The filters that list it, as indices into [`FILTERS`].
    pub filters: &'static [usize],
    pub summary: &'static str,
    pub help: &'static str,
    pub choices: &'static [Choice],
    pub hud: Option<Hud>,
}

pub const FPS: usize = 0;
pub const CPS: usize = 1;
pub const KEYSTROKES: usize = 2;
pub const PING: usize = 3;
pub const ARMOR: usize = 4;
pub const POTIONS: usize = 5;
pub const COMBO: usize = 6;
pub const REACH: usize = 7;
pub const SPRINT: usize = 8;
pub const ZOOM: usize = 9;
pub const FREELOOK: usize = 10;
pub const FULLBRIGHT: usize = 11;
pub const HITBOX: usize = 12;
pub const MINIMAP: usize = 13;
pub const COORDINATES: usize = 14;

/// The modules driven by a key of their own.
pub const KEYED: [usize; 2] = [FREELOOK, ZOOM];

/// The options FPS, CPS, Ping, Combo Counter and Coordinates share, then their own first one.
pub mod tag {
    pub const NAME: usize = 0;
    pub const PLATE: usize = 1;
    pub const COLOR: usize = 2;
    pub const OWN: usize = 3;
}
pub mod keystrokes {
    pub const CLICKS: usize = 0;
    pub const SPACE: usize = 1;
    pub const PLATE: usize = 2;
    pub const RAINBOW: usize = 3;
    pub const OPACITY: usize = 5;
    pub const INK: usize = 6;
    pub const FILL: usize = 7;
    pub const LIT: usize = 8;
}
pub mod armor {
    pub const HAND: usize = 0;
    pub const PERCENT: usize = 1;
    pub const PLATE: usize = 2;
}
pub mod potions {
    pub const PLATE: usize = 0;
    pub const HIDE: usize = 1;
    pub const COLOR: usize = 2;
}
pub mod sprint {
    pub const ALWAYS: usize = 0;
    pub const SNEAK: usize = 1;
}
pub mod zoom {
    pub const FACTOR: usize = 1;
    pub const SMOOTH: usize = 2;
    pub const WHEEL: usize = 3;
    pub const SLOW: usize = 4;
}
pub mod hitbox {
    pub const PLAYERS: usize = 0;
    pub const CREATURES: usize = 1;
    pub const COLOR: usize = 2;
    pub const WIDTH: usize = 3;
}
pub mod reach {
    pub const PRECISE: usize = 0;
    pub const UNIT: usize = 1;
    pub const PLATE: usize = 2;
    pub const COLOR: usize = 3;
    pub const SECONDS: usize = 4;
}
pub mod minimap {
    pub const ROUND: usize = 0;
    pub const TURN: usize = 1;
    pub const COORDINATES: usize = 2;
    pub const ZOOM: usize = 3;
}

/// Most options one module has.
pub const MAX_CHOICES: usize = 9;
/// The module page's filters: everything first, what is on last.
pub const FILTERS: [&str; 6] = ["TOUS", "HUD", "PVP", "VISUEL", "PRATIQUE", "ACTIVÉS"];
const HUD: usize = 1;
const PVP: usize = 2;
const VISUAL: usize = 3;
const PRACTICAL: usize = 4;
/// Where the first card sits on the module page and how far apart cards are, in GUI units.
pub const CARDS: [f32; 2] = [115.0, 72.0];
pub const CARD_STEP: [f32; 2] = [145.0, 120.0];
pub const CARD_COLUMNS: usize = 4;
/// Rows of cards on screen; the wheel moves through the others.
pub const CARD_ROWS: usize = 3;
/// Where the scroll bar runs, and the length of its thumb.
pub const BAR: [f32; 3] = [694.0, CARDS[1], 345.0];
pub const BAR_THUMB: f32 = 153.0;

/// Most profiles and waypoints, and characters in one's name.
pub const MAX_PROFILES: usize = 6;
pub const MAX_WAYPOINTS: usize = 8;
pub const MAX_NAME: usize = 16;
/// The profiles a new player starts with.
pub const PROFILES: [&str; 3] = ["Principal", "PvP", "Construction"];
/// Width and height of the drawn map, and the height its coordinates line adds.
pub const MAP_SIDE: f32 = 100.0;
pub const MAP_LINE: f32 = 14.0;
/// Height of a line of text on the HUD.
pub const TAG_HEIGHT: f32 = 16.0;
/// Rows of the armour and potion lists: most of them, their height, and one to the next.
pub const ARMOR_ROWS: usize = 5;
pub const POTION_ROWS: usize = 8;
pub const LIST_ROW: f32 = 19.0;
pub const LIST_STEP: f32 = 22.0;
/// Keystrokes: the four movement keys, the two clicks and jump, as `[x, y, width, height]`.
pub const KEYS: [[f32; 4]; 7] = [
    [24.0, 0.0, 22.0, 22.0],
    [0.0, 24.0, 22.0, 22.0],
    [24.0, 24.0, 22.0, 22.0],
    [48.0, 24.0, 22.0, 22.0],
    [0.0, 48.0, 34.0, 22.0],
    [36.0, 48.0, 34.0, 22.0],
    [0.0, 72.0, 70.0, 13.0],
];

/// Length of an options page slider and the size of its thumb.
pub const SLIDER_WIDTH: f32 = 274.0;
pub const SLIDER_THUMB: f32 = 9.0;

/// Colours an option can take, as sRGB.
pub const COLORS: [[u8; 3]; 9] = [
    [240, 242, 246],
    [232, 64, 64],
    [255, 150, 50],
    [250, 214, 70],
    [70, 214, 110],
    [70, 214, 230],
    [70, 130, 255],
    [180, 100, 255],
    [12, 13, 16],
];

const fn toggle(id: &'static str, label: &'static str, on: bool) -> Choice {
    Choice {
        id,
        label,
        kind: Kind::Toggle(on),
    }
}

const fn color(id: &'static str, label: &'static str, index: usize) -> Choice {
    Choice {
        id,
        label,
        kind: Kind::Color(index),
    }
}

const fn slider(
    id: &'static str,
    label: &'static str,
    [value, min, max, step]: [f32; 4],
    unit: &'static str,
) -> Choice {
    Choice {
        id,
        label,
        kind: Kind::Slider {
            value,
            min,
            max,
            step,
            unit,
        },
    }
}

const fn key(name: &'static str) -> Choice {
    Choice {
        id: "key",
        label: "Touche",
        kind: Kind::Key(name),
    }
}

/// A line of text on the HUD, `width` units wide until it is measured.
const fn line(control: &'static str, width: f32, place: [f32; 2]) -> Option<Hud> {
    Some(Hud {
        control,
        size: [width, TAG_HEIGHT],
        place,
        tag: Some([tag::PLATE, tag::COLOR]),
    })
}

/// The size option of every HUD module, in percent.
const SIZE: Choice = slider("size", "Taille", [100.0, 50.0, 250.0, 5.0], " %");
const PLATE: Choice = toggle("plate", "Fond derrière le texte", true);
const INK: Choice = color("color", "Couleur du texte", 0);

pub const MODULES: [Module; 15] = [
    Module {
        id: "fps",
        name: "FPS",
        on: true,
        filters: &[HUD],
        summary: "Affiche tes images par seconde",
        help: "",
        choices: &[toggle("name", "Écrire « FPS »", true), PLATE, INK, SIZE],
        hud: line("fps", 51.0, [0.0067, 0.0116]),
    },
    Module {
        id: "cps",
        name: "CPS",
        on: true,
        filters: &[HUD, PVP],
        summary: "Affiche tes clics par seconde",
        help: "",
        choices: &[
            toggle("name", "Écrire « CPS »", true),
            PLATE,
            INK,
            toggle("right", "Compter aussi le clic droit", true),
            SIZE,
        ],
        hud: line("cps", 57.0, [0.0067, 0.1636]),
    },
    Module {
        id: "keystrokes",
        name: "Keystrokes",
        on: true,
        filters: &[HUD, PVP],
        summary: "Affiche les touches que tu appuies",
        help: "",
        choices: &[
            toggle("clicks", "Afficher les clics (CPS)", true),
            toggle("space", "Afficher la barre espace", true),
            toggle("plate", "Fond derrière les touches", true),
            toggle("rainbow", "Texte arc-en-ciel", false),
            SIZE,
            slider("opacity", "Opacité du fond", [60.0, 0.0, 100.0, 5.0], " %"),
            color("ink", "Couleur du texte", 0),
            color("fill", "Couleur du fond", 8),
            color("lit", "Couleur touche appuyée", 0),
        ],
        hud: Some(Hud {
            control: "keys",
            size: [70.0, 85.0],
            place: [0.0067, 0.461],
            tag: None,
        }),
    },
    Module {
        id: "ping",
        name: "Ping",
        on: true,
        filters: &[HUD, PRACTICAL],
        summary: "Affiche ton délai avec le serveur",
        help: "",
        choices: &[toggle("name", "Écrire « Ping »", true), PLATE, INK, SIZE],
        hud: line("ping", 65.0, [0.0067, 0.0876]),
    },
    Module {
        id: "armor",
        name: "Armor Status",
        on: true,
        filters: &[HUD, PVP],
        summary: "Affiche la solidité restante de ton armure",
        help: "",
        choices: &[
            toggle("hand", "Afficher aussi l'objet en main", false),
            toggle("percent", "En pourcentage", false),
            toggle("plate", "Fond derrière le texte", true),
            SIZE,
        ],
        hud: Some(Hud {
            control: "armor",
            size: [55.0, 85.0],
            place: [0.9933, 0.942],
            tag: None,
        }),
    },
    Module {
        id: "potions",
        name: "Potion Effects",
        on: true,
        filters: &[HUD, PVP],
        summary: "Affiche tes effets et leur temps restant",
        help: "",
        choices: &[
            PLATE,
            toggle("hide", "Cacher les icônes du jeu", true),
            INK,
            SIZE,
        ],
        hud: Some(Hud {
            control: "potions",
            size: [92.0, 41.0],
            place: [0.9931, 0.2974],
            tag: None,
        }),
    },
    Module {
        id: "combo",
        name: "Combo Counter",
        on: false,
        filters: &[HUD, PVP],
        summary: "Compte tes coups d'affilée sans en prendre",
        help: "",
        choices: &[
            toggle("name", "Écrire « Combo »", true),
            PLATE,
            INK,
            slider(
                "seconds",
                "Remise à zéro après",
                [4.0, 2.0, 10.0, 1.0],
                " s",
            ),
            SIZE,
        ],
        hud: line("combo", 54.0, [0.5, 0.622]),
    },
    Module {
        id: "reach",
        name: "Reach Display",
        on: false,
        filters: &[HUD, PVP],
        summary: "Affiche à quelle distance tu viens de taper",
        help: "",
        choices: &[
            toggle("precise", "Deux décimales", true),
            toggle("unit", "Écrire « blocs »", true),
            toggle("plate", "Fond derrière le texte", true),
            Choice {
                id: "color",
                label: "Couleur du texte",
                kind: Kind::Color(0),
            },
            Choice {
                id: "seconds",
                label: "Durée d'affichage",
                kind: Kind::Slider {
                    value: 3.0,
                    min: 1.0,
                    max: 10.0,
                    step: 1.0,
                    unit: " s",
                },
            },
            SIZE,
        ],
        hud: Some(Hud {
            control: "reach",
            size: [72.0, TAG_HEIGHT],
            place: [0.5, 0.665],
            tag: Some([reach::PLATE, reach::COLOR]),
        }),
    },
    Module {
        id: "sprint",
        name: "Toggle Sprint",
        on: true,
        filters: &[PVP, PRACTICAL],
        summary: "Cours sans garder la touche appuyée",
        help: "Appuie une fois sur la touche sprint pour courir, une autre fois pour arrêter.",
        choices: &[
            toggle("always", "Toujours courir", false),
            toggle("sneak", "Pareil pour s'accroupir", false),
        ],
        hud: None,
    },
    Module {
        id: "zoom",
        name: "Zoom",
        on: true,
        filters: &[VISUAL, PRACTICAL],
        summary: "Rapproche ce que tu regardes",
        help: "Garde la touche appuyée pour zoomer. La molette règle le zoom.",
        choices: &[
            key("KeyC"),
            slider("factor", "Zoom", [4.0, 2.0, 10.0, 1.0], "x"),
            toggle("smooth", "Zoom progressif", true),
            toggle("wheel", "Régler avec la molette", true),
            toggle("slow", "Ralentir la souris", true),
        ],
        hud: None,
    },
    Module {
        id: "freelook",
        name: "Freelook",
        on: true,
        filters: &[VISUAL, PRACTICAL],
        summary: "Regarde autour de toi sans tourner ton personnage",
        help: "Garde la touche appuyée pour regarder autour de toi. Ton personnage continue tout droit.",
        choices: &[key("KeyV")],
        hud: None,
    },
    Module {
        id: "fullbright",
        name: "Fullbright",
        on: false,
        filters: &[VISUAL],
        summary: "Éclaire tout comme en plein jour",
        help: "Ce module n'a pas d'option : il suffit de l'activer.",
        choices: &[],
        hud: None,
    },
    Module {
        id: "hitbox",
        name: "Hitbox",
        on: false,
        filters: &[PVP, VISUAL],
        summary: "Affiche le contour des joueurs et des créatures",
        help: "Les contours s'arrêtent derrière les murs et les joueurs invisibles restent invisibles.",
        choices: &[
            toggle("players", "Joueurs", true),
            toggle("creatures", "Créatures et objets", true),
            Choice {
                id: "color",
                label: "Couleur",
                kind: Kind::Color(0),
            },
            Choice {
                id: "width",
                label: "Épaisseur",
                kind: Kind::Slider {
                    value: 2.0,
                    min: 1.0,
                    max: 6.0,
                    step: 1.0,
                    unit: " px",
                },
            },
        ],
        hud: None,
    },
    Module {
        id: "minimap",
        name: "Minimap",
        on: false,
        filters: &[HUD, PRACTICAL],
        summary: "Une petite carte du terrain autour de toi",
        help: "",
        choices: &[
            toggle("round", "Carte ronde", true),
            toggle("turn", "Tourne avec la caméra", true),
            toggle("coordinates", "Afficher les coordonnées", true),
            Choice {
                id: "zoom",
                label: "Zoom",
                kind: Kind::Slider {
                    value: 2.0,
                    min: 1.0,
                    max: 4.0,
                    step: 1.0,
                    unit: "x",
                },
            },
            SIZE,
        ],
        hud: Some(Hud {
            control: "map",
            size: [MAP_SIDE, MAP_SIDE + MAP_LINE],
            place: [1.0, 0.0],
            tag: None,
        }),
    },
    Module {
        id: "coordinates",
        name: "Coordinates",
        on: true,
        filters: &[HUD, PRACTICAL],
        summary: "Affiche ta position",
        help: "",
        choices: &[toggle("name", "Écrire X, Y et Z", true), PLATE, INK, SIZE],
        hud: line("coords", 85.0, [0.0067, 0.2396]),
    },
];
