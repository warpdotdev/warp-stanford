use std::path::Path;

use arborium::tree_sitter::{Parser, QueryCursor, StreamingIterator};
use warp_util::standardized_path::StandardizedPath;

use crate::{SUPPORTED_LANGUAGES, language_by_filename, language_by_local_filename, load_language};

/// Validate that every supported language can be loaded successfully.
/// This catches invalid node types, syntax errors, and other issues in .scm query files
/// (highlights, indents, identifiers) that would otherwise only surface at runtime.
#[test]
fn all_supported_languages_load_successfully() {
    let failures: Vec<_> = SUPPORTED_LANGUAGES
        .iter()
        .filter(|lang| load_language(lang).is_none())
        .collect();

    assert!(
        failures.is_empty(),
        "The following languages failed to load:\n{}",
        failures
            .iter()
            .map(|lang| format!("  - {lang}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Both `.html` and the legacy three-character `.htm` extension should resolve to
/// the same HTML language entry. `.htm` is widely produced by static-site generators
/// and historical web tooling (DOS 8.3 filename limits) and is already treated as
/// an HTML/text file elsewhere in the codebase
/// (see `is_development_text_extension` in `crates/warp_util/src/file_type.rs`).
#[test]
fn html_extensions_resolve_to_html() {
    for filename in ["index.html", "index.htm"] {
        let path = StandardizedPath::try_new(&format!("/tmp/{filename}"))
            .expect("test path should be absolute");
        let language = language_by_filename(&path)
            .unwrap_or_else(|| panic!("expected {filename} to resolve to a language"));
        assert_eq!(
            language.display_name(),
            "HTML",
            "{filename} should resolve to HTML",
        );
    }
}

#[test]
fn local_html_extensions_resolve_to_html() {
    for filename in ["index.html", "index.htm"] {
        let path = Path::new(filename);
        let language = language_by_local_filename(path)
            .unwrap_or_else(|| panic!("expected {filename} to resolve to a language"));
        assert_eq!(
            language.display_name(),
            "HTML",
            "{filename} should resolve to HTML",
        );
    }
}

/// `.command` is the macOS convention for double-clickable shell scripts.
/// Make sure `language_by_filename` recognizes it as shell so the editor
/// renders syntax highlighting instead of the
/// "Language support is unavailable for this file type" footer.
#[test]
fn command_extension_resolves_to_shell() {
    let path =
        StandardizedPath::try_new("/tmp/script.command").expect("test path should be absolute");
    let language =
        language_by_filename(&path).expect("`.command` files should resolve to a language");
    assert_eq!(language.display_name(), "Shell");
}

#[test]
fn local_command_extension_resolves_to_shell() {
    let language = language_by_local_filename(Path::new("script.command"))
        .expect("`.command` files should resolve to a language");
    assert_eq!(language.display_name(), "Shell");
}

/// `.md` and `.markdown` should resolve to the Markdown language so the editor applies
/// syntax highlighting to Markdown source files.
#[test]
fn markdown_extensions_resolve_to_markdown() {
    for filename in ["README.md", "notes.markdown"] {
        let path = StandardizedPath::try_new(&format!("/tmp/{filename}"))
            .expect("test path should be absolute");
        let language = language_by_filename(&path)
            .unwrap_or_else(|| panic!("expected {filename} to resolve to a language"));
        assert_eq!(
            language.display_name(),
            "Markdown",
            "{filename} should resolve to Markdown",
        );
    }
}

/// `.dart` files resolve to Dart so the editor highlights them instead of showing
/// "Language support is unavailable for this file type".
#[test]
fn dart_extension_resolves_to_dart() {
    let path = StandardizedPath::try_new("/tmp/main.dart").expect("test path should be absolute");
    let language = language_by_filename(&path).expect("`.dart` files should resolve to a language");
    assert_eq!(language.display_name(), "Dart");
}

#[test]
fn local_dart_extension_resolves_to_dart() {
    let language = language_by_local_filename(Path::new("main.dart"))
        .expect("`.dart` files should resolve to a language");
    assert_eq!(language.display_name(), "Dart");
}

/// The bundled Dart highlight query should capture the pieces of a typical file: keywords,
/// type names, function and method names, strings, numbers and comments. This guards against
/// the grammar loading but producing no highlights.
#[test]
fn dart_highlight_query_captures_dart_syntax() {
    let source = r#"// Entry point
import 'dart:math';

class Counter {
  final String label;
  int count = 0;

  Counter(this.label);

  int increment(int by) {
    if (by > 0) {
      count += by;
    }
    return count;
  }
}

Future<void> main() async {
  final counter = Counter('clicks');
  for (var i = 0; i < 3; i++) {
    counter.increment(2);
  }
  print(max(counter.count, 1.5));
}
"#;
    let language = load_language("dart").expect("dart should load");
    let mut parser = Parser::new();
    parser
        .set_language(&language.grammar)
        .expect("dart grammar should be compatible with the parser");
    let tree = parser
        .parse(source, None)
        .expect("dart source should parse");
    assert!(
        !tree.root_node().has_error(),
        "dart source should parse without errors"
    );

    let capture_names = language.highlight_query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut captures = cursor.captures(
        &language.highlight_query,
        tree.root_node(),
        source.as_bytes(),
    );
    let mut captured = Vec::new();
    while let Some((query_match, capture_index)) = captures.next() {
        let capture = query_match.captures[*capture_index];
        let text = &source[capture.node.byte_range()];
        captured.push((text.to_string(), capture_names[capture.index as usize]));
    }

    let is_captured_as = |text: &str, prefix: &str| {
        captured
            .iter()
            .any(|(t, name)| t == text && name.split('.').next() == Some(prefix))
    };
    for (text, prefix) in [
        ("import", "keyword"),
        ("class", "keyword"),
        ("final", "keyword"),
        ("if", "keyword"),
        ("return", "keyword"),
        ("async", "keyword"),
        ("for", "keyword"),
        ("var", "keyword"),
        ("Counter", "type"),
        ("String", "type"),
        ("int", "type"),
        ("Future", "type"),
        ("increment", "function"),
        ("main", "function"),
        ("print", "function"),
        ("max", "function"),
        ("'clicks'", "string"),
        ("'dart:math'", "string"),
        ("3", "number"),
        ("1.5", "number"),
        ("// Entry point", "comment"),
    ] {
        assert!(
            is_captured_as(text, prefix),
            "expected `{text}` to be captured as `{prefix}`, got {captured:?}"
        );
    }
}

/// Luau is derived from Lua and has no bundled grammar of its own, so `.luau` files should resolve
/// to Lua and get its syntax highlighting.
#[test]
fn luau_extension_resolves_to_lua() {
    let path = StandardizedPath::try_new("/tmp/script.luau").expect("test path should be absolute");
    let language = language_by_filename(&path).expect("`.luau` files should resolve to a language");
    assert_eq!(language.display_name(), "Lua");
}

#[test]
fn local_luau_extension_resolves_to_lua() {
    let language = language_by_local_filename(Path::new("script.luau"))
        .expect("`.luau` files should resolve to a language");
    assert_eq!(language.display_name(), "Lua");
}
