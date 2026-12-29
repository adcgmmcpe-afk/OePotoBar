use super::{
    super::tests::{layout, native_fixture},
    *,
};

#[test]
fn a_png_listed_by_the_pack_beside_it_wears_the_declared_model() {
    let layout = layout();
    native_fixture(&layout);
    let mut view = load(&layout, &LocalPlayerSkin::generated_default("fixture"));
    let folder = layout.user_data_root.join("unpacked");
    fs::create_dir_all(&folder).unwrap();
    for name in ["one.png", "two.png", "loose.png"] {
        let shade = name.as_bytes()[0];
        image::RgbaImage::from_pixel(64, 64, image::Rgba([shade, 0, 0, 255]))
            .save(folder.join(name))
            .unwrap();
    }
    fs::write(
        folder.join("skins.json"),
        r#"{"skins": [ // hand-written
            {"localization_name": "One", "geometry": "geometry.cape", "texture": "one.png", "type": "free"},
            {"localization_name": "Two", "geometry": "geometry.cape", "texture": "two.png", "type": "free"},
            {"localization_name": "Gone", "geometry": "geometry.cape", "texture": "gone.png", "type": "free"}
        ]}"#,
    )
    .unwrap();
    let cube = r#""cubes":[{"origin":[-5,8,3],"size":[10,16,1],"uv":[0,0]}]"#;
    fs::write(
        folder.join("geometry.json"),
        format!(
            r#"{{"format_version":"1.8.0",
            "geometry.other":{{"bones":[{{"name":"body",{cube}}}]}},
            "geometry.cape":{{"bones":[{{"name":"body"}},{{"name":"cape","parent":"body",{cube}}}]}}}}"#
        ),
    )
    .unwrap();

    import(&layout, &mut view, &folder.join("one.png")).unwrap();
    let selected = view.selected_skin().unwrap();
    assert_eq!(
        (selected.name.as_str(), selected.model),
        ("One", SkinModel::Custom)
    );
    let imported = |view: &DressingRoomView| view.skins.iter().filter(|s| s.imported).count();
    assert_eq!(imported(&view), 1);
    let upload = LocalPlayerSkin::load(&layout, "fixture")
        .to_client_skin()
        .geometry
        .unwrap();
    assert!(upload.resource_patch.contains("geometry.cape"));

    import(&layout, &mut view, &folder.join("loose.png")).unwrap();
    assert_eq!(view.selected_skin().unwrap().model, SkinModel::Classic);
    import(&layout, &mut view, &folder.join("skins.json")).unwrap();
    assert_eq!(imported(&view), 3);
}
