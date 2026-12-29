//! Hitbox: one retained wireframe per nearby actor. The game moves each box with its actor and
//! hides it behind walls, so this module only looks for new actors a few times a second.

use crate::{
    registry::{HITBOX, hitbox},
    store::{Slot, Store},
};
use mod_api::{
    bindings::cinnabar::extension::player_state::{Actor, read_actors_limited},
    drawing::{
        self,
        api::{
            Anchor, DrawError, EntityAnchor, ErrorCode, Handle, Instance, WidthMode, create,
            create_geometry, observe_entities, remove, update,
        },
        shapes::polyline,
    },
};

/// Seconds between two looks at the actors around the player.
const REFRESH_SECONDS: f32 = 0.15;
/// Drawing calls one refresh may make, well under the host's limit; the rest wait for the next.
const CHANGES: usize = 20;
/// Largest side a box may have, so a broken server value cannot fill the screen.
const MAX_SIDE: f32 = 64.0;

/// A box around an actor's feet: its lowest corner and its size.
type Shape = [[f32; 3]; 2];

struct Outline {
    actor: u64,
    draw: Handle,
    shape: Shape,
}

#[derive(Default)]
pub struct Hitboxes {
    session: (u64, i32),
    /// The unit cube every outline scales.
    cube: Option<Handle>,
    /// Every actor reference held, outlined or not.
    held: Vec<(u64, Handle)>,
    outlines: Vec<Outline>,
    style: Option<([u8; 3], f32)>,
    wait: f32,
}

/// One line through all twelve edges of the unit cube, so each actor costs a single drawing.
const CUBE: [[f32; 3]; 16] = {
    const A: [f32; 3] = [0.0, 0.0, 0.0];
    const B: [f32; 3] = [1.0, 0.0, 0.0];
    const C: [f32; 3] = [1.0, 0.0, 1.0];
    const D: [f32; 3] = [0.0, 0.0, 1.0];
    const E: [f32; 3] = [0.0, 1.0, 0.0];
    const F: [f32; 3] = [1.0, 1.0, 0.0];
    const G: [f32; 3] = [1.0, 1.0, 1.0];
    const H: [f32; 3] = [0.0, 1.0, 1.0];
    [A, B, C, D, A, E, F, B, F, G, C, G, H, D, H, E]
};

/// The actor's box relative to its feet; none when the options hide it. An invisible actor has
/// none, so this never shows more than the game does.
fn shape(actor: &Actor, slot: &Slot) -> Option<Shape> {
    let wanted = if actor.player {
        slot.flag(hitbox::PLAYERS)
    } else {
        slot.flag(hitbox::CREATURES)
    };
    let bounds = actor.boxes.first().filter(|_| wanted && !actor.invisible)?;
    let feet = [actor.position.0, actor.position.1, actor.position.2];
    let low = [bounds.min.0, bounds.min.1, bounds.min.2];
    let high = [bounds.max.0, bounds.max.1, bounds.max.2];
    // Rounded, so an actor's own movement never reads as a new size.
    let round = |value: f32| (value * 64.0).round() / 64.0;
    let from = std::array::from_fn(|axis| round(low[axis] - feet[axis]));
    let size: [f32; 3] = std::array::from_fn(|axis| round(high[axis] - low[axis]));
    size.iter()
        .all(|side| (1.0 / 64.0..=MAX_SIDE).contains(side))
        .then_some([from, size])
}

/// sRGB to the linear colour drawing takes.
fn linear(color: [u8; 3]) -> (f32, f32, f32, f32) {
    let [r, g, b] = color.map(|channel| (f32::from(channel) / 255.0).powf(2.2));
    (r, g, b, 1.0)
}

fn instance(
    cube: Handle,
    entity: Handle,
    [from, size]: Shape,
    (color, width): ([u8; 3], f32),
) -> Instance {
    let mut instance = drawing::instance(
        cube,
        Anchor::Entity(EntityAnchor {
            entity,
            body_rotation: false,
        }),
    );
    instance.transform.translation = (from[0], from[1], from[2]);
    instance.transform.scale = (size[0], size[1], size[2]);
    instance.tint = linear(color);
    instance.width = width;
    instance.width_mode = WidthMode::Pixels;
    instance
}

impl Hitboxes {
    /// Releases what is drawn, a few actors per frame; true once nothing is left.
    pub fn stop(&mut self) -> bool {
        self.style = None;
        self.wait = 0.0;
        self.release(|_| false, &mut { CHANGES })
    }

    pub fn frame(&mut self, seconds: f32, session: (u64, i32), store: &Store) {
        if session != self.session {
            // The game already released what belonged to the previous world.
            *self = Self {
                session,
                ..Self::default()
            };
        }
        self.wait -= seconds;
        if self.wait > 0.0 {
            return;
        }
        self.wait = REFRESH_SECONDS;
        match self.refresh(store.slot(HITBOX)) {
            Err(error) if error.code == ErrorCode::StaleHandle => {
                *self = Self {
                    session,
                    ..Self::default()
                };
            }
            Err(error) if error.code == ErrorCode::BudgetExceeded => {
                self.release(|_| false, &mut { CHANGES });
            }
            _ => {}
        }
    }

    /// Lets go of the actors `keep` refuses, within `left` calls; false when some remain.
    fn release(&mut self, keep: impl Fn(u64) -> bool, left: &mut usize) -> bool {
        let mut done = true;
        let outlines = &mut self.outlines;
        self.held.retain(|&(actor, entity)| {
            if keep(actor) {
                return true;
            }
            if *left < 2 {
                done = false;
                return true;
            }
            if let Some(index) = outlines.iter().position(|outline| outline.actor == actor) {
                let _ = remove(outlines.swap_remove(index).draw);
                *left -= 1;
            }
            let _ = remove(entity);
            *left -= 1;
            false
        });
        done
    }

    fn cube(&mut self) -> Result<Handle, DrawError> {
        if let Some(cube) = self.cube {
            return Ok(cube);
        }
        let mut line = polyline(&CUBE, false, [1.0; 4])?;
        let cube = create_geometry(&line.remove(0))?;
        self.cube = Some(cube);
        Ok(cube)
    }

    fn refresh(&mut self, slot: &Slot) -> Result<(), DrawError> {
        let actors = read_actors_limited(mod_api::MAX_READ_ACTORS as u32).unwrap_or_default();
        let near = |id: u64| actors.iter().find(|actor| actor.actor.runtime_id == id);
        let mut left = CHANGES;
        // Actors that walked away give their references back before new ones are asked for.
        if !self.release(|actor| near(actor).is_some(), &mut left) {
            return Ok(());
        }
        self.held = observe_entities()?
            .iter()
            .map(|entity| (entity.runtime_id, entity.entity))
            .collect();
        let cube = self.cube()?;
        let style = (slot.color(hitbox::COLOR), slot.values[hitbox::WIDTH]);
        let restyled = self.style != Some(style);
        for &(actor, entity) in &self.held {
            if left == 0 {
                return Ok(());
            }
            let shape = near(actor).and_then(|actor| shape(&actor.actor, slot));
            let index = self
                .outlines
                .iter()
                .position(|outline| outline.actor == actor);
            match (index, shape) {
                (Some(index), Some(shape)) => {
                    let outline = &mut self.outlines[index];
                    if outline.shape != shape || restyled {
                        update(outline.draw, &instance(cube, entity, shape, style))?;
                        outline.shape = shape;
                        left -= 1;
                    }
                }
                (Some(index), None) => {
                    remove(self.outlines.swap_remove(index).draw)?;
                    left -= 1;
                }
                (None, Some(shape)) => {
                    self.outlines.push(Outline {
                        actor,
                        draw: create(&instance(cube, entity, shape, style))?,
                        shape,
                    });
                    left -= 1;
                }
                (None, None) => {}
            }
        }
        self.style = Some(style);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::bindings::cinnabar::extension::player_state::Bounds;

    fn actor(player: bool) -> Actor {
        Actor {
            session: 1,
            dimension: 0,
            runtime_id: 7,
            player,
            position: (10.0, 64.0, -3.0),
            boxes: vec![Bounds {
                min: (9.7, 64.0, -3.3),
                max: (10.3, 65.8, -2.7),
            }],
            name: String::new(),
            identifier: String::new(),
            yaw: 0.0,
            pitch: 0.0,
            pickable: true,
            hittable: None,
            look_origin: None,
            look_direction: None,
            invisible: false,
            sneaking: false,
            hurt: false,
            health: None,
        }
    }

    #[test]
    fn an_outline_stands_on_the_actors_feet() {
        let store = Store::default();
        let [from, size] = shape(&actor(true), store.slot(HITBOX)).unwrap();
        assert_eq!(from[1], 0.0);
        for (value, wanted) in from
            .iter()
            .chain(&size)
            .zip([-0.3, 0.0, -0.3, 0.6, 1.8, 0.6])
        {
            assert!((value - wanted).abs() < 0.02, "{value} {wanted}");
        }
    }

    #[test]
    fn options_and_invisibility_hide_outlines() {
        let mut store = Store::default();
        let mut hidden = actor(true);
        hidden.invisible = true;
        assert!(shape(&hidden, store.slot(HITBOX)).is_none());
        store.slot_mut(HITBOX).set(HITBOX, hitbox::PLAYERS, 0.0);
        assert!(shape(&actor(true), store.slot(HITBOX)).is_none());
        assert!(shape(&actor(false), store.slot(HITBOX)).is_some());
    }

    #[test]
    fn the_line_draws_every_cube_edge() {
        let mut edges: Vec<_> = CUBE
            .windows(2)
            .map(|edge| {
                let ends = [edge[0], edge[1]].map(|point| point.map(|axis| axis as u8));
                [ends[0].min(ends[1]), ends[0].max(ends[1])]
            })
            .collect();
        edges.sort_unstable();
        edges.dedup();
        assert_eq!(edges.len(), 12);
        for [a, b] in edges {
            assert_eq!(a.iter().zip(b).filter(|(a, b)| **a != *b).count(), 1);
        }
    }
}
