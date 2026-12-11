import re,sys
doc='docs/implicit-states.md'
s=open(doc).read()
for n in sys.argv[1:]:
    r=open(f'.audit-6533/recheck-{n}.md').read()
    m=re.search(r'NEW CHECKED-AT:?\s*\n+(\*\*Checked at.*?)\n\s*\n',r,re.S)
    new=m.group(1).strip()
    assert new.startswith('**Checked at** `1cea938867`'), (n,new[:80])
    hdr=re.search(rf'\n## {n}\. [^\n]*\n\n',s)
    start=hdr.end()
    old='**Checked at** `cfc78bd12f`, plus #5962'
    assert s[start:start+len(old)]==old,(n,s[start:start+80])
    s=s[:start]+new+' Checked before at `cfc78bd12f`, plus #5962'+s[start+len(old):]
    print('applied',n)
open(doc,'w').write(s)
