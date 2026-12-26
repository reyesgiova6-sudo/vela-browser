# Avisos de terceros

Vela es software libre bajo licencia MIT. Incluye o deriva de los siguientes trabajos:

## Dependencias de Rust

Las licencias completas viajan en los metadatos de cada crate y se pueden consultar con `cargo metadata` o en <https://crates.io>. Las principales son:

| Crate | Uso | Licencia |
| --- | --- | --- |
| `wry` | WebView multiplataforma | Apache-2.0 OR MIT |
| `tao` | Ventana y bucle de eventos | Apache-2.0 OR MIT |
| `webview2-com` / `webview2-com-sys` | Enlaces COM a WebView2 | MIT |
| `windows` / `windows-core` | API de Windows | MIT OR Apache-2.0 |
| `serde` / `serde_json` | Serialización JSON | MIT OR Apache-2.0 |
| `url` / `percent-encoding` | Parseo y codificación de URLs | MIT OR Apache-2.0 |
| `chrono` | Fechas locales | MIT OR Apache-2.0 |
| `dirs` | Directorios del usuario | MIT OR Apache-2.0 |
| `open` | Abrir URLs y carpetas con Windows | MIT |
| `getrandom` | Token aleatorio de IPC | MIT OR Apache-2.0 |
| `winresource` (build) | Icono y metadatos del ejecutable | MIT |
| `zip` / `flate2` | Lectura del ZIP de las actualizaciones | MIT / MIT OR Apache-2.0 |
| `rusqlite` (SQLite embebido) | Lectura local del historial de otros navegadores | MIT (SQLite: dominio público) |
| `rfd` | Diálogos nativos de archivo y carpeta | MIT |

La descarga de actualizaciones usa el `curl.exe` firmado que incluye Windows 10/11; no se enlaza ninguna biblioteca TLS adicional.

## Lista de bloqueo

`data/blocklist.txt` es una lista de dominios derivada de **StevenBlack/hosts**:

- Proyecto: <https://github.com/StevenBlack/hosts>
- Licencia: **MIT**
- Copyright (c) Steven Black y colaboradores.

La lista se convirtió de formato hosts (`0.0.0.0 dominio`) a un dominio por línea y se filtró para eliminar entradas no válidas. Se embebe en el ejecutable y no se descarga en tiempo de ejecución.

## Tipografías

Los archivos WOFF2 en `ui/fonts/` se distribuyen bajo la **SIL Open Font License 1.1**:

- **Inter** — Copyright (c) 2016 The Inter Project Authors (<https://github.com/rsms/inter>).
- **Instrument Serif** — Copyright (c) 2022 The Instrument Serif Project Authors (<https://github.com/Instrument/instrument-serif>).
- **JetBrains Mono** — Copyright (c) 2020 The JetBrains Mono Project Authors (<https://github.com/JetBrains/JetBrainsMono>).

Texto de la licencia OFL 1.1: <https://openfontlicense.org/open-font-license-official-text/>

## Iconos e interfaz

Los iconos SVG de `ui/index.html` son trazos propios inspirados en el lenguaje visual de iconos de línea abiertos (estilo Lucide, ISC). El icono de la aplicación, la paleta, la tipografía editorial y el resto de la interfaz se diseñaron específicamente para Vela.

## WebView2 Runtime

Vela utiliza el **Microsoft Edge WebView2 Runtime** instalado en el sistema. Su uso se rige por los términos de Microsoft; Vela no redistribuye WebView2 ni Chromium.
