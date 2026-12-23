# Usage: python3 -I split.py <paper.rs> <repo root>      (see README)
# Reads map.txt (container, item, file) and vis.txt (private names that other files need), writes <repo>/rust/src/trading/algo/paper/.
import os, re, shutil, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lex import *
HERE = os.path.dirname(os.path.abspath(__file__))
src = open(sys.argv[1]).read()
algo = os.path.join(sys.argv[2], 'rust/src/trading/algo')
MAP = {}
for l in open(os.path.join(HERE, 'map.txt')):
    c, n, f = l.rstrip('\n').split('\t'); MAP[(c, n)] = f
vis_path = os.path.join(HERE, 'vis.txt')
VIS = [l.rstrip('\n').split('\t') for l in open(vis_path)] if os.path.exists(vis_path) else []
missing = []

def dest(c, n):
    if (c, n) not in MAP: missing.append(f'{c}\t{n}'); return 'UNMAPPED'
    return MAP[(c, n)]

def inner(a, b, kw):
    o = src.index('{', src.index(kw, a)) + 1
    return o + 1, src.rindex('}', a, b)        # after the newline of `{`

def declared(text, kw):
    """The lines of an item before the line of its keyword (comments and attributes)."""
    m = re.search(rf'^(pub(\([^)]*\))? )?{kw} ', text, re.M)
    return text[:m.start()]

def widen(text, kind, name):
    """Make one private thing visible to the other files of the folder. kind: item, field."""
    if kind == 'item':
        pat = re.compile(rf'^([ \t]*)((?:async |unsafe )?(?:const fn|fn|struct|enum|type|trait|const|static)\s+{name}\b)', re.M)
        return pat.sub(r'\1pub(super) \2', text)
    out = []
    for ln in text.split('\n'):
        code = ln.split('//')[0]
        m = None if code.lstrip().startswith('#') else re.search(rf'(^\s+|[{{(,]\s*)({name})\s*:(?!:)', code)
        if m: ln = ln[:m.start(2)] + 'pub(super) ' + ln[m.start(2):]
        out.append(ln)
    return '\n'.join(out)

def apply_vis(cont, n, text):
    for v in VIS:
        kind, owner, name = v
        if kind == 'item' and owner == cont and n.split()[-1] == name:
            text = widen(text, 'item', name)
        elif kind == 'field' and owner == f'{cont}/{n}':
            text = widen(text, 'field', name)
        elif kind == 'method' and owner == f'{cont}/{n}':
            text = widen(text, 'item', name)
        elif kind == 'tuple' and owner == f'{cont}/{n}':
            text = re.sub(rf'^(\s*(?:pub(?:\([a-z]+\))? )?struct {name}\()(?!pub)', r'\1pub(super) ', text, flags=re.M)
    return text

files = {}          # file -> list of (container, text)
header, uses, decls, test_uses = '', [], {}, []
def add(f, cont, text): files.setdefault(f, []).append((cont, text))

for a, b in items(src):
    t = src[a:b]; n = name_of(t)
    if not header and t.startswith('//!'):
        cut = re.search(r'^(?!//!)', t, re.M).start()
        header, t = t[:cut], t[cut:].lstrip('\n')
    if n.startswith('use '):
        uses.append(t)
    elif n == 'mod tests':
        decls['tests'] = declared(t, 'mod')
        for x, y in items(src, *inner(a, b, 'mod tests')):
            u = src[x:y]; m = name_of(u)
            if m.startswith('use '):
                if u.strip() != 'use super::*;': test_uses.append(u)
                continue
            add(dest('tests', m), 'tests', apply_vis('tests', m, u))
    elif n in ('mod marker_mock', 'mod report_admission_tests'):
        f = dest('top', n)
        x, y = inner(a, b, n)
        body = src[x:y]
        # The file is one folder deeper than paper.rs was: the include paths get one more `../`.
        body = body.replace('include_str!("../../../../', 'include_str!("../../../../../')
        decls[f] = declared(t, 'mod') + re.search(r'^(pub(\([^)]*\))? )?mod \w+', t, re.M).group(0) + ';\n'
        files[f] = [('raw', body)]
    elif n == 'impl PaperHook':
        x, y = inner(a, b, 'impl PaperHook')
        for p, q in items(src, x, y):
            u = src[p:q]; m = name_of(u); k = m.split()[-1]
            for v in VIS:
                if v == ['method', 'impl PaperHook', k]: u = widen(u, 'item', k)
            add(dest('impl PaperHook', m), 'impl PaperHook', u)
    else:
        add(dest('top', n), 'top', apply_vis('top', n, t))
if missing:
    sys.exit('items with no line in map.txt (add each as container<TAB>item<TAB>file):\n' + '\n'.join(missing))
present = {(c, name_of(x)) for f in files.values() for c, x in f if c != 'raw'}
stale = [f'{c}\t{n}' for c, n in MAP if MAP[(c, n)] != 'mod' and (c, n) not in present and not n.startswith('mod ')]
if stale: print('note: map.txt lines with no item:', *stale, sep='\n  ')

out = os.path.join(algo, 'paper')
shutil.rmtree(out, ignore_errors=True); os.makedirs(out)
def write(name, text):
    open(os.path.join(out, name + '.rs'), 'w').write(text.rstrip('\n') + '\n')

test_files = sorted(f for f in files if f.endswith('_tests') or f in ('test_support', 'marker_mock'))
code_files = sorted(f for f in files if f not in test_files)
for f, parts in files.items():
    if parts[0][0] == 'raw':
        write(f, parts[0][1]); continue
    if f == 'test_support':
        head = 'use super::*;\n' + ''.join('pub(super) ' + u.strip() + '\n' for u in test_uses)
    elif f in test_files:
        head = 'use super::*;\nuse super::test_support::*;\n'
    else:
        head = 'use super::*;\n'
    chunks, i = [], 0
    while i < len(parts):
        cont = parts[i][0]; j = i
        while j < len(parts) and parts[j][0] == cont: j += 1
        texts = '\n'.join(x for _, x in parts[i:j])
        chunks.append(f'impl PaperHook {{\n{texts}}}\n' if cont == 'impl PaperHook' else texts)
        i = j
    write(f, head + '\n' + '\n'.join(chunks))

# mod.rs: the module document, the imports of the old file, the modules; the test modules come last.
m = header + '\n' + ''.join(uses)
m += 'use super::{cli, engine, marker_present, source, targets};\n\n'
for f in code_files:
    public = any(re.search(r'^\s*pub (?!use)', x, re.M) for c, x in files[f] if c == 'top')
    has_top = any(c == 'top' for c, _ in files[f])
    m += f'mod {f};\n' + ('' if not has_top else f'pub use {f}::*;\n' if public else f'use {f}::*;\n')
m += '\n'
for f in test_files:
    m += decls.get(f, f'#[cfg(test)]\nmod {f};\n')
write('mod', m)
old = os.path.join(algo, 'paper.rs')
if os.path.exists(old): os.remove(old)
print('written:', len(files) + 1, 'files')
