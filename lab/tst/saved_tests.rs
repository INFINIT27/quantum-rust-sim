use super::*;

/// A folder of the test's own under the system's temporary folder, empty: removed first, in case
/// an earlier run stopped before cleaning up. The process id keeps two runs apart.
fn empty_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("quantum-lab-test-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_saved_example_is_listed_loads_its_program_and_survives_reopening() {
    let dir = empty_dir("save");
    let mut shelf = Shelf::at(&dir);
    assert!(
        shelf.examples().is_empty(),
        "a folder not made yet holds nothing"
    );
    assert_eq!(shelf.error(), None);

    let program = "## Two flips.\nqubit a\na.x\na.x\n";
    assert_eq!(
        shelf.save("  my flips  ", program),
        Ok("my flips".to_string())
    );
    assert_eq!(
        shelf.examples(),
        [SavedExample {
            name: "my flips".to_string(),
            path: dir.join("my flips.qsim"),
        }]
    );
    assert_eq!(shelf.load("my flips").as_deref(), Ok(program));
    assert_eq!(
        fs::read_to_string(dir.join("my flips.qsim")).unwrap(),
        program
    );

    // The file is the example: a new shelf on the same folder finds it, and reads what the file
    // holds now, even after a change made outside the lab.
    fs::write(dir.join("my flips.qsim"), "qubit b\n").unwrap();
    let reopened = Shelf::at(&dir);
    assert_eq!(reopened.examples().len(), 1);
    assert_eq!(reopened.load("MY FLIPS").as_deref(), Ok("qubit b\n"));

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn saving_under_a_name_already_used_replaces_it_whatever_its_case() {
    let dir = empty_dir("replace");
    let mut shelf = Shelf::at(&dir);
    shelf.save("Bell twice", "qubit a\n").unwrap();
    shelf.save("bell TWICE", "qubit b\n").unwrap();
    // One example, under the new name's case, holding the new program.
    assert_eq!(shelf.examples().len(), 1);
    assert_eq!(shelf.examples()[0].name, "bell TWICE");
    assert_eq!(shelf.load("Bell twice").as_deref(), Ok("qubit b\n"));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn deleting_removes_the_file_and_only_that_one() {
    let dir = empty_dir("delete");
    let mut shelf = Shelf::at(&dir);
    shelf.save("first", "qubit a\n").unwrap();
    shelf.save("second", "qubit b\n").unwrap();
    // Not a program: listed by no one, and left alone.
    fs::write(dir.join("notes.txt"), "not a program").unwrap();
    let names = |shelf: &Shelf| -> Vec<String> {
        shelf.examples().iter().map(|e| e.name.clone()).collect()
    };
    assert_eq!(names(&shelf), ["first", "second"]);

    shelf.delete("First").unwrap();
    assert_eq!(names(&shelf), ["second"]);
    assert!(!dir.join("first.qsim").exists());
    assert!(dir.join("second.qsim").exists());
    assert!(dir.join("notes.txt").exists());
    assert!(shelf
        .delete("first")
        .unwrap_err()
        .contains("No saved example"));
    assert!(shelf
        .load("first")
        .unwrap_err()
        .contains("No saved example"));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_list_is_sorted_by_name_without_regard_to_case() {
    let dir = empty_dir("sorted");
    let mut shelf = Shelf::at(&dir);
    for name in ["beta", "Alpha", "gamma 2", "Gamma 1"] {
        shelf.save(name, "qubit a\n").unwrap();
    }
    let names: Vec<&str> = shelf.examples().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Alpha", "beta", "Gamma 1", "gamma 2"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_name_must_be_a_file_name_on_every_system_and_not_a_built_in_example() {
    assert_eq!(
        check_name("  Grover, two marked (v2)  "),
        Ok("Grover, two marked (v2)")
    );
    assert_eq!(check_name("Ψ-state_3 + 'test'"), Ok("Ψ-state_3 + 'test'"));
    for (name, says) in [
        ("", "a name"),
        ("   ", "a name"),
        ("a/b", "“/”"),
        ("a\\b", "“\\”"),
        ("what?", "“?”"),
        ("a: b", "“:”"),
        ("tail.", "dot"),
        ("..", "dot"),
        ("CON", "device"),
        ("nul", "device"),
        ("com3", "device"),
        ("LPT1", "device"),
        ("bell pair", "built-in"),
        ("Multiplying", "built-in"),
    ] {
        let error = check_name(name).unwrap_err();
        assert!(error.contains(says), "{name:?}: {error}");
    }
    // Device names only as a whole: these are ordinary names.
    for name in ["console", "COM10", "com", "adder v1.2"] {
        assert!(check_name(name).is_ok(), "{name}");
    }
    let long = "x".repeat(SAVED_NAME_MAX_CHARS + 1);
    assert!(check_name(&long).unwrap_err().contains("at most"));
    assert!(check_name(&long[1..]).is_ok());
}

#[test]
fn a_shelf_with_no_folder_lists_nothing_and_refuses_to_save() {
    let mut shelf = Shelf::read(None);
    assert!(shelf.examples().is_empty());
    assert!(shelf
        .save("mine", "qubit a\n")
        .unwrap_err()
        .contains("No folder"));
}
