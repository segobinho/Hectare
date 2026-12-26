use super::{
    client::receive,
    protocol::{self, Incoming, Job, Order, Outgoing, Reply, deliver},
    server,
};
use crate::{
    Control, FallbackReason, Issues,
    follow::Target,
    mft::{
        self, MftError, Sink, Source, Table, TreeSink,
        tests::{Disk, Endless, dir, file, paths, request},
    },
};
use hectare_core::{Completeness, Tree};
use hectare_testkit::compare::check_rules;
use std::{io, path::Path, sync::Mutex, time::Duration};

const SHOWN: &str = "X:\\";

/// Varre sem auxiliar.
fn direct(source: &impl Source) -> (Tree, Issues) {
    let (shown, control) = (Path::new(SHOWN), Control::new());
    let mut sink = TreeSink::new(Target::plain(shown, &control)).unwrap();
    let table = Table::open(source).unwrap();
    let damaged = mft::scan(source, &table, &request(1), &control, &mut sink).unwrap();
    mft::finish(sink, damaged).unwrap()
}

/// O que o auxiliar enviaria.
fn messages(source: &impl Source) -> Vec<u8> {
    let (output, control) = (Mutex::new(Vec::new()), Control::new());
    protocol::send_hello(&mut *output.lock().unwrap()).unwrap();
    server::serve(&output, &control, |output| {
        let table = Table::open(source)?;
        mft::scan(source, &table, &request(1), &control, output)
    })
    .unwrap();
    output.into_inner().unwrap()
}

/// Recebe as mensagens como o Hectare faria.
fn read(bytes: &[u8], control: &Control) -> Result<(Tree, Issues), FallbackReason> {
    let mut incoming = Incoming::new(bytes);
    match incoming.reply() {
        Ok(Reply::Hello) => receive(&mut incoming, Target::plain(Path::new(SHOWN), control)),
        _ => Err(FallbackReason::Helper(None)),
    }
}

fn sample() -> Disk {
    Disk::new()
        .with(30, file(40, "b.txt", 5000))
        .with(31, file(5, "ação.txt", 1))
        .with(40, dir(50, "dentro"))
        .with(50, dir(5, "fora"))
        .with(
            51,
            file(5, "um", 70_000).file_name(5 | 1 << 48, &[0x64, 0xD800], 1),
        )
}

/// Uma mensagem montada à mão.
fn message(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut message = (body.len() as u32).to_le_bytes().to_vec();
    message.push(kind);
    message.extend(body);
    message
}

/// Tudo que se vê de cada item, na ordem da árvore.
fn everything(tree: &Tree) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![tree.root().id()];
    while let Some(dir) = pending.pop() {
        for entry in tree.children(dir) {
            pending.push(entry.id());
            found.push(format!(
                "{dir:?} {:?} {:?} {:?} {:?} {:?} {} {:?} {:?}",
                entry.name(),
                entry.kind(),
                entry.disk(),
                entry.logical(),
                entry.modified(),
                entry.is_shared(),
                entry.attributes(),
                entry.completeness(),
            ));
        }
    }
    found
}

#[test]
fn the_tree_is_the_same_with_messages() {
    let mut damaged = sample().image();
    damaged.damage(31);
    let circle = Disk::new()
        .with(30, dir(31, "um"))
        .with(31, dir(30, "dois"))
        // A numeração das pastas recomeça junto com o envio.
        .with(34, dir(5, "pasta"))
        .with(35, file(34, "comum", 1));
    for image in [sample().image(), damaged, circle.image()] {
        let control = Control::new();
        let (tree, issues) = read(&messages(&image), &control).unwrap();
        let (expected, expected_issues) = direct(&image);
        check_rules(&tree);
        assert_eq!(everything(&tree), everything(&expected));
        assert_eq!(tree.root().completeness(), expected.root().completeness());
        assert_eq!(issues.details(), expected_issues.details());
        assert_eq!(control.progress().issues, issues.total());
    }
}

#[test]
fn many_items_fill_many_messages() {
    let disk = Endless::new(60_000, Duration::ZERO);
    let bytes = messages(&disk);
    let mut incoming = Incoming::new(&bytes[..]);
    let mut full = 0;
    loop {
        match incoming.reply().unwrap() {
            Reply::Items(items) => full += usize::from(items.len() > 250 << 10),
            Reply::Done { .. } => break,
            _ => {}
        }
    }
    assert!(full >= 5, "{full}");
    let (tree, _) = read(&bytes, &Control::new()).unwrap();
    // Com `assert_eq`, uma falha mostraria tudo.
    assert!(everything(&tree) == everything(&direct(&disk).0));
}

#[test]
fn progress_arrives_during_the_work() {
    let (output, control) = (Mutex::new(Vec::new()), Control::new());
    server::serve(&output, &control, |_| {
        control.add_items(7, 4096);
        std::thread::sleep(Duration::from_millis(200));
        Ok(0)
    })
    .unwrap();
    let bytes = output.into_inner().unwrap();
    let seen = Control::new();
    receive(
        &mut Incoming::new(&bytes[..]),
        Target::plain(Path::new(SHOWN), &seen),
    )
    .unwrap();
    let progress = seen.progress();
    assert_eq!((progress.items, progress.disk.bytes()), (7, 4096));
}

#[test]
fn a_helper_that_stops_early_is_a_failure() {
    let bytes = messages(&sample().image());
    for len in 0..bytes.len() {
        let result = read(&bytes[..len], &Control::new());
        assert_eq!(result.unwrap_err(), FallbackReason::Helper(None), "{len}");
    }
}

#[test]
fn a_cancelled_scan_keeps_what_arrived() {
    let control = Control::new();
    control.cancel();
    let items = [&[0x80, 0, 0, 0, 0][..], &[1, 1, 0, b'a'], &[1, 1, 0, b'b']].concat();
    let mut bytes = message(1, &1_u32.to_le_bytes());
    bytes.extend(message(3, &items));
    // A mensagem seguinte fica pela metade.
    bytes.extend(&message(3, &items)[..6]);
    let (tree, issues) = read(&bytes, &control).unwrap();
    assert_eq!((paths(&tree).len(), issues.total()), (2, 0));
    assert_eq!(tree.root().completeness(), Completeness::Partial);
}

#[test]
fn a_failure_brings_its_reason() {
    for reason in [
        FallbackReason::NotNtfs,
        FallbackReason::Denied,
        FallbackReason::Read(None),
        FallbackReason::Read(Some(-5)),
        FallbackReason::Inconsistent,
    ] {
        let mut bytes = Vec::new();
        protocol::send_hello(&mut bytes).unwrap();
        protocol::send_failed(&mut bytes, reason).unwrap();
        assert_eq!(read(&bytes, &Control::new()).unwrap_err(), reason);
    }
    let output = Mutex::new(Vec::new());
    server::serve(&output, &Control::new(), |_| {
        Err(MftError::Read(io::ErrorKind::PermissionDenied.into()))
    })
    .unwrap();
    let bytes = output.into_inner().unwrap();
    let denied = Reply::Failed(FallbackReason::Denied);
    assert_eq!(Incoming::new(&bytes[..]).reply().unwrap(), denied);
}

#[test]
fn an_order_arrives_as_it_was_sent() {
    let job = Job {
        drive: 'C',
        dir: 5 | 5 << 48,
        threads: 12,
    };
    let mut bytes = Vec::new();
    protocol::send_job(&mut bytes, &job).unwrap();
    protocol::send_cancel(&mut bytes).unwrap();
    let mut incoming = Incoming::new(&bytes[..]);
    assert_eq!(incoming.order().unwrap(), Order::Job(job));
    assert_eq!(incoming.order().unwrap(), Order::Cancel);
    assert!(incoming.order().is_err());

    // A versão, a letra e as threads são conferidas, e nada pode sobrar.
    let body = &bytes[5..19];
    for (at, value) in [(0, 2), (4, b'c'), (4, b'\\'), (5, 0)] {
        let mut body = body.to_vec();
        body[at] = value;
        let bad = message(16, &body);
        assert!(Incoming::new(&bad[..]).order().is_err(), "{at} {value}");
    }
    let long = message(16, &[body, &[0]].concat());
    assert!(Incoming::new(&long[..]).order().is_err());
    for kind in [0, 1, 3, 18] {
        assert!(Incoming::new(&message(kind, &[])[..]).order().is_err());
    }
}

#[test]
fn a_message_that_makes_no_sense_is_refused() {
    let refused = |bytes: &[u8]| Incoming::new(bytes).reply().unwrap_err().kind();
    let huge = [1, 0, 4, 0, 3];
    let messages = [
        huge.to_vec(),
        // Outra versão, tipo desconhecido, sobra e registros demais.
        message(1, &2_u32.to_le_bytes()),
        message(9, &[]),
        message(4, &[0; 9]),
        message(4, &u64::MAX.to_le_bytes()),
        message(5, &[9, 0, 0, 0, 0]),
        message(2, &[0; 15]),
    ];
    for bytes in messages {
        assert_eq!(refused(&bytes), io::ErrorKind::InvalidData, "{bytes:?}");
    }

    // Duas apresentações, ou nenhuma.
    let hello = message(1, &1_u32.to_le_bytes());
    let done = message(4, &[0; 8]);
    let read = |parts: &[&[u8]]| read(&parts.concat(), &Control::new());
    assert!(read(&[&hello, &done]).is_ok());
    for parts in [&[&hello[..], &hello, &done][..], &[&done]] {
        assert_eq!(read(parts).unwrap_err(), FallbackReason::Helper(None));
    }
}

#[test]
fn items_that_make_no_sense_are_refused() {
    let open = [0x80, 0, 0, 0, 0];
    let folder = [1, 1, 0, b'a'];
    let leaf = [&[0, 1, 0, b'a'][..], &[1; 20]].concat();
    let shared = [&[16, 1, 0, b'b'][..], &[1; 24]].concat();
    let try_with = |parts: &[&[u8]]| {
        let control = Control::new();
        let mut sink = TreeSink::new(Target::plain(Path::new(SHOWN), &control)).unwrap();
        deliver(&parts.concat(), &mut sink).and_then(|()| sink.finish())
    };
    assert!(try_with(&[&open, &folder, &leaf, &shared, &[0x80, 1, 0, 0, 0]]).is_ok());
    // Depois de recomeçar, vale só o que vem depois.
    let again = try_with(&[&open, &folder, &[0x82], &open, &leaf]).unwrap();
    assert_eq!(paths(&again).len(), 1);

    let empty_name = [1, 0, 0];
    let long_name = [1, 200, 0, b'a'];
    let folder_of_nothing = [0x80, 1, 0, 0, 0];
    let bad: [&[&[u8]]; 12] = [
        &[&folder],
        &[&open, &folder_of_nothing],
        &[&open, &open],
        &[&open, &folder, &folder_of_nothing, &open],
        &[&open, &folder, &[0x82], &folder],
        &[&open, &empty_name],
        &[&open, &long_name],
        &[&open, &leaf[..23]],
        &[&open, &shared[..27]],
        &[&open, &[0x83]],
        &[&open, &[32, 1, 0, b'a']],
        &[&open, &[3, 1, 0, b'a'], &[0; 20]],
    ];
    for (number, parts) in bad.iter().enumerate() {
        assert!(try_with(parts).is_err(), "{number}");
    }
}

/// Muda cada byte. Não importa o resultado, só que não haja pânico e que a
/// árvore, se vier, siga as regras.
#[test]
fn a_changed_byte_never_panics() {
    let bytes = messages(&sample().image());
    for at in 0..bytes.len() {
        for change in [1, 0x80, 0xFF] {
            let mut bytes = bytes.clone();
            bytes[at] ^= change;
            if let Ok((tree, _)) = read(&bytes, &Control::new()) {
                check_rules(&tree);
            }
        }
    }
}

#[test]
fn a_name_too_long_for_a_message_is_an_error() {
    let mut output = Outgoing::new(io::sink());
    output.open(0, false).unwrap();
    assert!(output.dir(&vec![b'a'; 1 << 16]).is_err());
    assert_eq!(output.dir(&vec![b'a'; 1 << 15]).unwrap(), 1);
}

/// Grava mensagens certas, para o fuzzing começar delas.
#[test]
#[ignore = "só serve para o fuzzing"]
fn writes_messages_for_fuzzing() {
    let folder = std::env::var_os("HECTARE_MESSAGES").unwrap();
    let hello = message(1, &1_u32.to_le_bytes()).len();
    let circle = Disk::new()
        .with(30, dir(31, "um"))
        .with(31, dir(30, "dois"));
    for (name, image) in [("comum", sample().image()), ("circulo", circle.image())] {
        // O fuzzing começa depois da apresentação.
        let bytes = messages(&image).split_off(hello);
        std::fs::write(Path::new(&folder).join(name), bytes).unwrap();
    }
}

#[cfg(windows)]
mod processes;
