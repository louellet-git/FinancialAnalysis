# Usage: python3 -I prove.py <old paper.rs> <paper/ folder>. Compares the multisets of the non-empty lines.
import collections, glob, re, sys
old = collections.Counter(l for l in open(sys.argv[1]).read().split('\n') if l.strip())
new = collections.Counter(l for p in glob.glob(sys.argv[2] + '/*.rs') for l in open(p).read().split('\n') if l.strip())
lost, added = old - new, new - old
def novis(l): return re.sub(r'pub\(super\) ', '', l)
# A lost line and an added line that differ only by `pub(super) ` are one visibility change.
pairs = 0
for l in list(added.elements()):
    k = novis(l)
    if k != l and lost[k] > 0: lost[k] -= 1; added[l] -= 1; pairs += 1
lost, added = +lost, +added
def kind(l):
    s = l.strip()
    if re.fullmatch(r'(pub(\([a-z]+\))? )?use .*;', s): return 'use'
    if re.fullmatch(r'(pub(\([a-z]+\))? )?mod \w+( \{|;)', s): return 'mod'
    if re.fullmatch(r'impl PaperHook \{|[{}]', s): return 'brace / impl header'
    if s == '#[cfg(test)]': return 'cfg(test) line of a mod'
    if 'include_str!("../../../../' in s: return 'include path'
    return 'OTHER'
print('old non-empty lines:', sum(old.values()), ' new:', sum(new.values()), ' visibility-only changed lines:', pairs)
for name, c in (('only in old', lost), ('only in new', added)):
    k = collections.Counter()
    for l, n in c.items(): k[kind(l)] += n
    print(name, dict(k))
    for l, n in c.items():
        if kind(l) == 'OTHER': print('   ', n, l[:200])
# Each item of the old file is in one new file as one unbroken text (only `pub(super) ` and the include path may differ).
import os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lex import *
src = open(sys.argv[1]).read()
def norm(t): return novis(t).replace('include_str!("../../../../../', 'include_str!("../../../../').strip('\n')
blob = '\x00'.join(norm(open(p).read()) for p in sorted(glob.glob(sys.argv[2] + '/*.rs')))
n, bad = 0, []
def walk(a0, a1):
    global n
    for a, b in items(src, a0, a1):
        t = src[a:b]; k = name_of(t)
        if k.startswith('use '): continue
        if k.startswith(('mod ', 'impl PaperHook')):
            o = src.index('{', src.index(k.split()[0] + ' ', a)) + 2
            walk(o, src.rindex('}', a, b)); continue
        n += 1
        if norm(t) not in blob: bad.append(k)
text = src[re.search(r'^(?!//!)', src, re.M).start():]
base = len(src) - len(text)
walk(base, len(src))
print('items checked as unbroken text:', n, ' not found:', bad)
