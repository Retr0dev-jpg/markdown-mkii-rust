use std::fs;

use tempfile::TempDir;

use super::*;

const PASSWORD: &str = "una frase lunga";

fn open() -> (TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("notes.mkii")).unwrap();
    (dir, store)
}

fn add(store: &mut Store, text: &str) -> Note {
    store.create(&NewNote { text: text.into(), ..Default::default() }).unwrap()
}

fn ids(notes: &[&Note]) -> Vec<String> {
    notes.iter().map(|n| n.id.clone()).collect()
}

fn found(store: &Store, query: &str) -> Vec<String> {
    store.search(query, 50).unwrap().into_iter().map(|h| h.id).collect()
}

/// Everything the archive has on disk, as bytes.
fn disk(store: &Store) -> Vec<u8> {
    let mut all = Vec::new();
    for entry in fs::read_dir(store.path().parent().unwrap()).unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|e| e == "mkii-shm") {
            all.extend(fs::read(path).unwrap());
        }
    }
    all
}

fn on_disk(store: &Store, text: &str) -> bool {
    disk(store).windows(text.len()).any(|w| w == text.as_bytes())
}

/// Pretends the last save of a note happened a while ago.
fn age(store: &Store, note: &Note, minutes: i64) {
    store.db.execute("UPDATE note SET updated = updated - ?2 WHERE uid = ?1", params![note.id, minutes * 60_000]).unwrap();
    store.db.execute("UPDATE version SET at = at - ?1", [minutes * 60_000]).unwrap();
}

#[test]
fn new_notes_left_blank_go_away_at_the_next_start() {
    let (dir, mut store) = open();
    for text in ["", "# ", "#\n\n"] {
        add(&mut store, text);
    }
    let written = add(&mut store, "# a");
    let favorite = add(&mut store, "# ");
    store.patch(&ids(&[&favorite]), &Patch { favorite: Some(true), ..Default::default() }).unwrap();
    let erased = add(&mut store, "# Prima");
    age(&store, &erased, 60);
    store.save(&erased.id, erased.rev, "").unwrap();
    drop(store);
    let store = Store::open(&dir.path().join("notes.mkii")).unwrap();
    let mut left: Vec<String> = store.catalog().unwrap().into_iter().map(|n| n.id).collect();
    let mut wanted = ids(&[&written, &favorite, &erased]);
    left.sort();
    wanted.sort();
    assert_eq!(left, wanted, "the note that was erased keeps its versions");
}

#[test]
fn notes_survive_reopening() {
    let (dir, mut store) = open();
    let n = add(&mut store, "# Viaggio\n\nPrenotare il treno #casa");
    assert_eq!((n.title.as_str(), n.excerpt.as_str(), n.rev), ("Viaggio", "Prenotare il treno #casa", 1));
    let saved = store.save(&n.id, n.rev, "# Viaggio a Roma\n\nFatto").unwrap();
    drop(store);
    let store = Store::open(&dir.path().join("notes.mkii")).unwrap();
    assert_eq!(store.catalog().unwrap(), std::slice::from_ref(&saved));
    assert_eq!(store.read(&n.id).unwrap().text, "# Viaggio a Roma\n\nFatto");
    assert!(saved.tags.is_empty());
}

#[test]
fn a_stale_save_is_refused_and_changes_nothing() {
    let (_dir, mut store) = open();
    let n = add(&mut store, "uno");
    store.save(&n.id, n.rev, "due").unwrap();
    assert!(matches!(store.save(&n.id, n.rev, "tre"), Err(Error::Conflict)));
    assert_eq!(store.read(&n.id).unwrap().text, "due");
    assert!(matches!(store.save("manca", 1, "x"), Err(Error::NotFound)));
}

#[test]
fn saving_the_same_text_is_not_a_change() {
    let (_dir, mut store) = open();
    let n = add(&mut store, "uno");
    assert_eq!(store.save(&n.id, n.rev, "uno").unwrap(), n);
}

#[test]
fn versions_are_spaced_and_restoring_loses_nothing() {
    let (_dir, mut store) = open();
    let n = add(&mut store, "primo");
    let n = store.save(&n.id, n.rev, "secondo").unwrap();
    let n = store.save(&n.id, n.rev, "terzo").unwrap();
    assert_eq!(store.versions(&n.id).unwrap().len(), 1, "quick edits share one version");
    age(&store, &n, 20);
    let n = store.save(&n.id, n.rev, "quarto").unwrap();
    let versions = store.versions(&n.id).unwrap();
    let texts: Vec<_> = versions.iter().map(|v| store.version_text(&n.id, v.id).unwrap()).collect();
    assert!(texts.contains(&"primo".to_owned()), "{texts:?}");

    let first = versions.last().unwrap().id;
    let restored = store.restore_version(&n.id, first).unwrap();
    assert_eq!(restored.text, "primo");
    let after: Vec<_> = store.versions(&n.id).unwrap().iter().map(|v| store.version_text(&n.id, v.id).unwrap()).collect();
    assert!(after.contains(&"quarto".to_owned()), "{after:?}");
}

#[test]
fn versions_of_another_note_cannot_be_read() {
    let (_dir, mut store) = open();
    let a = add(&mut store, "a");
    store.save(&a.id, a.rev, "aa").unwrap();
    let b = add(&mut store, "b");
    let v = store.versions(&a.id).unwrap()[0].id;
    assert!(matches!(store.version_text(&b.id, v), Err(Error::NotFound)));
}

#[test]
fn only_the_latest_versions_are_kept() {
    let (_dir, mut store) = open();
    let mut n = add(&mut store, "0");
    for i in 1..=60 {
        age(&store, &n, 20);
        n = store.save(&n.id, n.rev, &format!("testo {i}")).unwrap();
    }
    assert_eq!(store.versions(&n.id).unwrap().len() as i64, VERSIONS_KEPT);
}

#[test]
fn search_finds_prefixes_and_accents_everywhere() {
    let (_dir, mut store) = open();
    let a = add(&mut store, "# Città\n\nUna passeggiata lungo il fiume");
    let b = add(&mut store, "# Altro\n\nLa citta nel testo #urgente");
    assert_eq!(found(&store, "citta"), ids(&[&a, &b]), "the title counts more than the text");
    assert_eq!(found(&store, "passeg"), ids(&[&a]));
    assert_eq!(found(&store, "#urgente"), ids(&[&b]));
    assert_eq!(found(&store, "\"*()- "), Vec::<String>::new());
    assert_eq!(found(&store, "fiume OR altro"), Vec::<String>::new(), "operators are plain words");
    assert!(store.search("fiume", 5).unwrap()[0].snippet.contains("lungo il fiume"));
    store.patch(&ids(&[&a]), &Patch { state: Some(State::Trash), ..Default::default() }).unwrap();
    assert_eq!(found(&store, "fiume"), Vec::<String>::new());
    store.save(&b.id, store.note(&b.id).unwrap().rev, "nuovo").unwrap();
    assert_eq!(found(&store, "citta"), Vec::<String>::new());
}

#[test]
fn categories_and_tags_are_shared_between_notes() {
    let (_dir, mut store) = open();
    let a = add(&mut store, "# A\n\n#viaggi e altro");
    let b = add(&mut store, "# B");
    let both = ids(&[&a, &b]);
    let patch = Patch { category: Some("Casa".into()), add_tags: Some(vec!["#Da Fare".into(), "viaggi".into()]), ..Default::default() };
    let notes = store.patch(&both, &patch).unwrap();
    assert!(notes.iter().all(|n| n.category == "Casa" && n.tags == ["da-fare", "viaggi"]));
    assert_eq!(store.patch(&both[1..], &Patch { category: Some(" CASA ".into()), ..Default::default() }).unwrap()[0].category, "Casa");

    store.rename_tag("viaggi", "treni").unwrap();
    assert_eq!(store.read(&a.id).unwrap().text, "# A\n\n#treni e altro");
    assert_eq!(store.note(&a.id).unwrap().tags, ["da-fare", "treni"]);
    assert_eq!(store.note(&b.id).unwrap().tags, ["da-fare", "treni"]);
    assert_eq!(found(&store, "treni").len(), 2);

    store.rename_tag("treni", "").unwrap();
    assert_eq!(store.read(&a.id).unwrap().text, "# A\n\ntreni e altro");
    assert_eq!(store.note(&a.id).unwrap().tags, ["da-fare"]);

    store.rename_category("Casa", "casa").unwrap();
    assert!(store.catalog().unwrap().iter().all(|n| n.category == "casa"));
    store.rename_category("casa", "").unwrap();
    assert!(store.catalog().unwrap().iter().all(|n| n.category.is_empty()));
}

#[test]
fn links_go_both_ways() {
    let (_dir, mut store) = open();
    let a = add(&mut store, "# Uno\n\nVedi [[Due]] e [[Manca]]");
    let b = add(&mut store, "# due");
    let links = store.links(&a.id).unwrap();
    assert_eq!(links.out, [NoteRef { title: "Due".into(), id: Some(b.id.clone()) }, NoteRef { title: "Manca".into(), id: None }]);
    assert_eq!(store.links(&b.id).unwrap().back, [NoteRef { title: "Uno".into(), id: Some(a.id) }]);
}

#[test]
fn only_the_trash_can_be_emptied() {
    let (_dir, mut store) = open();
    let a = add(&mut store, "# Parola segretissima");
    let both = ids(&[&a]);
    assert!(store.delete(&both).is_err());
    store.patch(&both, &Patch { state: Some(State::Trash), ..Default::default() }).unwrap();
    store.delete(&both).unwrap();
    assert!(store.catalog().unwrap().is_empty());
    assert!(!on_disk(&store, "segretissima"), "deleted text is gone from the disk");
}

#[test]
fn duplicating_keeps_details_and_changes_the_title() {
    let (_dir, mut store) = open();
    let a = store
        .create(&NewNote {
            text: "# Uno\n\ntesto #x".into(),
            category: Some("Casa".into()),
            tags: Some(vec!["y".into()]),
            ..Default::default()
        })
        .unwrap();
    let b = store.duplicate(&a.id, "Uno (copia)").unwrap();
    assert_eq!((b.title.as_str(), b.category.as_str()), ("Uno (copia)", "Casa"));
    assert_eq!((b.tags, b.inline_tags), (vec!["x".to_owned(), "y".to_owned()], vec!["x".to_owned()]));
    assert_eq!(store.read(&b.id).unwrap().text, "# Uno (copia)\n\ntesto #x");
}

#[test]
fn protected_text_never_stays_on_disk() {
    let (_dir, mut store) = open();
    let n = add(&mut store, "# Banca\n\nprimasegreta #conti [[Collegata]]");
    let n = store.save(&n.id, n.rev, "# Banca\n\nsecondasegreta #conti").unwrap();
    let link = store.attach(&n.id, "estratto-nascosto.txt", b"contenutoallegato").unwrap();
    let n = store.save(&n.id, n.rev, &format!("# Banca\n\nsecondasegreta #conti {link}")).unwrap();
    let words = ["primasegreta", "secondasegreta", "contenutoallegato", "estratto-nascosto", "conti", "collegata"];
    assert!(words.iter().any(|w| on_disk(&store, w)));

    assert!(matches!(store.protect(&ids(&[&n]), true), Err(Error::Locked)));
    store.setup_vault(PASSWORD, "").unwrap();
    let sealed = store.protect(&ids(&[&n]), true).unwrap().remove(0);
    for word in words {
        assert!(!on_disk(&store, word), "{word}");
    }
    assert!(sealed.protected && sealed.title == "Banca" && sealed.excerpt.is_empty() && sealed.tags.is_empty());
    assert_eq!(found(&store, "secondasegreta"), ids(&[&n]), "readable while unlocked");

    store.lock();
    assert!(matches!(store.read(&n.id), Err(Error::Locked)));
    assert!(matches!(store.save(&n.id, sealed.rev, "x"), Err(Error::Locked)));
    assert_eq!(found(&store, "secondasegreta"), Vec::<String>::new());
    let version = store.versions(&n.id).unwrap()[0].id;
    assert!(matches!(store.version_text(&n.id, version), Err(Error::Locked)));

    assert!(matches!(store.unlock("sbagliata del tutto"), Err(Error::WrongSecret)));
    store.unlock(PASSWORD).unwrap();
    assert_eq!(store.version_text(&n.id, version).unwrap(), "# Banca\n\nprimasegreta #conti [[Collegata]]");
    let text = store.read(&n.id).unwrap().text;
    let file = crate::markdown::facts(&text).files.remove(0);
    assert_eq!(
        store.file(&file).unwrap(),
        (FileInfo { name: "estratto-nascosto.txt".into(), mime: "application/octet-stream".into() }, b"contenutoallegato".to_vec())
    );

    let saved = store.save(&n.id, sealed.rev, &text.replace("seconda", "terza")).unwrap();
    assert!(!on_disk(&store, "terzasegreta"));
    let opened = store.protect(&ids(&[&saved]), false).unwrap().remove(0);
    assert_eq!(opened.tags, ["conti"]);
    assert_eq!(found(&store, "terzasegreta"), ids(&[&n]));
    let text = store.read(&n.id).unwrap().text;
    let file = crate::markdown::facts(&text).files.remove(0);
    store.lock();
    assert_eq!(store.file(&file).unwrap().1, b"contenutoallegato");
}

#[test]
fn a_shared_attachment_stays_readable_in_the_other_note() {
    let (_dir, mut store) = open();
    let a = add(&mut store, "# A");
    let link = store.attach(&a.id, "foto.png", &[0x89, b'P', b'N', b'G', 1]).unwrap();
    assert!(link.starts_with("![foto.png](attachment:"));
    let a = store.save(&a.id, a.rev, &format!("# A\n\n{link}")).unwrap();
    let b = add(&mut store, &format!("# B\n\n{link}"));
    store.setup_vault(PASSWORD, "").unwrap();
    store.protect(&ids(&[&a]), true).unwrap();
    store.lock();
    let file = crate::markdown::facts(&store.read(&b.id).unwrap().text).files.remove(0);
    assert!(store.file_available(&file));
}

#[test]
fn hidden_details_come_back_only_when_unlocked() {
    let (dir, mut store) = open();
    store.setup_vault(PASSWORD, "").unwrap();
    let n = store
        .create(&NewNote {
            text: "# Titoloriservato\n\ncorpo".into(),
            category: Some("Categoriariservata".into()),
            tags: Some(vec!["tagriservato".into()]),
            protected: Some(true),
            ..Default::default()
        })
        .unwrap();
    store.set_hide_details(true).unwrap();
    for word in ["Titoloriservato", "titoloriservato", "Categoriariservata", "tagriservato"] {
        assert!(!on_disk(&store, word), "{word}");
    }
    assert_eq!(store.note(&n.id).unwrap().title, "Titoloriservato");
    store.rename_tag("tagriservato", "nuovotag").unwrap();
    store.rename_category("Categoriariservata", "Nuova").unwrap();
    store.patch(&ids(&[&n]), &Patch { add_tags: Some(vec!["altro".into()]), ..Default::default() }).unwrap();
    let rev = store.note(&n.id).unwrap().rev;
    let n = store.save(&n.id, rev, "# Cambiato\n\ncorpo").unwrap();
    assert_eq!((n.title.as_str(), n.category.as_str()), ("Cambiato", "Nuova"));
    assert_eq!(store.find_title("cambiato").unwrap(), Some(n.id.clone()));

    drop(store);
    let mut store = Store::open(&dir.path().join("notes.mkii")).unwrap();
    let locked = store.note(&n.id).unwrap();
    assert!(locked.hidden && locked.title.is_empty() && locked.category.is_empty() && locked.tags.is_empty());
    assert!(matches!(store.patch(&ids(&[&n]), &Patch { category: Some("x".into()), ..Default::default() }), Err(Error::Locked)));
    assert!(store.patch(&ids(&[&n]), &Patch { favorite: Some(true), ..Default::default() }).unwrap()[0].favorite);

    store.unlock(PASSWORD).unwrap();
    store.set_hide_details(false).unwrap();
    store.lock();
    let shown = store.note(&n.id).unwrap();
    assert_eq!((shown.title.as_str(), shown.tags.as_slice()), ("Cambiato", ["altro".to_owned(), "nuovotag".to_owned()].as_slice()));
}

#[test]
fn the_vault_opens_in_every_declared_way_and_no_other() {
    let (_dir, mut store) = open();
    assert!(matches!(store.setup_vault("corta", ""), Err(Error::WeakPassword)));
    assert!(matches!(store.unlock(PASSWORD), Err(Error::NoVault)));
    let code = store.setup_vault(PASSWORD, "").unwrap();
    assert!(matches!(store.setup_vault(PASSWORD, ""), Err(Error::VaultExists)));
    let n = store.create(&NewNote { text: "segreto".into(), protected: Some(true), ..Default::default() }).unwrap();

    store.change_password(PASSWORD, "un'altra frase lunga", "").unwrap();
    store.lock();
    assert!(matches!(store.unlock(PASSWORD), Err(Error::WrongSecret)));
    let next = store.recover(&code.to_lowercase(), PASSWORD, "").unwrap();
    assert_eq!(store.read(&n.id).unwrap().text, "segreto");
    store.lock();
    assert!(matches!(store.recover(&code, "una terza frase", ""), Err(Error::WrongSecret)), "a used code stops working");
    assert!(!store.vault_status().unwrap().unlocked);
    store.unlock(PASSWORD).unwrap();
    let last = store.new_recovery_code(PASSWORD).unwrap();
    assert_ne!(*next, *last);

    let device = store.enable_device().unwrap();
    store.lock();
    assert!(store.vault_status().unwrap().device);
    assert!(matches!(store.unlock_device("AAAA"), Err(Error::WrongSecret)));
    store.unlock_device(&device).unwrap();
    store.disable_device().unwrap();
    store.lock();
    assert!(store.unlock_device(&device).is_err());
}

#[test]
fn the_hint_is_readable_while_locked_and_never_holds_the_password() {
    let (_dir, mut store) = open();
    assert!(matches!(store.setup_vault(PASSWORD, "la mia è Una Frase lunga, ecco"), Err(Error::HintReveals)));
    assert!(matches!(store.setup_vault(PASSWORD, "frase  lunga"), Err(Error::HintReveals)), "a piece of the password");
    store.setup_vault(PASSWORD, "").unwrap();
    assert!(!meta_get(&store.db, "vault").unwrap().unwrap().contains("hint"), "without a hint the record is the one of 0.1.0");
    assert!(!store.vault_status().unwrap().hint);

    store.lock();
    assert!(matches!(store.set_hint("sbagliata del tutto", "altro"), Err(Error::WrongSecret)));
    assert!(matches!(store.set_hint(PASSWORD, &"x".repeat(vault::MAX_HINT + 1)), Err(Error::Invalid(_))));
    store.set_hint(PASSWORD, "  quella   del quaderno ").unwrap();
    assert!(store.vault_status().unwrap().hint && !store.vault_status().unwrap().unlocked);
    assert_eq!(store.hint().unwrap().as_deref(), Some("quella del quaderno"));

    store.change_password(PASSWORD, "un'altra frase lunga", "").unwrap();
    assert_eq!(store.hint().unwrap(), None, "the hint of the old password goes with it");
    let code = store.new_recovery_code("un'altra frase lunga").unwrap();
    store.recover(&code, PASSWORD, "sul quaderno blu").unwrap();
    assert_eq!(store.hint().unwrap().as_deref(), Some("sul quaderno blu"));
    store.set_hint(PASSWORD, " ").unwrap();
    assert!(!store.vault_status().unwrap().hint);
}

#[test]
fn removing_the_password_gives_every_note_back_in_the_clear() {
    let (_dir, mut store) = open();
    store.setup_vault(PASSWORD, "sul quaderno").unwrap();
    let plain = add(&mut store, "# Aperta");
    let n = add(&mut store, "# Banca\n\nprimasegreta #conti");
    age(&store, &n, 60);
    let n = store.save(&n.id, n.rev, "# Banca\n\nsecondasegreta #conti").unwrap();
    let link = store.attach(&n.id, "estratto.txt", b"contenutoallegato").unwrap();
    let n = store.save(&n.id, n.rev, &format!("# Banca\n\nsecondasegreta #conti {link}")).unwrap();
    let gone = add(&mut store, "# Buttata\n\ntesto");
    store.patch(&ids(&[&gone]), &Patch { state: Some(State::Trash), ..Default::default() }).unwrap();
    store.protect(&ids(&[&n, &gone]), true).unwrap();
    store.set_hide_details(true).unwrap();
    // An open note that points to the encrypted attachment of another.
    let sealed = crate::markdown::facts(&store.read(&n.id).unwrap().text).files.remove(0);
    let borrower = add(&mut store, &format!("# Prestito\n\n[x]({}{sealed})", crate::markdown::FILE_SCHEME));
    let device = store.enable_device().unwrap();
    store.lock();
    assert!(!store.file_available(&sealed));

    assert!(matches!(store.remove_vault("sbagliata del tutto"), Err(Error::WrongSecret)));
    assert!(store.note(&n.id).unwrap().protected, "a wrong password changes nothing");
    store.remove_vault(PASSWORD).unwrap();

    let status = store.vault_status().unwrap();
    assert!(!status.configured && !status.unlocked && !status.device && !status.hint && !status.hide_details);
    assert!(matches!(store.unlock(PASSWORD), Err(Error::NoVault)));
    assert!(store.unlock_device(&device).is_err());
    let open = store.read(&n.id).unwrap();
    assert!(!open.note.protected && !open.note.hidden);
    assert_eq!((open.note.title.as_str(), open.note.tags.as_slice()), ("Banca", ["conti".to_owned()].as_slice()));
    let file = crate::markdown::facts(&open.text).files.remove(0);
    assert_eq!(store.file(&file).unwrap().1, b"contenutoallegato");
    assert_eq!(store.file(&sealed).unwrap().1, b"contenutoallegato", "the one the open note points to");
    assert_eq!(store.note(&gone.id).unwrap().title, "Buttata");
    assert_eq!(found(&store, "secondasegreta"), ids(&[&n]));
    let versions = store.versions(&n.id).unwrap();
    assert!(versions.iter().any(|v| store.version_text(&n.id, v.id).unwrap().contains("primasegreta")));
    let left: i64 = store
        .db
        .query_row(
            "SELECT (SELECT count(*) FROM note WHERE protected = 1 OR sealed IS NOT NULL OR details IS NOT NULL)
                  + (SELECT count(*) FROM file WHERE protected = 1) + (SELECT count(*) FROM version WHERE sealed IS NOT NULL)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
    assert_eq!(store.read(&plain.id).unwrap().text, "# Aperta");
    assert!(store.read(&borrower.id).is_ok());

    store.setup_vault("un'altra frase lunga", "").unwrap();
    assert!(store.vault_status().unwrap().configured);
}

#[test]
fn one_damaged_note_does_not_close_the_others() {
    let (_dir, mut store) = open();
    store.setup_vault(PASSWORD, "").unwrap();
    let protected = |text: &str| NewNote { text: text.into(), protected: Some(true), ..Default::default() };
    let a = store.create(&protected("# A\n\nparola")).unwrap();
    let b = store.create(&protected("# B\n\nparola")).unwrap();
    store.set_hide_details(true).unwrap();
    store.db.execute("UPDATE note SET sealed = zeroblob(400), details = zeroblob(400) WHERE uid = ?1", [&a.id]).unwrap();
    store.lock();
    store.unlock(PASSWORD).unwrap();
    assert!(matches!(store.read(&a.id), Err(Error::Damaged)));
    assert_eq!(store.read(&b.id).unwrap().text, "# B\n\nparola");
    assert_eq!(found(&store, "parola"), ids(&[&b]));
    assert!(store.links(&b.id).is_ok(), "links skip the damaged note");
}

#[test]
fn a_swapped_record_is_detected() {
    let (_dir, mut store) = open();
    store.setup_vault(PASSWORD, "").unwrap();
    let a = store.create(&NewNote { text: "a".into(), protected: Some(true), ..Default::default() }).unwrap();
    let b = store.create(&NewNote { text: "b".into(), protected: Some(true), ..Default::default() }).unwrap();
    store.db.execute("UPDATE note SET sealed = (SELECT sealed FROM note WHERE uid = ?2) WHERE uid = ?1", [&a.id, &b.id]).unwrap();
    assert!(matches!(store.read(&a.id), Err(Error::Damaged)));
}

#[test]
fn a_backup_restores_everything_except_the_device_key() {
    let (dir, mut store) = open();
    store.setup_vault(PASSWORD, "").unwrap();
    let a = add(&mut store, "# A");
    let b = store.create(&NewNote { text: "segreto".into(), protected: Some(true), ..Default::default() }).unwrap();
    store.enable_device().unwrap();
    store.set_settings("{\"theme\":\"dark\"}").unwrap();
    let file = dir.path().join("copia.mkii");
    store.backup_to(&file).unwrap();

    store.reset().unwrap();
    assert!(store.catalog().unwrap().is_empty() && !store.vault_status().unwrap().configured && store.settings().unwrap().is_none());
    add(&mut store, "# Dopo");
    let safety = store.restore_from(&file).unwrap();
    assert_eq!(store.catalog().unwrap().len(), 2);
    assert_eq!(store.read(&a.id).unwrap().text, "# A");
    assert!(!store.vault_status().unwrap().device);
    assert_eq!(store.settings().unwrap().as_deref(), Some("{\"theme\":\"dark\"}"));
    store.unlock(PASSWORD).unwrap();
    assert_eq!(store.read(&b.id).unwrap().text, "segreto");
    assert_eq!(Store::open(&safety).unwrap().catalog().unwrap()[0].title, "Dopo");
}

#[test]
fn a_bad_backup_is_refused_and_changes_nothing() {
    let (dir, mut store) = open();
    add(&mut store, "# A");
    let file = dir.path().join("altro.mkii");
    fs::write(&file, b"non e' un archivio").unwrap();
    assert!(store.restore_from(&file).is_err());
    let other = Connection::open(dir.path().join("sql.mkii")).unwrap();
    other.execute_batch("CREATE TABLE note(x); PRAGMA user_version = 1;").unwrap();
    assert!(matches!(store.restore_from(&dir.path().join("sql.mkii")), Err(Error::Unsupported)));
    assert_eq!(store.catalog().unwrap().len(), 1);
}

#[test]
fn a_newer_archive_is_not_opened() {
    let (dir, store) = open();
    store.db.pragma_update(None, "user_version", 99).unwrap();
    drop(store);
    assert!(matches!(Store::open(&dir.path().join("notes.mkii")), Err(Error::Unsupported)));
}

#[test]
fn patches_are_all_or_nothing() {
    let (_dir, mut store) = open();
    let a = add(&mut store, "# A");
    let list = vec![a.id.clone(), "manca".into()];
    assert!(store.patch(&list, &Patch { favorite: Some(true), ..Default::default() }).is_err());
    assert!(!store.note(&a.id).unwrap().favorite);
}

#[test]
fn a_large_archive_stays_fast() {
    let (_dir, mut store) = open();
    store.db.execute_batch("PRAGMA synchronous = OFF").unwrap();
    for i in 0..2_000 {
        add(&mut store, &format!("# Nota {i}\n\nTesto comune numero{i} {}", "parole varie ".repeat(50)));
    }
    let start = std::time::Instant::now();
    assert_eq!(store.catalog().unwrap().len(), 2_000);
    assert_eq!(found(&store, "numero1234").len(), 1);
    assert_eq!(found(&store, "comune").len(), 50);
    assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
}
