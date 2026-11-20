# Investigación: Oficina ejecutiva

## R1. CSS de la aplicación y tipografía local

- **Decisión:** definir los valores aprobados como propiedades compartidas de CSS; dejar la composición específica en las vistas. Empaquetar los recursos WOFF2 oficiales de IBM Plex Sans para pesos 400, 500 y 600 con licencia y procedencia, sin descargar recursos en tiempo de ejecución desde terceros. Verificar fuente efectiva, no solo el nombre declarado; comprobar cifras tabulares en el navegador sobre los datos existentes.
- **Razón:** `App.vue` ya contiene estilos globales y `LoginView.vue` usa estilos locales. No hace falta un sistema de temas. [IBM documenta fuentes web WOFF2 y su instalación manual](https://github.com/IBM/plex/tree/master/packages/plex-sans); la [fuente oficial está bajo OFL](https://github.com/IBM/plex).
- **Alternativas:** CDN, descartado por la dependencia de red y exposición a terceros; pila de fuentes del sistema, útil como respaldo pero insuficiente para SC-001; biblioteca de UI, innecesaria para el alcance.

Recursos incorporados: subconjunto Latin1 regular, medium y semibold del [paquete oficial IBM Plex Sans 1.1.0](https://www.npmjs.com/package/@ibm/plex-sans/v/1.1.0); archivo original de licencia OFL 1.1 incluido junto a las fuentes. El navegador no solicita archivos a un proveedor externo.

## R2. Estados accesibles y contraste por contexto

- **Decisión:** conservar controles HTML, etiquetas y las semánticas existentes que correspondan. Usar mensajes textuales junto a la tarea y regiones de anuncio para cambios relevantes, sin mover el foco al aviso. Comprobar teclado, foco visible, contraste efectivo y tamaño en el navegador, con una prueba de anuncios mediante lector de pantalla.
- **Razón:** el [estándar WCAG 2.2](https://www.w3.org/TR/WCAG22/) distingue contraste de texto, contraste no textual, teclado, foco y mensajes de estado. Los 44 × 44 px se aplican como requisito de la 004. Cálculo de pares a partir de los valores de la spec: blanco/cobalto 6,63:1; borde de entrada/blanco 3,47:1; borde/porcelana 3,24:1. El separador sobre blanco da 1,32:1: sirve como decoración, no como único límite de un control ni como señal necesaria de estado.
- **Alternativas:** solo color, omite señales exigidas; solo inspección automatizada del DOM, no acredita contraste efectivo, geometría ni anuncios audibles.

## R3. Preservar estados confirmados y permisos

- **Decisión:** reutilizar el cliente y las guardas. Tras crear una wiki, conservar su fila confirmada si falla el refresco; reintentar solo la lectura. Separar el estado vacío devuelto con éxito de un fallo al consultar destinos. Mostrar por separado el guardado confirmado de la configuración y el resultado de una prueba de identidad.
- **Razón:** `WikiAdminCreateView.vue` ya conserva una creación confirmada ante un refresco fallido; el escenario tiene cobertura en `wiki-admin-create.spec.ts`. En `AgentConnectionForm.vue`, un error limpia destinos y puede producir a la vez un aviso de catálogo vacío; el formulario también conserva guardas contra resultados obsoletos, que deben mantenerse. Los roles y permisos siguen siendo los existentes.
- **Alternativas:** un estado global de operaciones, descartado porque se perdería contexto de tarea; repetir el guardado al refrescar, descartado porque podría duplicar una mutación ya confirmada.

## R4. Evidencia sintética por nivel

- **Decisión:** Vitest con respuestas controladas para demoras, fallos, conteo de mutaciones y los cuatro resultados de conexión. Navegador y backend local con SQLite temporal para geometría, teclado, datos asignados y capturas. La persona revisora aporta evidencia independiente para SC-010.
- **Razón:** hay dobles de solicitudes en las pruebas 002/003. El [doble local optativo de la 003](../003-admin-agent-onboarding/quickstart.md#doble-local-optativo-para-el-panel) puede cubrir resultados en navegador si se necesita; tras una revocación el botón puede quedar deshabilitado y no emitir una prueba, por lo que el doble de Vitest debe cubrir explícitamente el resultado `not_testable` recibido. No se necesita contactar un SIPI real.
- **Alternativas:** solo capturas, insuficiente para guardas y permisos; solo jsdom, insuficiente para geometría y foco visual; nueva plataforma de pruebas de navegador, innecesaria para ejecutar la matriz documentada con las herramientas actuales.
