# Firma de Windows
Este paquete es código fuente para futuras versiones revisadas. No incluye certificados ni claves. Antes de distribuir, resuelve la detección de Defender y revisa el código y sus dependencias. No firmes el binario señalado como sustituto de esa revisión.

El editor necesita un certificado de firma de código de confianza con clave privada accesible desde el almacén Personal del usuario actual y el SDK de Windows con SignTool. Configura AERO_CERT_THUMBPRINT con la huella del certificado (40 dígitos hexadecimales) y AERO_TIMESTAMP_URL con el servicio HTTPS RFC 3161 de su proveedor. No introduzcas claves privadas ni contraseñas en los scripts.

Build.ps1 firma primero el actualizador, después el navegador y finalmente el instalador con SHA-256 y sello de tiempo. El instalador y el ZIP reciben los ejecutables ya firmados. Publish-Update.ps1 comprueba el editor y las firmas de los ejecutables incluso al reanudar. La firma RSA del manifiesto sigue siendo independiente. El modo -Comprobar del lanzador verifica la clave del manifiesto y las pruebas de desarrollo, no emite una firma Authenticode.
