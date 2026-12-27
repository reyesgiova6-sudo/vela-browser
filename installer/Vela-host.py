"""Lanzador local de Vela para equipos donde Smart App Control bloquea Vela.exe.

Carga vela.dll (el mismo motor Rust de Vela.exe) dentro de Python, un proceso
firmado que Windows permite. Acepta --private, --profile <id> o
--profile=<id> y una URL/búsqueda opcional.

Si Smart App Control bloquea una versión recién copiada, prueba con el respaldo
`vela.old.dll` que deja el actualizador (y con `vela-legacy.dll` si existe).
Con una DLL antigua usa la exportación `vela_run`.
"""
import ctypes
import os
import socket
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
os.environ.setdefault("VELA_HOST_SCRIPT", os.path.abspath(__file__))


def parse_args(argv):
    private = 0
    profile = None
    url = ""
    i = 0
    while i < len(argv):
        a = argv[i]
        if a in ("--private", "-p", "--incognito"):
            private = 1
            i += 1
        elif a == "--profile" and i + 1 < len(argv):
            profile = argv[i + 1]
            i += 2
        elif a.startswith("--profile="):
            profile = a.split("=", 1)[1]
            i += 1
        elif a.startswith("-"):
            i += 1
        else:
            if not url:
                url = a
            i += 1
    return private, profile, url


def setup_debug_port():
    """Solo para pruebas: abre un puerto CDP libre y lo escribe en VELA_PORT_FILE."""
    port_file = os.environ.get("VELA_PORT_FILE")
    if not port_file:
        return
    try:
        sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
        sock.close()
        os.environ["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = (
            f"--remote-debugging-port={port} --remote-allow-origins=*"
        )
        with open(port_file, "w", encoding="ascii") as handle:
            handle.write(str(port))
    except OSError:
        pass


def load_dll():
    candidates = []
    env_dll = os.environ.get("VELA_DLL", "").strip()
    if env_dll:
        candidates.append(env_dll)
    for name in ("vela.dll", "vela.old.dll", "vela-legacy.dll"):
        candidates.append(os.path.join(HERE, name))
    seen = set()
    for path in candidates:
        norm = os.path.normcase(os.path.abspath(path))
        if norm in seen or not os.path.exists(path):
            continue
        seen.add(norm)
        try:
            dll = ctypes.CDLL(path)
        except OSError:
            continue
        # El actualizador debe reemplazar la vela.dll principal; si se cargó un
        # respaldo (vela.old.dll / vela-legacy.dll) se mantiene el destino original.
        if os.path.basename(path).lower() == "vela.dll":
            os.environ["VELA_DLL"] = os.path.abspath(path)
        return dll, path
    return None, None


def show_error(message):
    try:
        ctypes.windll.user32.MessageBoxW(0, message, "Vela", 0x30)
    except Exception:  # noqa: BLE001
        print(message, file=sys.stderr)


private, profile, url = parse_args(sys.argv[1:])
setup_debug_port()
dll, path = load_dll()
if dll is None:
    show_error(
        "No se pudo cargar vela.dll. Windows (Smart App Control) puede estar "
        "bloqueándola o falta el archivo en la carpeta de instalación.\n\n"
        "Vuelve a instalar Vela con el instalador Vela-windows-x64-local.msi."
    )
    sys.exit(1)

url_bytes = url.encode("utf-8") if url else None
if hasattr(dll, "vela_run_profile"):
    dll.vela_run_profile.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_char_p]
    dll.vela_run_profile.restype = ctypes.c_int
    dll.vela_run_profile(
        private,
        profile.encode("utf-8") if profile else None,
        url_bytes,
    )
else:
    dll.vela_run.argtypes = [ctypes.c_int, ctypes.c_char_p]
    dll.vela_run.restype = ctypes.c_int
    dll.vela_run(private, url_bytes)
