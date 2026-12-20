# Rendimiento y comprobaciones · Aero 0.1
Windows x64 local. Una muestra por escenario, en compilaciones de desarrollo optimizadas sucesivas. No son promedios. Modo --test, sin cuentas. Se suma la memoria residente de todos los procesos descendientes y del proceso raíz. Puede duplicar páginas compartidas. No representa memoria privada ni VRAM.

|Escenario|Procesos leídos|MiB residentes sumados|
|---|---:|---:|
|Inicio nativo vacío tras unos 8 s|1/1|10|
|example.com|7/7|332|
|13 sitios a la vez antes de suspensión|54/54|4575|

La ventana vacía se creó en 5,28 ms desde el inicio de main. Esto excluye el arranque del proceso y no mide tiempo hasta interacción. La página inicial no crea WebView2. Las páginas reales sí tienen un costo considerable. No se ha demostrado ventaja frente a otros navegadores.
Se obtuvieron títulos en Google, GitHub, YouTube, Gmail (redirección a Google Workspace), Facebook, Instagram, TikTok, Discord, WhatsApp Web, ChatGPT, Maps, Twitch y Netflix. No prueba autenticación, interacción, llamadas, video ni DRM.
Se inspeccionó la capa GDI de inicio renderizada fuera de pantalla en 1024×600, 1366×768, 1920×1080, 2560×1440 y 3840×2160. La ventana real quedó limitada a 1370×749 de cliente en los tres tamaños mayores. Faltan pantallas físicas de alta resolución, DPI múltiples y pruebas de frecuencia.
Tres pruebas unitarias de direcciones, búsquedas y filtrado de esquemas. No se instaló en el equipo. Pendientes comparación controlada con Chrome, Edge, Firefox y Brave, series de 5 a 100 pestañas, mediciones de CPU, GPU, VRAM, red, reposo de 30 minutos, video HD y 4K, estabilidad y hardware de 2 y 4 GB.
