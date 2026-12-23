# Lists each pub(super) item or method whose name no other file of paper/ uses (a candidate for too-wide visibility).
import re, glob, os, sys
d = sys.argv[1]
files = {os.path.basename(p): '\n'.join(l.split('//')[0] for l in open(p).read().split('\n')) for p in glob.glob(d + '/*.rs')}
for f, t in files.items():
    for m in re.finditer(r'pub\(super\) (?:async |unsafe )?(?:const fn|fn|struct|enum|type|trait|const|static) (\w+)|pub\(super\) (\w+):', t):
        n = m.group(1) or m.group(2)
        if not any(re.search(rf'\b{n}\b', u) for g, u in files.items() if g != f): print(f, n)
