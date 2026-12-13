use maud::{Markup, PreEscaped};

const KEYWORDS: &[&str] = &[
    "pragma",
    "solidity",
    "import",
    "as",
    "from",
    "contract",
    "interface",
    "library",
    "abstract",
    "is",
    "struct",
    "enum",
    "event",
    "error",
    "modifier",
    "function",
    "constructor",
    "fallback",
    "receive",
    "returns",
    "return",
    "public",
    "external",
    "internal",
    "private",
    "view",
    "pure",
    "payable",
    "virtual",
    "override",
    "constant",
    "immutable",
    "memory",
    "storage",
    "calldata",
    "indexed",
    "anonymous",
    "if",
    "else",
    "for",
    "while",
    "do",
    "break",
    "continue",
    "try",
    "catch",
    "revert",
    "require",
    "assert",
    "emit",
    "new",
    "delete",
    "using",
    "unchecked",
    "assembly",
    "type",
    "true",
    "false",
];

const TYPES: &[&str] = &[
    "address", "bool", "string", "bytes", "mapping", "uint", "int", "uint8", "uint16", "uint32",
    "uint64", "uint96", "uint128", "uint160", "uint256", "int8", "int16", "int32", "int64",
    "int128", "int256", "bytes1", "bytes4", "bytes20", "bytes32",
];

fn escape_html_into(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

/// Fast zero-dependency server-side Solidity syntax highlighter with line numbers.
pub fn highlight_solidity(source: &str) -> Markup {
    let mut html_out = String::with_capacity(source.len() * 2);
    html_out.push_str("<div class=\"code-lines\">");
    let mut in_block_comment = false;

    for (idx, line) in source.lines().enumerate() {
        html_out.push_str("<div class=\"code-line\"><span class=\"ln\">");
        html_out.push_str(&(idx + 1).to_string());
        html_out.push_str("</span><span class=\"lc\">");
        highlight_line(line, &mut in_block_comment, &mut html_out);
        html_out.push_str("</span></div>");
    }

    html_out.push_str("</div>");
    PreEscaped(html_out)
}

fn highlight_line(line: &str, in_block_comment: &mut bool, out: &mut String) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        if *in_block_comment {
            if let Some(end_rel) = line[i..].find("*/") {
                let end = i + end_rel + 2;
                out.push_str("<span class=\"syn-cm\">");
                escape_html_into(&line[i..end], out);
                out.push_str("</span>");
                *in_block_comment = false;
                i = end;
            } else {
                out.push_str("<span class=\"syn-cm\">");
                escape_html_into(&line[i..], out);
                out.push_str("</span>");
                return;
            }
            continue;
        }

        // Line comment //
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            out.push_str("<span class=\"syn-cm\">");
            escape_html_into(&line[i..], out);
            out.push_str("</span>");
            return;
        }

        // Block comment /*
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            if let Some(end_rel) = line[i + 2..].find("*/") {
                let end = i + 2 + end_rel + 2;
                out.push_str("<span class=\"syn-cm\">");
                escape_html_into(&line[i..end], out);
                out.push_str("</span>");
                i = end;
            } else {
                out.push_str("<span class=\"syn-cm\">");
                escape_html_into(&line[i..], out);
                out.push_str("</span>");
                *in_block_comment = true;
                return;
            }
            continue;
        }

        // String literal "..." or '...'
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push_str("<span class=\"syn-str\">");
            escape_html_into(&line[start..i], out);
            out.push_str("</span>");
            continue;
        }

        // Hex or decimal number
        if bytes[i].is_ascii_digit() {
            let start = i;
            if i + 1 < len && bytes[i] == b'0' && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
                i += 2;
                while i < len && (bytes[i].is_ascii_hexdigit() || bytes[i] == b'_') {
                    i += 1;
                }
            } else {
                while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'_' || bytes[i] == b'e')
                {
                    i += 1;
                }
            }
            out.push_str("<span class=\"syn-num\">");
            escape_html_into(&line[start..i], out);
            out.push_str("</span>");
            continue;
        }

        // Identifier / keyword / type
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' || bytes[i] == b'$' {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
            {
                i += 1;
            }
            let word = &line[start..i];
            if KEYWORDS.contains(&word) {
                out.push_str("<span class=\"syn-kw\">");
                out.push_str(word);
                out.push_str("</span>");
            } else if TYPES.contains(&word) {
                out.push_str("<span class=\"syn-ty\">");
                out.push_str(word);
                out.push_str("</span>");
            } else {
                escape_html_into(word, out);
            }
            continue;
        }

        // Advance one UTF-8 char
        let ch = line[i..].chars().next().unwrap();
        let next = i + ch.len_utf8();
        escape_html_into(&line[i..next], out);
        i = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_solidity_keywords_types_comments_and_strings() {
        let src = "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.28;\ncontract Vault { uint256 public constant X = 42; string constant S = \"hi\"; }";
        let rendered = highlight_solidity(src).into_string();
        assert!(rendered.contains("syn-cm"));
        assert!(rendered.contains("syn-kw\">contract</span>"));
        assert!(rendered.contains("syn-ty\">uint256</span>"));
        assert!(rendered.contains("syn-num\">42</span>"));
        assert!(rendered.contains("syn-str\">&quot;hi&quot;</span>"));
        assert!(rendered.contains("<span class=\"ln\">3</span>"));
    }
}
