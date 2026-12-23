# Usage: python3 -I fix_vis.py <paper.rs> <repo root>. Runs split + cargo check until the build passes; each privacy error adds
# one line to vis.txt. So a private thing gets `pub(super)` only when the compiler needs it.
import json, os, re, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from lex import *
paper, repo = sys.argv[1], sys.argv[2]
src = open(paper).read()
env = dict(os.environ, CARGO_PROFILE_TEST_OPT_LEVEL='0', CARGO_PROFILE_DEV_OPT_LEVEL='0', CARGO_PROFILE_TEST_DEBUG='0',
           CARGO_PROFILE_DEV_DEBUG='0', CARGO_INCREMENTAL='0', CARGO_TARGET_DIR=os.path.join(repo, 'rust/target'))
# every definition: name -> (container, item key, text)
defs = []
def walk(cont, a0, a1):
    for a, b in items(src, a0, a1):
        t = src[a:b]; n = name_of(t)
        if n in ('mod tests', 'impl PaperHook'):
            o = src.index('{', src.index(n.split()[0] + ' ', a)) + 2
            walk('tests' if n == 'mod tests' else n, o, src.rindex('}', a, b))
        else:
            defs.append((cont, n, t))
walk('top', 0, len(src))
vis_path = os.path.join(HERE, 'vis.txt')
def load(): return [tuple(l.split('\t')) for l in open(vis_path).read().splitlines()] if os.path.exists(vis_path) else []
for round_ in range(40):
    subprocess.run([sys.executable, '-I', os.path.join(HERE, 'split.py'), paper, repo], check=True, stdout=subprocess.DEVNULL)
    r = subprocess.run(['cargo', 'check', '--manifest-path', os.path.join(repo, 'rust/Cargo.toml'), '-j', '3', '--locked', '--lib', '--tests', '--message-format=json'], env=env, capture_output=True, text=True)
    errs = [m['message'] for m in map(json.loads, r.stdout.splitlines()) if m['reason'] == 'compiler-message' and m['message']['level'] == 'error']
    if r.returncode == 0: print('build passes after', round_, 'rounds'); break
    new = []
    def item(name):
        for c, n, t in defs:
            if n.split()[-1] == name and not n.startswith(('impl', 'use')): new.append(('item', c, name))
    for e in errs:
        msg, code = e['message'], (e['code'] or {}).get('code')
        names = re.findall(r'`([^`]+)`', msg)
        if re.match(r'type `\w+(<.*>)?` is private', msg): item(names[0].split('<')[0])
        if code == 'E0624':        # private method
            for c, n, t in defs:
                if c == 'impl PaperHook' and n.split()[-1] == names[0]: new.append(('method', c, names[0]))
                if c != 'impl PaperHook' and n.startswith('impl') and re.search(rf'fn {names[0]}\b', t): new.append(('method', f'{c}/{n}', names[0]))
        elif code in ('E0616', 'E0451'):   # private field(s)
            typ = re.findall(r'(?:struct|type|union) `([^`<]+)', msg)[-1].split('::')[-1]
            fields = [x for x in names if x != typ and '::' not in x and x != names[-1]] if code == 'E0451' else [names[0]]
            for c, n, t in defs:
                if n == f'struct {typ}':
                    for f in fields: new.append(('field', f'{c}/{n}', f))
        elif (code == 'E0423' and 'built-in attribute' not in msg) or (code == 'E0603' and 'tuple struct' in msg):
            for c, n, t in defs:
                if n == f'struct {names[-1]}': new.append(('tuple', f'{c}/{n}', names[-1]))
        elif code in ('E0425', 'E0412', 'E0433', 'E0531', 'E0422', 'E0423', 'E0603', 'E0599'):
            for x in names: item(x.split('::')[-1])
    have = load()
    add = [v for v in dict.fromkeys(new) if v not in have]
    if not add:
        print('no new visibility; errors left:')
        for e in errs[:15]: print(e['rendered'])
        sys.exit(1)
    open(vis_path, 'a').write(''.join('\t'.join(v) + '\n' for v in add))
    print('round', round_, len(errs), 'errors, +', len(add), flush=True)
