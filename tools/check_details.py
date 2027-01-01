"""What Windows shows under Properties, Details of the program: the name, the version and who made it.
python -I tools/check_details.py <eq2cc.exe>   PASS or FAIL. Without a publisher in tauri.conf.json Tauri makes one up out of the identifier, and ours was "github" up to 0.7.1."""
import ctypes, os, re, sys
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'); V = re.search(r'\[workspace\.package\]\s*version = "([^"]+)"', open(os.path.join(R, 'Cargo.toml'), encoding='utf8').read())[1]
WANT = {'CompanyName': 'DronaEQ2', 'ProductName': 'EQ2 Combat Companion', 'FileDescription': 'EQ2 Combat Companion', 'FileVersion': V, 'ProductVersion': V, 'LegalCopyright': 'DronaEQ2, MIT License'}
d = ctypes.WinDLL('version'); exe = os.path.abspath(sys.argv[1]); n = d.GetFileVersionInfoSizeW(exe, None); b = ctypes.create_string_buffer(n or 1)
if not n or not d.GetFileVersionInfoW(exe, 0, n, b): print('FAIL no details in', exe); sys.exit(1)
def ask(what):
    p, l = ctypes.c_void_p(), ctypes.c_uint(); return (p, l.value) if d.VerQueryValueW(b, what, ctypes.byref(p), ctypes.byref(l)) and l.value else None
t = ask('\\VarFileInfo\\Translation'); lang = '%04x%04x' % tuple((ctypes.c_ushort * 2).from_address(t[0].value)) if t else '000004b0'
bad = 0
for k, v in WANT.items():
    g = ask(f'\\StringFileInfo\\{lang}\\{k}'); g = ctypes.wstring_at(g[0].value) if g else None; bad += g != v
    print('  ' if g == v else '  WRONG', k, '=', repr(g), '' if g == v else f'and not {v!r}')
print('FAIL' if bad else 'PASS', 'the details of', os.path.basename(exe)); sys.exit(bool(bad))
