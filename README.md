# Vela

<p align="center">
  <img src="assets/icon.png" alt="Icono de Vela" width="104">
</p>

> **Navega ligero. Vive sin ruido.**
> Un navegador minimalista y privado para Windows, con shell nativo en **Rust** y motor **WebView2**.

<p align="center">
  <img src="docs/screenshots/newtab.png" alt="Nueva pestaña de Vela en tema oscuro" width="860">
</p>

Vela nace de una idea sencilla: un navegador debería estar de tu lado y apartarse del camino. Sin anuncios, sin rastreadores, sin cuentas, sin telemetría y sin funciones que te distraigan. Solo tú y la web, con una interfaz cuidada que se adapta a ti.

- **Shell nativo en Rust** con [`tao`](https://github.com/tauri-apps/tao) + [`wry`](https://github.com/tauri-apps/wry) sobre WebView2. Un solo `.exe` de ~4,9 MB (ZIP ~2,2 MB, MSI ~2,0 MB); no empaqueta Chromium ni Electron.
- **Cero anuncios y rastreadores** gracias a un escudo local con **91 972 dominios** embebidos, prevención de rastreo estricta de WebView2, cabeceras `DNT`/`Sec-GPC` y limpieza de parámetros de seguimiento.
- **Cero rastreo propio**: sin analítica, sin cuentas, sin servidores de Vela, sin fuentes remotas, sin servicio remoto de favicons.
- **Pestañas de verdad**: cada pestaña tiene su propio WebView, conserva su página y su historial, se puede arrastrar para reordenar y recuperar si la cierras.
- **Buscador inteligente** (`Ctrl+L`): detecta URLs, busca en el motor que elijas, entiende *bangs* (`!w`, `!gh`, `!yt`…) y sugiere pestañas abiertas, favoritos, historial y sitios frecuentes sin salir de tu equipo.
- **Paleta de comandos** (`Ctrl+K`), **modo lectura**, **buscar en la página** con contador, **ventana privada aislada**, historial, favoritos, descargas y ajustes en tiempo real.

<p align="center">
  <img src="docs/screenshots/omnibox.png" alt="Buscador inteligente de Vela" width="420">
  <img src="docs/screenshots/commands.png" alt="Paleta de comandos de Vela" width="420">
</p>
<p align="center">
  <img src="docs/screenshots/shield.png" alt="Escudo de privacidad de Vela" width="420">
  <img src="docs/screenshots/settings-light.png" alt="Ajustes de Vela en tema claro" width="420">
</p>

---

## Índice

- [Instalación](#instalación)
- [Lo que hace especial a Vela](#lo-que-hace-especial-a-vela)
- [Privacidad por diseño](#privacidad-por-diseño)
- [Atajos de teclado](#atajos-de-teclado)
- [Arquitectura](#arquitectura)
- [Compilar desde el código](#compilar-desde-el-código)
- [Dónde se guardan tus datos](#dónde-se-guardan-tus-datos)
- [Inspiración y decisiones de diseño](docs/INSPIRACION.md)
- [Límites conocidos y hoja de ruta](#límites-conocidos-y-hoja-de-ruta)
- [Créditos y licencia](#créditos-y-licencia)

---

## Instalación

### Opción 1: descargar el ejecutable portable

1. Descarga **`Vela-windows-x64.zip`** desde la pestaña [Releases](https://github.com/reyesgiova6-sudo/vela-browser/releases/latest) o desde el artefacto de [Actions](https://github.com/reyesgiova6-sudo/vela-browser/actions).
2. Descomprime el ZIP y ejecuta **`Vela.exe`**.
3. No necesita instalación, ni Node, ni Python, ni Rust. Solo requiere **WebView2 Runtime**, que viene preinstalado en Windows 11 y en la mayoría de Windows 10 con Microsoft Edge.

> El ejecutable no está firmado con un certificado de código. Windows SmartScreen podría mostrar un aviso la primera vez («Más información» → «Ejecutar de todas formas»). El código es abierto y puedes compilarlo tú mismo con las instrucciones de abajo.

### Opción 2: instalador MSI (recomendada para uso diario)

Descarga **`Vela-windows-x64.msi`** de la misma Release y ábrelo con doble clic (o `msiexec /i Vela-windows-x64.msi`).

- Instalación **por usuario**, sin permisos de administrador: copia `Vela.exe` en `%LOCALAPPDATA%\Programs\Vela` y crea accesos directos en **Inicio → Vela** y en el **Escritorio** (con el icono de Vela).
- Aparece en **Configuración → Aplicaciones → Aplicaciones instaladas** como *Vela*, con su versión, para reparar o desinstalar.
- **No toca tus datos**: perfiles, historial, favoritos y ajustes viven en `%LOCALAPPDATA%\Vela` y se conservan al desinstalar o reinstalar.
- El **actualizador integrado sigue funcionando** en la instalación MSI: la carpeta `%LOCALAPPDATA%\Programs\Vela` es escribible por el usuario, así que Vela descarga, reemplaza su ejecutable y se reinicia conservando todo.
- ⚠️ El MSI **tampoco está firmado**; SmartScreen o Smart App Control pueden avisar o bloquearlo igual que al ejecutable portable.

El MSI se genera en cada build con [WiX Toolset](https://wixtoolset.org/) a partir de `installer/Vela.wxs`. Para generarlo tú mismo:

```powershell
dotnet tool install --tool-path .wix wix --version 5.0.2
.\.wix\wix.exe build installer\Vela.wxs -arch x64 -d Version=0.2.0 -o dist\Vela-windows-x64.msi
```

### Opción 3: MSI con lanzador local (si Smart App Control bloquea `Vela.exe`)

Si Windows muestra «Smart App Control bloqueó esta aplicación» al abrir Vela, es porque el ejecutable no está firmado con un certificado de código. En equipos con **Smart App Control activado y Python 3 instalado** puedes usar **`Vela-windows-x64-local.msi`**:

- Instala en `%LOCALAPPDATA%\Programs\Vela` el motor `vela.dll`, un pequeño anfitrión `Vela-host.py` y un lanzador `Vela.vbs`; los accesos directos pasan por Windows Script Host y Python (procesos firmados que Windows permite) y cargan el mismo motor Rust de Vela.
- **No sustituye a la solución definitiva**: para que `Vela.exe` funcione en cualquier equipo con Smart App Control hace falta un certificado de firma de código (Authenticode). El MSI normal sigue siendo el recomendado para la mayoría de equipos.
- El actualizador integrado también funciona en este modo (descarga y reemplaza `vela.dll`).
- El lanzador busca Python en `%LOCALAPPDATA%\Programs\Python`, `Program Files\Python`, el `PATH` (`pythonw.exe`) o `pyw.exe`.

### Opción 4: compilarlo tú mismo

Requisitos: Windows 10/11, [Rust](https://rustup.rs/) estable (MSVC) y WebView2 Runtime.

```powershell
git clone https://github.com/reyesgiova6-sudo/vela-browser.git
cd vela-browser
cargo build --release
.\target\release\vela.exe
```

El resultado es un único ejecutable portable. Para generar el ZIP de distribución:

```powershell
cargo test --release
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\vela.exe dist\Vela.exe
Compress-Archive -Path dist\Vela.exe -DestinationPath dist\Vela-windows-x64.zip -Force
```

### Actualizaciones automáticas

Vela incluye un actualizador propio. Al abrirse consulta la última Release de GitHub y, si hay una versión más nueva, muestra el aviso en **Ajustes → Actualizaciones** (y en el menú). Al pulsar **Descargar e instalar** baja el ZIP (o `vela.dll` si usas el lanzador local), lo verifica, reemplaza el archivo y reinicia Vela conservando todos tus perfiles y datos. Puedes desactivar la comprobación automática en esa misma tarjeta.

- La descarga usa el `curl.exe` firmado que incluye Windows 10/11 y HTTPS contra `github.com`; no hay servidores propios ni telemetría.
- Cada Release publica `SHA256SUMS.txt` (SHA-256 de todos los assets) y `SHA256SUMS.txt.sig` (firma Ed25519 del manifiesto). Vela rechaza cualquier actualización cuya firma o SHA-256 no coincida; si un asset no aparece en el manifiesto firmado, tampoco se instala. La clave privada solo vive como secreto de GitHub Actions (`VELA_SIGNING_KEY`).
- Cada Release publica `Vela-windows-x64.zip`, `Vela-windows-x64.msi`, `Vela-windows-x64-local.msi` y `vela.dll` como assets.
- Si Vela está en una carpeta protegida (por ejemplo `Program Files`), el reemplazo puede necesitar permisos de administrador; la instalación MSI usa `%LOCALAPPDATA%\Programs\Vela`, que no está protegida.
- Si instalaste con MSI, el actualizador reemplaza `Vela.exe` dentro de `%LOCALAPPDATA%\Programs\Vela` y sigue funcionando igual. Para desinstalar o reparar, usa **Configuración → Aplicaciones** o el nuevo MSI de una versión posterior.

### Uso desde la terminal

```powershell
Vela.exe                          # abre una nueva pestaña
Vela.exe https://github.com       # abre una URL
Vela.exe "rust webview minimal"   # busca en tu motor predeterminado
Vela.exe --private                # ventana privada aislada
Vela.exe --profile trabajo        # abre un perfil concreto (id o nombre del perfil)
Vela.exe --help                   # ayuda y atajos
```

---

## Lo que hace especial a Vela

### Navegación

- **Barra de direcciones inteligente** que se convierte en un panel de enfoque: al pulsarla, la página se aparta y ves sugerencias locales agrupadas (Web, pestañas abiertas, favoritos, historial, sitios frecuentes).
- **Detección de URLs** sin esquema (`github.com`, `localhost:3000`, `127.0.0.1:8080`, IPv6) y búsqueda con el motor elegido cuando escribes una frase.
- **Bangs**: `!g`, `!ddg`, `!b` (Brave), `!sp` (Startpage), `!w` (Wikipedia), `!gh` (GitHub), `!yt` (YouTube), `!bing`. Ejemplo: `!gh wry` busca «wry» en GitHub.
- **Pestañas reales**: cada una conserva su WebView, su historial de navegación y su reproducción. Las pestañas restauradas en segundo plano se crean solo cuando las abres (carga perezosa).
- **Reordenar pestañas** arrastrándolas, cerrar con clic central, `Ctrl+W` o la `×`, cambiar con `Ctrl+Tab` / `Ctrl+Shift+Tab` (con **selector visual de pestañas** al estilo Edge) o `Ctrl+1…9`. Opcionalmente, **Alt+Tab** también cambia de pestaña dentro de Vela (Ajustes → Pestañas y navegación, experimental).
- **Barra de favoritos** bajo la barra de direcciones: tus favoritos a un clic, con `Ctrl+clic` o clic central para abrirlos en pestaña nueva. Se puede ocultar en Ajustes → Apariencia.
- **Pantalla completa real**: cuando un vídeo o una página piden pantalla completa (`requestFullscreen`), Vela oculta su interfaz, pone la ventana en pantalla completa de Windows (cubre la barra de tareas) y la página ocupa todo el monitor; `Esc` sale. `F11` activa la pantalla completa de Vela.
- **Paneles que no tapan la página**: Ajustes, Escudo, Historial, Favoritos, Descargas, Perfiles, Importar y Atajos se abren como una **tarjeta flotante** centrada sobre la página, que sigue visible alrededor (y sigue cargando). En la nueva pestaña se muestran a pantalla completa como antes.
- **Recuperar pestaña cerrada** con `Ctrl+Shift+T` (las últimas 25).
- **Enlaces en pestaña nueva**: `Ctrl+clic` o clic central abre en segundo plano; `Shift+clic` y `target="_blank"` abren en primer plano.
- **Restaurar sesión** al volver a abrir Vela (desactivable en Ajustes).
- **Zoom por pestaña** (`Ctrl++`, `Ctrl+−`, `Ctrl+0`).
- **Buscar en la página** (`Ctrl+F`) con contador «3 de 27» y navegación anterior/siguiente. Usa la API `CSS Custom Highlight` para no modificar el DOM de la página.
- **Modo lectura**: extrae el artículo principal, lo limpia y lo muestra con tipografía cómoda, tamaño ajustable y modo claro/oscuro heredado del tema. No es un lector perfecto para todos los sitios, pero funciona muy bien en artículos, blogs y documentación.

### Escudo de privacidad

- **Bloqueo de red antes de que el recurso se descargue**: el handler `WebResourceRequested` de WebView2 intercepta cada petición y responde `403` vacío a los dominios de la lista local.
- **Lista local de 91 972 dominios** (anuncios, rastreadores y malware) derivada de [StevenBlack/hosts](https://github.com/StevenBlack/hosts), compilada dentro del ejecutable. Vela **no descarga listas** ni consulta servidores de reputación.
- **Prevención de rastreo estricta** de WebView2 (Edge) como segunda capa; se puede cambiar a equilibrada si algún sitio se rompe.
- **Cabeceras `DNT: 1` y `Sec-GPC: 1`** en las peticiones web.
- **Escudo por sitio**: si una página no funciona bien, desactívalo solo para ese dominio desde el panel del escudo; el resto sigue protegido.
- **Ocultación cosmética** de huecos publicitarios comunes (`ins.adsbygoogle`, iframes de DoubleClick/Google Ads, contenedores de Taboola/Outbrain, etc.).
- **Estadísticas locales**: bloqueos en la página actual, hoy y en total, con desglose por dominio en la página activa. Nada sale de tu equipo.
- **Limpieza de URL**: quita `utm_*`, `fbclid`, `gclid`, `msclkid`, `igshid`, etc. de la dirección visible (y de lo que copies desde la barra) y al interpretar lo que escribes en el omnibox o restauras desde la sesión.

### Privacidad y seguridad

- **Sin telemetría, sin cuentas, sin nube propia.** Vela no tiene servidor; no hay a dónde enviar tus datos.
- **Ventana privada aislada**: se abre con `Ctrl+Shift+N` o desde el menú. Usa un perfil WebView2 temporal distinto, no guarda historial, favoritos, descargas ni sesión, y programa su borrado al cerrar. Se distingue por el acento violeta y la insignia «Privada».
- **Permisos sensibles denegados por defecto**: cámara, micrófono, geolocalización, notificaciones, portapapeles, MIDI, sensores, fuentes locales, etc. Se muestra un aviso cuando una página los pide. (No hay todavía diálogo para concederlos; es una decisión deliberada de privacidad para esta versión).
- **Interfaz aislada**: el chrome de Vela se sirve desde un protocolo interno (`vela://`) con una **Content Security Policy** que prohíbe conexiones de red (`connect-src 'none'`), scripts inline y frames. No puede hablar con internet aunque quisiera.
- **IPC autenticado**: las páginas solo pueden enviar mensajes a Rust si conocen un token aleatorio de 128 bits inyectado en su script de inicialización; una página maliciosa no puede simular atajos ni abrir pestañas arbitrarias.
- **Esquemas externos restringidos**: solo se delegan a Windows esquemas conocidos (`mailto:`, `tel:`, `magnet:`, `ms-settings:`, etc.). `javascript:`, `data:` y `vbscript:` nunca se abren como navegación.
- **Sin recursos remotos en la UI**: fuentes Inter, Instrument Serif y JetBrains Mono empaquetadas en el binario; iconos SVG dibujados a mano; favicons cargados directamente del sitio visitado (nunca de un servicio de terceros como Google).
- **Datos locales y borrables**: historial, favoritos, ajustes, descargas y sesión viven en `%LOCALAPPDATA%\Vela`. Puedes borrar cookies/caché/almacenamiento desde Ajustes o el historial desde su panel.

### Personalización y detalles

- **Perfiles aislados**: crea perfiles con nombre, emoji y color (Trabajo, Estudios, Personal…). Cada uno tiene su propia carpeta, su perfil de WebView2 y, por tanto, su historial, favoritos, cookies, ajustes, descargas y sesión. Cambiar de perfil abre una ventana nueva con ese perfil; se puede editar, eliminar (nunca el activo) y elegir con `Vela.exe --profile <id>`. Los datos de la versión 0.1 se migran automáticamente al perfil **Principal**.
- **Importación desde otros navegadores**: detecta Chrome, Edge, Brave, Chromium, Vivaldi, Opera y Firefox instalados en el equipo y sus perfiles; importa **favoritos e historial** (lectura local en copias temporales, sin tocar el navegador de origen) y omite duplicados. También importa favoritos desde un archivo HTML exportado por cualquier navegador. No importa contraseñas, cookies ni extensiones.
- **Actualizador integrado y firmado**: consulta las releases de GitHub, compara versiones, muestra las notas, descarga el ZIP portable (o `vela.dll` si usas el lanzador local), **verifica la firma Ed25519 de `SHA256SUMS.txt.sig` y el SHA-256 del archivo** antes de instalar, reemplaza el ejecutable y reinicia Vela conservando perfiles y datos. Clave pública de firma (Ed25519, base64): `T0ihNCwUD5wjBBf3u7uknpwQ3nztGX9tS3XpE1t+1zs=`. Se puede desactivar la comprobación automática en Ajustes.
- **Navegador predeterminado y copias de seguridad**: los MSI registran a Vela como navegador (HTTP/HTTPS/HTML) para que aparezca en Configuración → Aplicaciones predeterminadas, con botón en Ajustes para abrir esa página; exportación de favoritos a HTML (formato Netscape) y copia de seguridad del perfil en ZIP.
- **Descargas más seguras**: aviso visible si el archivo es un ejecutable o script (`.exe`, `.msi`, `.bat`, `.ps1`, `.vbs`, `.lnk`…); Solo HTTPS activado por defecto; `cargo audit` y Dependabot en CI.
- **Más ajustes**: estilo de nueva pestaña (editorial/minimalista), **fondos animados** de nueva pestaña (**Aurora, Olas, Partículas, Estrellas, Rejilla** hechos con CSS/canvas sin red, o tu **imagen propia** local copiada al perfil, con control de animación y velo de lectura), barra de favoritos, animaciones de interfaz, accesos directos y contadores en nueva pestaña, sugerencias locales por tipo (pestañas, favoritos, historial, sitios), **Alt+Tab entre pestañas** (experimental), abrir pestañas nuevas junto a la actual, DNT/Sec-GPC, modo **Solo HTTPS** (experimental), carpeta de descargas personalizada, restablecer ajustes y búsqueda de actualizaciones.
- **Temas**: oscuro cálido («Noche»), claro papel («Papel») y automático según Windows.
- **5 acentos**: ámbar, menta, cielo, rosa y violeta (independientes del color del perfil).
- **Nueva pestaña editorial**: tipografía serif Instrument Serif, buscador central, accesos a sitios frecuentes/favoritos, contadores de bloqueo y atajos visibles. Se adapta al tema y al modo privado.
- **Paleta de comandos** (`Ctrl+K`): ejecuta acciones, salta a pestañas, favoritos, historial o sitios, o busca directamente. Inspirada en Quick Commands de Vivaldi, el command bar de Arc/Dia y el enfoque de Min.
- **Interfaz accesible**: foco visible, roles ARIA en pestañas, interruptores y diálogos, `prefers-reduced-motion`, tamaños de objetivo táctil razonables y contraste cuidado.
- **Sin ventanas emergentes propias ni anuncios**: Vela nunca abre nada que no hayas pedido.

---

## Privacidad por diseño

| Pregunta | Respuesta de Vela |
| --- | --- |
| ¿Vela recopila telemetría o estadísticas de uso? | **No.** No hay código de analítica ni peticiones a servidores nuestros. |
| ¿Se descargan listas de bloqueo o actualizaciones en segundo plano? | **No** para las listas: viajan dentro del ejecutable. Las actualizaciones solo se consultan en GitHub Releases si `Buscar actualizaciones automáticamente` está activo (se puede desactivar); no se envía ningún dato tuyo, solo la petición HTTPS a `api.github.com` / `github.com`. Las actualizaciones de WebView2 las gestiona Windows/Edge. |
| ¿Se usan fuentes, iconos o favicons de terceros? | **No.** Fuentes e iconos están embebidos. Los favicons se piden directamente al sitio que visitas. |
| ¿Se guarda el historial? | Solo en local, en `%LOCALAPPDATA%\Vela\history.json`, y solo si no estás en una ventana privada. Puedes borrarlo desde el panel de historial o Ajustes. |
| ¿Las ventanas privadas dejan rastro? | Usan un perfil temporal aislado que se programa para borrarse al cerrar. El historial, favoritos, descargas y sesión no se escriben en disco. |
| ¿Las páginas pueden leer mi historial o favoritos? | **No.** La interfaz vive en otro WebView aislado y las páginas no tienen acceso a su DOM ni a sus datos. |
| ¿Puedo usar Vela sin conexión? | La interfaz y el escudo funcionan sin conexión; las páginas web, obviamente, necesitan internet. |
| ¿Vela tiene cuenta, sync o VPN? | **No.** Esta versión no incluye cuentas, sincronización ni VPN. |
| ¿Cómo se actualiza? | Consulta la última Release de GitHub, descarga `Vela-windows-x64.zip` (o `vela.dll` en el lanzador local), reemplaza el ejecutable y se reinicia. Sin firmas de código propias; la descarga va por HTTPS desde GitHub. |

> **Nota honesta:** «cero anuncios» significa que Vela bloquea la publicidad y los rastreadores de la lista local y de la prevención de rastreo. Algún anuncio servido desde el mismo dominio que el contenido (first-party) o algún sitio con escudo desactivado podría seguir apareciendo. Si una página se rompe, desactiva el escudo solo para ese sitio.

---

## Atajos de teclado

| Atajo | Acción |
| --- | --- |
| `Ctrl+T` | Nueva pestaña |
| `Ctrl+W` | Cerrar pestaña |
| `Ctrl+Shift+T` | Recuperar pestaña cerrada |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Selector de pestañas: siguiente / anterior (suelta Ctrl para abrir) |
| `Alt+Tab` / `Alt+Shift+Tab` | Cambiar de pestaña dentro de Vela (opcional en Ajustes → Pestañas y navegación) |
| `Ctrl+1…9` | Ir a la pestaña 1–9 |
| `F11` | Pantalla completa de Vela (oculta la interfaz) |
| `Ctrl+L` o `F6` | Enfocar la barra de direcciones |
| `Ctrl+K` o `Ctrl+Shift+P` | Abrir la paleta de comandos |
| `Ctrl+F` | Buscar en la página |
| `F3` | Siguiente coincidencia |
| `Alt+←` / `Alt+→` | Atrás / adelante |
| `Ctrl+R` o `F5` | Recargar |
| `Ctrl+P` | Imprimir |
| `Ctrl+D` | Añadir / quitar de favoritos |
| `Ctrl+H` | Historial |
| `Ctrl+J` | Descargas |
| `Ctrl+B` | Favoritos |
| `Ctrl+,` | Ajustes |
| `Ctrl+Shift+N` | Nueva ventana privada |
| `Ctrl++` / `Ctrl+−` / `Ctrl+0` | Zoom más / menos / restablecer |
| `Ctrl+Shift+Supr` | Abrir ajustes de privacidad |
| `Esc` | Salir de pantalla completa, cerrar panel, búsqueda, modo lectura o menú |
| Clic central / `Ctrl+clic` en enlace | Abrir en pestaña nueva (segundo plano) |
| `Shift+clic` en enlace | Abrir en pestaña nueva (primer plano) |

Los atajos funcionan tanto con el foco en la interfaz (nueva pestaña, paneles) como con el foco dentro de una página.

---

## Arquitectura

```
┌──────────────────────────────────────────────────────────────────────────┐
│                         Vela.exe  (Rust · tao + wry)                    │
│                                                                          │
│  ┌─────────────────────────────┐        ┌──────────────────────────────┐ │
│  │  Chrome WebView (UI)        │  IPC   │  Núcleo Rust (App)           │ │
│  │  vela://localhost/index     │◄──────►│  pestañas, estado, ajustes   │ │
│  │  HTML + CSS + JS propios    │        │  historial, favoritos,       │ │
│  │  CSP sin red · sin fuentes  │        │  descargas, sesión, stats    │ │
│  │  remotas · sin telemetría   │        │  persistencia JSON local     │ │
│  └─────────────────────────────┘        └──────────────┬───────────────┘ │
│            ▲                                           │                 │
│            │ estado / comandos                         │ crea/gestiona   │
│            │                                           ▼                 │
│  ┌─────────────────────────────┐        ┌──────────────────────────────┐ │
│  │  Pestaña 1 · WebView2       │        │  Pestaña 2 · WebView2        │ │
│  │  página real                │  ...   │  página real                 │ │
│  │  ┌───────────────────────┐  │        └──────────────────────────────┘ │
│  │  │ Escudo de red local   │  │                                         │
│  │  │ 91 972 dominios       │  │        ┌──────────────────────────────┐ │
│  │  │ DNT / Sec-GPC         │  │        │  Prevención de rastreo       │ │
│  │  └───────────────────────┘  │        │  estricta (WebView2/Edge)    │ │
│  └─────────────────────────────┘        └──────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────┘
```

### Piezas principales

| Archivo | Responsabilidad |
| --- | --- |
| `src/main.rs` | Arranque, CLI (`--private`, `--help`, `--version`), ventana tao, bucle de eventos y salida. |
| `src/app.rs` | Núcleo: pestañas, creación perezosa de WebViews, layout de chrome/contenido, IPC, comandos, persistencia, ventana privada. |
| `src/privacy.rs` | Lista de bloqueo embebida, handler de red WebView2, cabeceras DNT/GPC, prevención de rastreo y borrado de datos. |
| `src/store.rs` | Modelos y persistencia JSON atómica: perfiles, ajustes, favoritos, historial, descargas, sesión, estadísticas, top sites y migración desde 0.1. |
| `src/import.rs` | Importador local: Chrome/Edge/Brave/Chromium/Vivaldi/Opera (`Bookmarks` JSON + `History` SQLite), Firefox (`places.sqlite`) y archivos HTML de favoritos. Lee copias temporales y no modifica el origen. |
| `src/updater.rs` | Actualizador GitHub Releases: consulta `releases/latest`, compara versiones, descarga con el `curl.exe` de Windows y extrae `Vela.exe` del ZIP o descarga `vela.dll`, y aplica el reemplazo con respaldo `.old`. |
| `src/urls.rs` | Parseo de la barra de direcciones, motores, bangs, limpieza de parámetros, utilidades de dominio y nombre de archivo. |
| `src/scripts.rs` | Sirve los assets embebidos por el protocolo `vela://` con CSP y genera los scripts de contenido. |
| `scripts/content_init.js` | Se inyecta en cada página: atajos, enlaces, favicon/meta, navegaciones SPA, búsqueda en página, cosmética del escudo. |
| `scripts/reader.js` | Extracción y presentación del modo lectura en Shadow DOM. |
| `ui/index.html`, `ui/styles.css`, `ui/app.js` | Interfaz completa del navegador (chrome, nueva pestaña, paneles, paleta, ajustes). |
| `data/blocklist.txt` | 91 972 dominios de anuncios/rastreadores/malware (derivada de StevenBlack/hosts). |
| `ui/fonts/` | Inter, Instrument Serif y JetBrains Mono (OFL), empaquetadas. |
| `assets/icon.*` | Icono de Vela generado con `scripts/make_icon.py`. |
| `installer/Vela.wxs` | Definición del instalador MSI (WiX Toolset 5): instalación por usuario en `%LOCALAPPDATA%\Programs\Vela`, accesos directos en Inicio y Escritorio, desinstalación limpia sin tocar los datos. |

### Cómo se hablan Rust y la interfaz

- La UI envía `window.ipc.postMessage(JSON.stringify({cmd: ...}))`.
- Rust responde evaluando JavaScript: `window.__vela.onInit`, `onState`, `onHistory`, `onEvent`, `onCommand`, `onFindResult`.
- Las páginas usan su propio canal con token: `{source:"page", token, type, ...}`. Solo se aceptan mensajes con el token correcto.
- El chrome ocupa solo la cabecera (86 px, más 34 px si la barra de favoritos está visible) cuando hay una página visible. Para el omnibox, la paleta o los paneles abiertos desde la nueva pestaña, el chrome se expande a toda la ventana. Sobre una página, los paneles se dibujan en una **tarjeta flotante** (el WebView del chrome se coloca como ventana hija centrada y se sube en el orden Z) mientras la página ocupa toda la ventana detrás. Cuando una página pide pantalla completa, la ventana pasa a modo borderless de Windows y el WebView de la página ocupa el monitor entero; la interfaz se oculta. La barra de búsqueda en página añade 46 px y empuja el contenido hacia abajo para que sigas viendo la página mientras buscas.

### Decisiones técnicas

- **¿Por qué WebView2 y no un motor propio?** Escribir un motor web completo es un proyecto de años. WebView2 es el motor Chromium que ya viene con Windows, se actualiza con el sistema y nos permite dedicar el esfuerzo a lo que diferencia a Vela: privacidad, interfaz, pestañas, comandos y experiencia. El shell, la lógica y la privacidad son Rust nativo; el render de páginas es WebView2.
- **¿Por qué dos/tres WebViews y no uno?** Un solo WebView con la UI y las páginas en iframes no funciona: miles de sitios prohíben iframes. Un WebView para el chrome y un WebView por pestaña da aislamiento real, conserva el estado de cada pestaña y permite ocultar el chrome cuando no se necesita.
- **¿Por qué sin Electron?** Electron empaqueta Chromium entero (~150 MB) y un runtime Node. Vela pesa ~4,9 MB, usa el WebView2 del sistema y tiene un núcleo Rust que controla todo.
- **¿Por qué JSON local y no SQLite?** Para el volumen de un navegador personal (miles de entradas), JSON atómico es suficiente, fácil de inspeccionar, exportar y borrar, y evita dependencias nativas. Si Vela crece, SQLite será una evolución natural.

---

## Compilar desde el código

### Requisitos

- Windows 10/11 x64.
- Rust estable con toolchain MSVC (`rustup default stable-msvc`) y Visual Studio Build Tools (linker MSVC).
- WebView2 Runtime (preinstalado en Windows 11; en Windows 10 se instala con Edge o desde Microsoft).
- Opcional: Python 3 + Pillow solo para regenerar iconos; Node.js solo si quieres validar la sintaxis de la UI.

### Comandos

```powershell
# Dependencias y compilación de desarrollo
cargo check
cargo test

# Ejecutable optimizado
cargo build --release
.\target\release\vela.exe

# Iconos (opcional)
python scripts\make_icon.py
```

El workflow de GitHub Actions (`.github/workflows/build.yml`) ejecuta `cargo test --release --locked`, compila, empaqueta `dist/Vela-windows-x64.zip`, lo sube como artefacto y, al empujar un tag `v*`, crea una Release con el ZIP.

El artefacto de CI incluye además `vela.dll` (la misma lógica de Vela compilada como biblioteca). Sirve para hospedar Vela desde un proceso de confianza —por ejemplo un pequeño anfitrión en Python— en equipos donde Smart App Control bloquea ejecutables nuevos sin firma. **El `Vela.exe` de la Release no usa Python ni necesita la DLL.**

### Vista previa de la interfaz sin compilar Rust

La UI se puede abrir en cualquier navegador con datos simulados:

```powershell
python -m http.server 8765 --directory ui
# Abre http://127.0.0.1:8765/preview.html?view=newtab
```

Prueba `view=newtab`, `omnibox`, `commands`, `history`, `bookmarks`, `downloads`, `settings`, `shield`, `menu`, `shortcuts`, `about`, `find`, `private`; añade `&theme=light` o `&accent=mint`. `ui/preview.html` y `ui/mock.js` son solo para desarrollo y no se sirven en el ejecutable real (el protocolo `vela://` solo whitelistea los assets de producción). `ui/test-page.html` es una página local de pruebas con rastreadores simulados y un artículo largo: sirve para comprobar el escudo, el modo lectura y la búsqueda en página.

### Estructura del proyecto

```
vela-browser/
├─ .github/workflows/build.yml   CI: tests, build, artefacto y release
├─ assets/                       icon.ico, icon.png, icon_64.rgba
├─ data/blocklist.txt            91 972 dominios (StevenBlack/hosts, MIT)
├─ docs/
│  ├─ INSPIRACION.md             investigación de navegadores y decisiones
│  └─ screenshots/               capturas para el README
├─ scripts/
│  ├─ content_init.js            script inyectado en páginas
│  ├─ reader.js                  modo lectura
│  └─ make_icon.py               generador de iconos
├─ src/
│  ├─ main.rs                    arranque + CLI
│  ├─ lib.rs                     run_gui + exports C (vela_run, vela_run_profile)
│  ├─ app.rs                     núcleo del navegador (pestañas, perfiles, IPC, actualizador)
│  ├─ privacy.rs                 escudo y privacidad WebView2
│  ├─ import.rs                  importación desde otros navegadores
│  ├─ updater.rs                 actualizador GitHub Releases
│  ├─ store.rs                   persistencia local y perfiles
│  ├─ urls.rs                    omnibox, motores, bangs, limpieza
│  └─ scripts.rs                 assets embebidos + scripts
├─ ui/
│  ├─ index.html · styles.css · app.js
│  ├─ fonts/                     Inter, Instrument Serif, JetBrains Mono
│  ├─ favicon.svg
│  └─ preview.html · mock.js     vista previa de desarrollo
├─ build.rs                      recursos de Windows (icono, versión)
├─ Cargo.toml · Cargo.lock
├─ LICENSE
├─ THIRD_PARTY_NOTICES.md
└─ README.md
```

---

## Dónde se guardan tus datos

Todo vive en `%LOCALAPPDATA%\Vela\`:

| Archivo / carpeta | Contenido |
| --- | --- |
| `profiles.json` | Lista de perfiles (id, nombre, emoji, color) y cuál está activo. |
| `profiles\<id>\settings.json` | Tema, acento, búsqueda, privacidad (DNT, Solo HTTPS, escudo), nueva pestaña (estilo, fondo, animación, velo), barra de favoritos, pestañas (Alt+Tab, nuevas junto a la actual), descargas, sugerencias y actualizaciones. |
| `profiles\<id>\newtab-bg.img` | Imagen de fondo propia de la nueva pestaña (opcional, copiada al elegirla; servida solo en local por `vela://`). |
| `profiles\<id>\bookmarks.json` | Favoritos del perfil (título, URL, fecha). |
| `profiles\<id>\history.json` | Historial local del perfil (máx. 2500 entradas), con título, URL, favicon, visitas y última visita. |
| `profiles\<id>\downloads.json` | Lista de descargas del perfil (los archivos van a la carpeta de Descargas configurada). |
| `profiles\<id>\stats.json` | Contadores locales de bloqueos por día (máx. 120 días). |
| `profiles\<id>\session.json` | Pestañas abiertas y pestaña activa para restaurar la sesión. |
| `profiles\<id>\WebView2\` | Perfil de WebView2 del perfil (cookies, caché, almacenamiento de sitios). Se borra desde Ajustes → Privacidad. |
| `updates\` | Descargas temporales del actualizador (`vela-<versión>.dll` o `Vela-<versión>.exe`); se limpian las de más de 14 días. |

Al actualizar desde la **versión 0.1**, los archivos antiguos de la raíz y `WebView2\` se mueven automáticamente a `profiles\default\` (perfil **Principal**).

Las ventanas privadas usan `%TEMP%\VelaPrivate-<pid>-<nanos>\WebView2\`, no usan perfiles ni leen/escriben los archivos anteriores, y su carpeta se borra al cerrar.

> **Desarrollo y pruebas:** define `VELA_DATA_DIR=C:\ruta\a\mi\perfil` antes de lanzar Vela para usar otro directorio de datos (útil para probar sin tocar tu perfil real o para llevarte Vela en un USB). Ahí se crearán `profiles.json` y `profiles\…`.

---

## Límites conocidos y hoja de ruta

Vela es un navegador real y usable, pero es joven. Esto es lo que **no** hace todavía o hace con matices:

- **No es un motor web propio**: usa WebView2 (Chromium/Edge). La privacidad y la experiencia son nuestras; el renderizado es de Microsoft.
- **Sin extensiones ni Chrome Web Store**.
- **Sin sincronización, cuentas, VPN, gestor de contraseñas ni bloqueo de huella digital avanzado** (más allá de la prevención de rastreo estricta y DNT/GPC).
- **Permisos siempre denegados**: no hay diálogo para conceder cámara, micrófono, geolocalización o notificaciones. Es intencional por privacidad, pero limita videollamadas o mapas que necesiten ubicación.
- **Modo lectura heurístico**: funciona bien en artículos, blogs y documentación; en apps web o páginas muy dinámicas puede no encontrar contenido suficiente y avisa con un toast.
- **Buscador en página**: usa `CSS Custom Highlight API`; en páginas con contenido dentro de iframes de otro origen no encontrará texto dentro del iframe (igual que muchos navegadores).
- **Progreso de descargas**: la lista muestra «Descargando» y luego «Completada/Fallida», sin barra de progreso ni pausa/reanudar.
- **Perfiles**: cada perfil abre su propia ventana y cierra la anterior al cambiar; no hay aún sincronización entre perfiles ni contraseñas/extensiones por perfil. El límite es de 12 perfiles.
- **Importación**: se importan favoritos e historial, **no** contraseñas, cookies, extensiones ni ajustes del navegador de origen. La lectura de historial usa SQLite embebido y copias temporales; si el navegador de origen está bloqueado de forma exclusiva puede fallar la lectura (reintenta con el navegador cerrado). El archivo HTML debe estar exportado en formato Netscape (el que generan Chrome, Edge, Firefox, Brave, Vivaldi, Opera y Safari).
- **Alt+Tab entre pestañas (experimental)**: cuando lo activas en Ajustes, un gancho de teclado de bajo nivel intercepta Alt+Tab / Alt+Mayús+Tab solo mientras la ventana de Vela está en primer plano y hay más de una pestaña; con una sola pestaña o el ajuste desactivado, Alt+Tab funciona como siempre en Windows. Algunos teclados o utilidades de accesibilidad que envían Alt+Tab de forma sintética podrían no pasar por el gancho.
- **Pantalla completa**: los vídeos y páginas que usan la API estándar `requestFullscreen` ocupan el monitor completo; si un sitio implementa su propio «cine» simulado sin esa API, solo ocultará su propia interfaz. En pantalla completa de página, `Esc` la cierra; `F11` alterna la de Vela.
- **Fondos animados**: los de canvas (Partículas y Estrellas) se pausan cuando la nueva pestaña no está visible y respetan `prefers-reduced-motion`, el ajuste «Animar el fondo» y el de animaciones de interfaz. La imagen propia debe ser PNG, JPG, WebP, GIF o BMP de hasta 16 MB.
- **Actualizador**: descarga desde GitHub Releases por HTTPS y reemplaza el ejecutable/DLL; no verifica firma de código propia (Vela no está firmado). Si Vela está en una carpeta protegida (por ejemplo `Program Files`) el reemplazo puede requerir permisos de administrador. Los datos y perfiles se conservan; las pestañas se restauran según el ajuste de sesión. En el lanzador local (Python + `vela.dll`), el actualizador requiere que la release publique `vela.dll` como asset.
- **Solo HTTPS (experimental)**: convierte `http://` en `https://` al navegar; un sitio que solo funcione por HTTP dejará de cargar mientras esté activo (puedes desactivarlo en Ajustes).
- **Solo Windows x64** por ahora (la arquitectura Rust/wry es portable, pero la integración WebView2, iconos y pruebas son Windows).
- **El ejecutable no está firmado**: SmartScreen puede avisar y Smart App Control puede bloquearlo en equipos nuevos.

### Próximos pasos soñados

1. **Pestañas verticales y grupos** inspirados en Vivaldi/Firefox/Arc, con vista de sidebar opcional.
2. **Permisos por sitio** con diálogo claro y memoria de decisión.
3. **Listas de bloqueo opcionales** (EasyList/EasyPrivacy) con actualización manual firmada, manteniendo la lista local por defecto.
4. **Split view** y **Peek** para enlaces.
5. **Progreso y pausa de descargas** usando los eventos de descarga de WebView2.
6. **Búsqueda de texto completo en historial** (índice local) al estilo Min.
7. **Tema de lector y tipografía configurables**, notas y resaltados locales.
8. **Importar contraseñas/extensiones** (requiere descifrado e integración con el almacén de Windows; fuera del alcance actual).
9. **Firma de código y actualizaciones diferenciales** para evitar avisos de SmartScreen.
10. **Pruebas E2E de UI** con WebDriver/Playwright integradas en el repositorio.

---

## Inspiración y decisiones de diseño

Vela no copia a nadie; aprendió de los mejores. El detalle está en [`docs/INSPIRACION.md`](docs/INSPIRACION.md). Resumen:

| Navegador | Lo que aportó a Vela |
| --- | --- |
| **Brave** | El concepto de *Shields*: protección activada por defecto, contador visible en la barra, desactivación por sitio y explicación clara de lo bloqueado. Vela añade lista local embebida (sin descargas) y escudo por sitio. |
| **Vivaldi** | Quick Commands (`Ctrl+K`) como centro de mando universal, atajos para todo y personalización real de la interfaz. Vela adopta la paleta de comandos y los ajustes en vivo, pero rechaza la sobrecarga de mail/calendario/feed. |
| **Firefox** | Privacidad por defecto, modo lectura, foco en el usuario y mensajes claros. Vela simplifica: sin cuentas ni servicios asociados. |
| **Min** | Minimalismo funcional: nueva pestaña enfocada, búsqueda rápida, pestañas que no gritan, adblock incluido. Vela toma la calma visual y el buscador central. |
| **Arc / Dia** | La idea de que la barra de direcciones y los comandos son el centro de la experiencia, no una barra de herramientas recargada. Arc cesó como producto el 22 de diciembre de 2026; su legado sigue en Dia. Vela toma el enfoque «comando primero» y el omnibox tipo spotlight, sin perfiles obligatorios ni IA impuesta. |
| **Orion / WebKit** | Recordatorio de que la privacidad puede ser una propiedad del producto, no un modo oculto. Vela lo aplica con Rust + WebView2 y sin telemetría. |
| **WebView2 / Edge** | Motor Chromium moderno, actualizado por Windows, con APIs de prevención de rastreo, bloqueo de red y perfil aislado. |

Lo que Vela **rechaza** deliberadamente: anuncios propios, telemetría, cuentas obligatorias, sincronización en la nube, asistentes de IA no solicitados, cripto, noticias patrocinadas y menús infinitos.

---

## Créditos y licencia

- **Código:** [reyesgiova6-sudo](https://github.com/reyesgiova6-sudo) · licencia [MIT](LICENSE).
- **Motor de ventana y WebView:** [`tao`](https://github.com/tauri-apps/tao) y [`wry`](https://github.com/tauri-apps/wry) (Apache-2.0 / MIT), [`webview2-com`](https://github.com/wravery/webview2-rs) y [`windows-rs`](https://github.com/microsoft/windows-rs) (MIT).
- **Lista de bloqueo:** derivada de [`StevenBlack/hosts`](https://github.com/StevenBlack/hosts) (MIT).
- **Tipografías:** [Inter](https://rsms.me/inter/) (SIL OFL 1.1), [Instrument Serif](https://github.com/Instrument/instrument-serif) (SIL OFL 1.1) y [JetBrains Mono](https://www.jetbrains.com/lp/mono/) (SIL OFL 1.1), empaquetadas localmente.
- **Icono y diseño:** hechos a medida para Vela.

Consulta [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) para más detalle.

---

<p align="center"><sub>Hecho con cariño y óxido. <b>Vela</b> — luz, no ruido.</sub></p>
