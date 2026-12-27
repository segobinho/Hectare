"""Experimento da Etapa 14: o diário do NTFS serviria para atualizar uma leitura salva?

Roda só no GitHub, em um disco inventado. Não faz parte do produto.
"""
import ctypes as c, os, random, struct, subprocess, sys, time
from ctypes import wintypes as w

k = c.WinDLL("kernel32", use_last_error=True)
k.CreateFileW.restype = w.HANDLE
k.CreateFileW.argtypes = [w.LPCWSTR, w.DWORD, w.DWORD, c.c_void_p, w.DWORD, w.DWORD, w.HANDLE]
k.OpenFileById.restype = w.HANDLE
k.OpenFileById.argtypes = [w.HANDLE, c.c_void_p, w.DWORD, w.DWORD, c.c_void_p, w.DWORD]
k.DeviceIoControl.argtypes = [w.HANDLE, w.DWORD, c.c_void_p, w.DWORD, c.c_void_p, w.DWORD, c.c_void_p, c.c_void_p]
k.GetFinalPathNameByHandleW.argtypes = [w.HANDLE, w.LPWSTR, w.DWORD, w.DWORD]
k.CloseHandle.argtypes = [w.HANDLE]
BAD = w.HANDLE(-1).value
QUERY, READ, READ_UNPRIVILEGED = 0x900F4, 0x900BB, (9 << 16) | (234 << 2) | 3
GENERIC_READ, TRAVERSE, BACKUP = 0x80000000, 0x20, 0x02000000


def aberto(path, access):
    h = k.CreateFileW(path, access, 7, None, 3, BACKUP, None)
    if h == BAD:
        raise c.WinError(c.get_last_error())
    return h


def pedir(h, code, data, size):
    out, got = c.create_string_buffer(size), w.DWORD()
    if not k.DeviceIoControl(h, code, data, len(data), out, size, c.byref(got), None):
        raise c.WinError(c.get_last_error())
    return out.raw[: got.value]


def diario(h):
    r = pedir(h, QUERY, b"", 80)
    ident, first, nxt, _, _, limite, _ = struct.unpack_from("<QqqqqQQ", r)
    return ident, first, nxt, limite


def ler(h, ident, start, code=READ):
    """Todos os registros desde `start`."""
    achados = []
    while True:
        r = pedir(h, code, struct.pack("<qIIQQQHH", start, 0xFFFFFFFF, 0, 0, 0, ident, 2, 3) + b"\0" * 4, 1 << 20)
        nxt, p = struct.unpack_from("<q", r)[0], 8
        if len(r) <= 8:
            return achados, nxt
        while p < len(r):
            tam, maior = struct.unpack_from("<IH", r, p)
            if maior == 2:
                fid, pai, usn, _, motivo, _, _, attr, nl, no = struct.unpack_from("<QQqqIIIIHH", r, p + 8)
            else:
                fid, pai = r[p + 8 : p + 24], r[p + 24 : p + 40]
                usn, _, motivo, _, _, attr, nl, no = struct.unpack_from("<qqIIIIHH", r, p + 40)
                fid, pai = (int.from_bytes(x, "little") for x in (fid, pai))
            achados.append((fid, pai, motivo, attr, r[p + no : p + no + nl].decode("utf-16-le", "replace"), tam))
            p += tam
        start = nxt


def caminho(h, fid):
    d = struct.pack("<IIQQ", 24, 0, fid, 0)
    f = k.OpenFileById(h, d, 0x80, 7, None, BACKUP)
    if f == BAD:
        return None
    b = c.create_unicode_buffer(40000)
    k.GetFinalPathNameByHandleW(f, b, 40000, 0)
    k.CloseHandle(f)
    return b.value.removeprefix("\\\\?\\")


def retrato(raiz):
    """Nome e tamanho de tudo, por pasta."""
    tudo = {}
    for pasta, pastas, arquivos in os.walk(raiz):
        if "System Volume Information" in pasta or "$" in pasta:
            continue
        tudo[pasta.lower()] = {n: os.path.getsize(os.path.join(pasta, n)) for n in arquivos} | dict.fromkeys(pastas, -1)
    return tudo


def comum(disco):
    """O que um programa sem administrador consegue."""
    for alvo, acesso in ((f"\\\\.\\{disco}:", GENERIC_READ), (f"\\\\.\\{disco}:", 0), (f"{disco}:\\", TRAVERSE), (f"{disco}:\\", GENERIC_READ)):
        for nome, code in (("comum", READ), ("sem privilégio", READ_UNPRIVILEGED)):
            try:
                h = aberto(alvo, acesso)
                ident, first, _, _ = diario(h)
                r, _ = ler(h, ident, first, code)
                com_nome = sum(1 for x in r if x[4])
                print(f"  {alvo} acesso {acesso:#x}, leitura {nome}: {len(r)} registros, {com_nome} com nome")
            except OSError as e:
                print(f"  {alvo} acesso {acesso:#x}, leitura {nome}: {e}")


def main(disco, hectare):
    raiz, sorte = f"{disco}:\\", random.Random(14)
    vol = aberto(f"\\\\.\\{disco}:", GENERIC_READ)
    try:
        print("diário de um disco novo:", diario(vol))
    except OSError as e:
        print("diário de um disco novo:", e)
    subprocess.run(["fsutil", "usn", "createjournal", "m=33554432", "a=4194304", f"{disco}:"], check=True)
    pastas = []
    for i in range(3000):
        p = os.path.join(raiz, f"grupo{i % 30}", f"pasta{i}")
        os.makedirs(p)
        pastas.append(p)
        for j in range(50):
            with open(os.path.join(p, f"arquivo{j}.bin"), "wb") as f:
                f.write(b"x" * sorte.choice((10, 5000, 20000)))
    ident, first, _, limite = diario(vol)
    r, inicio = ler(vol, ident, first)
    media = sum(x[5] for x in r) / len(r)
    print(f"criar 150 mil arquivos: {len(r)} registros guardados de {media:.0f} bytes em média; limite de {limite >> 20} MB; o mais antigo foi descartado: {first > 0}")
    print(f"cabem cerca de {limite / media:,.0f} registros neste limite")
    antes = retrato(raiz)
    for motor in ("folders", "mft"):
        t = time.perf_counter()
        subprocess.run([hectare, "save", raiz, "--engine", motor, "--output", f"{motor}.hectare"], check=False, capture_output=True)
        print(f"leitura completa com {motor}: {time.perf_counter() - t:.2f} s")
    # Um programa mantém um arquivo aberto, como um banco de dados.
    preso = open(os.path.join(raiz, "aberto.db"), "wb", buffering=0)
    preso.write(b"y" * 100_000)
    antes = retrato(raiz)
    _, inicio = ler(vol, ident, diario(vol)[1])

    preso.write(b"y" * 900_000)
    os.fsync(preso.fileno())
    r, _ = ler(vol, ident, inicio)
    print(f"arquivo que já estava aberto cresceu 900 KB: {len(r)} registros antes de fechar")
    for i in range(5000):
        p = os.path.join(sorte.choice(pastas), f"arquivo{sorte.randrange(50)}.bin")
        if not os.path.exists(p):
            continue
        o = sorte.randrange(5)
        if o == 0:
            os.remove(p)
        elif o == 1:
            open(p, "ab").write(b"z" * 9000)
        elif o == 2:
            os.rename(p, p + ".novo")
        elif o == 3:
            novo = os.path.join(sorte.choice(pastas), f"movido{i}.bin")
            os.rename(p, novo)
        else:
            os.link(p, os.path.join(sorte.choice(pastas), f"nome{i}.bin"))
    t = time.perf_counter()
    r, _ = ler(vol, ident, inicio)
    lido = time.perf_counter() - t
    pais = {x[1] for x in r} | {x[0] for x in r if x[3] & 16}
    h = aberto(raiz, GENERIC_READ)
    achadas = {(caminho(h, p) or "").lower() for p in pais}
    resolvido = time.perf_counter() - t
    for p in achadas:
        if p and os.path.isdir(p):
            list(os.scandir(p))
    relido = time.perf_counter() - t
    print(f"5 mil mudanças: {len(r)} registros lidos em {lido * 1000:.0f} ms, {len(pais)} pastas achadas em {resolvido:.2f} s e relidas em {relido:.2f} s")
    depois = retrato(raiz)
    mudaram = {p for p in antes.keys() | depois.keys() if antes.get(p) != depois.get(p)}
    faltou = {p for p in mudaram if p.rstrip("\\") not in {a.rstrip("\\") for a in achadas}}
    print(f"pastas que mudaram de verdade: {len(mudaram)}; o diário não apontou {len(faltou)}: {sorted(faltou)[:5]}")
    preso.close()
    print("como administrador:")
    comum(disco)
    print("disco do sistema:", diario(aberto("\\\\.\\C:", GENERIC_READ)))
    subprocess.run(["fsutil", "usn", "deletejournal", "/d", f"{disco}:"], check=True)
    time.sleep(2)
    subprocess.run(["fsutil", "usn", "createjournal", "m=33554432", "a=4194304", f"{disco}:"], check=True)
    print("número do diário antes e depois de recriar:", ident, diario(vol)[0])


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    if sys.argv[1] == "comum":
        print("administrador:", bool(c.windll.shell32.IsUserAnAdmin()))
        comum(sys.argv[2])
    else:
        main(sys.argv[1], sys.argv[2])
