//! Runs the program the game embeds the way the game does: every module on, a world to map, and
//! each page of the menu opened. A trap here would switch the modules off for the player.

#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "The measured costs and a skipped run are read from the test output."
)]

use mod_host::{
    ColumnAnswer, ColumnBudget, ColumnCheck, ColumnRequest, ColumnScheduler, ColumnSource,
    ControlEvent, ControlFrame, GameplaySnapshot, GameplayVector3, ListedColumns, ModHost,
    PlayerStateEffect, PlayerStateItem, PlayerStateSlot, PlayerStateSnapshot, TerrainColumn,
    TerrainColumnList, TerrainColumnParts, TerrainColumnSection, TerrainColumnState,
    TerrainColumnSummary, TerrainPackedStorage, TerrainReadError, TerrainStamp, WorldObservation,
};
use std::{path::Path, time::Instant};

const MODULES: usize = 15;
const FUEL: u64 = 1_000_000;

/// Hills of sixteen blocks in no order, the costliest contents to scan.
struct Hills;

fn stamp() -> TerrainStamp {
    TerrainStamp {
        session: 1,
        dimension: 0,
        registry: 1,
        revision: 1,
    }
}

impl ColumnSource for Hills {
    fn check(&mut self, _: &ColumnRequest, retained: Option<&ColumnAnswer>) -> ColumnCheck {
        match retained {
            Some(_) => ColumnCheck::Current,
            None => ColumnCheck::Stale,
        }
    }

    fn sample(&mut self, request: &ColumnRequest) -> Result<ColumnAnswer, TerrainReadError> {
        Ok(match request {
            ColumnRequest::List(area) => ColumnAnswer::List(ListedColumns {
                content: 1,
                list: TerrainColumnList {
                    session: 1,
                    dimension: 0,
                    columns: (area.min_x..area.max_x)
                        .flat_map(|x| (area.min_z..area.max_z).map(move |z| (x, z)))
                        .map(|(x, z)| TerrainColumnSummary {
                            x,
                            z,
                            revision: 1,
                            complete: true,
                        })
                        .collect(),
                },
            }),
            ColumnRequest::Read(query) => ColumnAnswer::Column(TerrainColumn {
                stamp: stamp(),
                x: query.x,
                z: query.z,
                complete: true,
                sections: (query.min_section.max(-4)..query.max_section.min(5))
                    .map(|y| TerrainColumnSection {
                        y,
                        layers: vec![TerrainPackedStorage {
                            bits: 4,
                            words: (0..512u32).map(|i| i.wrapping_mul(0x9e37_79b1)).collect(),
                            palette: (1..=16).collect(),
                        }],
                    })
                    .collect(),
                state_count: 16,
                states: if query.parts.contains(TerrainColumnParts::STATES) {
                    (1..=16)
                        .map(|runtime_id| TerrainColumnState {
                            runtime_id,
                            identifier: Some("minecraft:stone".into()),
                            canonical_state: None,
                        })
                        .collect()
                } else {
                    Vec::new()
                },
                biomes: Vec::new(),
                block_entity_count: 0,
                block_entities: Vec::new(),
                block_entity_nbt: Vec::new(),
            }),
        })
    }
}

fn worn(damage: u32) -> PlayerStateSlot {
    PlayerStateSlot {
        known: true,
        item: Some(PlayerStateItem {
            identifier: Some("minecraft:diamond_helmet".into()),
            network_id: 6,
            metadata: 0,
            count: 1,
            block: false,
            damage: Some(damage),
            max_durability: Some(363),
        }),
    }
}

struct Game {
    host: ModHost,
    columns: ColumnScheduler,
    frame: u32,
    most: u64,
    last: u64,
    used: u64,
    slowest: f64,
    total: f64,
}

impl Game {
    fn frame(&mut self, pressed: &[&str], events: &[(String, f32)]) {
        self.frame += 1;
        let step = self.frame;
        let host = &mut self.host;
        self.columns
            .refresh(&mut [&mut *host], ColumnBudget::FRAME, &mut Hills);
        host.observe_hud(
            Some(ui::mod_hud::HudViewport {
                width: 960.0,
                height: 540.0,
                scale: 2.0,
            }),
            Default::default(),
        );
        let x = step as f32 * 0.05;
        host.observe_presentation(
            Some(WorldObservation {
                session: 1,
                world: "fixture".into(),
                dimension: 0,
                position: (x, 70.0, 0.0),
                alive: true,
                runtime_id: 1,
            }),
            Some(200.0 + (step % 90) as f32),
            None,
            Vec::new(),
        )
        .unwrap();
        let unknown = PlayerStateSlot {
            known: false,
            item: None,
        };
        let state = PlayerStateSnapshot {
            session: 1,
            dimension: 0,
            selected_slot: Some(0),
            inventory: std::iter::once(worn(step % 300))
                .chain(vec![unknown.clone(); 35])
                .collect(),
            armor: (0..4).map(|slot| worn((step + slot * 50) % 360)).collect(),
            offhand: unknown,
            effects: (1..=8)
                .map(|effect_id| PlayerStateEffect {
                    effect_id,
                    amplifier: 1,
                    remaining_ticks: Some(u64::from(9_000 - step)),
                    ambient: false,
                    particles: true,
                })
                .collect(),
        };
        let open = host.panel_open();
        let held = ["KeyW", "Space", "MouseLeft"];
        let controls = ControlFrame {
            seconds: 0.016,
            focused: true,
            gameplay: !open,
            panel_open: open,
            keys_pressed: pressed.iter().map(|key| (*key).into()).collect(),
            keys_held: held.iter().map(|key| (*key).into()).collect(),
            keys_admitted: Vec::new(),
            events: events
                .iter()
                .map(|(id, value)| ControlEvent {
                    id: id.clone(),
                    value: *value,
                })
                .collect(),
            pointer: Some((300.0, 200.0)),
            wheel: 0.0,
        };
        let view = GameplaySnapshot {
            session: 1,
            dimension: 0,
            eye: GameplayVector3 { x, y: 71.6, z: 0.0 },
            yaw: x,
            pitch: 0.0,
            attack_held: false,
            frame_seconds: 0.016,
        };
        let start = Instant::now();
        host.frame_with_player_state(false, Some(view), Some(state), controls)
            .unwrap_or_else(|error| panic!("{:?} frame {step}, {events:?}: {error:#}", self.last));
        let spent = start.elapsed().as_secs_f64();
        self.total += spent;
        self.slowest = self.slowest.max(spent);
        assert!(
            !host.is_recovering(),
            "out of fuel at frame {step}, {events:?}"
        );
        assert!(host.is_active(), "stopped at frame {step}, {events:?}");
        self.last = host.last_fuel_used();
        self.used += self.last;
        self.most = self.most.max(self.last);
    }

    fn report(&mut self, what: &str) {
        println!(
            "{what}: {} frames, mean {:.4} ms, slowest {:.3} ms, fuel {} at most {}",
            self.frame,
            self.total * 1000.0 / f64::from(self.frame),
            self.slowest * 1000.0,
            self.used / u64::from(self.frame),
            self.most
        );
        assert!(self.most < FUEL * 900, "{what} leaves no margin");
        self.used = 0;
        (self.frame, self.most, self.slowest, self.total) = (0, 0, 0.0, 0.0);
    }

    fn send(&mut self, id: String, value: f32) {
        self.frame(&[], &[(id, value)]);
        for _ in 0..3 {
            self.frame(&[], &[]);
        }
        assert!(self.host.panel_open(), "the menu closed");
    }
}

/// Starts the embedded program with `settings`; none when it was not built.
fn start(name: &str, settings: &str) -> Option<(Game, std::path::PathBuf)> {
    let program =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/modules/modules.wasm");
    let Ok(bytes) = std::fs::read(program) else {
        eprintln!("skipping: run build.sh to build the embedded program");
        return None;
    };
    let folder = std::env::temp_dir().join(format!("oepotobar-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    if !settings.is_empty() {
        std::fs::write(folder.join("oepotobar.settings.json"), settings).unwrap();
    }
    let grants = mod_host::declarations_snapshot(&bytes)
        .unwrap()
        .requested
        .unwrap()
        .unwrap();
    let path = folder.join("oepotobar.wasm");
    let host = ModHost::load_snapshot_with_grants(&path, &bytes, grants).unwrap();
    let game = Game {
        host,
        columns: ColumnScheduler::default(),
        frame: 0,
        most: 0,
        last: 0,
        used: 0,
        slowest: 0.0,
        total: 0.0,
    };
    Some((game, folder))
}

#[test]
fn each_module_alone_stays_cheap() {
    const IDS: [&str; MODULES] = [
        "fps",
        "cps",
        "keystrokes",
        "ping",
        "armor",
        "potions",
        "combo",
        "reach",
        "sprint",
        "zoom",
        "freelook",
        "fullbright",
        "hitbox",
        "minimap",
        "coordinates",
    ];
    for alone in IDS {
        let states: Vec<String> = IDS
            .iter()
            .map(|id| format!("\"{id}\":[{},0,0]", u8::from(*id == alone)))
            .collect();
        let settings = format!("{{\"profiles\":[{{{}}}]}}", states.join(","));
        let Some((mut game, folder)) = start(alone, &settings) else {
            return;
        };
        for _ in 0..800 {
            game.frame(&[], &[]);
        }
        game.report(alone);
        drop(game);
        std::fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn every_module_and_page_runs_within_the_limits_of_the_game() {
    let Some((mut game, folder)) = start("embedded", "") else {
        return;
    };
    for _ in 0..200 {
        game.frame(&[], &[]);
    }
    game.report("as installed");
    game.frame(&["ShiftRight"], &[]);
    game.frame(&[], &[]);
    assert!(game.host.panel_open(), "the menu key opens the menu");
    for module in 0..MODULES {
        game.send(format!("on.{module}"), 1.0);
    }
    for module in 0..MODULES {
        game.send(format!("choices.{module}"), 1.0);
        for choice in 0..9 {
            game.send(format!("choice.{choice}"), 1.0);
            // A key choice waits for a key; Escape keeps the old one.
            game.frame(&["Escape"], &[]);
        }
        game.send("reset".into(), 1.0);
        game.send("back".into(), 1.0);
    }
    for page in [
        "filter.2",
        "filter.0",
        "settings",
        "new",
        "waypoints",
        "mark",
        "modules",
    ] {
        game.send(page.into(), 1.0);
    }
    // As much to save as there can be, then the wait before it is saved.
    for _ in 0..5 {
        game.send("new".into(), 1.0);
        game.send("mark".into(), 1.0);
    }
    for _ in 0..60 {
        game.frame(&[], &[]);
    }
    game.send("profile.0".into(), 1.0);
    game.send("place".into(), 1.0);
    game.send("home".into(), 1.0);
    game.report("menu");
    game.frame(&[], &[("done".into(), 1.0)]);
    for _ in 0..10 {
        game.frame(&[], &[]);
    }
    assert!(!game.host.panel_open());
    for _ in 0..3000 {
        game.frame(&[], &[]);
    }
    game.report("every module on");
    drop(game);
    let saved = std::fs::read_to_string(folder.join("oepotobar.settings.json")).unwrap();
    assert!(saved.contains("Principal"));
    let (mut game, again) = start("embedded", "").unwrap();
    assert_eq!(folder, again);
    for _ in 0..200 {
        game.frame(&[], &[]);
    }
    game.report("started again");
    drop(game);
    std::fs::remove_dir_all(folder).unwrap();
}
