use super::*;
use crate::testing::guard;

fn protects(path: impl AsRef<Path>) -> bool {
    guard().protects(path.as_ref(), &Facts::guess(Kind::Dir))
}

#[test]
fn the_folders_of_the_person_stay_and_their_contents_may_leave() {
    let known = [
        dirs::home_dir(),
        dirs::desktop_dir(),
        dirs::document_dir(),
        dirs::download_dir(),
        dirs::data_local_dir(),
        dirs::config_dir(),
    ];
    let mut checked = 0;
    for place in known.into_iter().flatten() {
        let Ok(place) = fs::canonicalize(place) else {
            continue;
        };
        assert!(protects(&place), "{}", place.display());
        assert!(protects(place.parent().unwrap()));
        assert!(
            !protects(place.join("pasta inventada")),
            "{}",
            place.display()
        );
        checked += 1;
    }
    assert!(checked > 0);
}

#[test]
fn the_program_and_its_own_folders_stay_whole() {
    let program = fs::canonicalize(env::current_exe().unwrap()).unwrap();
    assert!(protects(&program));
    assert!(program.ancestors().all(protects));
    assert!(protects(program.with_file_name("ao lado")));

    let own = tempfile::tempdir().unwrap();
    let guard = Guard::new(&[own.path().to_owned()]).unwrap();
    let own = fs::canonicalize(own.path()).unwrap();
    for place in [&own, &own.join("preferencias.json")] {
        assert!(guard.protects(place, &Facts::guess(Kind::File)));
    }
}

#[test]
fn a_program_loose_in_downloads_does_not_lock_it() {
    let downloads = fold(Path::new("/casa/downloads"));
    let loose = program(Path::new("/casa/downloads/hectare"), &[downloads]);
    assert_eq!(loose, fold(Path::new("/casa/downloads/hectare")));
    let own = program(Path::new("/casa/hectare/hectare"), &[]);
    assert_eq!(own, fold(Path::new("/casa/hectare")));
    let root = program(Path::new("/hectare"), &[]);
    assert_eq!(root, fold(Path::new("/hectare")));
}

#[cfg(windows)]
mod windows {
    use super::*;

    #[test]
    fn the_places_of_windows_stay_on_any_disk() {
        for place in [
            r"\\?\C:\",
            r"\\?\C:\Windows",
            r"\\?\C:\WINDOWS\Temp\x",
            r"\\?\D:\windows\System32",
            r"\\?\C:\Program Files\App\x.dll",
            r"\\?\C:\program files (x86)",
            r"\\?\C:\ProgramData",
            r"\\?\C:\ProgramData\Microsoft\x",
            r"\\?\C:\ProgramData\Package Cache",
            r"\\?\C:\System Volume Information\x",
            r"\\?\C:\$Recycle.Bin\S-1\x",
            r"\\?\C:\Recovery",
            r"\\?\C:\Boot\BCD",
            r"\\?\C:\EFI",
            r"\\?\C:\pagefile.sys",
            r"\\?\C:\hiberfil.sys",
            r"\\?\C:\bootmgr",
            r"\\?\C:\Users",
            r"\\?\E:\Users\Outra",
            r"\\?\E:\Users\Outra\NTUSER.DAT",
            r"\\?\E:\Users\Outra\ntuser.dat.LOG1",
            r"\\?\E:\Users\Outra\Desktop",
            r"\\?\E:\Users\Outra\AppData",
            r"\\?\E:\Users\Outra\AppData\Local",
            r"\\?\E:\Users\Outra\AppData\Local\Microsoft\x",
            r"\\?\E:\Users\Outra\AppData\Roaming\Microsoft",
            r"\\?\UNC\pc\disco\Windows\x",
        ] {
            assert!(protects(place), "{place}");
        }
    }

    #[test]
    fn similar_names_may_leave() {
        for place in [
            r"\\?\C:\Windows antigo",
            r"\\?\C:\Jogos\Windows",
            r"\\?\C:\ProgramData\App",
            r"\\?\E:\Users\Outra\AppData\Local\App",
            r"\\?\E:\Users\Outra\AppData\Local\Temp",
            r"\\?\E:\Users\Outra\Desktop\x",
            r"\\?\D:\Arquivos",
        ] {
            assert!(!protects(place), "{place}");
        }
    }

    #[test]
    fn system_items_at_the_root_stay() {
        let mut system = Facts::guess(Kind::File);
        system.is_system = true;
        assert!(guard().protects(Path::new(r"\\?\C:\novo.sys"), &system));
        assert!(!guard().protects(Path::new(r"\\?\C:\a\novo.sys"), &system));
    }

    /// Nomes curtos, maiúsculas e `..` chegam ao mesmo lugar.
    #[test]
    fn every_spelling_of_a_place_is_the_same() {
        for place in [
            r"C:\PROGRA~1",
            r"c:\windows\..\WINDOWS\system32",
            r"\\localhost\c$\Windows",
        ] {
            // Alguns computadores não têm nomes curtos ou o compartilhamento.
            if let Ok(place) = fs::canonicalize(place) {
                assert!(protects(&place), "{}", place.display());
            }
        }
    }
}

#[cfg(unix)]
mod unix {
    use super::*;

    #[test]
    fn the_places_of_linux_stay() {
        for place in [
            "/",
            "/usr",
            "/usr/bin/x",
            "/etc/x",
            "/boot",
            "/proc/1",
            "/var",
            "/var/lib/x",
            "/home",
            "/home/outra",
            "/tmp",
        ] {
            assert!(protects(place), "{place}");
        }
        for place in ["/home/outra/x", "/tmp/x", "/var/tmp/x", "/usrx"] {
            assert!(!protects(place), "{place}");
        }
    }

    #[test]
    fn another_disk_mounted_inside_stays() {
        let mount = Facts::guess(Kind::Mount);
        assert!(guard().protects(Path::new("/tmp/disco"), &mount));
    }
}
