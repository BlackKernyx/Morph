"""Build the reviewed source tree and the portable Windows distribution."""
from pathlib import Path
import hashlib, re, subprocess, sys, tomllib, zipfile
root=Path(__file__).resolve().parents[1]
version=tomllib.loads((root/'crates/shell/Cargo.toml').read_text())['package']['version']
exe=Path(sys.argv[1]).resolve().read_bytes()
if exe[:2]!=b'MZ' or b'PE\0\0\x64\x86' not in exe or ('Morph '+version).encode() not in exe:
    raise SystemExit('Wrong executable or version')
docs='LICENSE README.md README.en.md CHANGELOG.md NOTICE.md ROADMAP.md MODIFIED.txt PROJECT_STATE.md PROJECT_STATE_HISTORY.md SECURITY.md CONTRIBUTING.md RELEASE_NOTES.md PUBLISH.md'.split()
paths=docs+' .gitattributes .gitignore .github/FUNDING.yml .github/ISSUE_TEMPLATE .github/workflows/ci.yml .github/workflows/draft.yml Cargo.toml Cargo.lock rustfmt.toml crates scripts licenses'.split()
names=subprocess.check_output(['git','ls-files','-z','--',*paths],cwd=root).decode().strip('\0').split('\0')
src={n:(root/n).read_bytes() for n in names if n!='crates/shell/res/smooth.ico'}
for dep in tomllib.loads(src['Cargo.lock'].decode())['package']:
    if 'source' in dep and not any(n.startswith('licenses/'+dep['name']+'-'+dep['version']+'/') for n in src):
        raise SystemExit('Missing dependency notice: '+dep['name'])
files={'morph.exe':exe,**{n:src[n] for n in docs},**{'source/'+n:b for n,b in src.items()}}
def sha(b):return hashlib.sha256(b).hexdigest()
for name,data in files.items():
    if name.endswith(('.webp','.png','.jpg','.pfx','.pem','.env')):raise SystemExit(name)
    # Scan ordinary bytes and contiguous UTF-16 ASCII runs separately. Joining
    # all NUL-separated strings can fabricate a token from adjacent locale IDs.
    candidates=[data]
    candidates.extend(m.group()[::2] for m in re.finditer(rb'(?:[\x20-\x7e]\x00){6,}',data))
    candidates.extend(m.group()[1::2] for m in re.finditer(rb'(?:\x00[\x20-\x7e]){6,}',data))
    if any(re.search(rb'(/workspace[/]scratch/|/home[/]agent/|/Users[/][^/ ]+/|github_pat_[A-Za-z0-9_]{20,}|gh[pousr]_[a-zA-Z0-9]{28,}|AKIA[A-Z0-9]{16}|sk-[A-Za-z0-9_-]{28,}|-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----)',candidate) for candidate in candidates):
        raise SystemExit('Review paths or credentials in '+name)
files['SHA256SUMS.txt']=''.join(f'{sha(b)}  {n}\n' for n,b in sorted(files.items())).encode()
out=root/'out'
out.mkdir(exist_ok=True)
for suffix,items in [('source',src),('Portable',files)]:
    target=out/('Morph-Portable.zip' if suffix=='Portable' else f'Morph-{version}-source.zip')
    prefix='' if suffix=='Portable' else 'Morph/'
    with zipfile.ZipFile(target,'w') as z:
        for n,b in sorted(items.items()):
            info=zipfile.ZipInfo(prefix+n)
            info.create_system=3
            info.external_attr=0o100644 <<16
            z.writestr(info,b,compress_type=zipfile.ZIP_DEFLATED,compresslevel=7)
    with zipfile.ZipFile(target) as z:
        assert len(z.namelist())==len(items) and all(z.read(prefix+n)==b for n,b in items.items())
    digest=sha(target.read_bytes())+'  '+target.name
    print(digest,target.stat().st_size,len(items))
print('EXE',sha(exe))
(out/'Morph-Setup.exe').write_bytes(exe)
artifacts=['Morph-Setup.exe','Morph-Portable.zip',f'Morph-{version}-source.zip']
(out/'SHA256SUMS').write_bytes(''.join(f'{sha((out/n).read_bytes())}  {n}\n' for n in artifacts).encode())
