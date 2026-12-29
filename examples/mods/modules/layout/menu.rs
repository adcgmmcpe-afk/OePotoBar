//! The menu's pages: the module cards, one options page per module, the settings, the waypoints
//! and the placement page. Each page is a whole panel document whose changing values are
//! bindings and control values.

use super::{
    BLUE, Color, DIM, EDGE, GREEN, LINE, NONE, RAISED, RED, WHITE, at, bind, bold, button, edged,
    group, icons, logo, named, plate, shown_if, side, text,
};
use crate::registry::{
    BAR, BAR_THUMB, CARDS, Choice, FILTERS, Kind, MAX_NAME, MAX_PROFILES, MAX_WAYPOINTS, MODULES,
    Module,
};
use serde_json::{Value, json};

const WINDOW: [f64; 2] = [700.0, 430.0];
const LEFT: f64 = 8.0;
const LEFT_WIDTH: f64 = 97.0;
const BODY: f64 = CARDS[0] as f64;
const BODY_WIDTH: f64 = 573.0;
const TOP: f64 = 46.0;
/// The large box under the heading row of every page but the cards.
const BOX: f64 = CARDS[1] as f64;
const BOX_HEIGHT: f64 = 345.0;
const CARD: Color = [0.094, 0.102, 0.125, 0.92];
const STRIP: Color = [0.18, 0.196, 0.231, 1.0];
const CHIP: Color = [0.078, 0.086, 0.106, 0.92];
const FILTER: Color = [0.118, 0.133, 0.169, 1.0];
const SELECTED: Color = [0.173, 0.188, 0.227, 1.0];
const SOFT: Color = [0.745, 0.769, 0.816, 1.0];
const TRACK: Color = [0.204, 0.224, 0.267, 1.0];
const ROW: f64 = 32.0;
const SLIDER_ROW: f64 = 43.0;
/// Slider tracks on the options pages; the mod places thumbs along them.
const SLIDER_WIDTH: f64 = crate::registry::SLIDER_WIDTH as f64;
const THUMB: f64 = crate::registry::SLIDER_THUMB as f64;

/// Lighter by `amount`, for hovered plates.
fn lit([r, g, b, a]: Color, amount: f64) -> Color {
    [r + amount, g + amount, b + amount, a].map(|channel| channel.min(1.0))
}

/// The controls a page declares, in the order its actions name them.
#[derive(Default)]
struct Controls(Vec<Value>);

impl Controls {
    /// Declares a control and returns the action that presses it.
    fn add(&mut self, control: Value) -> String {
        self.0.push(control);
        format!("mod.control:{}", self.0.len() - 1)
    }

    fn button(&mut self, id: &str) -> String {
        self.add(json!({"kind": "button", "id": id, "label": id}))
    }

    /// A one-line text field of at most `most` characters that reports every edit.
    fn field(&mut self, id: &str, most: usize) -> String {
        self.add(json!({"kind": "text", "id": id, "label": id, "value": "",
            "max_chars": most, "live": true}))
    }

    /// The next control's position, which its automatic bindings carry.
    fn next(&self) -> usize {
        self.0.len()
    }
}

fn chip(action: &str, color: Color, mut label: Value) -> Value {
    if label["type"] == "label" {
        label["offset"] = json!([0, RAISED]);
    }
    button(
        action,
        edged(color, 2.5, 0.5, EDGE),
        edged(lit(color, 0.06), 2.5, 0.5, EDGE),
        vec![label],
    )
}

fn strong(label: &str, size: f64, color: Color) -> Value {
    bold(text(label, size, color))
}

/// Text against the left or right of the box it is in.
fn left(label: &str, size: f64, color: Color, inset: f64) -> Value {
    side(text(label, size, color), false, inset)
}

fn right(label: &str, size: f64, color: Color, inset: f64) -> Value {
    side(text(label, size, color), true, inset)
}

fn small(mut icon: Value, size: f64) -> Value {
    icon["size"] = json!([size, size]);
    icon
}

fn page(controls: Controls, body: Vec<Value>, brightness: f64, blur: f64, hud: bool) -> Value {
    let document = json!({"namespace": "modules_menu", "screen": {"type": "screen",
        "size": ["100%", "100%"], "controls": named(body)}});
    json!({"surface": {"screen": "modules_menu.screen", "document": document.to_string(),
            "bindings": {"#world_blur": blur, "#world_brightness": brightness}},
        "reference_size": [WINDOW[0] + 10.0, WINDOW[1] + 10.0],
        "controls": controls.0, "show_gameplay_hud": hud})
}

/// The tabs in the window's heading.
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Modules,
    Settings,
    Waypoints,
}

const TABS: [(Tab, &str, &str); 3] = [
    (Tab::Modules, "modules", "MODULES"),
    (Tab::Settings, "settings", "PARAMÈTRES"),
    (Tab::Waypoints, "waypoints", "REPÈRES"),
];

/// The profile list and the two buttons under it.
fn profiles(controls: &mut Controls) -> Vec<Value> {
    let mut parts = Vec::new();
    for index in 0..MAX_PROFILES {
        let action = controls.button(&format!("profile.{index}"));
        let name = format!("#profile_name_{index}");
        let selected = shown_if(
            group(vec![
                edged(SELECTED, 2.5, 0.5, [0.29, 0.557, 1.0, 0.67]),
                bold(left(&name, 15.0, WHITE, 8.0)),
            ]),
            &format!("#profile_{index}"),
        );
        let row = button(
            &action,
            edged(CHIP, 2.5, 0.5, LINE),
            edged(lit(CHIP, 0.05), 2.5, 0.5, LINE),
            vec![bold(left(&name, 15.0, DIM, 8.0)), selected],
        );
        parts.push(shown_if(
            at([LEFT, TOP + index as f64 * 23.0, LEFT_WIDTH, 19.0], row),
            &format!("#profile_on_{index}"),
        ));
    }
    let add = controls.button("new");
    parts.push(shown_if(
        at(
            [LEFT, 381.0, LEFT_WIDTH, 18.0],
            chip(&add, CHIP, strong("+ Nouveau profil", 15.0, DIM)),
        ),
        "#profile_free",
    ));
    let place = controls.button("place");
    parts.push(at(
        [LEFT, 404.0, LEFT_WIDTH, 18.0],
        chip(&place, BLUE, strong("Modifier l'affichage", 15.0, WHITE)),
    ));
    parts
}

/// The window with its logo, tabs, close box and profiles.
fn window(controls: &mut Controls, tab: Tab, mut body: Vec<Value>) -> Vec<Value> {
    let mut parts = vec![
        edged([0.051, 0.055, 0.071, 0.886], 5.0, 0.5, EDGE),
        at(
            [0.5, 0.5, WINDOW[0] - 1.0, 35.5],
            plate([0.031, 0.035, 0.047, 0.667], 5.0),
        ),
        logo(17.5, 7.7, 105.0),
        at(
            [672.0, 9.0, 18.0, 18.0],
            chip(
                "mod.close",
                [0.118, 0.129, 0.157, 1.0],
                small(icons::cross(), 11.0),
            ),
        ),
    ];
    for (index, (page, id, label)) in TABS.into_iter().enumerate() {
        let action = controls.button(id);
        let (color, ink) = if page == tab {
            ([0.188, 0.204, 0.243, 1.0], WHITE)
        } else {
            (CHIP, DIM)
        };
        parts.push(at(
            [190.0 + index as f64 * 85.0, 9.0, 79.0, 18.0],
            chip(&action, color, strong(label, 15.0, ink)),
        ));
    }
    parts.extend(profiles(controls));
    parts.append(&mut body);
    let mut window = group(parts);
    window["size"] = json!(WINDOW);
    vec![window]
}

/// A state strip that rounds only its lower corners, drawn while `binding` holds.
fn strip(color: Color, label: &str, binding: &str) -> Value {
    let mut upper = plate(color, 0.0);
    upper["size"] = json!(["100%", "50%"]);
    upper["anchor_from"] = json!("top_middle");
    upper["anchor_to"] = json!("top_middle");
    shown_if(
        group(vec![plate(color, 3.5), upper, strong(label, 14.0, WHITE)]),
        binding,
    )
}

fn state(row: usize) -> Vec<Value> {
    vec![
        strip(GREEN, "ACTIVÉ", &format!("#row_{row}_toggle_enabled")),
        strip(RED, "DÉSACTIVÉ", &format!("#row_{row}_toggle_disabled")),
    ]
}

fn icon(module: &Module, area: super::Area) -> Value {
    at(area, group(icons::module(module.id)))
}

/// One module's card; the mod moves it to its place among the cards the filters leave.
fn card(controls: &mut Controls, index: usize, module: &Module) -> Value {
    const WIDTH: f64 = 138.0;
    let choices = controls.button(&format!("choices.{index}"));
    let row = controls.next();
    let toggle = controls
        .add(json!({"kind": "toggle", "id": format!("on.{index}"), "label": "on", "value": false}));
    // The options label and its gear are one button drawn as two boxes.
    let boxes = |color: Color| {
        group(vec![
            at([0.0, 0.0, WIDTH - 23.5, 19.0], plate(color, 0.0)),
            at([WIDTH - 22.5, 0.0, 21.5, 19.0], plate(color, 0.0)),
        ])
    };
    let card = at(
        [0.0, 0.0, WIDTH, 113.0],
        group(vec![
            edged(CARD, 4.0, 0.5, EDGE),
            icon(module, [WIDTH / 2.0 - 15.5, 15.5, 31.0, 31.0]),
            at(
                [0.0, 54.0, WIDTH, 14.0],
                group(vec![text(module.name, 20.0, WHITE)]),
            ),
            at(
                [0.5, 74.0, WIDTH - 1.0, 19.0],
                button(
                    &choices,
                    boxes(STRIP),
                    boxes(lit(STRIP, 0.07)),
                    vec![
                        at(
                            [0.0, 0.0, WIDTH - 23.5, 19.0],
                            group(vec![strong("OPTIONS", 14.0, WHITE)]),
                        ),
                        side(small(icons::gear(), 10.0), true, 6.0),
                    ],
                ),
            ),
            at(
                [0.5, 93.5, WIDTH - 1.0, 19.0],
                button(&toggle, group(state(row)), group(state(row)), Vec::new()),
            ),
        ]),
    );
    shown_if(
        bind(card, &format!("#card_at_{index}"), "#offset"),
        &format!("#card_{index}"),
    )
}

/// The page of module cards with its filters and search field.
pub fn modules() -> Value {
    let mut controls = Controls::default();
    let mut body = Vec::new();
    let mut x = BODY;
    for (index, (label, width)) in FILTERS
        .into_iter()
        .zip([37.0, 35.0, 33.0, 44.0, 52.0, 49.0])
        .enumerate()
    {
        let action = controls.button(&format!("filter.{index}"));
        let selected = shown_if(
            group(vec![
                edged(BLUE, 2.5, 0.5, EDGE),
                strong(label, 15.0, WHITE),
            ]),
            &format!("#filter_{index}"),
        );
        body.push(at(
            [x, TOP, width, 18.0],
            button(
                &action,
                edged(FILTER, 2.5, 0.5, EDGE),
                edged(lit(FILTER, 0.05), 2.5, 0.5, EDGE),
                vec![strong(label, 15.0, SOFT), selected],
            ),
        ));
        x += width + 4.0;
    }
    let row = controls.next();
    let search = controls.field("search", 32);
    let area = [535.0, TOP, 153.0, 18.0];
    body.push(at(area, edged(CHIP, 2.5, 0.5, EDGE)));
    body.push(at([area[0] + 4.5, TOP + 3.5, 11.0, 11.0], icons::search()));
    body.push(at(
        [area[0] + 18.0, TOP, area[2] - 20.0, 18.0],
        button(
            &search,
            plate(NONE, 0.0),
            plate(NONE, 0.0),
            vec![
                shown_if(
                    left("Rechercher un module", 15.0, DIM, 2.0),
                    "#search_empty",
                ),
                left(&format!("#row_{row}_value"), 15.0, WHITE, 2.0),
            ],
        ),
    ));
    for (index, module) in MODULES.iter().enumerate() {
        body.push(card(&mut controls, index, module));
    }
    let bar = [BAR[0], BAR[1], 2.5, BAR_THUMB].map(f64::from);
    let bar = at(bar, plate([0.353, 0.384, 0.447, 1.0], 1.25));
    body.push(shown_if(bind(bar, "#bar_at", "#offset"), "#bar"));
    body.push(shown_if(
        at(
            [BODY, 150.0, BODY_WIDTH, 20.0],
            group(vec![text("Aucun module trouvé", 17.0, DIM)]),
        ),
        "#none",
    ));
    let body = window(&mut controls, Tab::Modules, body);
    page(controls, body, 0.6, 8.0, false)
}

/// A whole row that is clickable and lights up a little under the pointer.
fn clickable(action: &str, label: &str, width: f64, end: Vec<Value>) -> Value {
    let mut parts = vec![
        left(label, 17.0, WHITE, 0.0),
        at([0.0, ROW - 0.5, width, 0.5], plate(LINE, 0.0)),
    ];
    parts.extend(end);
    button(
        action,
        plate(NONE, 2.0),
        plate([1.0, 1.0, 1.0, 0.03], 2.0),
        parts,
    )
}

/// An on/off switch at the end of a row, following toggle control `row`.
fn switches(row: usize, width: f64) -> Vec<Value> {
    let switch = |color: Color, x: f64, binding: String| {
        shown_if(
            at(
                [width - 24.0, 9.5, 24.0, 13.0],
                group(vec![
                    plate(color, 6.5),
                    at([x, 2.0, 9.0, 9.0], plate(WHITE, 4.5)),
                ]),
            ),
            &binding,
        )
    };
    vec![
        switch(GREEN, 12.5, format!("#row_{row}_toggle_enabled")),
        switch(TRACK, 2.5, format!("#row_{row}_toggle_disabled")),
    ]
}

/// A box at the end of a row holding the key control `row` shows.
fn key_box(row: usize, width: f64) -> Value {
    at(
        [width - 60.0, 7.0, 60.0, 18.0],
        group(vec![
            edged(STRIP, 2.5, 0.5, EDGE),
            strong(&format!("#row_{row}_value"), 15.0, WHITE),
        ]),
    )
}

/// One option's row in a box of `width`, and the height it takes.
fn choice(controls: &mut Controls, index: usize, choice: &Choice, width: f64) -> (Value, f64) {
    let id = format!("choice.{index}");
    let row = controls.next();
    match choice.kind {
        Kind::Toggle(on) => {
            let action = controls
                .add(json!({"kind": "toggle", "id": id, "label": choice.label, "value": on}));
            let end = switches(row, width);
            (clickable(&action, choice.label, width, end), ROW)
        }
        Kind::Color(_) => {
            let action = controls.button(&id);
            let swatch = at(
                [width - 24.0, 9.5, 24.0, 13.0],
                bind(
                    edged(WHITE, 2.5, 0.5, [1.0, 1.0, 1.0, 0.27]),
                    &format!("#color_{index}"),
                    "#color",
                ),
            );
            (clickable(&action, choice.label, width, vec![swatch]), ROW)
        }
        Kind::Key(_) => {
            let action = controls.add(json!({"kind": "keybind", "id": id, "label": choice.label,
                "key": ""}));
            let end = vec![key_box(row, width)];
            (clickable(&action, choice.label, width, end), ROW)
        }
        Kind::Slider {
            value,
            min,
            max,
            step,
            ..
        } => {
            let action = controls.add(json!({"kind": "slider", "id": id, "label": choice.label,
                "value": value, "min": min, "max": max, "step": step}));
            let mut filled = plate(BLUE, 1.0);
            filled["cinnabar_transform"] = json!({"scale": 1, "origin": [0, 0.5]});
            let filled = bind(filled, &format!("#fill_{index}"), "#cinnabar_scale");
            let thumb = bind(
                at([0.0, 0.0, THUMB, THUMB], plate(WHITE, THUMB / 2.0)),
                &format!("#thumb_{index}"),
                "#offset",
            );
            let track = button(
                &action,
                plate(NONE, 0.0),
                plate(NONE, 0.0),
                vec![
                    at(
                        [0.0, 5.75, width, 2.5],
                        group(vec![plate(TRACK, 1.0), filled]),
                    ),
                    thumb,
                ],
            );
            let heading = group(vec![
                left(choice.label, 17.0, WHITE, 0.0),
                right(&format!("#value_{index}"), 16.0, DIM, 0.0),
            ]);
            let row = group(vec![
                at([0.0, 7.0, width, 12.0], heading),
                at([0.0, 19.25, width, 14.0], track),
                at([0.0, SLIDER_ROW - 0.5, width, 0.5], plate(LINE, 0.0)),
            ]);
            (row, SLIDER_ROW)
        }
    }
}

fn heading(label: &str, x: f64) -> Value {
    at(
        [x, TOP, 300.0, 18.0],
        group(vec![bold(left(label, 22.0, WHITE, 0.0))]),
    )
}

/// The options of one module beside its live preview.
pub fn choices(index: usize) -> Value {
    let module = &MODULES[index];
    let mut controls = Controls::default();
    let row = controls.next();
    let on = controls.add(json!({"kind": "toggle", "id": "on", "label": "on", "value": false}));
    let back = controls.button("back");
    let list = [BODY, BOX, SLIDER_WIDTH + 24.0, BOX_HEIGHT];
    let preview = [420.0, BOX, 268.0, BOX_HEIGHT];
    let pill = |color: Color, label: &str, binding: String| {
        shown_if(
            group(vec![
                edged(color, 2.5, 0.5, EDGE),
                strong(label, 15.0, WHITE),
            ]),
            &binding,
        )
    };
    let states = || {
        group(vec![
            pill(GREEN, "ACTIVÉ", format!("#row_{row}_toggle_enabled")),
            pill(RED, "DÉSACTIVÉ", format!("#row_{row}_toggle_disabled")),
        ])
    };
    let mut body = vec![
        at(
            [BODY, TOP, 18.0, 18.0],
            chip(
                &back,
                [0.118, 0.129, 0.157, 1.0],
                small(icons::back(), 11.0),
            ),
        ),
        heading(&module.name.to_uppercase(), 142.0),
        at(
            [636.0, TOP, 52.0, 18.0],
            button(&on, states(), states(), Vec::new()),
        ),
        at(list, edged(CARD, 4.0, 0.5, EDGE)),
        at(preview, edged([0.071, 0.078, 0.098, 0.92], 4.0, 0.5, EDGE)),
    ];
    let mut y = BOX + 2.0;
    for (index, entry) in module.choices.iter().enumerate() {
        let (node, height) = choice(&mut controls, index, entry, SLIDER_WIDTH);
        body.push(at([BODY + 12.0, y, SLIDER_WIDTH, height], node));
        y += height;
    }
    if module.choices.is_empty() {
        body.push(at(
            [BODY + 12.0, y, SLIDER_WIDTH, ROW],
            group(vec![left(module.help, 15.0, DIM, 0.0)]),
        ));
    } else {
        let reset = controls.button("reset");
        body.push(at(
            [BODY + 12.0, 389.0, 95.0, 18.0],
            chip(&reset, STRIP, strong("Remettre par défaut", 15.0, WHITE)),
        ));
    }
    let inner = [preview[0] + 12.0, preview[1] + 10.0, preview[2] - 24.0];
    if let Some(hud) = module.hud {
        body.push(at(
            [inner[0], inner[1], inner[2], 10.0],
            group(vec![bold(left("APERÇU", 15.0, DIM, 0.0))]),
        ));
        body.push(at(
            [inner[0], inner[1] + 14.0, inner[2], preview[3] - 48.0],
            json!({"type": "custom", "renderer": "cinnabar_hud_control", "control": hud.control,
                "fit": 0.9, "max_scale": 1.6}),
        ));
    } else {
        let middle = preview[0] + preview[2] / 2.0;
        body.push(icon(module, [middle - 24.0, preview[1] + 90.0, 48.0, 48.0]));
        let help = if module.choices.is_empty() {
            ""
        } else {
            module.help
        };
        for (line, y) in [(module.summary, 170.0), (help, 205.0)] {
            body.push(at(
                [inner[0], preview[1] + y, inner[2], 30.0],
                group(vec![paragraph(line, "center")]),
            ));
        }
    }
    let body = window(&mut controls, Tab::Modules, body);
    page(controls, body, 0.6, 8.0, false)
}

/// Wrapped text across its whole box.
fn paragraph(line: &str, alignment: &str) -> Value {
    let mut node = text(line, 15.0, DIM);
    node["size"] = json!(["100%", "default"]);
    node["text_alignment"] = json!(alignment);
    node["line_padding"] = json!(3);
    node
}

/// A text field's box with its value, as control `row`.
fn field(action: &str, row: usize) -> Value {
    button(
        action,
        edged(CHIP, 2.5, 0.5, EDGE),
        edged(lit(CHIP, 0.05), 2.5, 0.5, EDGE),
        vec![left(&format!("#row_{row}_value"), 15.0, WHITE, 6.0)],
    )
}

/// The settings that belong to no module.
pub fn settings() -> Value {
    let mut controls = Controls::default();
    let width = BODY_WIDTH - 24.0;
    let mut rows = Vec::new();
    let row = controls.next();
    let open = controls.add(json!({"kind": "keybind", "id": "open", "label": "open", "key": ""}));
    rows.push(clickable(
        &open,
        "Touche qui ouvre le menu",
        width,
        vec![key_box(row, width)],
    ));
    let row = controls.next();
    let blur =
        controls.add(json!({"kind": "toggle", "id": "blur", "label": "blur", "value": true}));
    rows.push(clickable(
        &blur,
        "Flou derrière le menu",
        width,
        switches(row, width),
    ));
    let row = controls.next();
    let azerty =
        controls.add(json!({"kind": "toggle", "id": "azerty", "label": "azerty", "value": true}));
    rows.push(clickable(
        &azerty,
        "Clavier AZERTY (Keystrokes)",
        width,
        switches(row, width),
    ));
    let row = controls.next();
    let name = controls.field("name", MAX_NAME);
    rows.push(group(vec![
        left("Nom du profil choisi", 17.0, WHITE, 0.0),
        at([width - 110.0, 7.0, 110.0, 18.0], field(&name, row)),
        at([0.0, ROW - 0.5, width, 0.5], plate(LINE, 0.0)),
    ]));
    let remove = controls.button("remove");
    rows.push(shown_if(
        group(vec![
            left("Supprimer le profil choisi", 17.0, WHITE, 0.0),
            at(
                [width - 60.0, 7.0, 60.0, 18.0],
                chip(&remove, RED, strong("Supprimer", 15.0, WHITE)),
            ),
        ]),
        "#profile_removable",
    ));
    let mut body = vec![
        heading("PARAMÈTRES", BODY),
        at(
            [BODY, BOX, BODY_WIDTH, BOX_HEIGHT],
            edged(CARD, 4.0, 0.5, EDGE),
        ),
        at(
            [BODY + 12.0, 385.0, width, 24.0],
            group(vec![paragraph(
                "Freelook, Hitbox, Reach Display ou Minimap peuvent être interdits sur certains serveurs : vérifie leurs règles avant de les activer.",
                "left",
            )]),
        ),
    ];
    for (index, row) in rows.into_iter().enumerate() {
        body.push(at(
            [BODY + 12.0, BOX + 2.0 + index as f64 * ROW, width, ROW],
            row,
        ));
    }
    let body = window(&mut controls, Tab::Settings, body);
    page(controls, body, 0.6, 8.0, false)
}

/// The places the player marked, which the minimap points at.
pub fn waypoints() -> Value {
    let mut controls = Controls::default();
    let width = BODY_WIDTH - 24.0;
    let add = controls.button("mark");
    let mut body = vec![
        heading("REPÈRES", BODY),
        shown_if(
            at(
                [588.0, TOP, 100.0, 18.0],
                chip(&add, BLUE, strong("+ Marquer ma position", 15.0, WHITE)),
            ),
            "#mark_free",
        ),
        at(
            [BODY, BOX, BODY_WIDTH, BOX_HEIGHT],
            edged(CARD, 4.0, 0.5, EDGE),
        ),
        shown_if(
            at(
                [BODY, 200.0, BODY_WIDTH, 40.0],
                group(vec![text(
                    "Aucun repère : marque ta position pour la retrouver sur la minimap",
                    17.0,
                    DIM,
                )]),
            ),
            "#mark_none",
        ),
    ];
    for index in 0..MAX_WAYPOINTS {
        let row = controls.next();
        let name = controls.field(&format!("mark_name.{index}"), MAX_NAME);
        let color = controls.button(&format!("mark_color.{index}"));
        let remove = controls.button(&format!("mark_remove.{index}"));
        let swatch = bind(
            edged(WHITE, 4.5, 0.5, [1.0, 1.0, 1.0, 0.27]),
            &format!("#mark_color_{index}"),
            "#color",
        );
        let row = group(vec![
            at(
                [0.0, 11.5, 9.0, 9.0],
                button(&color, swatch.clone(), swatch, Vec::new()),
            ),
            at([18.0, 7.0, 120.0, 18.0], field(&name, row)),
            at(
                [152.0, 0.0, 250.0, ROW],
                group(vec![left(&format!("#mark_text_{index}"), 16.0, DIM, 0.0)]),
            ),
            at(
                [width - 60.0, 7.0, 60.0, 18.0],
                chip(&remove, STRIP, strong("Supprimer", 15.0, WHITE)),
            ),
            at([0.0, ROW - 0.5, width, 0.5], plate(LINE, 0.0)),
        ]);
        body.push(shown_if(
            at(
                [BODY + 12.0, BOX + 2.0 + index as f64 * ROW, width, ROW],
                row,
            ),
            &format!("#mark_{index}"),
        ));
    }
    body.push(at(
        [BODY + 12.0, 385.0, width, 24.0],
        group(vec![paragraph(
            "Les repères sont gardés par dimension et sont les mêmes sur tous les serveurs.",
            "left",
        )]),
    ));
    let body = window(&mut controls, Tab::Waypoints, body);
    page(controls, body, 0.6, 8.0, false)
}

/// The page that shows the live HUD while the player drags its modules around.
pub fn place() -> Value {
    let mut controls = Controls::default();
    let modules = controls.button("modules");
    let reset = controls.button("home");
    let done = controls.button("done");
    let dark = [0.055, 0.059, 0.075, 0.94];
    let line = |size: Value| {
        let mut node = plate([1.0, 1.0, 1.0, 0.16], 0.0);
        node["size"] = size;
        node
    };
    let mut buttons = group(vec![
        logo(7.5, 0.0, 165.0),
        at(
            [0.0, 56.0, 180.0, 25.0],
            chip(&modules, dark, strong("Modules", 20.0, WHITE)),
        ),
        at(
            [0.0, 86.0, 88.0, 23.0],
            chip(&reset, dark, strong("Réinitialiser", 17.0, WHITE)),
        ),
        at(
            [92.0, 86.0, 88.0, 23.0],
            chip(&done, GREEN, strong("Enregistrer", 17.0, WHITE)),
        ),
        at(
            [-60.0, 115.0, 300.0, 14.0],
            group(vec![text("#hint", 17.0, [0.784, 0.808, 0.847, 1.0])]),
        ),
    ]);
    buttons["size"] = json!([180, 130]);
    buttons["offset"] = json!([0, -96]);
    let body = vec![
        line(json!([0.5, "100%"])),
        line(json!(["100%", 0.5])),
        buttons,
    ];
    page(controls, body, 0.55, 0.0, true)
}
