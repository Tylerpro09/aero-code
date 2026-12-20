# Firma de Windows

La revisión de Microsoft de Aero.exe 0.2.0 concluyó sin detección de malware. Ese dictamen se limita a la muestra enviada. No implica que SignPath haya aprobado el proyecto.

## SignPath Foundation

El flujo Aero Windows solo se inicia manualmente desde main. Con la opción sign desactivada, compila y prueba sin solicitar firma ni conservar binarios. Requiere un ejecutor Windows de GitHub disponible. No modifica Releases ni el manifiesto.

Tras obtener aprobación de la Fundación, vincula solo este repositorio al conector de SignPath. Configura SIGNPATH_API_TOKEN como secreto de Actions con permiso de solicitante y SIGNPATH_ORGANIZATION_ID, SIGNPATH_PROJECT_SLUG y SIGNPATH_POLICY_SLUG como variables. Configura los artefactos programs (Aero.exe y AeroUpdater.exe) e installer (Setup.exe). Restringe origen, rama, metadatos de producto Aero y versión, y exige aprobación humana para cada solicitud. Actualiza Cargo.toml, recursos de Windows, atributos del actualizador y setup.iss juntos al cambiar la versión.

Con sign activada, revisa el commit antes de aprobar cada etapa. Primero se firman las aplicaciones, después se crea el instalador y se solicita su firma. El flujo verifica Authenticode y el sello de tiempo. El paquete Aero-signed se conserva un día para revisión. La integración con el certificado real está pendiente de prueba.

La publicación sigue separada. No uses Build.ps1 para recompilar artefactos firmados por SignPath. El publicador local existente requiere un certificado local y aún no importa Aero-signed. La firma del manifiesto es independiente.
