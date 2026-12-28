//! Keep every launchable study file compatible with the study catalog.
#[test]
fn study_files_open_and_render() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("experiments/studies");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "ron") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let setup = studies::Setup::read(&text)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let frame = setup.frame().unwrap();
        assert!(!frame.series.is_empty());
        assert!(frame.image.linear().iter().all(|p| p.is_finite()));
        assert_eq!(
            setup,
            studies::Setup::read(&setup.write().unwrap()).unwrap()
        );
        count += 1;
    }
    assert!(count > 0);
}
