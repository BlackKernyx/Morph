"""Heuristic scan of reachable local commits. Review private data manually too."""
import re, subprocess
def git(*args):
    return subprocess.check_output(['git',*args])
pattern=re.compile(rb'(/workspace[/]scratch/|/home[/]agent/|/Users[/][^/ ]+/|[A-Za-z]:\\Users\\[^\\\s]+\\|github_pat_[A-Za-z0-9_]{20,}|gh[pousr]_[a-zA-Z0-9]{28,}|AKIA[A-Z0-9]{16}|sk-[A-Za-z0-9_-]{28,}|-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----|libfile_[0-9a-f]{32})')
seen=set()
hits=set()
commits=git('rev-list','--all').splitlines()
for rev in commits:
    if pattern.search(git('show','-s','--format=full',rev.decode())): hits.add('commit metadata')
    for item in git('ls-tree','-r','-z',rev.decode()).split(b'\0'):
        if not item: continue
        meta,name=item.split(b'\t',1)
        blob=meta.split()[2].decode()
        if pattern.search(name) or name.lower().endswith((b'.jpg',b'.jpeg',b'.bmp',b'.webp',b'.png',b'.gif',b'.env',b'.pem',b'.exe',b'.pfx',b'.dll')): hits.add(name.decode())
        if blob in seen: continue
        seen.add(blob)
        data=git('cat-file','blob',blob).replace(b'\0',b'')
        if name==b'crates/core/src/removal.rs': # reviewed synthetic fixture
            data=data.replace(b'C:\\Users\\a\\AppData\\Local\\',b'fixture/')
        if pattern.search(data): hits.add(name.decode())
print(len(commits),'commits,',len(seen),'blobs, review:',sorted(hits))
raise SystemExit(bool(hits))
