//! As telas de análise numa janela de teste, com mouse e teclado.

#![expect(
    clippy::unwrap_used,
    reason = "em um teste, um erro inesperado deve parar tudo"
)]

use gpui_kit::{
    AppContext as _, Context, ElementId, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, TestAppContext, VisualTestContext, Window,
    component::v_flex,
    div, px, size,
    test::{ClickOptions, TestWindowExt as _},
};
use hectare_analyze_ui::{AnalyzeTab, Analyzer, ShowInExplorer, bind_keys};
use hectare_core::{ItemPath, Preview, Timestamp, Tree};
use hectare_design::{Design, Language, Library, Look};
use hectare_session::{Content, Place, Session};
use hectare_testkit::nested::{self, Nested, dir};
use std::{fs, path::Path, sync::Arc};

const DAY: i64 = 86_400;
const MB: u64 = 1 << 20;

struct Screen {
    session: Entity<Session>,
    analyzer: Entity<Analyzer>,
    /// Quantas vezes um arquivo foi levado ao Explorar.
    opened: usize,
    _subscription: Subscription,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = self.analyzer.read(cx).footer(cx);
        v_flex()
            .size_full()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.analyzer.clone()),
            )
            .child(footer)
    }
}

fn item(name: &str, size: u64, days_ago: i64) -> Nested {
    Nested::File {
        name: name.to_owned(),
        size,
        modified: u32::try_from(Timestamp::now().unix() - days_ago * DAY).unwrap(),
    }
}

fn disk() -> Vec<Nested> {
    vec![
        dir(
            "Vídeos",
            vec![
                item("Praia.mp4", 3_000 * MB, 500),
                item("Férias.mkv", 2_000 * MB, 20),
                item("Curto.mp4", 5 * MB, 900),
            ],
        ),
        dir(
            "Fotos",
            vec![item("Praia.jpg", 40 * MB, 100), item("Sol.png", 20 * MB, 1)],
        ),
        nested::file("sem data.zip", 1_500 * MB),
    ]
}

fn open<'a>(
    items: &[Nested],
    cx: &'a mut TestAppContext,
) -> (Entity<Screen>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
        let look = Look {
            language: Language::Portuguese,
            ..Look::default()
        };
        Design::apply(look, Library::load(None), cx);
    });
    let (screen, cx) = cx.add_window_view(|window, cx| {
        let session = cx.new(|_| Session::default());
        let analyzer = cx.new(|cx| Analyzer::new(session.clone(), window, cx));
        let subscription =
            cx.subscribe(&analyzer, |this: &mut Screen, _, _: &ShowInExplorer, _| {
                this.opened += 1;
            });
        cx.observe(&analyzer, |_, _, cx| cx.notify()).detach();
        Screen {
            session,
            analyzer,
            opened: 0,
            _subscription: subscription,
        }
    });
    cx.simulate_resize(size(px(1024.), px(640.)));
    read(&screen, "/dados", items, cx);
    show(&screen, AnalyzeTab::Search, cx);
    (screen, cx)
}

fn read(screen: &Entity<Screen>, path: &str, items: &[Nested], cx: &mut VisualTestContext) {
    let tree = Arc::new(nested::tree(items).unwrap());
    let session = screen.read_with(cx, |screen, _| screen.session.clone());
    session.update(cx, |session, cx| {
        let place = Place {
            path: path.into(),
            name: "Dados".into(),
        };
        let reading = session.start(place, cx);
        session.show_tree(reading, tree, cx);
    });
    settle(cx);
}

fn show(screen: &Entity<Screen>, tab: AnalyzeTab, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let analyzer = screen.read(cx).analyzer.clone();
        analyzer.update(cx, |analyzer, cx| analyzer.show(tab, window, cx));
    });
    settle(cx);
}

/// Espera as contas, que são feitas em segundo plano, e desenha de novo.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.render_frame(cx));
    }
}

fn click(id: impl Into<ElementId>, cx: &mut VisualTestContext) {
    let id = id.into();
    cx.update(|window, cx| window.click(id, cx));
    settle(cx);
}

fn press(keys: &[&str], cx: &mut VisualTestContext) {
    for key in keys {
        cx.update(|window, cx| window.press(key, cx));
        settle(cx);
    }
}

fn type_text(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    settle(cx);
}

fn exists(id: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.try_find(id).is_some())
}

fn footer(cx: &mut VisualTestContext) -> String {
    cx.update(|window, _| window.find("footer-title").label().unwrap().to_owned())
}

/// Quantas partes do programa seguram a árvore.
fn holders(tree: &Arc<Tree>, cx: &mut VisualTestContext) -> usize {
    settle(cx);
    Arc::strong_count(tree)
}

/// Escolhe a opção `position` de um menu, contada a partir de 1.
fn choose(menu: &'static str, position: usize, cx: &mut VisualTestContext) {
    click(menu, cx);
    press(&vec!["down"; position], cx);
    press(&["enter"], cx);
}

fn selected(screen: &Entity<Screen>, cx: &VisualTestContext) -> Option<ItemPath> {
    screen.read_with(cx, |screen, cx| screen.session.read(cx).selected().cloned())
}

fn path(names: &[&str]) -> ItemPath {
    let root = ItemPath::root();
    names
        .iter()
        .fold(root, |path, name| path.child(name.as_bytes()))
}

#[gpui_kit::test]
fn answers_which_large_videos_did_not_change_for_a_year(cx: &mut TestAppContext) {
    let (screen, cx) = open(&disk(), cx);
    assert_eq!(footer(cx), "6 resultados");
    choose("filter-kind", 1, cx);
    assert_eq!(footer(cx), "3 resultados");
    // Mais de 1 GB é a terceira opção, e um ano sem mudar é a segunda.
    choose("filter-size", 3, cx);
    assert_eq!(footer(cx), "2 resultados");
    choose("filter-age", 2, cx);
    assert_eq!(footer(cx), "1 resultado");
    // Do nome para a lista, e da lista para o Explorar.
    click("search-name", cx);
    press(&["down", "enter"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["Vídeos", "Praia.mp4"])));
    assert_eq!(screen.read_with(cx, |screen, _| screen.opened), 1);
    let folder = screen.read_with(cx, |screen, cx| screen.session.read(cx).folder().clone());
    assert_eq!(folder, path(&["Vídeos"]));

    // Cada X tira só o filtro dele.
    click("remove-size", cx);
    assert_eq!(footer(cx), "2 resultados");
    click("remove-kind", cx);
    click("remove-age", cx);
    assert_eq!(footer(cx), "6 resultados");
    assert!(!exists("remove-kind", cx));
}

#[gpui_kit::test]
fn typing_searches_at_once_and_escape_clears(cx: &mut TestAppContext) {
    let (_screen, cx) = open(&disk(), cx);
    type_text("PRAIA", cx);
    assert_eq!(footer(cx), "2 resultados");
    type_text(" jpg", cx);
    assert_eq!(footer(cx), "1 resultado");
    press(&["escape"], cx);
    assert_eq!(footer(cx), "6 resultados");
    // O cursor continua no nome.
    type_text("ferias", cx);
    assert_eq!(footer(cx), "1 resultado");
    press(&["down", "escape"], cx);
    assert_eq!(footer(cx), "6 resultados");
}

#[gpui_kit::test]
fn typing_fast_shows_only_the_last_answer(cx: &mut TestAppContext) {
    let (screen, cx) = open(&disk(), cx);
    // Nenhuma busca termina entre uma letra e outra.
    for letter in ["s", "o", "l"] {
        cx.update(|window, cx| window.press(letter, cx));
    }
    settle(cx);
    assert_eq!(footer(cx), "1 resultado");
    // Uma leitura nova no meio de uma busca.
    cx.update(|window, cx| window.press("backspace", cx));
    let mut items = disk();
    items.push(item("Sonho.txt", 1, 1));
    read(&screen, "/dados", &items, cx);
    assert_eq!(footer(cx), "2 resultados");
}

#[gpui_kit::test]
fn finding_nothing_offers_to_remove_the_filters(cx: &mut TestAppContext) {
    let (_screen, cx) = open(&disk(), cx);
    choose("filter-kind", 1, cx);
    click("search-name", cx);
    type_text("jpg", cx);
    assert_eq!(footer(cx), "0 resultados");
    click("clear-filters", cx);
    assert_eq!(footer(cx), "6 resultados");
    assert!(!exists("remove-kind", cx));
}

#[gpui_kit::test]
fn a_place_without_files_says_so(cx: &mut TestAppContext) {
    let (screen, cx) = open(&[dir("vazia", vec![])], cx);
    assert_eq!(footer(cx), "0 resultados");
    assert!(!exists("clear-filters", cx), "não há filtro para tirar");
    for tab in [AnalyzeTab::Largest, AnalyzeTab::Kinds, AnalyzeTab::Ages] {
        show(&screen, tab, cx);
        assert!(!exists("file-list", cx));
    }
}

#[gpui_kit::test]
fn a_folder_filter_belongs_to_its_place(cx: &mut TestAppContext) {
    let (screen, cx) = open(&disk(), cx);
    cx.update(|window, cx| {
        let analyzer = screen.read(cx).analyzer.clone();
        analyzer.update(cx, |analyzer, cx| {
            analyzer.search_in(path(&["Fotos"]), window, cx);
        });
    });
    settle(cx);
    assert_eq!(footer(cx), "2 resultados");
    // Ler o mesmo lugar de novo mantém o filtro. Outro lugar tira só a pasta.
    read(&screen, "/dados", &disk(), cx);
    assert_eq!(footer(cx), "2 resultados");
    read(&screen, "/outro", &disk(), cx);
    assert_eq!(footer(cx), "6 resultados");
}

#[gpui_kit::test]
fn the_largest_come_first_from_any_folder(cx: &mut TestAppContext) {
    let (screen, cx) = open(&disk(), cx);
    show(&screen, AnalyzeTab::Largest, cx);
    assert_eq!(footer(cx), "6 maiores arquivos");
    press(&["down", "down"], cx);
    assert_eq!(footer(cx), "Férias.mkv");
    press(&["ctrl-c"], cx);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().unwrap().text().unwrap());
    let expected = Path::new("/dados").join("Vídeos").join("Férias.mkv");
    assert_eq!(copied, expected.display().to_string());
    let options = ClickOptions::new().with_count(2);
    cx.update(|window, cx| window.click_with_options(("row", 2_usize), options, cx));
    settle(cx);
    assert_eq!(selected(&screen, cx), Some(path(&["sem data.zip"])));
}

#[gpui_kit::test]
fn see_files_opens_the_search_with_that_condition_only(cx: &mut TestAppContext) {
    let (screen, cx) = open(&disk(), cx);
    type_text("sol", cx);
    choose("filter-size", 1, cx);
    show(&screen, AnalyzeTab::Kinds, cx);
    // Vídeo é o primeiro tipo.
    click(("see-kind", 0_usize), cx);
    let tab = screen.read_with(cx, |screen, cx| screen.analyzer.read(cx).tab());
    assert_eq!(tab, Some(AnalyzeTab::Search));
    assert_eq!(footer(cx), "3 resultados");
    assert!(!exists("remove-size", cx));

    show(&screen, AnalyzeTab::Ages, cx);
    // Um a dois anos é a quarta faixa.
    click(("see-age", 3_usize), cx);
    assert_eq!(footer(cx), "1 resultado");
    assert!(!exists("remove-kind", cx));
}

#[gpui_kit::test]
fn exports_what_is_on_the_screen(cx: &mut TestAppContext) {
    let (_screen, cx) = open(&disk(), cx);
    let folder = tempfile::tempdir().unwrap();
    choose("filter-kind", 1, cx);
    choose("export", 1, cx);
    assert!(cx.did_prompt_for_new_path());
    // Sem extensão, ela é completada.
    cx.simulate_new_path_selection(|_| Some(folder.path().join("vídeos")));
    cx.executor().allow_parking();
    settle(cx);
    assert!(exists("close-export", cx));
    let text = fs::read_to_string(folder.path().join("vídeos.csv")).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(
        lines[0],
        "\u{FEFF}Nome;Pasta;Tamanho em bytes;Alterado;Tipo"
    );
    assert_eq!(lines.len(), 4);
    assert!(lines[1].starts_with("Praia.mp4;"));
    assert!(lines[1].ends_with(";Vídeos"));
    click("close-export", cx);
    assert!(!exists("close-export", cx));

    // Desistir não avisa nada.
    choose("export", 2, cx);
    cx.simulate_new_path_selection(|_| None);
    settle(cx);
    assert!(!exists("close-export", cx));

    // Um lugar em que não dá para gravar.
    choose("export", 2, cx);
    cx.simulate_new_path_selection(|_| Some(folder.path().join("não existe/lista.json")));
    settle(cx);
    assert!(exists("close-export", cx));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[gpui_kit::test]
fn only_the_page_on_the_screen_works_and_a_new_reading_frees_the_tree(cx: &mut TestAppContext) {
    let (screen, cx) = open(&disk(), cx);
    let session = screen.read_with(cx, |screen, _| screen.session.clone());
    let tree = session.read_with(cx, |session, _| match session.content() {
        Content::Ready(tree) => tree.clone(),
        _ => panic!("a leitura terminou"),
    });
    for tab in [AnalyzeTab::Largest, AnalyzeTab::Kinds] {
        show(&screen, tab, cx);
    }
    // Uma leitura nova mostra o primeiro retrato. Só este teste pode continuar com
    // a árvore antiga.
    let place = session.read_with(cx, |session, _| session.place().cloned().unwrap());
    let preview = Arc::<Preview>::default();
    let reading = session.update(cx, |session, cx| {
        let reading = session.start(place, cx);
        session.show_preview(reading, preview, cx);
        reading
    });
    assert_eq!(holders(&tree, cx), 1);

    // Fora da vista, a árvore nova fica só com a sessão.
    cx.update(|_, cx| {
        let analyzer = screen.read(cx).analyzer.clone();
        analyzer.update(cx, |analyzer, cx| analyzer.set_shown(false, cx));
        session.update(cx, |session, cx| {
            session.show_tree(reading, tree.clone(), cx)
        });
    });
    assert_eq!(holders(&tree, cx), 2);
    show(&screen, AnalyzeTab::Kinds, cx);
    assert_eq!(holders(&tree, cx), 3);
}

#[gpui_kit::test]
fn new_results_start_without_a_selection(cx: &mut TestAppContext) {
    let (screen, cx) = open(&disk(), cx);
    press(&["down", "down", "down"], cx);
    click("search-name", cx);
    type_text("praia", cx);
    // Do nome, a seta vai para o primeiro, e não para onde a seleção estava.
    press(&["down", "enter"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["Vídeos", "Praia.mp4"])));
}
