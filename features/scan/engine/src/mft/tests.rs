use super::{MftError, ROOT, Request, Source, Table, TreeSink, assemble::ORPHANS};
use crate::{Control, Issues, Operation, follow::Target, ignored::Ignored};
use hectare_core::{Completeness, EntryKind, Tree};
use hectare_ntfs::{FileRef, NtfsError};
use hectare_testkit::{
    compare::check_rules,
    large::LargeTree,
    measure::peak_memory,
    ntfs::{self, RecordBuilder, Sizes, boot_sector},
};
use std::{
    collections::BTreeMap,
    io,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

const CLUSTER: u64 = 4096;
const RECORD: usize = 1024;
const PER_CLUSTER: usize = CLUSTER as usize / RECORD;
const JUNCTION: u32 = 0xA000_0003;
const WOF: u32 = 0x8000_0017;
/// Primeiro dia de 2026, no formato do Windows.
const NEW_YEAR: i64 = (1_767_225_600 + 11_644_473_600) * 10_000_000;

fn scan(
    source: &impl Source,
    request: &Request,
    control: &Control,
) -> Result<(Tree, Issues), MftError> {
    let shown = Path::new("X:\\");
    let mut sink = TreeSink::new(Target::plain(shown, control))?;
    let damaged = super::scan(source, &Table::open(source)?, request, control, &mut sink)?;
    super::finish(sink, damaged)
}

/// Um disco na memória. Os registros que faltam ficam em branco.
pub(crate) struct Disk {
    records: BTreeMap<usize, RecordBuilder>,
    /// Onde a tabela está: primeiro cluster e quantidade de cada pedaço.
    pieces: Vec<(u64, u64)>,
}

pub(crate) struct Image(Vec<u8>);

impl Image {
    /// Estraga um registro, no primeiro pedaço da tabela.
    pub(crate) fn damage(&mut self, index: usize) {
        self.0[4 * CLUSTER as usize + index * RECORD + 510] ^= 1;
    }
}

impl Source for Image {
    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> io::Result<()> {
        assert!(offset.is_multiple_of(512) && buffer.len().is_multiple_of(512));
        let bytes = self.0.get(offset as usize..).unwrap_or_default();
        let len = bytes.len().min(buffer.len());
        buffer[..len].copy_from_slice(&bytes[..len]);
        buffer[len..].fill(0);
        Ok(())
    }
}

/// Identificação de um registro que nunca foi reaproveitado.
fn at(index: usize) -> u64 {
    index as u64 | 1 << 48
}

fn units(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}

pub(crate) fn dir(parent: usize, name: &str) -> RecordBuilder {
    RecordBuilder::new(RECORD)
        .dir()
        .information(NEW_YEAR, 0)
        .file_name(at(parent), &units(name), 1)
}

pub(crate) fn file(parent: usize, name: &str, logical: u64) -> RecordBuilder {
    let sizes = Sizes {
        allocated: logical.next_multiple_of(CLUSTER),
        logical,
        ..Sizes::default()
    };
    let runs = ntfs::runs(&[(Some(9), sizes.allocated / CLUSTER)]);
    RecordBuilder::new(RECORD)
        .information(NEW_YEAR, 0x20)
        .file_name(at(parent), &units(name), 1)
        .non_resident(0x80, "", 0, sizes, &runs)
}

impl Disk {
    /// Um volume com a raiz e nada mais.
    pub(crate) fn new() -> Self {
        Self {
            records: BTreeMap::from([(5, dir(5, "."))]),
            pieces: vec![(4, 100)],
        }
    }

    pub(crate) fn with(mut self, index: usize, record: RecordBuilder) -> Self {
        assert!(self.records.insert(index, record).is_none());
        self
    }

    fn len(&self) -> u64 {
        self.pieces.iter().map(|piece| piece.1 * CLUSTER).sum()
    }

    /// Registro da própria tabela, com os pedaços de `range`.
    fn own(&self, first: usize, count: usize) -> RecordBuilder {
        let skipped = self.pieces[..first].iter().map(|piece| piece.1).sum();
        let list: Vec<_> = self.pieces[first..first + count]
            .iter()
            .map(|piece| (Some(piece.0), piece.1))
            .collect();
        let sizes = Sizes {
            allocated: self.len(),
            logical: self.len(),
            ..Sizes::default()
        };
        let runs = ntfs::runs(&list);
        RecordBuilder::new(RECORD).non_resident(0x80, "", skipped, sizes, &runs)
    }

    pub(crate) fn image(&self) -> Image {
        let mut disk = self.records.clone();
        disk.entry(0).or_insert_with(|| {
            self.own(0, self.pieces.len())
                .file_name(at(5), &units("$MFT"), 1)
        });
        let end = self.pieces.iter().map(|piece| piece.0 + piece.1).max();
        let mut bytes = vec![0; (end.unwrap() * CLUSTER) as usize];
        bytes[..512].copy_from_slice(&boot_sector(8, -10));
        let clusters: Vec<u64> = self
            .pieces
            .iter()
            .flat_map(|piece| piece.0..piece.0 + piece.1)
            .collect();
        for (index, record) in disk {
            let cluster = clusters[index / PER_CLUSTER] * CLUSTER;
            let start = cluster as usize + index % PER_CLUSTER * RECORD;
            bytes[start..start + RECORD].copy_from_slice(&record.build());
        }
        Image(bytes)
    }
}

pub(crate) fn request(threads: usize) -> Request {
    Request {
        dir: FileRef::from_raw(at(ROOT as usize)),
        in_order: false,
        threads,
    }
}

/// Varre de vários jeitos e confere se todos dão o mesmo resultado.
fn read(disk: &Disk) -> (Tree, u64) {
    let image = disk.image();
    let mut last: Option<(Tree, u64)> = None;
    for (threads, in_order) in [(1, false), (3, false), (12, false), (3, true)] {
        let request = Request {
            in_order,
            ..request(threads)
        };
        let control = Control::new();
        let (tree, issues) = scan(&image, &request, &control).unwrap();
        check_rules(&tree);
        assert_eq!(control.progress().issues, issues.total());
        if let Some((other, _)) = &last {
            assert_eq!(paths(&tree), paths(other));
        }
        last = Some((tree, issues.total()));
    }
    last.unwrap()
}

/// Tipo, espaço e conteúdo de cada item, pelo caminho.
pub(crate) fn paths(tree: &Tree) -> BTreeMap<String, (EntryKind, u64, u64)> {
    let mut found = BTreeMap::new();
    let mut pending = vec![(tree.root().id(), String::new())];
    while let Some((dir, above)) = pending.pop() {
        for entry in tree.children(dir) {
            let path = format!("{above}{}", str::from_utf8(entry.name()).unwrap());
            let sizes = (entry.kind(), entry.disk().bytes(), entry.logical().bytes());
            pending.push((entry.id(), format!("{path}/")));
            assert!(found.insert(path, sizes).is_none());
        }
    }
    found
}

fn names(tree: &Tree) -> Vec<String> {
    paths(tree).into_keys().collect()
}

fn failure(image: &impl Source) -> MftError {
    scan(image, &request(2), &Control::new()).unwrap_err()
}

#[test]
fn folders_come_in_any_order() {
    let disk = Disk::new()
        .with(30, file(40, "b.txt", 5000))
        .with(31, file(5, "a.txt", 1))
        .with(40, dir(50, "dentro"))
        .with(50, dir(5, "fora"));
    let (tree, issues) = read(&disk);
    let expected = [
        ("a.txt", (EntryKind::File, 4096, 1)),
        ("fora", (EntryKind::Dir, 8192, 5000)),
        ("fora/dentro", (EntryKind::Dir, 8192, 5000)),
        ("fora/dentro/b.txt", (EntryKind::File, 8192, 5000)),
    ];
    let expected = expected.map(|(path, item)| (path.to_owned(), item));
    assert_eq!(paths(&tree), BTreeMap::from(expected));
    assert_eq!(issues, 0);
    assert_eq!(tree.root().completeness(), Completeness::Complete);
    assert_eq!(tree.root().modified().unwrap().unix(), 1_767_225_600);
}

#[test]
fn files_of_ntfs_and_deleted_files_stay_hidden() {
    let disk = Disk::new()
        .with(8, file(5, "$BadClus", 1 << 30))
        .with(11, dir(5, "$Extend"))
        .with(26, file(11, "$UsnJrnl", 1 << 30))
        .with(27, dir(11, "$RmMetadata"))
        .with(28, dir(27, "$TxfLog"))
        .with(29, file(28, "$Tops", 1 << 20))
        .with(30, file(5, "comum", 1))
        .with(31, file(5, "apagado", 1).deleted());
    assert_eq!(names(&read(&disk).0), ["comum"]);
}

#[test]
fn a_fragmented_table_is_followed_to_the_end() {
    // Os pedaços estão fora de ordem no disco, e a descrição dos últimos está
    // em outro registro.
    let mut disk = Disk::new();
    disk.pieces = vec![(90, 8), (4, 1), (30, 9), (20, 2), (60, 5)];
    disk.records
        .insert(0, disk.own(0, 2).resident(0x20, "", &[0; 8]));
    // Os registros que a descrevem também estão fora de ordem.
    disk.records.insert(13, disk.own(3, 2).extends(at(0)));
    disk.records.insert(15, disk.own(2, 1).extends(at(0)));
    let last = 25 * PER_CLUSTER - 1;
    for index in 24..=last {
        disk.records
            .insert(index, file(5, &index.to_string(), index as u64));
    }
    // O segundo registro de um arquivo comum não descreve a tabela.
    let common = file(5, "35", 35).resident(0x20, "", &[0; 8]);
    disk.records.insert(35, common);
    let more = RecordBuilder::new(RECORD).extends(at(35));
    let more = more.non_resident(0x80, "", 8, Sizes::default(), &ntfs::runs(&[(Some(50), 1)]));
    disk.records.insert(14, more);
    let mut image = disk.image();
    // O NTFS põe o início da tabela onde o primeiro setor diz.
    image.0[48..56].copy_from_slice(&90u64.to_le_bytes());
    for in_order in [false, true] {
        let request = Request {
            in_order,
            ..request(4)
        };
        let (tree, _) = scan(&image, &request, &Control::new()).unwrap();
        assert_eq!(tree.root().file_count() as usize, last - 23);
        assert_eq!(
            tree.root().logical().bytes(),
            (24..=last as u64).sum::<u64>()
        );
    }

    // Sem o registro que descreve o resto, não dá para confiar na tabela.
    disk.records.remove(&15);
    let mut image = disk.image();
    image.0[48..56].copy_from_slice(&90u64.to_le_bytes());
    assert!(matches!(failure(&image), MftError::Inconsistent));
}

/// Anota de onde cada bloco foi lido, e não aceita duas leituras juntas.
struct Watched(Image, Mutex<Vec<u64>>);

impl Source for Watched {
    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> io::Result<()> {
        let mut offsets = self.1.try_lock().expect("duas leituras juntas");
        offsets.push(offset);
        std::thread::sleep(Duration::from_millis(2));
        self.0.read_at(offset, buffer)
    }
}

#[test]
fn a_hard_disk_is_read_from_start_to_end() {
    let mut disk = Disk::new();
    disk.pieces = vec![(9000, 2048), (4, 2048)];
    let mut image = disk.image();
    image.0[48..56].copy_from_slice(&9000u64.to_le_bytes());
    let watched = Watched(image, Mutex::default());
    let request = Request {
        in_order: true,
        ..request(4)
    };
    scan(&watched, &request, &Control::new()).unwrap();
    // As duas primeiras leituras só procuram a tabela.
    let offsets = watched.1.into_inner().unwrap().split_off(2);
    assert_eq!((offsets.len(), offsets[0]), (16, 4 * CLUSTER));
    assert!(offsets.is_sorted(), "{offsets:?}");
}

#[test]
fn what_was_never_written_is_not_read() {
    let mut disk = Disk::new().with(30, file(5, "bom", 1));
    let sizes = Sizes {
        allocated: disk.len(),
        logical: disk.len(),
        initialized: Some(40 * RECORD as u64),
        ..Sizes::default()
    };
    let runs = ntfs::runs(&[(Some(4), 100)]);
    let own = RecordBuilder::new(RECORD).non_resident(0x80, "", 0, sizes, &runs);
    disk.records.insert(0, own);
    let mut image = disk.image();
    // Lixo de um arquivo antigo, além da parte gravada.
    let garbage = 4 * CLUSTER as usize + 40 * RECORD;
    image.0[garbage..].fill(b'x');
    let (tree, issues) = scan(&image, &request(2), &Control::new()).unwrap();
    assert_eq!((names(&tree), issues.total()), (vec!["bom".into()], 0));
}

#[test]
fn a_file_with_many_names_counts_once() {
    // Os nomes e o conteúdo estão em três registros, e o principal é o do
    // meio.
    let more = |list: &[&str]| {
        let base = RecordBuilder::new(RECORD).extends(at(35));
        list.iter().fold(base, |record, name| {
            record.file_name(at(5), &units(name), 1)
        })
    };
    let sizes = Sizes {
        allocated: 8192,
        logical: 5000,
        ..Sizes::default()
    };
    let runs = ntfs::runs(&[(Some(9), 2)]);
    let disk = Disk::new()
        .with(
            30,
            more(&["b", "c"]).non_resident(0x80, "", 0, sizes, &runs),
        )
        .with(
            35,
            RecordBuilder::new(RECORD)
                .information(NEW_YEAR, 0x20)
                .resident(0x20, "", &[0; 32])
                .file_name(at(5), &units("a"), 1),
        )
        .with(40, more(&["d"]))
        // Outro arquivo dividido, com os registros no meio dos do primeiro.
        .with(
            33,
            RecordBuilder::new(RECORD)
                .extends(at(45))
                .file_name(at(5), &units("w"), 1),
        )
        .with(45, file(5, "v", 1).resident(0x20, "", &[0; 32]))
        // Dois nomes em um registro só, e um terceiro, do DOS.
        .with(
            41,
            file(5, "x", 1)
                .file_name(at(5), &units("y"), 1)
                .file_name(at(5), &units("X~1"), 2),
        );
    let (tree, issues) = read(&disk);
    assert_eq!(names(&tree), ["a", "b", "c", "d", "v", "w", "x", "y"]);
    assert_eq!(tree.root().disk().bytes(), 8192 + 2 * 4096);
    assert_eq!(tree.root().logical().bytes(), 5002);
    let shared = tree.children(tree.root().id()).filter(|x| x.is_shared());
    assert_eq!((shared.count(), issues), (5, 0));
}

#[test]
fn a_continuation_without_its_file_is_an_issue() {
    let lost = file(5, "perdido", 1).extends(at(90));
    let (tree, issues) = read(&Disk::new().with(30, lost));
    assert_eq!((names(&tree).len(), issues), (0, 1));
    assert_eq!(tree.root().completeness(), Completeness::Partial);
}

#[test]
fn items_without_a_folder_go_to_a_group() {
    let other_time = 70 | 9 << 48;
    let disk = Disk::new()
        .with(30, file(5, "comum", 1))
        .with(31, file(99, "pasta inexistente", 10))
        .with(32, file(30, "dentro de um arquivo", 100))
        .with(70, dir(5, "nova"))
        .with(
            71,
            RecordBuilder::new(RECORD).file_name(other_time, &units("da pasta antiga"), 1),
        )
        .with(72, dir(99, "sozinha"))
        .with(73, file(72, "nela", 1000));
    let (tree, issues) = read(&disk);
    let group = |name: &str| format!("{ORPHANS}/{name}");
    let expected = [
        ORPHANS.to_owned(),
        group("da pasta antiga"),
        group("dentro de um arquivo"),
        group("pasta inexistente"),
        group("sozinha"),
        group("sozinha/nela"),
        "comum".to_owned(),
        "nova".to_owned(),
    ];
    assert_eq!(names(&tree), expected);
    assert_eq!((tree.root().logical().bytes(), issues), (1111, 0));
}

#[test]
fn folders_in_a_circle_go_to_the_group() {
    let disk = Disk::new()
        .with(30, dir(32, "um"))
        .with(31, dir(30, "dois"))
        .with(32, dir(31, "tres"))
        .with(33, file(31, "dentro", 7))
        .with(34, dir(34, "dela mesma"))
        .with(35, file(5, "comum", 1));
    let (tree, _) = read(&disk);
    let found = names(&tree);
    assert!(
        found.contains(&format!("{ORPHANS}/dela mesma")),
        "{found:?}"
    );
    // Sem nenhum outro órfão, o círculo também aparece.
    let circle = Disk::new()
        .with(30, dir(31, "um"))
        .with(31, dir(30, "dois"));
    let circle = read(&circle).0;
    let group = |path: &str| format!("{ORPHANS}{path}");
    assert_eq!(names(&circle), [group(""), group("/um"), group("/um/dois")]);

    let inside = found.iter().filter(|path| path.ends_with("/dentro"));
    assert_eq!((inside.count(), found.len()), (1, 7), "{found:?}");
    assert_eq!(tree.root().logical().bytes(), 8);
}

#[test]
fn a_damaged_record_is_an_issue() {
    let disk = Disk::new()
        .with(30, file(5, "bom", 1))
        .with(31, file(5, "ruim", 1));
    let mut image = disk.image();
    image.damage(31);
    let (tree, issues) = scan(&image, &request(2), &Control::new()).unwrap();
    assert_eq!(names(&tree), ["bom"]);
    assert_eq!(tree.root().completeness(), Completeness::Partial);
    assert_eq!(issues.failed(), 1);
    assert_eq!(issues.details()[0].operation, Operation::ReadRecord);

    // Com muitos, a tabela não é confiável.
    for index in 50..200 {
        let start = 4 * CLUSTER as usize + index * RECORD;
        image.0[start..start + 4].copy_from_slice(b"BAAD");
    }
    assert!(matches!(failure(&image), MftError::Inconsistent));
}

/// Um disco em que cada leitura pega uma gravação pela metade, até a última.
struct Busy {
    image: Image,
    record: u64,
    torn: AtomicUsize,
}

impl Source for Busy {
    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> io::Result<()> {
        self.image.read_at(offset, buffer)?;
        let inside = self.record.checked_sub(offset);
        if let Some(mark) = inside.and_then(|start| buffer.get_mut(start as usize + 510))
            && self
                .torn
                .try_update(Relaxed, Relaxed, |left| left.checked_sub(1))
                .is_ok()
        {
            *mark ^= 1;
        }
        Ok(())
    }
}

#[test]
fn a_record_being_written_is_read_again() {
    let image = || Disk::new().with(30, file(5, "novo", 1)).image();
    for (torn, issues) in [(1, 0), (3, 0), (4, 1)] {
        let busy = Busy {
            image: image(),
            record: 4 * CLUSTER + 30 * RECORD as u64,
            torn: AtomicUsize::new(torn),
        };
        let (tree, found) = scan(&busy, &request(1), &Control::new()).unwrap();
        assert_eq!(found.total(), issues, "{torn}");
        assert_eq!(names(&tree).len() as u64, 1 - issues);
    }
}

#[test]
fn a_table_that_makes_no_sense_is_refused() {
    let image = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut image = Disk::new().image();
        change(&mut image.0);
        failure(&image)
    };
    let table = 4 * CLUSTER as usize;
    let not_ntfs = image(&|bytes| bytes[3] = b'X');
    assert!(matches!(not_ntfs, MftError::Ntfs(NtfsError::NotNtfs)));
    let no_table = image(&|bytes| bytes[table..].fill(0));
    assert!(matches!(no_table, MftError::Ntfs(NtfsError::Signature)));
    let no_root = image(&|bytes| bytes[table + 5 * RECORD..][..RECORD].fill(0));
    assert!(matches!(no_root, MftError::Inconsistent));

    // A tabela está além do fim do volume, em um buraco ou no próprio registro.
    let mut disk = Disk::new();
    let records = [
        ntfs::runs(&[(Some(1 << 30), 100)]),
        ntfs::runs(&[(Some(4), 99), (Some(125_000), 1)]),
        ntfs::runs(&[(None, 100)]),
        ntfs::runs(&[(Some(i64::MAX as u64 - 200), 100)]),
    ];
    let sizes = Sizes {
        allocated: disk.len(),
        logical: disk.len(),
        ..Sizes::default()
    };
    let records = records
        .map(|runs| RecordBuilder::new(RECORD).non_resident(0x80, "", 0, sizes, &runs))
        .into_iter()
        .chain([
            RecordBuilder::new(RECORD).resident(0x80, "", &[1]),
            disk.own(0, 1).deleted(),
            disk.own(0, 1).extends(at(7)),
        ]);
    for record in records {
        disk.records.insert(0, record);
        assert!(matches!(failure(&disk.image()), MftError::Inconsistent));
    }
}

/// Um disco que falha a partir de certa posição.
struct Broken(Image, u64);

impl Source for Broken {
    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> io::Result<()> {
        if offset + buffer.len() as u64 > self.1 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.0.read_at(offset, buffer)
    }
}

#[test]
fn a_disk_that_fails_stops_the_scan() {
    for limit in [0, CLUSTER, 6 * CLUSTER] {
        for threads in [1, 4] {
            let disk = Broken(Disk::new().image(), limit);
            let error = scan(&disk, &request(threads), &Control::new()).unwrap_err();
            let MftError::Read(error) = error else {
                panic!("{error:?}");
            };
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        }
    }
}

#[test]
fn one_folder_can_be_the_root() {
    let disk = Disk::new()
        .with(30, dir(5, "fora"))
        .with(31, dir(30, "dentro"))
        .with(32, file(31, "a", 1))
        .with(33, file(30, "b", 1))
        .with(34, file(5, "c", 1))
        .with(35, file(99, "sem pasta", 1));
    let from = |raw| {
        let request = Request {
            dir: FileRef::from_raw(raw),
            ..request(2)
        };
        scan(&disk.image(), &request, &Control::new())
    };
    let (tree, _) = from(at(30)).unwrap();
    assert_eq!(names(&tree), ["b", "dentro", "dentro/a"]);
    // Uma pasta apagada, um arquivo e um registro que não existe.
    for raw in [30 | 2 << 48, at(34), at(90), at(5000)] {
        assert!(matches!(from(raw), Err(MftError::Inconsistent)));
    }
}

#[test]
fn special_files_match_the_common_engine() {
    let with_tag = |attributes, tag: u32, name: &str| {
        RecordBuilder::new(RECORD)
            .information(NEW_YEAR, attributes)
            .file_name(at(5), &units(name), 1)
            .resident(0xC0, "", &tag.to_le_bytes())
    };
    let hole = Sizes {
        allocated: 65536,
        logical: 50_000,
        compressed: Some(0),
        sparse: true,
        ..Sizes::default()
    };
    let disk = Disk::new()
        .with(30, with_tag(0x400, JUNCTION, "juncao").dir())
        // Compactado pelo Windows, e tão pequeno que fica no registro.
        .with(
            31,
            with_tag(0x400, WOF, "wof")
                .non_resident(0x80, "", 0, hole, &ntfs::runs(&[(None, 16)]))
                .resident(0x80, "WofCompressedData", &[1; 300]),
        )
        .with(32, with_tag(0x40_0400, 0x9000_001A, "nuvem"))
        .with(
            33,
            dir(5, "pasta da nuvem").resident(0xC0, "", &0x9000_001A_u32.to_le_bytes()),
        )
        .with(34, file(33, "dentro", 1));
    let (tree, _) = read(&disk);
    let entry = |name: &str| {
        let mut children = tree.children(tree.root().id());
        children
            .find(|entry| entry.name() == name.as_bytes())
            .unwrap()
    };
    assert_eq!(entry("juncao").kind(), EntryKind::Link);
    let wof = entry("wof");
    assert_eq!((wof.disk().bytes(), wof.logical().bytes()), (4096, 50_000));
    assert!(wof.attributes().compressed && !wof.attributes().online_only);
    assert!(entry("nuvem").attributes().online_only);
    assert_eq!(entry("nuvem").kind(), EntryKind::File);
    assert_eq!(entry("pasta da nuvem").file_count(), 1);
}

#[test]
fn a_large_random_tree_keeps_the_totals() {
    let mut large = LargeTree::new(30_000, 7);
    let mut disk = Disk::new();
    // As pastas têm registros embaralhados, para que venham fora de ordem.
    let spot = |number: usize| match number {
        0 => 5,
        number => 24 + (number * 7919) % 40_009,
    };
    let mut files = 40_009 + 24;
    let mut records = Vec::new();
    loop {
        let mut items = Vec::new();
        let next = large.next_dir(|name, item| items.push((name.to_vec(), item)));
        let Some(parent) = next.map(spot) else { break };
        for (name, item) in items {
            let name = String::from_utf8(name).unwrap();
            let record = match item.dir {
                Some(number) => (spot(number), dir(parent, &name)),
                None => {
                    files += 1;
                    (files, file(parent, &name, item.logical))
                }
            };
            records.push(record);
        }
    }
    disk.records.extend(records);
    disk.pieces = vec![(4, 7000), (9000, 12_000)];
    let (tree, issues) = read(&disk);
    let (root, totals) = (tree.root(), large.totals());
    assert_eq!(issues, 0);
    assert_eq!(root.disk().bytes(), totals.disk);
    assert_eq!(root.logical().bytes(), totals.logical);
    assert_eq!(root.file_count() as usize, totals.files);
    assert_eq!(root.dir_count() as usize, totals.dirs);
}

#[test]
fn a_huge_folder_arrives_in_parts() {
    let mut disk = Disk::new();
    disk.pieces = vec![(4, 5100)];
    for index in 24..20_024 {
        disk.records
            .insert(index, file(5, &format!("arquivo {index}"), 1));
    }
    let (tree, _) = read(&disk);
    assert_eq!(tree.root().file_count(), 20_000);
    assert_eq!(tree.root().completeness(), Completeness::Complete);
}

/// Um disco com muitos arquivos, criados na hora de ler.
pub(crate) struct Endless {
    records: u64,
    template: Vec<u8>,
    first: Vec<u8>,
    /// Quanto cada leitura demora.
    delay: Duration,
}

/// Posição do nome no registro de [`Endless`].
const NAME: &str = "arq-0000000000.txt";

impl Endless {
    pub(crate) fn new(records: u64, delay: Duration) -> Self {
        let clusters = records.div_ceil(PER_CLUSTER as u64);
        let sizes = Sizes {
            allocated: clusters * CLUSTER,
            logical: records * RECORD as u64,
            ..Sizes::default()
        };
        let runs = ntfs::runs(&[(Some(4), clusters)]);
        let own = RecordBuilder::new(RECORD).non_resident(0x80, "", 0, sizes, &runs);
        Self {
            records,
            template: file(0, NAME, 5000).build(),
            first: own.build(),
            delay,
        }
    }

    /// Um registro em cada dez é uma pasta, e cada uma tem cerca de dez itens.
    fn write(&self, index: u64, record: &mut [u8]) {
        if index == 0 {
            return record.copy_from_slice(&self.first);
        }
        if index != ROOT && index < 24 || index >= self.records {
            return record.fill(0);
        }
        record.copy_from_slice(&self.template);
        let parent = match index {
            ROOT => ROOT,
            index if index < 300 => ROOT,
            index => index / 10 / 10 * 10 + 30,
        };
        if index == ROOT || index.is_multiple_of(10) {
            record[22] |= 2;
        }
        let units: Vec<u8> = units(NAME).iter().flat_map(|x| x.to_le_bytes()).collect();
        let name = record.windows(units.len()).position(|x| x == units);
        let name = name.unwrap();
        record[name - 66..name - 58].copy_from_slice(&at(parent as usize).to_le_bytes());
        let mut number = index;
        for digit in (4..14).rev() {
            record[name + digit * 2] = b'0' + (number % 10) as u8;
            number /= 10;
        }
    }
}

impl Source for Endless {
    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> io::Result<()> {
        std::thread::sleep(self.delay);
        if offset == 0 {
            buffer[..512].copy_from_slice(&boot_sector(8, -10));
            // Um volume grande o bastante para a tabela.
            buffer[40..48].copy_from_slice(&(1u64 << 40).to_le_bytes());
            return Ok(());
        }
        let first = (offset - 4 * CLUSTER) / RECORD as u64;
        for (index, record) in (first..).zip(buffer.as_chunks_mut::<RECORD>().0) {
            self.write(index, record);
        }
        Ok(())
    }
}

#[test]
fn cancelling_before_the_first_read_gives_an_incomplete_tree() {
    let control = Control::new();
    let sink = TreeSink::new(Target::plain(Path::new("/disco"), &control)).unwrap();
    let (tree, issues) = super::finish(sink, 0).unwrap();
    assert_eq!((tree.root().file_count(), issues.total()), (0, 0));
    assert_ne!(tree.root().completeness(), Completeness::Complete);
}

#[test]
fn cancelling_keeps_what_was_read() {
    for in_order in [false, true] {
        let disk = Endless::new(2_000_000, Duration::from_millis(5));
        let control = Control::new();
        let request = Request {
            in_order,
            ..request(4)
        };
        let (tree, late) = std::thread::scope(|scope| {
            let thread = scope.spawn(|| scan(&disk, &request, &control).unwrap());
            while control.progress().items < 4000 {
                std::thread::sleep(Duration::from_millis(1));
            }
            control.cancel();
            let start = Instant::now();
            let (tree, issues) = thread.join().unwrap();
            assert_eq!(issues.total(), 0);
            (tree, start.elapsed())
        });
        assert!(tree.root().file_count() > 100);
        assert!((tree.root().file_count() as u64) < 1_700_000);
        assert_eq!(tree.root().completeness(), Completeness::Partial);
        // A meta é 200 ms com otimização. Aqui basta não ler tudo.
        assert!(late < Duration::from_secs(5), "{late:?}");
    }

    let control = Control::new();
    control.cancel();
    let (tree, _) = scan(&Disk::new().image(), &request(2), &control).unwrap();
    assert_eq!(tree.root().completeness(), Completeness::Partial);
}

#[test]
#[ignore = "usa muita memória e só faz sentido com --release"]
fn three_million_files_stay_within_the_memory_limit() {
    let count = 3_300_000;
    let disk = Endless::new(count, Duration::ZERO);
    let before = peak_memory().unwrap();
    let start = Instant::now();
    let (tree, _) = scan(&disk, &request(8), &Control::new()).unwrap();
    let elapsed = start.elapsed();
    let peak = peak_memory().unwrap() - before;
    let own = tree.memory().bytes as u64;
    let root = tree.root();
    assert_eq!(u64::from(root.file_count() + root.dir_count()), count - 24);
    let ratio = peak as f64 / own as f64;
    println!("{elapsed:?}, pico de {peak}, árvore de {own}, {ratio:.2} vezes");
    assert!(ratio <= 2.3, "{ratio:.2}");
}

#[test]
fn an_ignored_folder_appears_empty() {
    // Uma pasta pode vir antes ou depois da que a contém.
    let disk = Disk::new()
        .with(30, file(41, "fundo", 1))
        .with(31, dir(5, "a"))
        .with(32, file(31, "fica", 1))
        .with(40, dir(31, "sai"))
        .with(41, dir(40, "dentro"))
        .with(42, file(40, "some", 1))
        .with(43, dir(5, "sai"))
        .with(44, file(43, "também fica", 1));
    let image = disk.image();
    let shown = Path::new("X:\\");
    let shown = &std::path::absolute(shown).unwrap();
    let ignored = Ignored::new(shown, &[shown.join("a").join("sai")]);
    let control = Control::new();
    control.follow(vec![hectare_core::ItemPath::root()]);
    let target = Target {
        shown,
        ignored: &ignored,
        control: &control,
        updatable: false,
    };
    let mut sink = TreeSink::new(target).unwrap();
    let table = Table::open(&image).unwrap();
    super::scan(&image, &table, &request(1), &control, &mut sink).unwrap();
    let (tree, _) = super::finish(sink, 0).unwrap();
    check_rules(&tree);
    assert_eq!(
        names(&tree),
        ["a", "a/fica", "a/sai", "sai", "sai/também fica"]
    );
    let a = tree
        .children(tree.root().id())
        .find(|entry| entry.name() == b"a");
    let marks: Vec<_> = tree
        .children(a.unwrap().id())
        .map(|entry| (entry.name().to_vec(), entry.is_ignored()))
        .collect();
    assert!(marks.contains(&(b"sai".to_vec(), true)) && marks.contains(&(b"fica".to_vec(), false)));
    assert_eq!(tree.root().completeness(), Completeness::Complete);
    assert!(control.preview().is_some());
}
