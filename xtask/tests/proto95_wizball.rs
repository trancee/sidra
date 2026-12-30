//! PROTOTYPE (issue 95, throwaway): replays Wizball #7's vsid dump into the compiled chip and
//! writes the mix and solo stems into `$OUT` for comparing two `fitted.rs` builds.

#[test]
#[ignore]
fn replay_wizball_7() {
    let root = std::path::Path::new("/Users/grosswilerp/Projects/sidra");
    let out = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
    std::fs::create_dir_all(&out).unwrap();
    let rom = |name: &str| std::fs::read(root.join("files/ROM").join(name)).unwrap();
    let roms = sidra_machine::Roms::new(
        &rom("basic.901226-01.bin"),
        &rom("kernal.901227-03.bin"),
        &rom("characters.901225-01.bin"),
    )
    .unwrap();
    let tune = sidra_sidfile::SidFile::parse(&std::fs::read(root.join("files/Wizball.sid")).unwrap()).unwrap();
    let dump = std::fs::read_to_string(root.join(".cache/t2/vsid-dump/Wizball-7.txt")).unwrap();
    let parts: [(&str, &[usize]); 4] = [("mix", &[]), ("v1", &[2, 3]), ("v2", &[1, 3]), ("v3", &[1, 2])];
    for (part, mute) in parts {
        let wav = xtask::t2::replay::render(&roms, &tune, 7, &dump, mute).unwrap();
        std::fs::write(out.join(format!("Wizball-7-sidra-{part}.wav")), wav).unwrap();
    }
}
