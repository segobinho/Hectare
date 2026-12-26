use super::{Request, RowContent, Rows};
use hectare_core::{
    Direction, EntryKind, ItemPath, Preview, PreviewFolder, PreviewItem, SortKey, Tree,
};
use hectare_session::{Content, Sort};
use hectare_testkit::nested::{Nested, dir, file, tree};
use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};

fn path(names: &[&str]) -> ItemPath {
    names
        .iter()
        .fold(ItemPath::root(), |path, name| path.child(name.as_bytes()))
}

fn sample() -> Vec<Nested> {
    vec![
        dir(
            "grande",
            vec![
                file("b", 30),
                dir("dentro", vec![file("c", 20)]),
                file("A", 5),
            ],
        ),
        file("solto", 40),
        dir("pequena", vec![file("d", 1)]),
    ]
}

fn request(content: Content, folder: &[&str], open: &[&[&str]]) -> Request {
    Request {
        content,
        folder: path(folder),
        open: open.iter().map(|names| path(names)).collect::<HashSet<_>>(),
        sort: Sort {
            key: SortKey::Disk,
            direction: Direction::Descending,
        },
    }
}

fn ready(items: &[Nested]) -> Content {
    Content::Ready(Arc::new(tree(items).unwrap()))
}

/// Retrato completo de uma árvore, com todas as pastas.
fn preview(tree: &Tree) -> Preview {
    let mut folders = Vec::new();
    let mut pending = vec![tree.root()];
    while let Some(folder) = pending.pop() {
        let items = tree
            .children(folder.id())
            .map(|entry| {
                if entry.kind() == EntryKind::Dir {
                    pending.push(entry);
                }
                PreviewItem {
                    name: entry.name().into(),
                    kind: entry.kind(),
                    disk: entry.disk(),
                    files: entry.file_count(),
                    dirs: entry.dir_count(),
                    modified: entry.modified(),
                    ignored: entry.is_ignored(),
                }
            })
            .collect();
        folders.push(PreviewFolder {
            path: tree.item_path(folder.id()).unwrap(),
            disk: folder.disk(),
            items,
            hidden: 0,
        });
    }
    Preview {
        folders,
        ..Preview::default()
    }
}

/// Nome e nível de cada linha.
fn lines(rows: &Rows) -> Vec<(String, u16)> {
    (0..rows.len())
        .map(|index| {
            let row = rows.get(index).unwrap();
            let name = match row.content {
                RowContent::Item(item) => String::from_utf8_lossy(item.name).into_owned(),
                RowContent::Hidden(count) => format!("+{count}"),
            };
            (name, row.depth)
        })
        .collect()
}

fn names(rows: &Rows) -> Vec<String> {
    lines(rows).into_iter().map(|(name, _)| name).collect()
}

#[test]
fn open_folders_show_their_items_right_below() {
    let open: &[&[&str]] = &[&["grande"], &["grande", "dentro"]];
    let rows = Rows::build(&request(ready(&sample()), &[], open), &Rows::default());
    let expected = [
        ("grande", 0),
        ("b", 1),
        ("dentro", 1),
        ("c", 2),
        ("A", 1),
        ("solto", 0),
        ("pequena", 0),
    ];
    assert_eq!(
        lines(&rows),
        expected.map(|(name, depth)| (name.to_owned(), depth))
    );
    assert_eq!(rows.parent(3), Some(2));
    assert_eq!(rows.parent(4), Some(0));
    assert_eq!(rows.parent(5), None);
}

#[test]
fn a_folder_open_inside_a_closed_one_stays_hidden() {
    let rows = Rows::build(
        &request(ready(&sample()), &[], &[&["grande", "dentro"]]),
        &Rows::default(),
    );
    assert_eq!(names(&rows), ["grande", "solto", "pequena"]);
}

#[test]
fn the_current_folder_sets_the_total_and_the_largest() {
    let content = ready(&sample());
    let rows = Rows::build(
        &request(content.clone(), &["grande"], &[]),
        &Rows::default(),
    );
    assert_eq!(names(&rows), ["b", "dentro", "A"]);
    assert_eq!((rows.total.bytes(), rows.largest.bytes()), (55, 30));
    let missing = Rows::build(&request(content, &["sumiu"], &[]), &Rows::default());
    assert_eq!(missing.len(), 0);
}

#[test]
fn every_row_leads_to_its_item_and_back() {
    let open: &[&[&str]] = &[&["grande"], &["grande", "dentro"]];
    let tree = Arc::new(tree(&sample()).unwrap());
    let live = Content::Live(Arc::new(preview(&tree)));
    for content in [Content::Ready(tree), live] {
        let rows = Rows::build(&request(content, &[], open), &Rows::default());
        assert_eq!(rows.path(3), Some(path(&["grande", "dentro", "c"])));
        for index in 0..rows.len() {
            assert_eq!(rows.position(&rows.path(index).unwrap()), Some(index));
        }
        assert_eq!(rows.position(&path(&["pequena", "d"])), None);
    }
}

#[test]
fn the_order_is_the_same_during_and_after_the_reading() {
    let tree = Arc::new(tree(&sample()).unwrap());
    let live = Content::Live(Arc::new(preview(&tree)));
    let open: &[&[&str]] = &[&["grande"]];
    for key in [
        SortKey::Name,
        SortKey::Disk,
        SortKey::Items,
        SortKey::Modified,
    ] {
        for direction in [Direction::Ascending, Direction::Descending] {
            let build = |content| {
                let mut request = request(content, &[], open);
                request.sort = Sort { key, direction };
                lines(&Rows::build(&request, &Rows::default()))
            };
            assert_eq!(
                build(live.clone()),
                build(Content::Ready(tree.clone())),
                "{key:?} {direction:?}"
            );
        }
    }
}

#[test]
fn items_left_out_of_the_preview_appear_as_a_count_at_the_end() {
    let mut preview = preview(&tree(&sample()).unwrap());
    let folder = preview
        .folders
        .iter_mut()
        .find(|folder| folder.path == path(&["grande"]));
    folder.unwrap().hidden = 7;
    let content = Content::Live(Arc::new(preview));
    let rows = Rows::build(&request(content, &[], &[&["grande"]]), &Rows::default());
    assert_eq!(
        names(&rows),
        ["grande", "b", "dentro", "A", "+7", "solto", "pequena"]
    );
    assert_eq!(rows.path(4), None);
    assert_eq!(rows.parent(4), Some(0));
    assert_eq!(rows.position(&path(&["grande"])), Some(0));
}

#[test]
fn a_new_order_or_tree_does_not_reuse_the_old_one() {
    let first = request(ready(&sample()), &[], &[]);
    let rows = Rows::build(&first, &Rows::default());
    let mut by_name = first.clone();
    by_name.sort = Sort {
        key: SortKey::Name,
        direction: Direction::Ascending,
    };
    let renamed = Rows::build(&by_name, &rows);
    assert_eq!(names(&renamed), ["grande", "pequena", "solto"]);
    let other = request(ready(&[file("novo", 1)]), &[], &[]);
    assert_eq!(names(&Rows::build(&other, &rows)), ["novo"]);
    assert_eq!(names(&Rows::build(&first, &renamed)), names(&rows));
}

#[test]
#[ignore = "mede tempo, então só vale com --release"]
fn a_folder_with_a_million_items_is_sorted_fast() {
    let files = (0..1_000_000_u32).map(|number| {
        let mixed = number.wrapping_mul(2_654_435_761);
        file(&format!("Arquivo {mixed:010}.dat"), u64::from(mixed))
    });
    let mut request = request(ready(&files.collect::<Vec<_>>()), &[], &[]);
    let mut rows = Rows::default();
    for key in [SortKey::Disk, SortKey::Name, SortKey::Modified] {
        request.sort.key = key;
        let start = Instant::now();
        rows = Rows::build(&request, &rows);
        let time = start.elapsed();
        println!("{key:?}: {time:?}");
        assert_eq!(rows.len(), 1_000_000);
        assert!(time < Duration::from_millis(500), "{key:?}: {time:?}");
    }
}
