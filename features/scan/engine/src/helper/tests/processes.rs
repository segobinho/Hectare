//! O canal e o auxiliar com dois processos de verdade.
//!
//! O auxiliar é este mesmo programa de testes, que roda só [`as_helper`]. Aqui
//! ele não é administrador, e por isso alguns casos usam um disco simulado.

use super::super::windows::{GRACE, Output, answer, run_if_asked, scan};
use super::{Endless, everything};
use crate::{
    Control, Engine, FallbackReason, Issues, Options, UsedEngine,
    follow::Target,
    helper::Job,
    mft::{self, ROOT, Request, Table, tests::request},
    sys::windows::{elevate, pipe::Pipe, process, raw_volume},
};
use hectare_core::{Completeness, Tree};
use hectare_testkit::measure::peak_memory;
use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, Read, Write},
    num::NonZeroUsize,
    os::windows::io::OwnedHandle,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

/// Itens do disco simulado.
const FEW: u64 = 60_000;
const MANY: u64 = 3_300_000;

/// Os argumentos que fazem este programa virar o auxiliar.
fn arguments(role: &str, name: &str) -> [String; 7] {
    [
        "--exact",
        "helper::tests::processes::as_helper",
        "--ignored",
        "--nocapture",
        role,
        name,
        &std::process::id().to_string(),
    ]
    .map(str::to_owned)
}

fn command(role: &str, name: &str) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(arguments(role, name)).stdout(Stdio::null());
    command
}

fn launch(role: &'static str) -> impl FnOnce(&str) -> io::Result<OwnedHandle> + Send {
    move |name| command(role, name).spawn().map(OwnedHandle::from)
}

/// Não é um teste: é o que o outro processo faz.
#[test]
#[ignore = "só serve para os outros testes"]
fn as_helper() {
    let arguments: Vec<_> = env::args().skip(5).collect();
    let [role, name, parent] = &arguments[..] else {
        return;
    };
    let parent_id = parent.parse().unwrap();
    let simulated = |records, delay| {
        move |job: &Job, control: &Control, output: &mut Output<'_, '_>| {
            let disk = Endless::new(records, delay);
            let request = Request {
                threads: job.threads.into(),
                ..request(1)
            };
            let damaged = mft::scan(&disk, &Table::open(&disk)?, &request, control, output)?;
            write_peak();
            Ok(damaged)
        }
    };
    let result = match role.as_str() {
        "real" => {
            let asked = ["--hectare-helper", name, parent].map(OsString::from);
            let code = run_if_asked(asked.into_iter()).unwrap();
            assert_eq!(code, ExitCode::SUCCESS);
            Ok(())
        }
        "few" => answer(name, parent_id, simulated(FEW, Duration::ZERO)),
        "many" => answer(name, parent_id, simulated(MANY, Duration::ZERO)),
        "slow" => answer(name, parent_id, simulated(MANY, Duration::from_millis(100))),
        "steady" => answer(name, parent_id, simulated(MANY, Duration::from_millis(20))),
        "stuck" => answer(name, parent_id, |_, _, _| {
            thread::sleep(Duration::from_secs(60));
            Ok(0)
        }),
        "crash" => answer(name, parent_id, |_, _, _| std::process::exit(7)),
        "silent" => {
            let _pipe = Pipe::connect(name).unwrap();
            thread::sleep(Duration::from_secs(5));
            Ok(())
        }
        "wrong parent" => answer(name, 4, |_, _, _| Ok(0)),
        "absent" => Ok(()),
        role => panic!("{role}"),
    };
    assert_eq!(result.is_ok(), role != "wrong parent", "{result:?}");
}

/// Conta quanta memória este processo já usou, se o teste pediu.
fn write_peak() {
    if let Ok(path) = env::var(PEAK) {
        fs::write(path, peak_memory().unwrap().to_string()).unwrap();
    }
}

/// Variável com o arquivo em que o auxiliar anota a memória que usou.
const PEAK: &str = "HECTARE_HELPER_PEAK";

fn job(threads: u8) -> Job {
    Job {
        drive: 'C',
        dir: ROOT | 1 << 48,
        threads,
    }
}

type Outcome = Result<(Tree, Issues), FallbackReason>;

/// Varre com o auxiliar no papel pedido. Devolve também o processo dele.
fn scan_as(role: &'static str, threads: u8, control: &Control) -> (Outcome, OwnedHandle) {
    scan_with_grace(GRACE, role, threads, control)
}

fn scan_with_grace(
    grace: Duration,
    role: &'static str,
    threads: u8,
    control: &Control,
) -> (Outcome, OwnedHandle) {
    let started = Arc::new(Mutex::new(None));
    let keep = Arc::clone(&started);
    let outcome = scan(
        &job(threads),
        Target::plain(Path::new("X:\\"), control),
        grace,
        move |name| {
            let helper = launch(role)(name)?;
            *keep.lock().unwrap() = Some(helper.try_clone()?);
            Ok(helper)
        },
    );
    let helper = started.lock().unwrap().take().unwrap();
    (outcome, helper)
}

/// Espera o auxiliar terminar sozinho.
fn check_gone(helper: &OwnedHandle) {
    let start = Instant::now();
    while process::is_running(helper) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "o auxiliar ficou aberto"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_tree_comes_from_another_process() {
    let control = Control::new();
    let (outcome, helper) = scan_as("few", 1, &control);
    let (tree, issues) = outcome.unwrap();
    let expected = super::direct(&Endless::new(FEW, Duration::ZERO)).0;
    assert!(everything(&tree) == everything(&expected));
    assert_eq!(issues.total(), 0);
    check_gone(&helper);
}

#[test]
fn a_helper_that_fails_is_noticed_and_leaves() {
    for role in ["crash", "absent", "wrong parent"] {
        let start = Instant::now();
        let (outcome, helper) = scan_as(role, 1, &Control::new());
        let error = outcome.unwrap_err();
        assert!(matches!(error, FallbackReason::Helper(_)), "{error:?}");
        assert!(start.elapsed() < Duration::from_secs(10), "{role}");
        check_gone(&helper);
    }
}

#[test]
fn cancelling_answers_fast_and_the_helper_leaves() {
    // Lendo, presa em uma leitura e sem nem se apresentar.
    for role in ["slow", "stuck", "silent"] {
        let control = Control::new();
        let (outcome, helper, late) = thread::scope(|scope| {
            let scanning = scope.spawn(|| scan_as(role, 4, &control));
            thread::sleep(Duration::from_millis(1500));
            control.cancel();
            let start = Instant::now();
            let (outcome, helper) = scanning.join().unwrap();
            (outcome, helper, start.elapsed())
        });
        let (tree, issues) = outcome.unwrap();
        println!("{role}: {late:?}, {} itens", tree.memory().slots);
        assert_ne!(tree.root().completeness(), Completeness::Complete);
        assert_eq!(issues.total(), 0);
        // A meta é 200 ms com otimização. Aqui basta não esperar o auxiliar.
        assert!(late < Duration::from_secs(1), "{role} {late:?}");
        if role != "silent" {
            check_gone(&helper);
        }
    }
}

/// O auxiliar para de ler e envia o que tem. O prazo longo faz o resultado não
/// depender da pressa do computador.
#[test]
fn cancelling_keeps_what_the_helper_read() {
    let grace = Duration::from_secs(60);
    let control = Control::new();
    let (outcome, helper) = thread::scope(|scope| {
        let scanning = scope.spawn(|| scan_with_grace(grace, "steady", 2, &control));
        while control.progress().items < 1000 {
            thread::sleep(Duration::from_millis(1));
        }
        control.cancel();
        scanning.join().unwrap()
    });
    let (tree, _) = outcome.unwrap();
    let slots = tree.memory().slots;
    assert!((1000..MANY as usize).contains(&slots), "{slots} itens");
    assert_ne!(tree.root().completeness(), Completeness::Complete);
    check_gone(&helper);
}

#[test]
fn cancelling_before_the_answer_opens_nothing() {
    let control = Control::new();
    let (sender, receiver) = std::sync::mpsc::channel();
    let start = Instant::now();
    let (tree, _) = thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(Duration::from_millis(50));
            control.cancel();
        });
        // A pessoa só responde depois do cancelamento.
        scan(
            &job(1),
            Target::plain(Path::new("X:\\"), &control),
            GRACE,
            move |name| {
                thread::sleep(Duration::from_millis(400));
                let result = command("few", name).stderr(Stdio::null()).status();
                sender.send(result.unwrap().success()).unwrap();
                Err(io::ErrorKind::Other.into())
            },
        )
        .unwrap()
    });
    assert!(start.elapsed() < Duration::from_millis(350));
    assert_ne!(tree.root().completeness(), Completeness::Complete);
    let found_the_pipe = receiver.recv().unwrap();
    assert!(!found_the_pipe);
}

#[test]
fn a_refusal_has_its_own_reason() {
    let refuse = |_: &str| Err(io::Error::from_raw_os_error(1223));
    let result = scan(
        &job(1),
        Target::plain(Path::new("X:\\"), &Control::new()),
        GRACE,
        refuse,
    );
    assert_eq!(result.unwrap_err(), FallbackReason::Refused);
    let fail = |_: &str| Err(io::Error::from_raw_os_error(225));
    let result = scan(
        &job(1),
        Target::plain(Path::new("X:\\"), &Control::new()),
        GRACE,
        fail,
    );
    assert_eq!(result.unwrap_err(), FallbackReason::Helper(Some(225)));
}

#[test]
fn whoever_connects_first_must_be_the_helper() {
    let start = Instant::now();
    let result = scan(
        &job(1),
        Target::plain(Path::new("X:\\"), &Control::new()),
        GRACE,
        |name| {
            // Este processo entra no lugar do auxiliar.
            let intruder = Pipe::connect(name)?;
            std::mem::forget(intruder);
            launch("absent")("sem nome")
        },
    );
    assert_eq!(result.unwrap_err(), FallbackReason::Helper(None));
    // É recusado na hora, sem esperar que ele diga algo.
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_pipe_takes_a_single_visitor_and_no_strange_name() {
    let (pipe, name) = Pipe::create().unwrap();
    let (_other, another) = Pipe::create().unwrap();
    assert_ne!(name, another);
    let mut visitor = Some(Pipe::connect(&name).unwrap());
    pipe.accept(&mut || true).unwrap();
    assert_eq!(pipe.client().unwrap(), std::process::id());
    assert_eq!(
        visitor.as_ref().unwrap().server().unwrap(),
        std::process::id()
    );
    assert!(Pipe::connect(&name).is_err());
    visitor.take();
    assert!(Pipe::connect(&name).is_err());

    for bad in [
        "",
        "abc",
        r"..\..\C$\0123456789abcdef01234567",
        &"g".repeat(32),
    ] {
        let error = Pipe::connect(bad).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }
}

#[test]
fn giving_up_does_not_wait_for_a_pause_in_the_data() {
    let (pipe, name) = Pipe::create().unwrap();
    let visitor = Pipe::connect(&name).unwrap();
    visitor.during(|| true).write_all(b"pronto").unwrap();
    let mut buffer = [0; 6];
    let error = pipe.during(|| false).read(&mut buffer).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    // Nada se perdeu, e desistir no meio de uma espera também funciona.
    pipe.during(|| true).read_exact(&mut buffer).unwrap();
    assert_eq!(&buffer, b"pronto");
    let mut left = 3;
    let few = || {
        left -= 1;
        left > 0
    };
    let error = pipe.during(few).read(&mut buffer).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn only_the_exact_arguments_make_a_helper() {
    let run = |arguments: &[&str]| run_if_asked(arguments.iter().map(OsString::from));
    assert_eq!(run(&[]), None);
    assert_eq!(run(&["scan", "--hectare-helper"]), None);
    for bad in [
        &["--hectare-helper"][..],
        &["--hectare-helper", "x"],
        &["--hectare-helper", "x", "y"],
        &["--hectare-helper", "x", "1"],
        &["--hectare-helper", "x", "1", "z"],
    ] {
        assert_eq!(run(bad), Some(ExitCode::FAILURE), "{bad:?}");
    }
}

/// O próprio auxiliar, sem administrador: conta que não pôde ler o disco. Com
/// administrador, lê o volume do sistema.
#[test]
fn the_real_helper_answers() {
    let is_admin = fs::File::open(r"\\.\C:").is_ok();
    if is_admin {
        return println!("testado em `the_real_helper_reads_a_quiet_volume`");
    }
    let (outcome, helper) = scan_as("real", 2, &Control::new());
    assert_eq!(outcome.unwrap_err(), FallbackReason::Denied);
    check_gone(&helper);
}

/// Lê um volume de verdade, com o auxiliar aberto pelo pedido de permissão. No
/// GitHub, o Windows permite sem perguntar.
fn scan_volume(drive: char, control: &Control) -> (Tree, Issues) {
    let root = PathBuf::from(format!("{drive}:\\"));
    let job = Job {
        drive,
        dir: raw_volume::ntfs_dir(&root).unwrap().unwrap(),
        threads: 8,
    };
    let launch = |name: &str| elevate::run_as_admin(&arguments("real", name).join(" "));
    scan(&job, Target::plain(&root, control), GRACE, launch).unwrap()
}

fn scan_here(drive: char) -> (Tree, Issues) {
    let options = Options {
        engine: Engine::Mft,
        threads: NonZeroUsize::new(8),
        ..Options::default()
    };
    let root = PathBuf::from(format!("{drive}:\\"));
    let scan = crate::scan(&root, &options, &Control::new()).unwrap();
    assert_eq!(scan.engine, UsedEngine::Mft, "{:?}", scan.fallback);
    (scan.tree, scan.issues)
}

fn drive(variable: &str) -> char {
    let root = env::var(variable).expect("falta preparar o disco");
    root.chars().next().unwrap()
}

/// O que se vê de cada item, pelo caminho. A ordem de leitura varia.
fn sorted(tree: &Tree) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![(tree.root().id(), String::new())];
    while let Some((dir, above)) = pending.pop() {
        for entry in tree.children(dir) {
            let path = format!("{above}/{:?}", entry.name());
            found.push(format!(
                "{path} {:?} {:?} {:?} {:?} {} {:?} {:?}",
                entry.kind(),
                entry.disk(),
                entry.logical(),
                entry.modified(),
                entry.is_shared(),
                entry.attributes(),
                entry.completeness(),
            ));
            pending.push((entry.id(), path));
        }
    }
    found.sort_unstable();
    found
}

#[test]
#[ignore = "exige um disco de teste e administrador"]
fn the_real_helper_reads_a_quiet_volume() {
    let drive = drive("HECTARE_NTFS_MOUNT");
    let (here, there) = (scan_here(drive), scan_volume(drive, &Control::new()));
    let (one, other) = (sorted(&here.0), sorted(&there.0));
    assert!(one == other);
    assert_eq!((here.1.total(), there.1.total()), (0, 0));
    println!("{} itens iguais com o auxiliar", one.len());
}

#[test]
#[ignore = "exige um disco grande e administrador"]
fn the_real_helper_is_almost_as_fast() {
    let drive = drive("HECTARE_LARGE_VOLUME");
    let mut times: [Vec<Duration>; 2] = Default::default();
    for _ in 0..5 {
        let start = Instant::now();
        drop(scan_here(drive));
        times[0].push(start.elapsed());
        let start = Instant::now();
        drop(scan_volume(drive, &Control::new()));
        times[1].push(start.elapsed());
    }
    let [here, there] = times.map(|mut times| {
        times.sort_unstable();
        times[2]
    });
    println!("sem auxiliar {here:?}, com auxiliar {there:?}");

    for wait in [0, 50, 200, 400, 800, 1500] {
        let control = Control::new();
        let late = thread::scope(|scope| {
            let scanning = scope.spawn(|| scan_volume(drive, &control));
            thread::sleep(Duration::from_millis(wait));
            control.cancel();
            let start = Instant::now();
            scanning.join().unwrap();
            start.elapsed()
        });
        println!("cancelada em {wait} ms, parou em {late:?}");
        assert!(late < Duration::from_millis(400), "{late:?}");
    }
    thread::sleep(Duration::from_secs(1));
    let list = Command::new("tasklist").output().unwrap().stdout;
    let own = env::current_exe().unwrap();
    // O `tasklist` corta nomes longos.
    let own = &own.file_name().unwrap().to_str().unwrap()[..20];
    let open = String::from_utf8_lossy(&list).matches(own).count();
    assert_eq!(open, 1, "sobrou um auxiliar");
}

/// Outra conta do computador, sem ser administradora, tenta entrar no canal.
#[test]
#[ignore = "cria uma conta no computador"]
fn another_account_cannot_connect() {
    // A conta `$who` abre o canal e sai com zero se conseguir.
    let script = r#"
        $ErrorActionPreference = 'Stop'
        $try = "try { `$p = New-Object IO.Pipes.NamedPipeClientStream '.', '$env:PIPE', 'InOut'; `$p.Connect(2000); exit 0 } catch [UnauthorizedAccessException] { exit 5 } catch { exit 9 }"
        $code = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($try))
        $run = @{ FilePath = 'powershell'; ArgumentList = '-NoProfile', '-EncodedCommand', $code; Wait = $true; PassThru = $true; WorkingDirectory = 'C:' }
        if ($env:OTHER) {
            $password = ConvertTo-SecureString "Aa1!$([guid]::NewGuid())" -AsPlainText -Force
            New-LocalUser hectare-teste -Password $password | Out-Null
            $run.Credential = New-Object PSCredential 'hectare-teste', $password
        }
        (Start-Process @run).ExitCode
        if ($env:OTHER) { Remove-LocalUser hectare-teste }
    "#;
    let try_as = |other: &str| {
        let (_pipe, name) = Pipe::create().unwrap();
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .env("PIPE", format!("hectare-{name}"))
            .env("OTHER", other)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let errors = String::from_utf8_lossy(&output.stderr).into_owned();
        (text, errors)
    };
    let (own, other) = (try_as(""), try_as("sim"));
    assert_eq!(
        (own.0.as_str(), other.0.as_str()),
        ("0", "5"),
        "{own:?} {other:?}"
    );
    println!("a própria conta entra, e a outra é recusada");
}

/// Compara tempo e memória com e sem o auxiliar, em um disco simulado.
#[test]
#[ignore = "usa muita memória e só faz sentido com --release"]
fn the_helper_costs_little() {
    let shown = Path::new("X:\\");
    let file = tempfile::NamedTempFile::new().unwrap();
    let before = peak_memory().unwrap();
    let path = file.path().to_owned();
    let (tree, _) = scan(
        &job(8),
        Target::plain(shown, &Control::new()),
        GRACE,
        move |name| {
            let mut command = command("many", name);
            command.env(PEAK, path).spawn().map(OwnedHandle::from)
        },
    )
    .unwrap();
    let own = peak_memory().unwrap() - before;
    let other: u64 = fs::read_to_string(file.path()).unwrap().parse().unwrap();
    // O auxiliar vazio também ocupa alguma coisa, que entra na conta.
    let ratio = (own + other) as f64 / tree.memory().bytes as f64;
    drop(tree);

    let with = || drop(scan_as("many", 8, &Control::new()).0.unwrap());
    let without = || {
        let disk = Endless::new(MANY, Duration::ZERO);
        let (control, table) = (Control::new(), Table::open(&disk).unwrap());
        let mut sink = mft::TreeSink::new(Target::plain(shown, &control)).unwrap();
        mft::scan(&disk, &table, &request(8), &control, &mut sink).unwrap();
        mft::finish(sink, 0).unwrap();
    };
    let time = |work: &dyn Fn()| {
        let start = Instant::now();
        work();
        start.elapsed()
    };
    let mut times: Vec<_> = (0..5).map(|_| (time(&with), time(&without))).collect();
    times.sort_unstable();
    let with = times[2].0;
    times.sort_unstable_by_key(|times| times.1);
    let without = times[2].1;
    println!("com auxiliar {with:?}, sem {without:?}, os dois com {ratio:.2} vezes a árvore");
    assert!(ratio <= 2.3, "{ratio:.2}");
}
