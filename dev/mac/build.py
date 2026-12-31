# Собрать promiscuity-mac.zip прямо на Windows, без Mac и без Xcode:
#   python dev/mac/build.py [куда положить zip]
# Нужны: rustup target add aarch64-apple-darwin x86_64-apple-darwin, Python с Pillow и уже собранный promiscuity.exe (он подписывает).
import io, os, struct, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from PIL import Image
HERE = Path(__file__).resolve().parent; APP = HERE.parent.parent / 'app'
TARGET = Path(os.environ.get('CARGO_TARGET_DIR', APP / 'target')); OUT = Path(sys.argv[1] if len(sys.argv) > 1 else HERE.parent.parent / 'promiscuity-mac.zip').resolve()
WORK = TARGET / 'mac'; SDK = WORK / 'sdk'
# вместо Xcode хватает списка системных библиотек: где они лежат на Mac. Сами функции находит система при запуске
FW = {'AppKit': 'C', 'Foundation': 'C', 'CoreFoundation': 'A', 'CoreGraphics': 'A', 'CoreVideo': 'A', 'CoreServices': 'A', 'ApplicationServices': 'A', 'Carbon': 'A', 'IOKit': 'A', 'OpenGL': 'A', 'AudioToolbox': 'A', 'QuartzCore': 'A', 'ColorSync': 'A', 'Security': 'A', 'SystemConfiguration': 'A', 'Metal': 'A', 'CoreData': 'A', 'CoreImage': 'A', 'UniformTypeIdentifiers': 'A'}
LIB = {'libSystem': 'libSystem.B', 'libc': 'libSystem.B', 'libm': 'libSystem.B', 'libobjc': 'libobjc.A', 'libiconv': 'libiconv.2'}
def tbd(p, name):
    p.parent.mkdir(parents=True, exist_ok=True); sym = "\nexports:\n  - targets: [ x86_64-macos, arm64-macos ]\n    symbols: [ dyld_stub_binder ]" if 'libSystem' in name else ''
    p.write_text(f"--- !tapi-tbd\ntbd-version: 4\ntargets: [ x86_64-macos, arm64-macos ]\ninstall-name: '{name}'\ncurrent-version: 1\ncompatibility-version: 1{sym}\n...\n", newline='\n')
def sdk():
    for n, v in FW.items(): tbd(SDK / f'System/Library/Frameworks/{n}.framework/{n}.tbd', f'/System/Library/Frameworks/{n}.framework/Versions/{v}/{n}')
    for n, r in LIB.items(): tbd(SDK / f'usr/lib/{n}.tbd', f'/usr/lib/{r}.dylib')
def icon():
    # значок из крупных пикселей: увеличиваем без размытия, вокруг оставляем поля, как принято на Mac
    i = Image.open(APP / 'data/icon.png').convert('RGBA'); o = b''
    for k, s in [(b'ic11', 32), (b'ic12', 64), (b'ic07', 128), (b'ic13', 256), (b'ic08', 256), (b'ic14', 512), (b'ic09', 512), (b'ic10', 1024)]:
        q = i.resize((s, s), Image.NEAREST if s >= 256 else Image.LANCZOS); b = io.BytesIO(); q.save(b, 'PNG', optimize=True); b = b.getvalue(); o += k + struct.pack('>I', len(b) + 8) + b
    p = WORK / 'icon.icns'; p.write_bytes(b'icns' + struct.pack('>I', len(o) + 8) + o); return p
def linker():
    # rustc отдаёт компоновщику список файлов с обратными косыми, а тот читает их как знаки: переворачиваем
    root = subprocess.run(['rustc', '--print', 'sysroot'], cwd=APP, capture_output=True, text=True, check=True).stdout.strip(); lld = next(Path(root).glob('lib/rustlib/*windows*/bin/rust-lld.exe')); w = WORK / 'link.py'
    w.write_text(f"""import subprocess, sys
a = []
for x in sys.argv[1:]:
    if x.startswith('@'):
        b = open(x[1:], 'rb').read(); t = b.decode('utf-16') if b[:2] == b'\\xff\\xfe' else b.decode('utf-8'); n = x[1:] + '.fix'; open(n, 'w', encoding='utf-8', newline='\\n').write(t.replace('\\\\\\\\', '/').replace('\\\\', '/')); a.append('@' + n)
    else: a.append(x.replace('\\\\', '/'))
sys.exit(subprocess.run([r'{lld}'] + a).returncode)
""", encoding='utf-8'); c = WORK / 'link.cmd'; c.write_text(f'@"{sys.executable}" "{w}" %*\r\n', newline=''); return c
def one(t):
    e = dict(os.environ, SDKROOT=str(SDK), MACOSX_DEPLOYMENT_TARGET='11.0', CARGO_TARGET_DIR=str(WORK / t)); u = t.upper().replace('-', '_')
    e[f'CARGO_TARGET_{u}_LINKER'] = str(WORK / 'link.cmd'); e[f'CARGO_TARGET_{u}_RUSTFLAGS'] = f'--remap-path-prefix={Path.home()}=~ -C linker-flavor=ld64.lld -C link-arg=-undefined -C link-arg=dynamic_lookup -C link-arg=-adhoc_codesign'
    r = subprocess.run(['cargo', 'build', '--release', '--features', 'portable', '--target', t], cwd=APP, env=e, capture_output=True, text=True, encoding='utf-8', errors='replace')
    if r.returncode: sys.exit(f'{t} не собрался:\n' + r.stderr[-6000:])
    return WORK / t / t / 'release/promiscuity'
if __name__ == '__main__':
    WORK.mkdir(parents=True, exist_ok=True); sdk(); linker(); ic = icon()
    with ThreadPoolExecutor(2) as x: a, b = x.map(one, ['aarch64-apple-darwin', 'x86_64-apple-darwin'])
    exe = os.environ.get('PROMISCUITY_EXE') or TARGET / 'release/promiscuity.exe'; r = subprocess.run([str(exe), '--cli', 'mac', str(a), str(b), str(ic), str(OUT)], capture_output=True, text=True, encoding='utf-8', errors='replace'); print(r.stdout, r.stderr)
    sys.exit(0 if OUT.exists() and r.returncode == 0 else 1)
