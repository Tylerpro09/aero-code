# Aero Sync · diseño local
El motor actual no tiene un cliente cloud ni envía perfiles a Aero-Metrics. El SQL es un borrador para un proyecto Supabase independiente. No está aplicado ni validado en un servidor. El instalador no ejecuta SQL.

La identidad se deriva de la sesión de Supabase. Cada fila contiene un identificador de perfil, categoría, elemento y revisión. Para evitar pérdidas, las escrituras del futuro cliente deben filtrar por la revisión leída, solicitar la fila devuelta y resolver conflictos si no hubo cambios. Las bajas ordinarias mantienen un marcador. Para la eliminación total se requiere borrar las filas y los secretos del usuario. Una reconciliación periódica debe cubrir transacciones que confirmen fuera de orden.

Antes de desplegar faltan pruebas de aislamiento con dos usuarios, autorización de los proveedores, cifrado de extremo a extremo con recuperación de claves, cola local, reintentos, reconciliación y consentimiento por categoría. No reutilizar la clave DPAPI como clave entre dispositivos. Probar con datos sintéticos en un entorno de desarrollo.
