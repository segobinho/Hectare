//! Regras das telas: textos nos dois idiomas e nenhum valor solto.
//!
//! São conferidas no texto do código. Isso basta para pegar um descuido, que é
//! o objetivo, sem precisar entender Rust por completo.

use serde_json::{Map, Value};
use std::{
    collections::BTreeSet,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

const LANGUAGES: [&str; 2] = ["pt-BR", "en"];

/// Nomes que o sistema operacional escolheu, iguais em qualquer idioma.
const SYSTEM_NAMES: [&str; 2] = ["System Volume Information", "Library/Application Support"];

/// Funções que criam medidas, cores e letras sem passar pelo tema.
const LOOSE_CALLS: [&str; 7] = [
    "px(",
    "rems(",
    "rgb(",
    "rgba(",
    "hsla(",
    "hex(",
    "font_family(\"",
];

/// Métodos com a medida no nome, como `gap_2` ou `text_sm`.
const SIZED_METHODS: [&str; 24] = [
    "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt", "mb", "ml", "mr", "gap",
    "gap_x", "gap_y", "w", "h", "size", "text", "rounded", "min_w", "min_h",
];

/// Confere as telas do projeto que fica em `root` e devolve uma frase por
/// problema.
///
/// # Errors
///
/// Falha se uma pasta ou um arquivo de textos não puder ser lido.
pub fn violations(root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let with_texts = ["apps/desktop", "shared/charts", "shared/exporter"];
    let mut crates = with_texts.map(|name| root.join(name)).to_vec();
    for slice in fs::read_dir(root.join("features"))? {
        crates.push(slice?.path().join("ui"));
    }
    let mut problems = Vec::new();
    for folder in crates.iter().filter(|folder| folder.is_dir()) {
        let name = folder.strip_prefix(root).unwrap_or(folder).display();
        let texts = read_texts(&folder.join("locales"))?;
        let mut used = BTreeSet::new();
        for file in source_files(&folder.join("src"))? {
            let code = Code::parse(&fs::read_to_string(&file)?);
            let file = file.strip_prefix(root).unwrap_or(&file).display();
            let found = code.loose_values().into_iter().chain(code.loose_texts());
            problems.extend(found.map(|(line, problem)| format!("{file}:{line}: {problem}")));
            used.extend(code.keys());
        }
        let found = check_texts(&texts, &used);
        problems.extend(
            found
                .into_iter()
                .map(|problem| format!("{name}: {problem}")),
        );
    }
    problems.sort();
    Ok(problems)
}

/// Junta os arquivos de textos de um crate.
fn read_texts(folder: &Path) -> Result<Map<String, Value>, Box<dyn Error>> {
    let mut texts = Map::new();
    for file in fs::read_dir(folder)? {
        let read: Map<String, Value> = serde_json::from_slice(&fs::read(file?.path())?)?;
        texts.extend(read);
    }
    texts.remove("_version");
    Ok(texts)
}

/// Arquivos do programa, sem os testes.
fn source_files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                if !path.ends_with("tests") {
                    folders.push(path);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && !path.ends_with("tests.rs")
            {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn check_texts(texts: &Map<String, Value>, used: &BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    for key in used {
        if !texts.contains_key(key) {
            problems.push(format!("o texto \"{key}\" não existe"));
        }
    }
    for (key, value) in texts {
        if !used.contains(key) {
            problems.push(format!("o texto \"{key}\" não é usado"));
        }
        let translations = LANGUAGES.map(|language| {
            let text = value.get(language).and_then(Value::as_str);
            text.filter(|text| !text.trim().is_empty())
        });
        for (language, text) in LANGUAGES.iter().zip(translations) {
            if text.is_none() {
                problems.push(format!("o texto \"{key}\" não existe em {language}"));
            }
        }
        if let [Some(one), Some(other)] = translations
            && slots(one) != slots(other)
        {
            problems.push(format!("o texto \"{key}\" recebe valores diferentes"));
        }
    }
    // A ordem dos textos muda com as opções da biblioteca de JSON.
    problems.sort();
    problems
}

/// Nomes entre `%{` e `}`.
fn slots(text: &str) -> BTreeSet<&str> {
    text.split("%{")
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .map(|(name, _)| name)
        .collect()
}

/// Um arquivo sem comentários.
struct Code {
    lines: Vec<String>,
}

impl Code {
    fn parse(text: &str) -> Self {
        let lines = text.lines().map(|line| {
            let is_comment = line.trim_start().starts_with("//");
            // Um atributo só fala com quem programa.
            let is_attribute = line.contains("reason = ") && !line.contains("let reason = ");
            if is_comment || is_attribute {
                String::new()
            } else {
                line.to_owned()
            }
        });
        Self {
            lines: lines.collect(),
        }
    }

    fn numbered(&self) -> impl Iterator<Item = (usize, &str)> {
        (1..).zip(self.lines.iter().map(String::as_str))
    }

    /// Chaves pedidas com `t!`, também quando ela está na linha de baixo.
    fn keys(&self) -> Vec<String> {
        let text = self.lines.join("\n");
        text.match_indices("t!(")
            // `format!(` também termina assim.
            .filter(|&(start, _)| !text[..start].ends_with(char::is_alphanumeric))
            .map(|(start, call)| &text[start + call.len()..])
            .filter_map(|rest| rest.trim_start().strip_prefix('"')?.split_once('"'))
            .map(|(key, _)| key.to_owned())
            .collect()
    }

    fn loose_values(&self) -> Vec<(usize, String)> {
        let mut found = Vec::new();
        for (number, line) in self.numbered() {
            for call in LOOSE_CALLS {
                if starts_word(line, call) {
                    found.push((
                        number,
                        format!("valor solto: {}", call.trim_end_matches('"')),
                    ));
                }
            }
            found.extend(
                line.split('.')
                    .skip(1)
                    .filter_map(|rest| rest.split_once("()"))
                    .filter(|(method, _)| has_size_in_name(method))
                    .map(|(method, _)| (number, format!("valor solto: .{method}()"))),
            );
            for literal in literals(line) {
                let hex = literal.strip_prefix('#');
                if hex.is_some_and(|hex| hex.len() >= 6 && is_hex(hex)) {
                    found.push((number, format!("cor solta: {literal}")));
                }
            }
        }
        found
    }

    /// Frases escritas no código em vez de no arquivo de textos.
    fn loose_texts(&self) -> Vec<(usize, String)> {
        self.numbered()
            .flat_map(|(number, line)| literals(line).map(move |text| (number, text)))
            .filter(|(_, text)| is_phrase(text) && !SYSTEM_NAMES.contains(text))
            .map(|(number, text)| (number, format!("texto sem tradução: \"{text}\"")))
            .collect()
    }
}

/// Procura `call` como função, e não como fim de outro nome ou método.
fn starts_word(line: &str, call: &str) -> bool {
    line.match_indices(call).any(|(start, _)| {
        let before = line[..start].chars().next_back();
        let is_method = call.starts_with("font_family");
        is_method || before.is_none_or(|before| !before.is_alphanumeric() && !"._".contains(before))
    })
}

fn has_size_in_name(method: &str) -> bool {
    let Some((name, size)) = method.rsplit_once('_') else {
        return false;
    };
    // `min_w_0` e `size_full` não dependem do tema.
    let is_size = size.parse::<u16>().is_ok_and(|size| size > 0)
        || ["xs", "sm", "base", "md", "lg", "xl", "2xl"].contains(&size);
    is_size && SIZED_METHODS.contains(&name)
}

fn is_hex(text: &str) -> bool {
    text.chars().all(|letter| letter.is_ascii_hexdigit())
}

/// Textos entre aspas de uma linha.
fn literals(line: &str) -> impl Iterator<Item = &str> {
    line.split('"').skip(1).step_by(2)
}

/// Duas palavras seguidas, ou uma letra com acento.
fn is_phrase(text: &str) -> bool {
    let is_word = |word: &str| word.chars().all(char::is_alphabetic) && word.len() > 1;
    let words: Vec<_> = text.split(' ').collect();
    let has_two_words = words
        .windows(2)
        .any(|pair| pair.iter().all(|word| is_word(word)));
    let has_accent = text
        .chars()
        .any(|letter| letter.is_alphabetic() && !letter.is_ascii());
    has_two_words || has_accent
}
