//! Lyricsfile (`Titre.lyricsfile.yaml`) : paroles synchronisées mot à mot, le format
//! de LRCLIB et de LRCGET (brouillon 1.0, https://github.com/tranxuanthang/lyricsfile).
//!
//! Lecteur maison, sans crate : la spécification n'autorise que des mappings, des
//! séquences et des scalaires (chaînes, entiers, booléens, null), sans ancres ni tags.
//! On lit donc le YAML « en blocs » — indentation, `- ` pour les éléments, chaînes
//! nues, entre apostrophes ou entre guillemets, blocs `|` et `>` — plus `[]` et `{}`
//! vides. Le reste du style « en ligne » (`[a, b]`, `{a: 1}`) n'est pas lu : le fichier
//! est alors ignoré et le `.lrc` prend le relais.

use serde::{Deserialize, Serialize};

/// Un mot (ou une syllabe) : son texte garde les espaces qui le suivent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: Option<u64>,
}

/// Une ligne chantée ; `words` vide quand elle n'est synchronisée qu'à la ligne.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lyricsfile {
    pub lines: Vec<Line>,
    pub plain: Option<String>,
}

impl Lyricsfile {
    /// Au moins une ligne découpée en mots.
    pub fn has_words(&self) -> bool {
        self.lines.iter().any(|l| !l.words.is_empty())
    }

    /// Les mêmes paroles en LRC ligne à ligne (`[mm:ss.cc]texte`).
    pub fn to_lrc(&self) -> Option<String> {
        if self.lines.is_empty() {
            return None;
        }
        let lrc = self.lines.iter().map(|l| format!("{}{}", stamp(l.start_ms), l.text)).collect::<Vec<_>>().join("\n");
        Some(lrc)
    }
}

fn stamp(ms: u64) -> String {
    let cs = ms / 10;
    format!("[{:02}:{:02}.{:02}]", cs / 6000, (cs / 100) % 60, cs % 100)
}

/// Lit un Lyricsfile. `None` s'il est illisible, d'une autre version, ou sans paroles.
pub fn parse(source: &str) -> Option<Lyricsfile> {
    let doc = Reader::new(source).document()?;
    let version = doc.get("version").and_then(Value::as_str)?;
    if !version.starts_with("1.") && version != "1" {
        return None;
    }
    let lines = match doc.get("lines") {
        Some(Value::Seq(items)) => items.iter().filter_map(line_of).collect(),
        _ => Vec::new(),
    };
    let plain = doc.get("plain").and_then(Value::as_str).map(str::to_string).filter(|p| !p.trim().is_empty());
    let mut lines: Vec<Line> = lines;
    lines.sort_by_key(|l| l.start_ms);
    (!lines.is_empty() || plain.is_some()).then_some(Lyricsfile { lines, plain })
}

fn line_of(item: &Value) -> Option<Line> {
    let words: Vec<Word> = match item.get("words") {
        Some(Value::Seq(words)) => words
            .iter()
            .filter_map(|w| Some(Word { text: w.get("text")?.as_str()?.to_string(), start_ms: w.get("start_ms")?.as_ms()?, end_ms: w.get("end_ms").and_then(Value::as_ms) }))
            .collect(),
        _ => Vec::new(),
    };
    let text = match item.get("text").and_then(Value::as_str) {
        Some(t) => t.to_string(),
        None if !words.is_empty() => words.iter().map(|w| w.text.as_str()).collect(),
        None => return None,
    };
    Some(Line { text, start_ms: item.get("start_ms")?.as_ms()?, end_ms: item.get("end_ms").and_then(Value::as_ms), words })
}

// ─── YAML en blocs ───

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Map(Vec<(String, Value)>),
    Seq(Vec<Value>),
    Str(String),
    Null,
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    fn as_ms(&self) -> Option<u64> {
        self.as_str()?.trim().parse().ok()
    }
}

struct Row {
    indent: usize,
    text: String,
}

struct Reader {
    rows: Vec<Row>,
    at: usize,
}

impl Reader {
    fn new(source: &str) -> Self {
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        let rows = source
            .lines()
            .map(|l| {
                let l = l.trim_end_matches('\r');
                let text = l.trim_start_matches(' ');
                Row { indent: l.len() - text.len(), text: text.trim_end().to_string() }
            })
            .collect();
        Self { rows, at: 0 }
    }

    /// Ligne utile suivante : ni vide, ni commentaire, ni séparateur de document.
    fn peek(&mut self) -> Option<&Row> {
        while let Some(row) = self.rows.get(self.at) {
            if row.text.is_empty() || row.text.starts_with('#') || (row.indent == 0 && row.text == "---") {
                self.at += 1;
            } else {
                break;
            }
        }
        self.rows.get(self.at).filter(|r| !(r.indent == 0 && r.text == "..."))
    }

    fn document(mut self) -> Option<Value> {
        let indent = self.peek()?.indent;
        let doc = self.block(indent)?;
        // Tout doit avoir été lu : sinon l'indentation est incohérente.
        self.peek().is_none().then_some(doc)
    }

    fn block(&mut self, indent: usize) -> Option<Value> {
        if is_item(&self.peek()?.text) { self.sequence(indent) } else { self.mapping(indent) }
    }

    fn sequence(&mut self, indent: usize) -> Option<Value> {
        let mut items = Vec::new();
        while let Some(row) = self.peek() {
            if row.indent != indent || !is_item(&row.text) {
                break;
            }
            let rest = row.text[1..].trim_start().to_string();
            let inner = indent + (row.text.len() - rest.len());
            if rest.is_empty() {
                self.at += 1;
                items.push(self.nested(indent)?);
            } else if is_item(&rest) || split_key(&rest).is_some() {
                // `- clé: valeur` : la suite du mapping est alignée sur `clé`.
                self.rows[self.at] = Row { indent: inner, text: rest };
                items.push(self.block(inner)?);
            } else {
                self.at += 1;
                items.push(self.scalar_or_block(&rest, indent)?);
            }
        }
        Some(Value::Seq(items))
    }

    fn mapping(&mut self, indent: usize) -> Option<Value> {
        let mut entries = Vec::new();
        while let Some(row) = self.peek() {
            if row.indent < indent {
                break;
            }
            if row.indent > indent || is_item(&row.text) {
                return None;
            }
            let (key, rest) = split_key(&row.text)?;
            self.at += 1;
            let value = if rest.is_empty() {
                // Valeur sur les lignes suivantes : plus indentée, ou une séquence au même niveau.
                match self.peek() {
                    Some(next) if next.indent > indent || (next.indent == indent && is_item(&next.text)) => {
                        let next_indent = next.indent;
                        self.block(next_indent)?
                    }
                    _ => Value::Null,
                }
            } else {
                self.scalar_or_block(&rest, indent)?
            };
            entries.push((key, value));
        }
        Some(Value::Map(entries))
    }

    /// Valeur vide sur la ligne de son `- ` : le contenu suit, plus indenté.
    fn nested(&mut self, indent: usize) -> Option<Value> {
        match self.peek() {
            Some(next) if next.indent > indent => {
                let next_indent = next.indent;
                self.block(next_indent)
            }
            _ => Some(Value::Null),
        }
    }

    fn scalar_or_block(&mut self, text: &str, indent: usize) -> Option<Value> {
        match text.chars().next() {
            Some('|') | Some('>') => Some(Value::Str(self.block_scalar(text, indent))),
            _ => scalar(text),
        }
    }

    /// `|` garde les retours à la ligne, `>` les replie en espaces ; `-` retire le dernier.
    fn block_scalar(&mut self, header: &str, indent: usize) -> String {
        let folded = header.starts_with('>');
        let mut taken: Vec<&Row> = Vec::new();
        while let Some(row) = self.rows.get(self.at) {
            if !row.text.is_empty() && row.indent <= indent {
                break;
            }
            taken.push(row);
            self.at += 1;
        }
        while taken.last().is_some_and(|r| r.text.is_empty()) {
            taken.pop();
            self.at -= 1;
        }
        let base = taken.iter().filter(|r| !r.text.is_empty()).map(|r| r.indent).min().unwrap_or(0);
        let lines: Vec<String> = taken
            .iter()
            .map(|r| if r.text.is_empty() { String::new() } else { format!("{}{}", " ".repeat(r.indent - base), r.text) })
            .collect();
        let mut text = if folded {
            lines.split(|l| l.is_empty()).map(|p| p.join(" ")).collect::<Vec<_>>().join("\n")
        } else {
            lines.join("\n")
        };
        if !header.contains('-') && !text.is_empty() {
            text.push('\n');
        }
        text
    }
}

fn is_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ")
}

/// `clé: reste` ; la clé peut être entre apostrophes ou guillemets.
fn split_key(text: &str) -> Option<(String, String)> {
    let (key, after) = match text.chars().next()? {
        q @ ('\'' | '"') => {
            let end = closing_quote(text, q)?;
            let rest = text[end + 1..].strip_prefix(':')?;
            (unquote(&text[..=end])?, rest)
        }
        '{' | '[' => return None,
        _ => {
            let at = text.find(": ").or_else(|| text.ends_with(':').then(|| text.len() - 1))?;
            (text[..at].trim().to_string(), &text[at + 1..])
        }
    };
    if !after.is_empty() && !after.starts_with(' ') {
        return None;
    }
    Some((key, after.trim().to_string()))
}

fn scalar(text: &str) -> Option<Value> {
    let text = text.trim();
    match text.chars().next() {
        Some(q @ ('\'' | '"')) => {
            let end = closing_quote(text, q)?;
            let tail = text[end + 1..].trim();
            if !tail.is_empty() && !tail.starts_with('#') {
                return None;
            }
            Some(Value::Str(unquote(&text[..=end])?))
        }
        Some('[') => (text == "[]").then(|| Value::Seq(Vec::new())),
        Some('{') => (text == "{}").then(|| Value::Map(Vec::new())),
        _ => {
            let text = text.find(" #").map_or(text, |at| text[..at].trim_end());
            Some(match text {
                "" | "~" | "null" | "Null" | "NULL" => Value::Null,
                _ => Value::Str(text.to_string()),
            })
        }
    }
}

/// Position de l'apostrophe ou du guillemet qui ferme la chaîne ouverte en 0.
fn closing_quote(text: &str, quote: char) -> Option<usize> {
    let bytes = text.as_bytes();
    let q = quote as u8;
    let mut i = 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if quote == '"' => i += 2,
            b if b == q && quote == '\'' && bytes.get(i + 1) == Some(&q) => i += 2,
            b if b == q => return Some(i),
            _ => i += 1,
        }
    }
    None
}

fn unquote(text: &str) -> Option<String> {
    let inner = &text[1..text.len() - 1];
    if text.starts_with('\'') {
        return Some(inner.replace("''", "'"));
    }
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '0' => out.push('\0'),
            ' ' => out.push(' '),
            '/' => out.push('/'),
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            'x' => out.push(hex_char(&mut chars, 2)?),
            'u' => out.push(hex_char(&mut chars, 4)?),
            'U' => out.push(hex_char(&mut chars, 8)?),
            _ => return None,
        }
    }
    Some(out)
}

fn hex_char(chars: &mut std::str::Chars, len: usize) -> Option<char> {
    let hex: String = chars.by_ref().take(len).collect();
    char::from_u32(u32::from_str_radix(&hex, 16).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'exemple de la spécification, tel quel.
    const SPEC: &str = "version: '1.0'

metadata:
  title: 'Example Song'
  artist: 'Example Artist'
  language: 'en'
  instrumental: false

lines:
  - text: 'Hello world'
    start_ms: 1200
    end_ms: 2800
    words:
      - text: 'Hello '
        start_ms: 1200
        end_ms: 1900
      - text: 'world'
        start_ms: 1900
        end_ms: 2800

plain: |
  Hello world
";

    #[test]
    fn reads_the_example_of_the_specification() {
        let file = parse(SPEC).unwrap();
        assert_eq!(file.lines.len(), 1);
        let line = &file.lines[0];
        assert_eq!((line.text.as_str(), line.start_ms, line.end_ms), ("Hello world", 1200, Some(2800)));
        assert_eq!(line.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), vec!["Hello ", "world"]);
        assert_eq!(line.words[1], Word { text: "world".into(), start_ms: 1900, end_ms: Some(2800) });
        assert_eq!(file.plain.as_deref(), Some("Hello world\n"));
        assert!(file.has_words());
    }

    #[test]
    fn sequences_may_sit_at_the_level_of_their_key() {
        let src = "version: \"1.0\"\nmetadata:\n  title: T\n  artist: A\nlines:\n- text: It's \"fine\"\n  start_ms: 61500\n- text: 'Don''t stop'\n  start_ms: 5000\n  words: []\n";
        let file = parse(src).unwrap();
        // Rangées par début, apostrophes doublées et guillemets intérieurs compris.
        assert_eq!(file.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), vec!["Don't stop", "It's \"fine\""]);
        assert!(!file.has_words());
        assert_eq!(file.to_lrc().unwrap(), "[00:05.00]Don't stop\n[01:01.50]It's \"fine\"");
    }

    #[test]
    fn double_quoted_strings_keep_their_escapes() {
        let src = "version: '1.0'\r\nmetadata:\r\n  title: \"Caf\\u00e9\"\r\n  artist: A # commentaire\r\nlines:\r\n  -\r\n    text: \"Ligne \\\"un\\\"\"\r\n    start_ms: 10\r\n";
        let file = parse(src).unwrap();
        assert_eq!(file.lines[0].text, "Ligne \"un\"");
    }

    #[test]
    fn a_line_without_text_is_rebuilt_from_its_words() {
        let src = "version: '1.0'\nmetadata: {}\nlines:\n  - start_ms: 0\n    words:\n      - {text: a}\n";
        // Le style en ligne n'est pas lu : le fichier entier est écarté.
        assert_eq!(parse(src), None);
        let src = "version: '1.0'\nmetadata: {}\nlines:\n  - start_ms: 0\n    words:\n      - text: 'Hel'\n        start_ms: 0\n      - text: 'lo'\n        start_ms: 300\n";
        assert_eq!(parse(src).unwrap().lines[0].text, "Hello");
    }

    #[test]
    fn plain_only_files_and_other_versions() {
        let plain = "version: '1.0'\nmetadata:\n  title: T\n  artist: A\nplain: |-\n  Un\n\n  Deux\n";
        let file = parse(plain).unwrap();
        assert_eq!(file.plain.as_deref(), Some("Un\n\nDeux"));
        assert_eq!(file.to_lrc(), None);
        assert_eq!(parse("version: '2.0'\nplain: x\n"), None);
        assert_eq!(parse("version: '1.0'\nmetadata:\n  instrumental: true\n"), None);
        assert_eq!(parse("pas du yaml"), None);
        assert_eq!(parse("version: '1.0'\n  bad: indent\n"), None);
    }
}
