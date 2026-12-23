# A small Rust item splitter: comments, strings, chars and lifetimes do not count as brackets.
import re
def items(src, start=0, end=None):
    """Spans (a, b) of the items in src[start:end]. A span begins at a line start (leading comments and attributes are part of
    the item) and ends after the newline of the closing `}` or `;`."""
    end = len(src) if end is None else end
    out, i, depth, a, attr = [], start, 0, None, False
    while i < end:
        c = src[i]
        if a is None:
            if c == '\n' or c in ' \t':
                i += 1; continue
            a = src.rfind('\n', 0, i) + 1
        if src.startswith('//', i):
            i = src.index('\n', i); continue
        if src.startswith('/*', i):
            i = src.index('*/', i) + 2; continue
        m = re.compile(r'(?<![A-Za-z0-9_])b?r(#*)"').match(src, i)
        if m:
            i = src.index('"' + m.group(1), m.end()) + 1 + len(m.group(1)); continue
        if c == '"':
            i += 1
            while src[i] != '"':
                i += 2 if src[i] == '\\' else 1
            i += 1; continue
        if c == "'":
            m = re.compile(r"'(\\(x..|u\{[^}]*\}|.)|[^\\'])'").match(src, i)
            i = m.end() if m else i + 1; continue
        if c in '{([':
            if depth == 0 and c == '[' and re.search(r'#!?$', src[max(0, i-2):i]):
                attr = True
            depth += 1
        elif c in '})]':
            depth -= 1
            assert depth >= 0, ('unbalanced', src.count('\n', 0, i) + 1)
            if depth == 0 and c == ']' and attr:
                attr = False
            elif depth == 0 and c == '}':
                j = i + 1
                if src[j:j+1] != ';':   # `use a::{..};` and `const X: T = S {..};` end at the `;`
                    nl = src.index('\n', i) + 1
                    out.append((a, nl)); a = None; i = nl; continue
        elif c == ';' and depth == 0:
            nl = src.index('\n', i) + 1
            out.append((a, nl)); a = None; i = nl; continue
        i += 1
    assert depth == 0 and (a is None or not src[a:end].strip()), ('open item', src[a:a+200] if a else depth)
    return out

def name_of(text):
    """The key of an item: `fn x`, `struct X`, `impl Tr for X`, `mod x`, `use ...`."""
    body = '\n'.join(l for l in text.split('\n') if not l.lstrip().startswith(('//', '#[', '#![')))
    body = body.strip()
    body = re.sub(r'^pub(\([^)]*\))?\s+', '', body)
    m = re.match(r'impl(<[^>]*>)?\s+([^{]+?)\s*(where[^{]*)?\{', body)
    if m: return 'impl ' + ' '.join(m.group(2).split())
    m = re.match(r'(?:async\s+|unsafe\s+|const\s+(?=fn))?(fn|struct|enum|trait|type|const|static|mod|macro_rules!|thread_local!)\s*([A-Za-z_][A-Za-z0-9_]*)?', body)
    if m: return f'{m.group(1)} {m.group(2) or ""}'.strip()
    return body.split('\n')[0]
