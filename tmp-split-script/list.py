from lex import *
src = open('paper.orig.rs').read()
def show(a0, a1, ind=''):
    for a, b in items(src, a0, a1):
        t = src[a:b]; n = name_of(t); l0 = src.count('\n', 0, a) + 1
        print(f'{ind}{l0}\t{t.count(chr(10))}\t{n}')
        if n.startswith(('impl PaperHook', 'mod ')) and t.rstrip().endswith('}'):
            o = src.index('{', a + t.index(n.split()[0] + ' ' )) + 1
            show(o, src.rindex('}', a, b), ind + '    ')
show(0, len(src))
