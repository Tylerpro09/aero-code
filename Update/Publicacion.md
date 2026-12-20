# Publicación de Aero
Fuentes en Tylerpro09/aero-code. Distribución en Tylerpro09/Aero-Updates.
## Preparación local
Windows x64, Windows PowerShell y PowerShell 7, GitHub CLI autenticado con escritura en el repositorio, Rust MSVC, herramientas C++ de Visual Studio, Windows SDK, WebView2, .NET Framework 4.8 e Inno Setup 6 con idioma español en PATH o instalado por usuario. Comprueba la sesión con gh auth status.
Solo el mantenedor puede publicar. La clave privada protegida debe estar configurada fuera del repositorio en el perfil de Windows.
## Lanzamiento
Confirma que Cargo.toml y Cargo.lock identifican la versión real, agrega las notas opcionales en Update/VERSION.md y ejecuta el siguiente comando con esa versión. Ejemplo de sintaxis para una versión futura, no publicada aquí.
    
    powershell -File .\Publish-Update.ps1 -Version 1.0.1

Solo se aceptan versiones estables X.Y.Z superiores. El script sincroniza Inno y el ensamblado del actualizador. Compila, prueba WebView2 con example.com, firma los archivos y comprueba el borrador. Descarga y verifica los cuatro binarios públicos antes de actualizar los manifiestos y el historial en un solo commit sin forzar main. Si se interrumpe después de crear el borrador conserva dist y usa -Resume con la misma versión. No reutilices una versión publicada para cambiar sus bytes. -PrepareOnly permite probar sin publicar. La caché de contenido raw puede tardar varios minutos en reflejar el commit.
## Publicación local con doble clic
Abre Publicar-Actualizacion.bat. Lee Cargo.toml y valida la clave. Si hace falta, inicia sesión en GitHub CLI como Tylerpro09. Para distribuir una versión superior escribe PUBLICAR. Puedes apagar el equipo al terminar.
Usa Publicar-Actualizacion.bat -Comprobar para probar la firma, compilar el actualizador y ejecutar las pruebas sin publicar. Requiere dependencias en caché. Para recuperar una publicación interrumpida con los archivos originales de dist usa Publicar-Actualizacion.bat -Reanudar.

## Verificación y alcance
El cliente usa TLS, ETag y RSA-3072 PKCS#1 v1.5 con SHA-256. El manifiesto se verifica antes de interpretar sus campos. La selección estable exige arquitectura x64 y Windows build 10240 o superior. Se valida la versión de Releases y se compara tamaño, hash y firma al descargar y antes de instalar. La versión portátil solo extrae los dos ejecutables. El instalador se invoca con parámetros silenciosos. Se comprueban los archivos instalados y una ventana nativa de prueba. La recuperación intenta reponer los dos ejecutables si falla el arranque, no revierte el registro de Inno. Las publicaciones futuras requieren Authenticode. AeroUpdate/status.log guarda el diagnóstico. El canal beta, dev y canary está reservado sin versiones. No existen versiones ficticias de estos canales.

