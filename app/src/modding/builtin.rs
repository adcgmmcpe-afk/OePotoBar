//! The game's own modules. Their program is part of the executable, so they are always present,
//! need no import or permission review, and are absent from the player's mod list.

use mod_host::ModHost;
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::{Arc, LazyLock},
};

/// Built from `examples/mods/modules` by its `build.sh`.
static PROGRAM: LazyLock<(Arc<[u8]>, [u8; 32])> = LazyLock::new(|| {
    let bytes: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/modules.wasm"));
    (Arc::from(bytes), Sha256::digest(bytes).into())
});

/// Names the program beside the player's saved module settings. No such file is ever read.
const LOCATION: &str = "modules/oepotobar.wasm";

/// Starts the modules with exactly the capabilities they declare; a failure leaves the game
/// playable without them.
pub(super) fn load(user_data: &Path) -> Option<ModHost> {
    let path = user_data.join(LOCATION);
    let load = || {
        let bytes = &PROGRAM.0;
        std::fs::create_dir_all(path.parent().expect("module folder"))?;
        let grants = mod_host::declarations_snapshot(bytes)?
            .requested?
            .unwrap_or_default();
        let mut host = ModHost::load_snapshot_with_grants(&path, bytes, grants)?;
        adopt(&mut host);
        anyhow::Ok(host)
    };
    load()
        .inspect_err(|error| bevy::log::warn!("OePotoBar modules unavailable: {error:#}"))
        .ok()
}

/// Gives the game's own modules, however they were started, frames that are never cut short.
/// Joining a world restarts them, and a cut frame would then drop the menu it opens.
pub(super) fn adopt(host: &mut ModHost) {
    if let mod_host::Source::Component(path) = host.source()
        && path.ends_with(LOCATION)
    {
        host.run_whole_frames();
    }
}

/// The embedded program and its digest when `path` names the game's own modules.
pub(super) fn program(path: &Path) -> Option<(Arc<[u8]>, [u8; 32])> {
    path.ends_with(LOCATION).then(|| PROGRAM.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_modules_start_without_any_file_and_reload_as_the_same_program() {
        if PROGRAM.0.is_empty() {
            eprintln!("skipping: run examples/mods/modules/build.sh to embed the modules");
            return;
        }
        let folder = std::env::temp_dir().join(format!("oepotobar-builtin-{}", std::process::id()));
        let host = load(&folder).expect("embedded modules");
        assert!(host.is_active());
        assert!(host.grants().hud && host.grants().controls && host.grants().settings);
        assert!(!folder.join(LOCATION).exists());
        let mod_host::Source::Component(path) = host.source() else {
            panic!("the modules are one component");
        };
        assert_eq!(program(path).unwrap().1, host.source_digest());
        assert!(program(Path::new("mods/other.wasm")).is_none());
        drop(host);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
