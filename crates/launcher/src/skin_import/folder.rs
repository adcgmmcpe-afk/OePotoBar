//! Unpacked skin packs: a `skins.json` beside its textures and `geometry.json`.

use super::{SkinImportError as Error, safe_path};
use serde_json::Value;
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

const CATALOG: &str = "skins.json";
const GEOMETRY: &str = "geometry.json";

/// Packs the skins an unpacked folder declares, or only the one drawn from `texture`.
///
/// Returns `None` when the folder has no catalog or its catalog does not list `texture`, so the
/// file is an ordinary loose skin. Entries whose texture is absent are left out.
pub fn pack_folder(directory: &Path, texture: Option<&str>) -> Result<Option<Vec<u8>>, Error> {
    let limit = render_api::MAX_SKIN_GEOMETRY_SOURCE_BYTES as u64;
    let Some(catalog) = read(&directory.join(CATALOG), limit)? else {
        return Ok(None);
    };
    // A picked texture may sit beside an unrelated catalog, which must not block it.
    let entries = match declared(&catalog) {
        Ok(entries) => entries,
        Err(_) if texture.is_some() => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut skins = Vec::new();
    let mut total = 0;
    for entry in entries {
        let Some(name) = entry.get("texture").and_then(Value::as_str) else {
            continue;
        };
        if texture.is_some_and(|wanted| !name.eq_ignore_ascii_case(wanted)) {
            continue;
        }
        if !safe_path(name) {
            return Err(Error::Archive);
        }
        if !files.iter().any(|(path, _)| path == name) {
            let Some(bytes) = read(&directory.join(name), resource_pack::MAX_PACK_TEXTURE_BYTES)?
            else {
                continue;
            };
            total += bytes.len();
            if total > resource_pack::MAX_ARCHIVE_BYTES {
                return Err(Error::TooLarge);
            }
            files.push((name.to_owned(), bytes));
        }
        skins.push(entry);
    }
    if skins.is_empty() {
        return if texture.is_some() {
            Ok(None)
        } else {
            Err(Error::MissingFile)
        };
    }
    if let Some(geometry) = read(&directory.join(GEOMETRY), limit)? {
        files.push((GEOMETRY.to_owned(), geometry));
    }
    let catalog = serde_json::json!({ "skins": skins }).to_string();
    files.push((CATALOG.to_owned(), catalog.into_bytes()));
    let manifest = serde_json::json!({"modules": [{"type": "skin_pack"}]}).to_string();
    files.push(("manifest.json".to_owned(), manifest.into_bytes()));

    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, bytes) in files {
        archive
            .start_file(path, zip::write::SimpleFileOptions::default())
            .map_err(|_| Error::Archive)?;
        archive.write_all(&bytes).map_err(|_| Error::Archive)?;
    }
    let archive = archive.finish().map_err(|_| Error::Archive)?;
    Ok(Some(archive.into_inner()))
}

/// Lists the entries of a catalog without validating them.
fn declared(catalog: &[u8]) -> Result<Vec<Value>, Error> {
    let catalog: Value = super::json(catalog)?;
    catalog
        .get("skins")
        .and_then(Value::as_array)
        .cloned()
        .ok_or(Error::Metadata)
}

/// Reads one bounded file, or nothing when it does not exist.
fn read(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, Error> {
    let Ok(file) = fs::File::open(path) else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::MissingFile)?;
    if bytes.len() as u64 > limit {
        return Err(Error::TooLarge);
    }
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKINS: &str = r#"{"skins": [
        {"localization_name": "one // not a comment", "geometry": "geometry.cape", "texture": "one.png", "type": "free"},
        {"localization_name": "two", ///LE
         "geometry": "geometry.cape", "texture": "two.png", "type": "free"}, /* gone */
        {"localization_name": "gone", "geometry": "geometry.cape", "texture": "gone.png", "type": "free"}
    ]}"#;

    /// An unpacked pack whose catalog has comments and one missing texture.
    fn folder() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (name, bytes) in [
            (CATALOG, SKINS.as_bytes().to_vec()),
            (GEOMETRY, super::super::tests::geometry("geometry.cape")),
            ("one.png", vec![1]),
            ("two.png", vec![2]),
            ("other.png", vec![3]),
        ] {
            fs::write(folder.path().join(name), bytes).unwrap();
        }
        folder
    }

    fn names(pack: &[u8]) -> Vec<String> {
        let entries = super::super::parse_skin_pack(pack).unwrap();
        assert!(entries.iter().all(|entry| entry.geometry.is_some()));
        entries.into_iter().map(|entry| entry.name).collect()
    }

    #[test]
    fn a_folder_yields_its_present_skins_or_only_the_picked_one() {
        let folder = folder();
        let all = pack_folder(folder.path(), None).unwrap().unwrap();
        assert_eq!(names(&all), ["one // not a comment", "two"]);
        let one = pack_folder(folder.path(), Some("TWO.png"))
            .unwrap()
            .unwrap();
        assert_eq!(names(&one), ["two"]);
    }

    #[test]
    fn unrelated_textures_and_catalogs_stay_loose_skins() {
        let folder = folder();
        assert!(matches!(
            pack_folder(folder.path(), Some("other.png")),
            Ok(None)
        ));
        fs::write(folder.path().join(CATALOG), "not json").unwrap();
        assert!(matches!(
            pack_folder(folder.path(), Some("one.png")),
            Ok(None)
        ));
        assert!(pack_folder(folder.path(), None).is_err());
        fs::remove_file(folder.path().join(CATALOG)).unwrap();
        assert!(matches!(pack_folder(folder.path(), None), Ok(None)));
    }
}
