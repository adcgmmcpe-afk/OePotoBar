//! The menu's icons as strokes and shapes in a box from -0.5 to 0.5.

use serde_json::{Value, json};
use std::f64::consts::TAU;

type Points = Vec<[f64; 2]>;

const STROKE: f64 = 0.075;

fn stroke(paths: Vec<Points>, width: f64, closed: bool) -> Value {
    json!({"type": "custom", "renderer": "cinnabar_vector_path", "view_box": [-0.5, -0.5, 1, 1],
        "size": ["100%", "100%"], "paths": paths, "stroke_width": width, "closed": closed,
        "color": super::WHITE})
}

fn fill(paths: Vec<Points>) -> Value {
    json!({"type": "custom", "renderer": "cinnabar_vector_path", "view_box": [-0.5, -0.5, 1, 1],
        "size": ["100%", "100%"], "paths": paths, "closed": true, "color": super::WHITE})
}

/// An ellipse around the box's centre.
fn ellipse([width, height]: [f64; 2]) -> Points {
    (0..48)
        .map(|step| f64::from(step) / 48.0 * TAU)
        .map(|angle| [angle.cos() * width, angle.sin() * height])
        .collect()
}

fn moved(points: Points, [x, y]: [f64; 2]) -> Points {
    points.into_iter().map(|[a, b]| [a + x, b + y]).collect()
}

fn boxed([left, top, right, bottom]: [f64; 4]) -> Points {
    vec![[left, top], [right, top], [right, bottom], [left, bottom]]
}

/// An upright box with half circles for ends.
fn capsule([radius, half]: [f64; 2]) -> Points {
    (0..32)
        .map(|step| f64::from(step) / 32.0 * TAU + TAU / 64.0)
        .map(|angle| {
            let end = (half - radius) * angle.sin().signum();
            [angle.cos() * radius, angle.sin() * radius + end]
        })
        .collect()
}

/// An ellipse's outline. The host rejects a path whose edge covers too many pixels, so it is
/// drawn in quarters that stay small enough on a 4K screen.
fn ring(size: [f64; 2], middle: [f64; 2], width: f64) -> Vec<Value> {
    let mut outline = moved(ellipse(size), middle);
    outline.push(outline[0]);
    (0..4)
        .map(|quarter| {
            let arc = outline[quarter * 12..=quarter * 12 + 12].to_vec();
            stroke(vec![arc], width, false)
        })
        .collect()
}

/// A map pin: a circle drawn out to a point.
fn pin() -> Points {
    let mut points: Points = (0..=24)
        .map(|step| (150.0 + f64::from(step) * 10.0) / 360.0 * TAU)
        .map(|angle| [angle.cos() * 0.3, angle.sin() * 0.3 - 0.12])
        .collect();
    points.push([0.0, 0.46]);
    points
}

/// Armour, half of it hollow.
pub fn shield() -> Value {
    fill(vec![
        vec![
            [0.0, -0.44],
            [0.38, -0.3],
            [0.34, 0.12],
            [0.0, 0.46],
            [-0.34, 0.12],
            [-0.38, -0.3],
        ],
        vec![[0.0, -0.32], [0.27, -0.22], [0.24, 0.07], [0.0, 0.32]],
    ])
}

/// A half full potion as one shape, so one binding colours all of it.
pub fn flask() -> Value {
    let around = |radius: f64, from: f64, to: f64| -> Points {
        (0..=24)
            .map(|step| (from + f64::from(step) / 24.0 * (to - from)) / 360.0 * TAU)
            .map(|angle| [angle.cos() * radius, 0.14 + angle.sin() * radius])
            .collect()
    };
    let mut glass = vec![[-0.12, -0.46], [0.12, -0.46], [0.12, -0.15]];
    glass.extend(around(0.32, -68.0, 248.0));
    glass.push([-0.12, -0.15]);
    let mut inside = vec![[-0.045, -0.38], [0.045, -0.38], [0.045, -0.1]];
    inside.extend(around(0.245, -79.0, 0.0));
    inside.extend(around(0.245, 180.0, 259.0));
    inside.push([-0.045, -0.1]);
    fill(vec![glass, inside])
}

/// A module's icon by module id.
pub fn module(id: &str) -> Vec<Value> {
    match id {
        "fps" => {
            let arc = |radius: f64| {
                (0..=24)
                    .map(|step| TAU / 2.0 + f64::from(step) / 24.0 * TAU / 2.0)
                    .map(move |angle| [angle.cos() * radius, 0.14 + angle.sin() * radius])
            };
            let dial = arc(0.44).chain(arc(0.31).rev()).collect();
            vec![
                fill(vec![dial]),
                stroke(vec![vec![[0.0, 0.14], [0.2, -0.12]]], STROKE, false),
                fill(vec![moved(ellipse([0.08, 0.08]), [0.0, 0.14])]),
            ]
        }
        "cps" => vec![
            stroke(vec![capsule([0.2225, 0.4025])], STROKE, true),
            stroke(
                vec![
                    vec![[0.0, -0.4], [0.0, -0.02]],
                    vec![[-0.21, -0.02], [0.21, -0.02]],
                ],
                STROKE,
                false,
            ),
            fill(vec![vec![
                [-0.21, -0.2],
                [-0.15, -0.33],
                [-0.03, -0.39],
                [-0.03, -0.04],
                [-0.21, -0.04],
            ]]),
        ],
        "keystrokes" => {
            let cap = |x: f64, y: f64| {
                let side = 0.1225;
                vec![
                    [x - side, y - side],
                    [x + side, y - side],
                    [x + side, y + side],
                    [x - side, y + side],
                ]
            };
            vec![
                stroke(
                    vec![
                        cap(0.0, -0.26),
                        cap(-0.34, 0.14),
                        cap(0.0, 0.14),
                        cap(0.34, 0.14),
                    ],
                    STROKE,
                    true,
                ),
                fill(vec![boxed([-0.5, 0.37, 0.5, 0.46])]),
            ]
        }
        "ping" => vec![fill(
            (0..4)
                .map(|bar| {
                    let (x, height) = (-0.4 + f64::from(bar) * 0.22, 0.18 * f64::from(bar + 1));
                    boxed([x, 0.36 - height, x + 0.14, 0.36])
                })
                .collect(),
        )],
        "armor" => vec![shield()],
        "potions" => vec![flask()],
        "combo" => vec![
            stroke(
                vec![
                    vec![[-0.38, -0.38], [0.3, 0.3]],
                    vec![[0.38, -0.38], [-0.3, 0.3]],
                ],
                0.11,
                false,
            ),
            stroke(
                vec![
                    vec![[0.14, 0.36], [0.36, 0.14]],
                    vec![[-0.14, 0.36], [-0.36, 0.14]],
                    vec![[0.3, 0.3], [0.42, 0.42]],
                    vec![[-0.3, 0.3], [-0.42, 0.42]],
                ],
                STROKE,
                false,
            ),
        ],
        "sprint" => vec![
            fill(vec![moved(ellipse([0.1, 0.1]), [0.16, -0.36])]),
            stroke(
                vec![
                    vec![[0.08, -0.18], [-0.06, 0.1], [0.14, 0.24], [0.06, 0.46]],
                    vec![[-0.06, 0.1], [-0.18, 0.3], [-0.42, 0.32]],
                ],
                0.105,
                false,
            ),
            stroke(
                vec![
                    vec![
                        [-0.24, -0.02],
                        [-0.12, -0.2],
                        [0.08, -0.18],
                        [0.22, 0.0],
                        [0.38, -0.04],
                    ],
                    vec![[-0.48, -0.2], [-0.3, -0.2]],
                    vec![[-0.5, 0.0], [-0.34, 0.0]],
                ],
                STROKE,
                false,
            ),
        ],
        "zoom" => {
            let mut parts = ring([0.25, 0.25], [-0.08, -0.08], 0.1);
            parts.push(stroke(vec![vec![[0.15, 0.15], [0.42, 0.42]]], 0.14, false));
            parts
        }
        "freelook" => {
            let mut parts = ring([0.46, 0.28], [0.0, 0.0], STROKE);
            parts.push(fill(vec![ellipse([0.14, 0.14])]));
            parts
        }
        "fullbright" => {
            let rays = (0..8)
                .map(|ray| f64::from(ray) / 8.0 * TAU)
                .map(|angle| {
                    [0.3, 0.44]
                        .map(|far| [angle.cos() * far, angle.sin() * far])
                        .to_vec()
                })
                .collect();
            vec![fill(vec![ellipse([0.2, 0.2])]), stroke(rays, STROKE, false)]
        }
        "coordinates" => vec![fill(vec![
            pin(),
            moved(ellipse([0.12, 0.12]), [0.0, -0.12]),
        ])],
        "hitbox" => vec![stroke(
            vec![
                vec![
                    [-0.4, -0.18],
                    [0.14, -0.18],
                    [0.14, 0.42],
                    [-0.4, 0.42],
                    [-0.4, -0.18],
                ],
                vec![[-0.4, -0.18], [-0.14, -0.42], [0.4, -0.42], [0.14, -0.18]],
                vec![[0.4, -0.42], [0.4, 0.18], [0.14, 0.42]],
            ],
            STROKE,
            false,
        )],
        "reach" => vec![stroke(
            vec![
                vec![[-0.44, 0.0], [0.44, 0.0]],
                vec![[-0.26, -0.18], [-0.44, 0.0], [-0.26, 0.18]],
                vec![[0.26, -0.18], [0.44, 0.0], [0.26, 0.18]],
            ],
            STROKE,
            false,
        )],
        "minimap" => vec![stroke(
            vec![
                vec![
                    [-0.42, -0.26],
                    [-0.14, -0.38],
                    [0.14, -0.26],
                    [0.42, -0.38],
                    [0.42, 0.26],
                    [0.14, 0.38],
                    [-0.14, 0.26],
                    [-0.42, 0.38],
                    [-0.42, -0.26],
                ],
                vec![[-0.14, -0.38], [-0.14, 0.26]],
                vec![[0.14, -0.26], [0.14, 0.38]],
            ],
            STROKE,
            false,
        )],
        _ => Vec::new(),
    }
}

pub fn gear() -> Value {
    let mut outline = Points::new();
    for tooth in 0..8 {
        let middle = f64::from(tooth) / 8.0 * TAU;
        for (radius, turn) in [(0.32, -0.26), (0.46, -0.17), (0.46, 0.17), (0.32, 0.26)] {
            let angle: f64 = middle + turn;
            outline.push([angle.cos() * radius, angle.sin() * radius]);
        }
    }
    fill(vec![outline, ellipse([0.15, 0.15])])
}

pub fn cross() -> Value {
    stroke(
        vec![
            vec![[-0.27, -0.27], [0.27, 0.27]],
            vec![[-0.27, 0.27], [0.27, -0.27]],
        ],
        0.12,
        false,
    )
}

pub fn back() -> Value {
    stroke(
        vec![vec![[0.14, -0.3], [-0.16, 0.0], [0.14, 0.3]]],
        0.12,
        false,
    )
}

/// The player's arrow on the map, pointing up.
pub fn arrow() -> Value {
    fill(vec![vec![
        [0.0, -0.46],
        [0.34, 0.4],
        [0.0, 0.22],
        [-0.34, 0.4],
    ]])
}

/// The dark rim that keeps the arrow readable over snow.
pub fn arrow_rim() -> Value {
    let mut node = stroke(
        vec![vec![[0.0, -0.46], [0.34, 0.4], [0.0, 0.22], [-0.34, 0.4]]],
        0.26,
        true,
    );
    node["color"] = json!([0.03, 0.03, 0.04, 0.9]);
    node
}

pub fn search() -> Value {
    let mut lens: Points = ellipse([0.27, 0.27])
        .into_iter()
        .map(|[x, y]| [x - 0.08, y - 0.08])
        .collect();
    lens.push(lens[0]);
    let mut node = stroke(vec![lens, vec![[0.12, 0.12], [0.36, 0.36]]], 0.08, false);
    node["color"] = json!(super::DIM);
    node
}
