# Run once on the original paper.rs to write map.txt (item -> file) from line ranges. After that, edit map.txt by hand.
import re
from lex import *
src = open('paper.orig.rs').read()
def line(a): return src.count('\n', 0, a) + 1
def pick(n, table):
    for upto, f in table:
        if n <= upto: return f
    raise SystemExit(f'no range for line {n}')
TOP = [(40,'transport'),(91,'limits'),(208,'transport'),(359,'limits'),(395,'transport'),(554,'account'),(601,'broker_state'),(779,'sleeves'),
 (958,'broker_state'),(1055,'history'),(1438,'ledger'),(1675,'broker_read'),(1687,'transport'),(1723,'helpers'),(1960,'hook'),(4324,'hook'),(4355,'host'),
 (4431,'host'),(4553,'tasks'),(4585,'envelope'),(4615,'limits'),(5064,'envelope'),(5215,'report_data'),(5672,'report'),(5893,'gate'),(6032,'stops'),
 (6083,'history'),(6130,'host'),(6241,'helpers')]
IMPL = [(2245,'hook'),(2731,'hook_start'),(3320,'hook_orders'),(3718,'hook_option'),(9999,'hook_close')]
TESTS = [(6535,'*'),(6694,'transport_tests'),(6719,'hook_start_tests'),(6761,'limits_tests'),(7004,'hook_tests'),(7035,'helpers_tests'),(7234,'hook_tests'),
 (7333,'host_tests'),(7520,'tasks_tests'),(7752,'hook_start_tests'),(7879,'helpers_tests'),(7932,'broker_state_tests'),(8222,'*'),(8576,'hook_option_tests'),
 (8721,'envelope_tests'),(8996,'report_tests'),(9034,'hook_option_tests'),(9090,'hook_tests'),(9312,'hook_option_tests'),(9404,'hook_start_tests'),
 (9443,'envelope_tests'),(9537,'hook_option_tests'),(9566,'envelope_tests'),(9799,'limits_tests'),(9929,'hook_sync_tests'),(10196,'ledger_tests'),
 (10598,'hook_close_tests'),(10635,'report_tests'),(10713,'history_tests'),(10886,'hook_close_tests'),(10996,'ledger_tests'),(11150,'account_tests'),
 (11215,'hook_start_tests'),(11446,'history_tests'),(11555,'ledger_tests'),(11695,'report_tests'),(11821,'gate_tests'),(11838,'ledger_tests'),
 (11997,'stops_tests'),(12093,'gate_tests'),(12131,'stops_tests')]
out, helpers = [], []
def first(t): return line(t)
def body(a, b, t):
    o = src.index('{', src.index(t.split()[0] == 'impl' and 'impl ' or 'mod ', a)) + 1
    return o, src.rindex('}', a, b)
for a, b in items(src):
    t = src[a:b]; n = name_of(t); ln = line(a)
    if n.startswith('use '):
        out.append(('top', n, 'mod')); continue
    if n == 'mod tests':
        o, c = body(a, b, 'mod')
        for x, y in items(src, o, c):
            u = src[x:y]; m = name_of(u)
            if m.startswith('use '): continue
            f = pick(line(x), TESTS)
            if '#[test]' in u: assert f != '*', (line(x), m); out.append(('tests', m, f))
            else: helpers.append((m, u))
        continue
    if n in ('mod marker_mock', 'mod report_admission_tests'):
        out.append(('top', n, n.split()[1])); continue
    if n == 'impl PaperHook':
        o, c = body(a, b, 'impl')
        for x, y in items(src, o, c):
            out.append(('impl PaperHook', name_of(src[x:y]), pick(line(x), IMPL)))
        continue
    out.append(('top', n, pick(ln, TOP)))
# A test helper goes to the one test file that uses it; with more than one, to test_support.
where = {}
tests = {}
for a, b in items(src):
    if name_of(src[a:b]) == 'mod tests':
        o, c = body(a, b, 'mod')
        for x, y in items(src, o, c):
            u = src[x:y]
            if '#[test]' in u: tests[name_of(u)] = u
filemap = {m: f for c, m, f in out if c == 'tests'}
def key(m):
    return m.split()[-1]
for m, u in helpers:
    where[m] = None
changed = True
texts = {}
for m, u in helpers: texts.setdefault(m, []).append(u)
while changed:
    changed = False
    for m in texts:
        k = m.split()[-1]
        if m.startswith('impl'): continue
        users = {filemap[t] for t, u in tests.items() if re.search(rf'\b{k}\b', u)}
        for other in texts:
            o = other.split()[-1]
            if o != k and any(re.search(rf'\b{k}\b', u) for u in texts[other]):
                users.add(where[other] or 'test_support')
        new = users.pop() if len(users) == 1 else 'test_support'
        if where[m] != new: where[m] = new; changed = True
for m in texts:
    if m.startswith('impl'):
        k = m.split()[-1]
        where[m] = next(where[o] for o in texts if not o.startswith('impl') and o.split()[-1] == k)
    out.append(('tests', m, where[m]))
seen = {}
with open('map.txt', 'w') as fh:
    for c, m, f in out:
        if (c, m) in seen: assert seen[(c, m)] == f, (c, m, seen[(c, m)], f); continue
        seen[(c, m)] = f
        fh.write(f'{c}\t{m}\t{f}\n')
