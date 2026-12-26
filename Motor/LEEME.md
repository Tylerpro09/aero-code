# Aero Motor 0.3.0 Dev para Windows x64
La rama mantiene el navegador anterior en la raíz para evitar afectar a Stable. Todo el código de la versión experimental se encuentra en Motor. La compilación Dev usa el motor Rust del proyecto, GDI, WinHTTP, OpenGL y un selector de perfiles .NET Framework. No carga Chromium, WebView2 ni Wry.

## Primer arranque
Extrae el paquete completo y abre Aero.exe. AeroMotor.exe es el proceso del navegador y por separado abre una vista temporal. El selector permite añadir, personalizar y abrir perfiles locales. El menú de puntos permite cambiar la foto y el color, elegir buscador y tema de lectura, mover un perfil al inicio, marcarlo predeterminado, crear un acceso directo, importar o exportar favoritos HTML, hacer una copia y moverlo a la papelera. Cierra ese perfil antes de respaldarlo o eliminarlo. La restauración de una copia crea otro perfil. Usa el mismo canal y cuenta de Windows. Los perfiles antiguos del navegador WebView2 no se importan automáticamente.

    Aero.exe --profile-picker
    Aero.exe --profile-directory="Default"
    Aero.exe --profile-directory="Profile 1"
    Aero.exe --guest
    Aero.exe --incognito
    Aero.exe --channel=Beta --profile-picker

Dev es el canal local predeterminado. Stable, Beta, Canary y Dev tienen carpetas distintas en %LOCALAPPDATA%\Aero\User Data. El parámetro de canal selecciona el almacenamiento y no descarga otra versión. Hay un bloqueo por perfil. Historial y favoritos se guardan con DPAPI de Windows. El índice Local State contiene los nombres, preferencias y avatares sin cifrar, con respaldo .bak. El aislamiento no protege frente a otro programa ejecutado bajo la misma cuenta de Windows. Invitado no carga el perfil y el modo incógnito hereda las preferencias sin guardar la actividad. Las cookies solo duran el proceso. Los archivos exportados como HTML son legibles.

## Navegación
- Ctrl+L para la dirección, Ctrl+T, Ctrl+Tab y Ctrl+W para pestañas. Hasta 24 por ventana. F5 recarga. Ctrl+D guarda la dirección, Ctrl+B abre favoritos y Ctrl+H muestra el historial. Las consultas se envían al buscador elegido.
- aero://profiles y aero://settings/profiles abren el selector. aero://settings/profile personaliza. aero://settings/importData permite cargar favoritos HTML. aero://settings/sync informa que el servicio está inactivo.
- En formularios GET sencillos pulsa el campo, escribe en la barra y pulsa Enter. Esc cancela. Solo un campo de texto o búsqueda del mismo origen. Sin POST ni acceso a credenciales.
- Las páginas locales de prueba admiten CSS de etiqueta, clase e ID, columnas uniformes de Flexbox y Grid, colores, fuentes y espaciado básicos. No se implementan todas las reglas de cascada y distribución.
- El intérprete limitado procesa variables, aritmética y asignación de texto por ID, también en botones con onclick. El lienzo acepta una secuencia limitada con getContext, clearColor, clear y scissor mediante OpenGL. No hay JavaScript general, DOM completo, WebGL completo, shaders, streaming, DRM ni compatibilidad funcional con YouTube o Discord.
- PNG, JPEG, GIF estático y WebP. Hasta 10 imágenes y 3 hojas externas del mismo origen. Documentos UTF-8 y recursos de hasta 4 MiB. El reproductor MCI usa archivos temporales y códecs de Windows. Pulsa Reproducir, F8 para pausa y Esc para cerrar. Probados WAV y AVI MJPEG. MP3 y MP4 dependen de los códecs instalados.
- Prototipo para pruebas con contenido de confianza. Sin aislamiento de seguridad por pestaña, inicio de sesión cloud ni sincronización de datos personales. No uses cuentas reales o datos sensibles.

## Desarrollo
Ejecuta Build-Dev.ps1 con Rust MSVC, Windows SDK y .NET Framework 4.8. Los binarios nuevos no heredan la firma de las copias distribuidas. El archivo perfiles.csv registra los resultados del selector firmado. El tiempo corresponde a refrescar el selector y private_bytes al total del proceso. No se alcanzó el objetivo de 15 MiB. La prueba usa perfiles temporales, restaura el índice tras corrupción, comprueba acceso exclusivo, archiva y restaura y prueba una copia cifrada.

Con Python y psutil, integration.py comprueba la ventana y los recursos locales. profiles_test.py comprueba aislamiento de cookies y archivos, invitados, incógnito, cambio de canal y recuperación tras terminar un proceso. smoke.py mide el primer dibujo. Para probar los códecs con cargo test player::playback asigna a AERO_TEST_CLIP la ruta de un WAV o AVI. La demo del ZIP requiere Python y los archivos silence.wav y test.avi incluidos. No usa el proyecto de telemetría.

Aero Sync está separado en Sync como diseño local sin despliegue ni claves. No se probaron reinicios de Windows, migraciones del navegador antiguo, accesos con cuentas externas ni sincronización real.
