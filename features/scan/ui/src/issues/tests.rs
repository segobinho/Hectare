use super::{list, what, what_to_do};
use hectare_scan::{Issue, IssueKind, Operation, UsedEngine};

fn issue(path: &str, operation: Operation, code: Option<i32>) -> Issue {
    Issue {
        path: path.into(),
        operation,
        kind: match code {
            None => IssueKind::Denied,
            Some(_) => IssueKind::Failed,
        },
        code,
    }
}

const DAMAGED: i32 = if cfg!(windows) { 1392 } else { 5 };

#[test]
fn each_cause_has_its_own_advice() {
    rust_i18n::set_locale("pt-BR");
    let advice = |issue: &Issue, engine| {
        (
            what(issue).into_owned(),
            what_to_do(issue, engine).into_owned(),
        )
    };
    let (folders, mft) = (UsedEngine::Folders, UsedEngine::Mft);

    let reserved = issue("C:/System Volume Information", Operation::ListDir, None);
    let (_, todo) = advice(&reserved, folders);
    assert_eq!(todo, "Normal: o Windows reserva esta pasta");

    let denied = issue("C:/dados", Operation::ListDir, None);
    let (happened, todo) = advice(&denied, folders);
    assert_eq!(happened, "Sem permissão");
    let expected = if cfg!(windows) {
        "Leia o disco inteiro com a leitura rápida"
    } else {
        "Só o dono da pasta pode abrir"
    };
    assert_eq!(todo, expected);
    // A leitura rápida já foi usada: não adianta sugerir de novo.
    assert_eq!(advice(&denied, mft).1, "Só o dono da pasta pode abrir");

    let damaged = issue("C:/fotos", Operation::ListDir, Some(DAMAGED));
    let expected = (
        "Pasta danificada".into(),
        "Verifique o disco no sistema".into(),
    );
    assert_eq!(advice(&damaged, folders), expected);

    let other = issue("C:/fotos", Operation::ReadItem, Some(9999));
    let expected = (
        "Falha na leitura (código 9999)".into(),
        "Tente ler de novo".into(),
    );
    assert_eq!(advice(&other, folders), expected);
}

#[test]
fn the_copied_list_has_one_line_for_each_problem() {
    rust_i18n::set_locale("pt-BR");
    let issues = [
        issue("a", Operation::ListDir, Some(DAMAGED)),
        issue("b", Operation::ReadItem, Some(9999)),
    ];
    let text = list(&issues, UsedEngine::Folders);
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "a\tPasta danificada\tVerifique o disco no sistema",
            "b\tFalha na leitura (código 9999)\tTente ler de novo",
        ]
    );
}
