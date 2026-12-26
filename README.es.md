<p align="center">
  <a href="README.md">English</a> |
  <b>Español</b>
</p>

<img alt="Talis: programas de escritorio pequeños y rápidos escritos en Rust, con un mismo aspecto sereno en todos" src="docs/banner.svg" width="100%">

<p align="center">
  <b>Programas de escritorio pequeños y rápidos escritos en Rust,<br>con un mismo aspecto sereno en todos.</b><br>
  Sin cuentas, sin anuncios y sin enviar nada a ningún lado. Licencia MIT, cada línea se puede leer.
</p>

<p align="center">
  <img alt="Windows 10 en adelante" src="https://img.shields.io/badge/Windows-10_en_adelante-3d3d44?labelColor=232326">
  <a href="#linux"><img alt="Linux, KDE Plasma" src="https://img.shields.io/badge/Linux-KDE_Plasma-3d3d44?labelColor=232326"></a>
  <img alt="Hecho en Rust" src="https://img.shields.io/badge/Rust-GPUI-3d3d44?labelColor=232326">
  <a href="LICENSE"><img alt="Licencia MIT" src="https://img.shields.io/badge/licencia-MIT-3d3d44?labelColor=232326"></a>
</p>

<p align="center">
  <a href="https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis.exe"><img alt="Descargar Talis, el centro portátil" src="https://img.shields.io/badge/Descargar_Talis-0A64C8?style=for-the-badge&logo=windows11&logoColor=white"></a>
</p>

<p align="center">
  <a href="#programas">Programas</a> |
  <a href="#instalar">Instalar</a> |
  <a href="#linux">Linux</a> |
  <a href="#compilar-y-contribuir">Compilar</a> |
  <a href="CONTRIBUTING.md">Contribuir</a>
</p>

## Programas

| Programa | Qué es | Windows | Linux | Descargar |
|---|---|:-:|:-:|:-:|
| **[Talis Files](apps/files/README.md)** | Un explorador de archivos que reemplaza al de Windows, con pestañas, vistas previas, búsqueda instantánea y un lanzador. | Sí | Sí | **[Windows](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-Setup.exe)**<br>**[Linux](#descargas-portables-y-para-linux)** |
| **[Talis Replay](apps/replay/README.md)** | Guarda lo que acaba de pasar en la pantalla, con la PC, Discord y el micrófono en [pistas separadas](#talis-replay-arreglá-el-sonido-después-del-clip). | Sí | Sí | **[Windows](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-Setup.exe)**<br>**[Linux](#descargas-portables-y-para-linux)** |
| **[Talis Notes](apps/notes/README.md)** | Notas en markdown o texto plano, como archivos comunes, con enlaces entre ellas. | Sí | Sí | **[Windows](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-Setup.exe)**<br>**[Linux](#descargas-portables-y-para-linux)** |
| **[Talis Shot](apps/shot/README.md)** | Capturas sobre las que se puede dibujar: flechas, cajas, círculos numerados, texto, pixelar y desenfocar. | Sí | Sí | **[Windows](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-Setup.exe)**<br>**[Linux](#descargas-portables-y-para-linux)** |

Windows 10 en adelante (Replay necesita la versión 2004 y una placa de video que codifique H.264). Linux se prueba en
KDE Plasma con Wayland: [qué funciona ahí](#linux). Cada nombre abre el README del programa, en inglés.

**¿Querés varios?** [Talis](apps/hub/README.md) es un programa portátil que los instala y actualiza a todos.

<table>
  <tr>
    <td width="33%" valign="top">
      <b>Sereno y coherente</b><br>
      Un mismo aspecto en toda la suite: los mismos colores, tipografía y movimiento, con un tema oscuro que puede ser negro del todo.
    </td>
    <td width="33%" valign="top">
      <b>Tuyo para cambiar</b><br>
      Menús, barra, disposición, atajos y colores son ajustes, y lo que los ajustes no alcanzan está en archivos de texto.
    </td>
    <td width="33%" valign="top">
      <b>Honesto con la confianza</b><br>
      Releases firmadas, actualizaciones que vuelven atrás si fallan y un reporte de problemas que te muestra todo antes de enviarlo.
    </td>
  </tr>
</table>

## Talis Files

<img alt="Talis Files con su tema oscuro, mostrando una carpeta en la lista con detalles" src="docs/files-list.png" width="100%">

<sub>Talis Files con su tema oscuro por defecto (en Configuración, Apariencia, se elige uno más claro o más negro).</sub>

<p align="center"><img alt="Talis Launcher buscando fi: Firefox y otros programas instalados" src="docs/launcher.png" width="520"></p>

<sub>Talis Launcher (`Win+Alt+Space`): programas, archivos y ajustes de Windows desde una sola caja.</sub>

<div align="center">

<table>
  <tr>
    <td align="center" valign="top" width="25%"><h3>9×</h3>más rápido en abrir una carpeta, en segundo plano<br><sub>31 ms, el Explorador: 279 ms (2,2× desde cero: 125 ms)</sub></td>
    <td align="center" valign="top" width="25%"><h3>7×</h3>más rápido en mostrar la carpeta, listo para usar<br><sub>72 ms en segundo plano, el Explorador: 526 ms (2,6× desde cero: 199 ms)</sub></td>
    <td align="center" valign="top" width="25%"><h3>8,2×</h3>más rápido copiando 10.000 archivos pequeños<br><sub>1,9 s, el motor del Explorador: 15,5 s</sub></td>
    <td align="center" valign="top" width="25%"><h3>5 a 45 ms</h3>para buscar entre 1,3 millones de nombres<br><sub>el índice carga en 57 ms</sub></td>
  </tr>
</table>

</div>

<img alt="Copiar 10.000 archivos pequeños de C: a D:, en segundos: robocopy con 16 hilos 1,89, Talis Files 1,89, Copy-Item 4,35, robocopy 4,86, el motor del Explorador de Windows 15,46" src="docs/copy.svg" width="100%">

<details>
<summary><b>Todas las mediciones y cómo se tomaron</b></summary>

Windows 10 con un Ryzen 5 5600G, una prueba a la vez y sin nada más trabajando. Memoria en uso: 57 a 65 MB, y unos
42 MB mientras espera en segundo plano.

| Tiempo hasta que la ventana de una carpeta es visible (mediana de 10) | Talis Files |
|---|--:|
| Desde cero (un proceso nuevo cada vez) | 125 ms (2,2× más rápido que el Explorador) |
| En segundo plano (opcional) | **31 ms** (9× más rápido que el Explorador) |
| Explorador de Windows, siempre en marcha | 279 ms |

| Tiempo hasta que la lista deja de cambiar, «listo para usar» (mediana de 8) | Talis Files |
|---|--:|
| Desde cero | 199 ms (2,6× más rápido que el Explorador) |
| En segundo plano (opcional) | **72 ms** (7× más rápido que el Explorador) |
| Explorador de Windows, siempre en marcha | 526 ms |


| Copiar de C: a D: (un SSD NVMe) | Talis Files | Motor del Explorador | robocopy | robocopy, 16 hilos | PowerShell Copy-Item |
|---|--:|--:|--:|--:|--:|
| 10.000 archivos pequeños (40 MB) | **1,89 s** | 15,46 s (8,2×) | 4,86 s (2,6×) | 1,89 s | 4,35 s (2,3×) |
| 100 archivos de 20 MB (2 GB) | **3,74 s** | 4,07 s (1,1×) | 3,81 s | 3,65 s | 3,83 s |
| Un archivo de 2 GB | **0,86 s** | 0,98 s (1,1×) | 1,02 s | 0,99 s | 0,87 s |

Mediana de tres corridas, con los archivos ya en la caché de Windows. El número entre paréntesis es cuántas veces más
lenta fue esa herramienta que Talis Files. «Motor del Explorador» es el que usa el Explorador para copiar, manejado
con el objeto de shell de Windows y no con la ventana. Las dos tablas son de la versión actual y se tomaron igual para los tres: desde el momento de lanzar, hasta que la
ventana existe (primera tabla) y hasta que lo que muestra deja de cambiar (segunda tabla, capturando la ventana una y
otra vez, con una resolución de unos 25 ms).

Una lectura honesta: con archivos grandes todas las herramientas dependen del disco y empatan. Con muchos archivos
pequeños Talis Files copia varios a la vez y iguala a robocopy con 16 hilos. Antes de agregarlo (copiaba un archivo
por vez) la misma prueba tardaba 3,98 s, el doble. La velocidad de un archivo grande, o de pocos, es la del disco y
ningún programa la mejora.

</details>

## Talis Replay: arreglá el sonido después del clip

Una jugada buenísima con alguien hablando encima, o tu micrófono captando lo que no debía: con el sonido mezclado en
una sola pista, el clip se pierde. Replay guarda **el sonido de la PC, Discord y tu micrófono en pistas separadas**,
así que decidís qué se escucha **después** de guardar.

1. Apretá **Ctrl+Alt+S** para quedarte con los últimos segundos.
2. En el clip, abrí **⋯ → Editar** y ajustá el volumen de cada sonido o apagá lo que no quieras: sonido de la PC, Discord, micrófono. Escuchás cómo
   queda mientras tanto, y ahí mismo podés recortar el clip.
3. **Guardar copia.** El original queda como estaba, y la imagen se copia tal cual, sin perder calidad.

El clip se reproduce en cualquier lado con todo mezclado, y un editor de video además encuentra cada pista por
separado. Las pistas separadas vienen activadas; Discord tiene la suya cuando está abierto mientras grabás.

<p align="center"><img alt="La biblioteca de Talis Replay: seis clips con su duración y tamaño" src="apps/replay/docs/library.png" width="600"></p>

También graba a pedido con pausa, comprime un clip para que entre en Discord y graba cualquiera de tus monitores. Más en [su README](apps/replay/README.md).

<div align="center">

<table>
  <tr>
    <td align="center" valign="top" width="33%"><h3>0,3%</h3>del procesador mientras graba<br><sub>una pantalla 1080p a 60 cuadros por segundo</sub></td>
    <td align="center" valign="top" width="33%"><h3>120 MB</h3>de memoria<br><sub>con los últimos 30 segundos listos para guardar</sub></td>
    <td align="center" valign="top" width="33%"><h3>3</h3>sonidos por separado<br><sub>PC, Discord y micrófono</sub></td>
  </tr>
</table>

<sub>Medido en Linux, con un Ryzen 5 5600G y una Radeon RX 7600; codificar lo hace la placa de video.</sub>

</div>

## Talis Notes: notas que siguen siendo tuyas

Notas en markdown o texto plano, guardadas como archivos comunes en tus documentos: sin base de datos ni formato propio.
Búsqueda, `#etiquetas`, la nota de hoy, enlaces entre notas y un grafo de ellas. Más en
[su README](apps/notes/README.md).

<p align="center"><img alt="La primera pantalla de Talis Notes: búsqueda, etiquetas y las notas recientes" src="apps/notes/docs/home.png" width="600"></p>

<div align="center">

<table>
  <tr>
    <td align="center" valign="top" width="50%"><h3>119 ms</h3>en abrir su ventana<br><sub>desde que se lanza</sub></td>
    <td align="center" valign="top" width="50%"><h3>56 MB</h3>de memoria<br><sub>con su primera pantalla abierta</sub></td>
  </tr>
</table>

<sub>Medido en Linux, con un Ryzen 5 5600G.</sub>

</div>

## Talis Shot: dibujá sobre tus capturas

Apretá **Impr Pant**, elegí el área, marcala y pegala donde quieras, sin abrir ninguna ventana. Flechas, cajas, elipses,
círculos numerados, texto, resaltador, y pixelar o desenfocar lo que no debe verse. Más en
[su README](apps/shot/README.md).

<p align="center"><img alt="Un área seleccionada con un WOW escrito a mano, resaltador, una curva, una flecha, una caja, números, una clave pixelada y la barra" src="apps/shot/docs/capture.png" width="720"></p>

<div align="center">

<table>
  <tr>
    <td align="center" valign="top" width="50%"><h3>66 MB</h3>de memoria mientras seleccionás<br><sub>en una pantalla de 1280×800</sub></td>
    <td align="center" valign="top" width="50%"><h3>0</h3>procesos entre capturas<br><sub>la tecla lo abre y termina con la captura</sub></td>
  </tr>
</table>

<sub>Medido en Linux, con un Ryzen 5 5600G. En Windows queda junto al reloj.</sub>

</div>

## Instalar

1. **Descargá** el programa que quieras de la [tabla](#programas): en Windows es el instalador de su versión más nueva, y en Linux elegí el
   archivo para tu sistema [más abajo](#descargas-portables-y-para-linux).
2. Ejecutalo, elegí tus opciones y pulsá **Instalar**. Cada opción se puede cambiar después desde dentro del programa
   (sus Ajustes, o el menú de su ícono). Una de ellas es **Ícono en la bandeja**, apagada salvo que la elijas.

Los instaladores todavía no tienen certificado de firma de código, así que Windows o tu antivirus pueden avisarte la
primera vez: **Más información → Ejecutar de todas formas**. Cada release enlaza su análisis de VirusTotal. Los
programas se actualizan solos y se desinstalan desde *Aplicaciones instaladas*. Las versiones anteriores están en
[Releases](https://github.com/juanigarciadev/talis/releases).

> [!IMPORTANT]
> **Descargá Talis solo desde las [Releases](https://github.com/juanigarciadev/talis/releases) de este repositorio.**
> Un instalador ofrecido en otro lado no es de este proyecto. Cada archivo de una release está firmado, y los
> programas solo instalan una actualización cuya firma sea válida.

### Descargas portables y para Linux

Los mismos programas sin instalador: el `.zip` de Windows corre desde cualquier carpeta y no toca nada más. En Linux, el
programa solo se instala para tu usuario con `./TalisFiles-linux-x86_64 --setup` (sin permisos de administrador) y es de
donde se actualizan; el `.tar.gz` es lo mismo con su ícono y su entrada de menú; el `.deb` y el `.rpm` son paquetes del sistema (Debian y Ubuntu, Fedora) y el AppImage
corre en cualquier distribución. Todos los archivos están firmados, igual que los instaladores.

| Programa | Windows (portable) | Linux (programa solo) | Linux (portable) | Debian y Ubuntu | Fedora | Cualquier distribución |
|---|---|---|---|---|---|---|
| **Talis Files** | [.zip](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-0.4.2-windows-portable.zip) | [TalisFiles-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-0.4.2-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/talis-files_0.4.2_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/talis-files-0.4.2-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-0.4.2-x86_64.AppImage) |
| **Talis Replay** | [.zip](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-0.2.0-windows-portable.zip) | [TalisReplay-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-0.2.0-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/talis-replay_0.2.0_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/talis-replay-0.2.0-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-0.2.0-x86_64.AppImage) |
| **Talis Notes** | [.zip](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-0.1.2-windows-portable.zip) | [TalisNotes-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-0.1.2-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/talis-notes_0.1.2_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/talis-notes-0.1.2-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-0.1.2-x86_64.AppImage) |
| **Talis Shot** | [.zip](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-0.2.2-windows-portable.zip) | [TalisShot-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-0.2.2-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/talis-shot_0.2.2_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/talis-shot-0.2.2-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-0.2.2-x86_64.AppImage) |
| **Talis** | [.zip](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis-0.3.1-windows-portable.zip) | [Talis-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis-0.3.1-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/talis_0.3.1_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/talis-0.3.1-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis-0.3.1-x86_64.AppImage) |

### Verificar tu instalador

<details>
<summary><b>Cómo comprobar que un archivo es el publicado acá</b></summary>

Para comprobar que un instalador es el publicado acá, ejecutá en PowerShell:

```powershell
Get-FileHash .\TalisFiles-Setup.exe
```

El `Hash` que muestra debe ser igual al `sha256` que aparece junto a ese archivo en su
[release](https://github.com/juanigarciadev/talis/releases). Si difiere, no lo ejecutes.

Cada release trae además una firma `.minisig` junto al instalador, hecha con una clave que solo tiene quien
mantiene el proyecto (la mitad pública está en [`shared/src/update.rs`](shared/src/update.rs)). Los programas la
comprueban antes de instalar una actualización. Para comprobarla a mano, con [minisign](https://jedisct1.github.io/minisign/):

```powershell
minisign -Vm .\TalisFiles-Setup.exe -P RWRNVVm7bs+edPvyS0nENPz8ELTvNERWS7312Wh2HD04uNSdKbih90o3
```

Cómo informar de un problema y qué cambian los programas en tu sistema está en la [política de seguridad](SECURITY.md).

</details>

## Linux

Todos los programas funcionan en Linux, probados en **KDE Plasma con Wayland**, y la idea es que tengan las mismas
funciones que en Windows, adaptadas a cada sistema. Cada release trae sus
[descargas portables y para Linux](#descargas-portables-y-para-linux). Files, Shot, Notes y Replay se instalan para tu usuario con `--setup` (`talis-files --setup`).

- **Files:** el lanzador con la tecla Super, el ícono junto al reloj, ubicaciones de red (carpetas compartidas, SFTP y
  WebDAV a través de KDE) y vista previa de video y sonido (necesita `ffmpeg`).
- **Shot:** las mismas marcas que en Windows, con Impr Pant tomada del programa que la tenga y devuelta al apagar la
  opción. La selección puede abarcar varios monitores.
- **Replay:** la grabadora, sus atajos globales, la biblioteca y el editor, con la PC, Discord y el micrófono por
  separado. Necesita una placa de video que codifique H.264 o AV1 por VA-API.
- Lo que falta, sobre todo **los atajos globales y el lanzador en escritorios que no sean Plasma**, está en el README de
  [Talis Shot](apps/shot/README.md#linux) y en el de [Talis Files](apps/files/README.md#linux), en inglés.

## Hoja de ruta

Ideas para más adelante, sin orden. Lo de cada programa está en su propio README, y la lista completa del proyecto
(Linux y macOS, entre otras) en el [README en inglés](README.md#roadmap).

## Compilar y contribuir

Las instrucciones para compilar están en el [README en inglés](README.md#building-from-source), y cómo colaborar
en [CONTRIBUTING.md](CONTRIBUTING.md). Cada programa debe tener las mismas funciones en Windows y en Linux: un aporte
para uno solo es bienvenido, pero tiene que indicarlo. El aspecto (colores, tipografía, tamaños, movimiento) se describe en [DESIGN.md](DESIGN.md).

## El nombre

Me gustan mucho las estrellas. La primera vez que leí «Tauri», buscando proyectos hechos en Rust, di por hecho que
venía de *Alpha Centauri*, y me encantó la idea: elegir una estrella y quedarse con un pedazo de su nombre. No tengo
idea de si Tauri sabe que se llama así por una estrella. Me gustó demasiado como para comprobarlo.

Así que esta suite es **Talis**, de **Talitha**, una estrella de la Osa Mayor. Su nombre viene del árabe «la tercera».

## Licencia

[MIT](LICENSE).
