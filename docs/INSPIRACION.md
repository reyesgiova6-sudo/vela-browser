# Inspiración: qué aprendimos de otros navegadores

Antes de escribir una línea de Vela revisamos cómo resuelven los navegadores actuales los mismos problemas: privacidad, organización de pestañas, búsqueda, comandos y calma visual. Este documento resume lo observado, lo que adoptamos y lo que decidimos dejar fuera.

> Fecha de la investigación: **22 de diciembre de 2026**. Las webs cambian; esto es una foto de ese momento.

## Fuentes consultadas

- **Brave — Shields**: <https://brave.com/shields/>
- **Vivaldi — Features**: <https://vivaldi.com/features/>
- **Firefox — Features**: <https://www.mozilla.org/en-US/firefox/features/>
- **Min Browser**: <https://minbrowser.org/>
- **Arc — Farewell / transición a Dia**: <https://arc.net/>
- **Orion Browser (Kagi)**: <https://orionbrowser.com/>
- **Zen Browser**: su web no respondió durante la investigación; no se incluyó en la matriz para no atribuirle características no verificadas.

---

## Brave

### Qué hace bien

- **Shields activado por defecto**, sin configuración previa. La protección no es un modo oculto: está encendida desde la primera visita.
- **Contador visible en la barra** y panel con el detalle de lo bloqueado. El usuario ve el valor de la protección sin abrir ajustes.
- **Interruptor por sitio**: si una página se rompe, se baja el escudo solo ahí, no en todo el navegador.
- **Listas de bloqueo de la comunidad** (EasyList, EasyPrivacy, uBlock Origin, listas propias de Brave) y técnicas adicionales como *CNAME uncloaking*, partición de cookies, almacenamiento efímero y aleatorización de huella digital.
- **Modos Estándar / Agresivo** para equilibrar privacidad y compatibilidad.

### Qué tomamos para Vela

- Escudo activado por defecto y **contador en la barra de direcciones** (`shield-chip` con el número de bloqueos de la página).
- **Panel del escudo** con estado del sitio, interruptor por sitio, contadores (página, hoy, total) y desglose por dominio.
- **Dos capas**: lista local de dominios + prevención de rastreo estricta de WebView2. La segunda se puede bajar a equilibrada sin tocar la primera.
- Cabeceras `DNT: 1` y `Sec-GPC: 1` en todas las peticiones web.

### Qué dejamos fuera (por ahora)

- Tokens/crypto, Brave Rewards, VPN de pago, búsqueda propia y funciones de IA.
- Aleatorización avanzada de huella digital (canvas, audio, fuentes…). Es un frente enorme y con riesgo alto de romper sitios; queda en la hoja de ruta.
- Listas EasyList/EasyPrivacy completas con sintaxis ABP. Vela usa una lista de hosts (StevenBlack) que es robusta y muy rápida de consultar; ampliarla con reglas cosméticas y de red más finas es trabajo futuro.

---

## Vivaldi

### Qué hace bien

- **Quick Commands**: un buscador universal que ejecuta comandos, encuentra pestañas, historial, favoritos y búsquedas web. Es probablemente la función más útil de Vivaldi.
- **Gestión de pestañas muy rica**: apilado en dos niveles, hibernación, mosaico (*tiling*), sesiones guardadas, workspaces.
- **Personalización extrema**: barras editables, temas, auto-ocultar interfaz, gestos de ratón, atajos reasignables.
- **Panel lateral** para notas, correo, calendario, feeds y web panels.
- **Modo lectura** y vista de inicio tipo dashboard.
- **Comandos encadenados**: secuencias de acciones disparadas por un atajo.

### Qué tomamos para Vela

- **Paleta de comandos (`Ctrl+K`)** como ciudadano de primera: acciones, pestañas, favoritos, historial y sitios frecuentes en un solo lugar, con búsqueda difusa y navegación por teclado.
- **Atajos para todo** y una tabla de atajos consultable desde el propio navegador.
- **Personalización en vivo**: tema claro/oscuro/sistema, 5 acentos, interruptores de privacidad y sesión que se aplican al instante.
- **Sesiones**: Vela guarda y restaura las pestañas abiertas (versión sencilla de las sesiones de Vivaldi).
- **Modo lectura** integrado.

### Qué dejamos fuera (por ahora)

- Mail, calendario, feeds, notas y dashboard: Vela quiere ser un navegador, no una suite. Cada función extra compite por atención y por mantenimiento.
- Apilado de pestañas, mosaico y workspaces: están en la hoja de ruta, pero no en la primera versión.
- Auto-ocultar la interfaz y gestos de ratón: interesantes, pero añaden complejidad de layout (el chrome de Vela es un WebView separado del contenido).

---

## Firefox

### Qué hace bien

- **Protección contra rastreadores por defecto** y *Total Cookie Protection*: las cookies quedan aisladas por sitio.
- **Pestañas verticales y grupos de pestañas** para organizar proyectos.
- **Modo lectura** muy pulido y *Reader View* con tipografía y temas.
- **Elección de herramientas**: el usuario decide qué servicios usa; nada de IA impuesta.
- **Mensaje claro**: «la mayoría de navegadores se construyeron para capturar tu atención y monetizar tus datos; Firefox para darte control».

### Qué tomamos para Vela

- **Privacidad por defecto** sin modo privado obligatorio ni configuración previa.
- **Modo lectura** con extracción del artículo, tipografía serif cómoda, ancho de lectura limitado y control de tamaño.
- **Mensaje y filosofía**: el navegador debe reducir el ruido, no competir por la atención.
- **Búsqueda en página** con contador y navegación clara.

### Qué dejamos fuera (por ahora)

- Pestañas verticales y grupos: roadmap.
- Contenedores de identidad y sincronización con cuenta Mozilla.
- Motor Gecko: Vela usa WebView2 para no reescribir un motor web.

---

## Min

### Qué hace bien

- **Enfoque radical**: las pestañas ocupan poco, las páginas que no miras se atenúan y el *Focus Mode* oculta las demás pestañas.
- **Búsqueda de texto completo en el historial**, en local, sin servidores.
- **Tasks**: agrupación de pestañas por tareas que se colapsan solas.
- **Adblock y anti-tracking incluidos** por defecto.
- **Etiquetas y sugerencias** a partir de tus marcadores.
- Es software libre y muy ligero.

### Qué tomamos para Vela

- **Nueva pestaña enfocada**: un buscador central, accesos discretos y nada de noticias ni widgets que griten.
- **Buscador que aprende de tu historial local** para sugerir sitios frecuentes, pestañas abiertas y favoritos.
- **Adblock integrado** sin extensiones.
- **Calma visual**: pocos elementos, jerarquía clara, tipografía editorial.

### Qué dejamos fuera (por ahora)

- Búsqueda de texto completo en el historial (requiere indexación local; roadmap).
- Tasks y etiquetas automáticas.
- Modo enfoque que oculta pestañas inactivas.

---

## Arc y su sucesor Dia

### Contexto

Arc dejó de estar disponible el **22 de diciembre de 2026**. Su equipo continúa con **Dia**, que hereda Spaces (ahora Profiles), carpetas/grupos de pestañas, pestañas ancladas, barra lateral, *Air Traffic Control* (reglas de enrutamiento de enlaces) y *Peek* (previsualizar un enlace sin dejar la página).

### Qué hace bien

- **La barra lateral y los comandos como centro**: la barra de direcciones deja de ser solo un campo de texto y se convierte en un lugar para hacer cosas.
- **Espacios/perfiles con color** para separar contextos (trabajo, personal).
- **Pestañas ancladas y favoritos** con nombres personalizados.
- **Peek** para mirar un enlace sin perder el sitio.
- **Estética muy cuidada** y animaciones con intención.

### Qué tomamos para Vela

- **Omnibox tipo spotlight**: al enfocar la barra de direcciones, la página se aparta y aparece un panel limpio con sugerencias locales. Es el mismo gesto mental que el command bar de Arc, adaptado a una ventana con chrome propio.
- **La paleta de comandos como interfaz principal**, no como función escondida.
- **Cuidado por la tipografía y el detalle** (serif editorial para títulos, mono para atajos, acentos cálidos).
- **Pestañas que se pueden recuperar** y sesión persistente.

### Qué dejamos fuera (por ahora)

- Perfiles/espacios obligatorios y reglas de enrutamiento automáticas.
- Barra lateral vertical y Peek: roadmap.
- Integración profunda con IA: Vela no impone asistente; si algún día lo hay, será opcional y local-first.

---

## Orion (Kagi)

### Qué hace bien

- **Cero telemetría** como promesa central del producto.
- **Adblock y anti-tracking integrados**.
- **Personalización profunda** más allá de temas.
- **Extensiones curadas** de Safari, Chrome y Firefox.
- **Filosofía de pago por el usuario** (Orion Plus), sin anuncios ni acuerdos con terceros.

### Qué tomamos para Vela

- La idea de que **la privacidad sea una propiedad del producto**, no un modo que se activa.
- **Cero telemetría** y ausencia total de servidores propios.
- **Personalización real** sin caos visual.

### Qué dejamos fuera (por ahora)

- Extensiones (WebView2 no ofrece una tienda de extensiones de navegador para apps de terceros).
- Servicios de pago integrados (búsqueda, traducción).

---

## Lo que Vela decidió no ser

- **No es una suite**: nada de correo, calendario, noticias, cripto, wallets o tienda.
- **No es un navegador con IA de fábrica**: sin resúmenes no solicitados ni barras laterales de chatbots.
- **No es una plataforma de cuentas**: sin login, sin sync, sin perfil en la nube.
- **No es un motor web**: usa WebView2 y lo dice abiertamente.
- **No es una copia**: las ideas se adaptaron a una arquitectura distinta (Rust + chrome WebView + un WebView por pestaña) y a una filosofía propia: *luz, no ruido*.

---

## Matriz de decisiones

| Dimensión | Brave | Vivaldi | Firefox | Min | Arc / Dia | Orion | **Vela** |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Bloqueo por defecto | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ lista local + WebView2 |
| Lista local sin descargas | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |
| Contador en barra | ✅ | ✅ | ✅ | ⚠️ | ⚠️ | ⚠️ | ✅ |
| Escudo por sitio | ✅ | ✅ | ✅ | ⚠️ | ⚠️ | ⚠️ | ✅ |
| Paleta de comandos | ❌ | ✅ | ⚠️ | ⚠️ | ✅ | ⚠️ | ✅ |
| Modo lectura | ❌ | ✅ | ✅ | ⚠️ | ✅ | ✅ | ✅ |
| Pestañas verticales / grupos | ❌ | ✅ | ✅ | ⚠️ | ✅ | ⚠️ | 🔜 |
| Búsqueda en página con contador | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Ventana privada aislada | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Cero telemetría propia | ⚠️ | ⚠️ | ⚠️ | ✅ | ⚠️ | ✅ | ✅ |
| Sin cuentas ni nube | ❌ | ❌ | ❌ | ✅ | ❌ | ⚠️ | ✅ |
| Extensiones | ✅ | ✅ | ✅ | ⚠️ | ✅ | ✅ | ❌ |
| Motor propio | ❌ | ❌ | ✅ | ❌ | ❌ | ⚠️ | ❌ |
| Shell nativo en Rust | ⚠️ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |

Leyenda: ✅ sí · ⚠️ parcial o depende de configuración/extensión · ❌ no · 🔜 en hoja de ruta.

---

## Principios que salieron de esta investigación

1. **La privacidad se demuestra con el comportamiento por defecto**, no con una página de ajustes interminable.
2. **El usuario debe ver el valor**: un contador discreto en la barra vale más que un informe escondido.
3. **La mejor función es la que ahorra pasos**: `Ctrl+K`, `Ctrl+L`, `!bangs`, clic central, `Ctrl+Shift+T`.
4. **La calma es una característica**: nueva pestaña sin noticias, sin widgets, sin anuncios, sin badges rojos.
5. **La personalización debe ser inmediata y reversible**: tema y acento en vivo, sin reiniciar.
6. **Menos superficie, menos riesgo**: si una función no aporta al núcleo, no entra. Cada permiso y cada petición de red se cuestionan.
7. **Todo lo que se pueda hacer en local, se hace en local**: lista, fuentes, iconos, historial, búsqueda, estadísticas.
