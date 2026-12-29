//! The game's own module menu, through the same input routing and frame the player uses.
use super::*;
use client_extensions::modding::multi;

fn frame(app: &mut App, playing: bool) {
    app.update();
    app.world_mut()
        .resource_scope(|world, mut runtime: Mut<ModRuntime>| {
            let controls = std::mem::replace(&mut runtime.controls, mod_host::empty_controls());
            let snapshot = mod_host::GameplaySnapshot {
                session: 1,
                dimension: 0,
                eye: mod_host::GameplayVector3 {
                    x: 0.0,
                    y: 71.6,
                    z: 0.0,
                },
                yaw: 0.0,
                pitch: 0.0,
                attack_held: false,
                frame_seconds: 0.016,
            };
            runtime.hosts.begin_frame();
            multi::run_frame(
                &mut runtime.hosts,
                multi::FrameInput {
                    pressed: false,
                    controls: &controls,
                    native_editing: None,
                    previous_cues: &[],
                    player_state: None,
                    world_observation: None,
                    modules: None,
                    fps: None,
                    sidebar: None,
                    chat: &[],
                    chat_events: &[],
                    gameplay_facts: Default::default(),
                },
                |_| (playing.then(|| snapshot.clone()), None),
                |_, error| panic!("{error}"),
            );
            let mut presentation = world.resource_mut::<UiPresentationResource>();
            super::super::super::drive::present_frame_panel(&mut runtime, &mut presentation);
        });
}

/// The menu key opens the menu and the menu stays, also where the game reports no gameplay
/// view, as under a camera the server drives.
#[test]
fn the_menu_key_opens_the_embedded_menu_with_and_without_a_gameplay_view() {
    for playing in [true, false] {
        let folder = tempfile::tempdir().unwrap();
        let Some(host) = super::super::super::builtin::load(folder.path()) else {
            eprintln!("skipping: run examples/mods/modules/build.sh to embed the modules");
            return;
        };
        let (mut app, window) = personal_panel_app(false);
        app.insert_resource(ModRuntime::new(
            host,
            super::super::super::registration::HostMetadata::environment(0),
        ));
        app.world_mut()
            .resource_mut::<UiPresentationResource>()
            .mod_ui_mut()
            .set_mod_panel_open(false);
        for _ in 0..30 {
            frame(&mut app, playing);
        }
        for state in [ButtonState::Pressed, ButtonState::Released] {
            app.world_mut().write_message(KeyboardInput {
                key_code: KeyCode::ShiftRight,
                logical_key: Key::Shift,
                state,
                text: None,
                repeat: false,
                window,
            });
            frame(&mut app, playing);
        }
        for _ in 0..30 {
            frame(&mut app, false);
        }
        let open = app
            .world()
            .resource::<ModRuntime>()
            .hosts
            .host(0)
            .panel_open();
        let shown = app
            .world()
            .resource::<UiPresentationResource>()
            .mod_ui()
            .mod_panel_open();
        assert!(
            open && shown,
            "playing {playing}: open {open}, shown {shown}"
        );
    }
}
