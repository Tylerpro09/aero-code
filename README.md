# Aero · Windows x64

Navegador experimental con interfaz nativa Win32 en Rust, motor Microsoft WebView2 y actualizador en C#. La nueva pestaña y las páginas internas usan HTML integrado en WebView2 sin descargar recursos externos.

> Microsoft retiró la detección de Aero.exe 0.2.0 tras revisar esa muestra. La firma Authenticode mediante SignPath sigue pendiente.

## Desarrollo

Usa Windows x64, PowerShell 7, Rust MSVC, Windows SDK, Visual Studio Build Tools con C++, .NET Framework 4.8 y WebView2. Desde la raíz, para compilar el componente del actualizador y correr las pruebas unitarias sin publicar:

```powershell
./Update/Compile.ps1
cargo test --release --locked
```

Las fuentes incluyen cambios posteriores a la publicación de 0.2.0 para exigir Authenticode en futuras distribuciones. Consulta [firma](FIRMA.md), [arquitectura](Arquitectura.md) y [mediciones](Rendimiento.md). Las actualizaciones se distribuyen por separado en [Aero-Updates](https://github.com/Tylerpro09/Aero-Updates).

Licencia [MIT](LICENSE) para el código propio. WebView2 y las dependencias externas conservan sus respectivas licencias.

## Uso
Ctrl+L enfoca la dirección. Ctrl+T abre una pestaña, Ctrl+W la cierra, Ctrl+Tab cambia de pestaña y la flecha superior muestra la lista. Ctrl+D alterna favoritos. Ctrl+H abre historial. Ctrl+J abre descargas. Ctrl+Shift+N abre una ventana privada con WebView2 InPrivate sin guardar historial ni sesión de Aero. Las descargas permanecen. F11 alterna pantalla completa. Shift+Esc o aero://performance abre las estadísticas de memoria. Menú de tres puntos para buscador, tema, impresión, zoom, herramientas y modos de ahorro.
La hibernación manual conserva solo la URL. Las pestañas de la sesión anterior se cargan al seleccionarlas salvo la primera. Evita abrir dos ventanas normales simultáneas porque podrían sobrescribir la sesión. El historial y los favoritos locales son JSON sin cifrar. El candado indica el esquema HTTPS. No certifica que el sitio sea confiable.
## Alcance
Versión experimental. Pendientes extensiones y permisos avanzados, bloqueo de anuncios y rastreadores, gestión de contraseñas propia, perfiles múltiples, grupos, arrastre, pestañas fijadas, carpetas e importación de favoritos, traducción, captura de páginas, adaptación por GPU y CPU. Los diálogos de descarga y las funciones de compatibilidad web dependen de WebView2. No se verificaron todos los atajos ni el aislamiento privado de extremo a extremo.

## Actualizaciones
Usa el menú Buscar actualizaciones. En ventanas normales Aero comprueba el canal estable al abrir y vuelve a intentarlo cada hora si han pasado seis horas desde la última consulta correcta. Tras la descarga cierra todas las ventanas y deja terminar la instalación antes de abrir de nuevo. Se requiere escritura en la carpeta del programa. Usa el instalador o extrae el ZIP completo. No se actualizan copias 0.1 sin instalar una vez 0.2.0.
Consulta Update/Publicacion.md para publicar. El proyecto no contiene claves privadas.


## Code signing policy

Propuesta pendiente de aprobación. [Tylerpro09](https://github.com/Tylerpro09) mantiene el código, revisa contribuciones y aprueba solicitudes de firma. Consulta [el proceso](FIRMA.md) y [la política de privacidad](https://tylerpro09.github.io/aero-web/privacy/). El proyecto no dispone todavía de un certificado de SignPath Foundation.


## Páginas internas

Escribe aero://newtab, aero://settings, aero://history, aero://downloads, aero://bookmarks, aero://extensions, aero://performance, aero://passwords, aero://privacy, aero://flags, aero://version, aero://about, aero://tabs o aero://telemetry en la barra. El registro de descargas dura una sesión. La opción de contraseñas controla el guardado en WebView2 sin leer credenciales. No se ofrece instalación de extensiones. Las páginas web externas se abren en una vista sin el canal de comandos de las páginas internas.
