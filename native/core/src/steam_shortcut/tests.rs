use super::*;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("peligames-steam-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The file with one program of the person, as Steam writes it.
fn of_the_person() -> Vec<u8> {
    let mut other = blank();
    set(&mut other, "appid", Value::Number(3_000_000_001));
    set(&mut other, "AppName", text(b"Caf\xe9"));
    set(&mut other, "Exe", text("\"/opt/peligames-tools/other\""));
    set(&mut other, "tags", Value::Map(vec![(b"0".to_vec(), text("favorite"))]));
    let list = Value::Map(vec![(b"0".to_vec(), Value::Map(other))]);
    binary::write(&vec![(LIST.into(), list)])
}

fn names(account: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(account.join("grid"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn the_launcher_is_added_moved_and_removed_beside_the_programs_of_the_person() {
    let folder = Folder::new();
    let account = folder.path();
    let path = account.join("shortcuts.vdf");
    let before = of_the_person();
    fs::write(&path, &before).unwrap();

    let command = Path::new("/home/ana/.local/share/PeliGames/peligames");
    write_added(account, command).unwrap();
    let mut file = read(&path).unwrap();
    let shortcuts = list(&mut file).unwrap();
    assert_eq!(shortcuts.len(), 2);
    let ours = launchers(shortcuts).next().unwrap().clone();
    assert!(opens(&ours, command) && !opens(&ours, Path::new("/opt/other/peligames")));
    let id = identifier(&ours).unwrap();
    let artwork = names(account);
    assert_eq!(artwork.len(), 5);
    assert!(artwork.contains(&format!("{id}p.jpg")) && artwork.contains(&format!("{id}.jpg")));

    // The person chose another cover, and then the program moved.
    fs::write(account.join(format!("grid/{id}p.png")), "x").unwrap();
    let place = Path::new("/games/PeliGames-x86_64.AppImage");
    write_added(account, place).unwrap();
    let mut file = read(&path).unwrap();
    let shortcuts = list(&mut file).unwrap();
    assert_eq!(shortcuts.len(), 2, "it is not added again");
    let ours = launchers(shortcuts).next().unwrap();
    assert!(opens(ours, place) && identifier(ours) == Some(id), "its pictures still apply");
    assert_eq!(names(account), artwork);

    write_removed(account).unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(names(account).is_empty());
}

#[test]
fn an_account_without_shortcuts_gets_the_file() {
    let folder = Folder::new();
    write_added(folder.path(), Path::new("/usr/bin/peligames")).unwrap();
    let mut file = read(&folder.path().join("shortcuts.vdf")).unwrap();
    assert_eq!(launchers(list(&mut file).unwrap()).count(), 1);
}

#[test]
fn an_unknown_file_is_never_written() {
    let folder = Folder::new();
    let path = folder.path().join("shortcuts.vdf");
    let known = of_the_person();
    for broken in [&known[..known.len() - 2], b"\x00shortcuts\x00\x07a\x00", b"text"] {
        fs::write(&path, broken).unwrap();
        assert!(write_added(folder.path(), Path::new("/usr/bin/peligames")).is_err());
        assert_eq!(fs::read(&path).unwrap(), broken);
    }
}

#[test]
fn a_game_of_the_launcher_is_not_the_launcher() {
    let mut game = blank();
    set(&mut game, "Exe", text("\"/usr/bin/peligames\""));
    assert!(is_launcher(&game));
    set(&mut game, "LaunchOptions", text("--launch-game 42"));
    assert!(!is_launcher(&game));
}

#[test]
fn the_identifier_is_the_one_steam_calculates() {
    // CRC-32 of the command and the name, with the highest bit.
    assert_eq!(new_identifier(b"\"/usr/bin/peligames\""), CRC_OF_USR_BIN);
}
const CRC_OF_USR_BIN: u32 = 3817567957;
