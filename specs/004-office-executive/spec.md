# Especificación de funcionalidad: SIPI-brain — Oficina ejecutiva

- **Rama de la funcionalidad**: `codex/004-office-executive`
- **Creada**: 2026-11-18
- **Estado**: Borrador
- **Entrada**: [Preespecificación de la dirección A](../pre-spec-office-executive.md).

**Objetivo**: que una persona identifique dónde está, qué acción puede tomar y si esta terminó, falló o está bloqueada. En una demostración al cliente que evalúa el presupuesto, la aplicación debe transmitir seriedad, calma y control. Esa persona es audiencia de la demostración, no un rol del producto.

## Clarifications

### Session 2026-11-18

- Q: ¿Qué evidencia debe exigirse para confirmar que una persona ajena al desarrollo entiende las capturas de la demostración? → A: Una persona ajena al desarrollo identifica, sin ayuda, la vista, la acción principal y si la operación terminó o está bloqueada. Se registran sus respuestas.
- Q: ¿Qué pantallas deben superar la prueba a 390 y 320 px de ancho? → A: Inicio de sesión, **Manage wikis** con sus formularios abiertos y **My wikis**.

## Escenarios de usuario y pruebas

### HU1 — Gestionar el inventario de wikis (P1)

Como persona administradora, quiero reconocer la vista, escanear las wikis y distinguir las acciones para crear una wiki, registrar un agente y configurar una conexión.

- **Valor**: el inventario sigue siendo el centro de la vista incluso al iniciar una tarea.
- **Prueba independiente**: abrir **Manage wikis** con cinco wikis sintéticas y desplegar **Create wiki**, sin realizar guardados ni probar conexiones.

1. **Dado** el inventario con cinco wikis, **cuando** se abre **Manage wikis** a 1440 × 900, **entonces** se identifican la navegación activa, el título de vista y la acción primaria, y se ven completas las primeras tres filas sin desplazarse.
2. **Dado** el mismo inventario, **cuando** se abre **Create wiki**, **entonces** el formulario tiene título y controles identificables, su acción domina dentro del formulario y al menos la primera fila sigue completamente visible.
3. **Dado** un inventario vacío, **cuando** termina su carga, **entonces** el panel indica que aún no hay wikis, sin presentarlo como fallo.

### HU2 — Distinguir el estado de una operación (P2)

Como persona administradora, quiero distinguir qué se está ejecutando, qué se guardó y qué está bloqueado, sin confundir una prueba de identidad con un permiso de acceso.

- **Valor**: se puede decidir si continuar, esperar o revisar un problema sin repetir acciones a ciegas.
- **Prueba independiente**: usar un agente existente y respuestas controladas para conexiones, guardados y refrescos; no requiere ejecutar HU1 ni contactar servicios reales.

1. **Dado** un catálogo sin destinos aprobados, **cuando** se abre **Configure connections**, **entonces** se indica la restricción junto al área de conexión, sin mostrarla como error técnico ni éxito.
2. **Dado** un agente con configuración válida para la prueba controlada, **cuando** la operación devuelve cada uno de los cuatro resultados existentes, **entonces** se muestra el mensaje correspondiente sin depender del color ni sugerir que se concedieron permisos.
3. **Dado** un formulario incompleto o un guardado en curso, **cuando** se intenta activar el guardado, **entonces** no se inicia una operación no válida o duplicada. Si el guardado se confirma y falla solo el refresco, se comunica que el guardado sí ocurrió.

### HU3 — Navegar por las wikis asignadas (P3)

Como persona no administradora, quiero acceder a mis wikis asignadas desde una interfaz legible y manejable con teclado y en pantallas estrechas.

- **Valor**: el estilo compartido no cambia las fronteras de acceso.
- **Prueba independiente**: iniciar sesión con una cuenta no administradora, abrir **My wikis** y seleccionar una wiki asignada sin usar ningún flujo administrativo.

1. **Dada** una cuenta no administradora, **cuando** abre **My wikis**, **entonces** solo ve sus wikis asignadas y no aparecen acciones ni destinos administrativos.
2. **Dada** una wiki de nombre largo, **cuando** se navega a 390 o 320 px de ancho con teclado, **entonces** el nombre se conserva legible, no hay desplazamiento horizontal de página ni controles superpuestos y el foco permanece visible.

### Casos límite

- Una wiki de nombre largo puede aumentar la altura de su fila; no se pierde información para mantener la densidad.
- Sin destinos aprobados, no se presenta el vacío como fallo de conexión; **Connection cannot be tested** sigue siendo un resultado distinto de **Destination did not respond**.
- Una operación pendiente no muestra confirmación ni permite duplicados. Un error de guardado se distingue de un fallo de refresco posterior al guardado.
- Los estados, restricciones, vista activa y foco siguen siendo identificables sin que el color sea su única señal.

## Requisitos

### Requisitos funcionales

- **FR-001**: Aplicar la dirección A a cabecera, navegación, inicio de sesión, componentes compartidos y **My wikis**. **Manage assignments** y **Wiki activity** heredan la base visual sin cambios de composición ni comportamiento. La interfaz se mantiene en inglés.
- **FR-002**: La vista activa se distingue con un indicador adicional al color; el título de vista domina sobre la marca y la cuenta y **Sign out** conservan peso secundario.
- **FR-003**: En **Manage wikis**, mostrar el nombre de cada wiki como dato principal y el agente asociado como secundario. Distinguir **Create wiki** como acción primaria y separar **Register agent** y **Configure connections** como secundarias. Mostrar un estado vacío cuando corresponda.
- **FR-004**: Los formularios tienen títulos y etiquetas que distinguen sus tareas, en particular **Connection agent** y **Agent**. Un control deshabilitado no conserva la prominencia de la acción habilitada ni permite guardar fuera de las condiciones existentes.
- **FR-005**: El área de conexión distingue la falta de destinos aprobados de los resultados existentes: **Connection verified**, **Destination did not respond**, **Agent identity could not be verified** y **Connection cannot be tested**. Ningún resultado de identidad implica autorización o intercambio.
- **FR-006**: La interfaz distingue operación en curso, error, éxito confirmado y éxito con fallo de refresco. El error aparece junto a la tarea afectada; no se confirma antes de tiempo ni se repite la operación mientras está en curso.
- **FR-007**: Los controles habilitados son accesibles por teclado en orden lógico y con foco visible. Los avisos de estado relevantes se anuncian sin mover el foco solo para leerlos. La vista se adapta al ancho disponible sin ocultar acciones ni datos.
- **FR-008**: Se conservan roles, asignaciones y permisos. Las personas no administradoras no ven acciones administrativas; administrar agentes, crear wikis o verificar conexiones no concede acceso.

### Dirección A: reglas de diseño

**Oficina ejecutiva** toma como referencias visuales [Stripe](https://stripe.com/payments) y [Mercury](https://mercury.com/). No replica sus marcas, funcionalidades ni composiciones. Los valores describen el resultado perceptible, sin prescribir su implementación.

| Uso | Valor |
| --- | --- |
| Fondo general / superficie | Porcelana `#F5F7FC` / blanco `#FFFFFF`. |
| Texto principal / secundario | Azul tinta `#142344` / `#51617C`. |
| Acción primaria, enlaces y selección | Cobalto `#264DDB`; texto blanco sobre botón relleno. Acción primaria al pasar el puntero `#1D3CB4`; fondo de selección `#E8EEFF`, con indicador y peso tipográfico. |
| Separador / borde de entrada | `#D9E1EF` / `#7D8AA5`. |
| Foco | Contorno `#264DDB` de 2 px con separación de 2 px. |
| Éxito / atención / error / deshabilitado | Pares fondo–texto: `#E6F6EE`–`#145A39`; `#FFF3D8`–`#754000`; `#FDECEF`–`#9A2540`; `#E8EDF6`–`#51617C`. |
| Tipografía | IBM Plex Sans: 400 lectura, 500 botones, 600 títulos y etiquetas prioritarias. Cifras tabulares para cantidades, fechas y horas comparables que ya existan. |
| Escala tipográfica | Tamaño/alto de línea: título de vista 28/36 px, sección 20/28 px, datos y controles 16/24 px, metadatos 14/20 px. Marca no mayor al título de vista y visualmente secundaria. |
| Espaciado y densidad | Escala de 4, 8, 12, 16, 24, 32 y 48 px; mínimo de 8 px entre acciones; filas de 56–64 px con nombres cortos y altura flexible con nombres largos. |
| Controles y paneles | Objetivos de al menos 44 × 44 px en las superficies intervenidas. Radios de 8 px en controles y 12 px en paneles. Sin degradados ni sombras decorativas. |
| Formularios | Ancho máximo de 560 px en escritorio cuando están apilados; en ancho estrecho, ocupan el espacio disponible. |
| Contraste | Mínimo de 4,5:1 para texto normal y de 3:1 para texto grande y señales no textuales necesarias para identificar controles o estados, según los criterios aplicables de [WCAG 2.2](https://www.w3.org/TR/WCAG22/). |

## Criterios de éxito

Cada criterio se evalúa como **sí/no**. Usar cuentas sintéticas administradora y no administradora, cinco wikis de nombres cortos, otra prueba con un nombre largo y un catálogo de prueba vacío o poblado. No usar datos, credenciales ni destinos reales.

| ID | Se cumple únicamente si… | Origen |
| --- | --- | --- |
| SC-001 | Los cuatro colores base cumplen sus roles y la tipografía efectiva es IBM Plex Sans en títulos, datos y controles. Las cifras comparables existentes se alinean con anchos tabulares. | CA-01 |
| SC-002 | La vista activa se reconoce con una señal no cromática, **Manage wikis** domina sobre la marca y **Create wiki** se distingue de las acciones secundarias con una separación mínima de 8 px. | CA-02 |
| SC-003 | A 1440 × 900 se ven completas tres filas sin desplazamiento en reposo y al menos la primera al abrir **Create wiki**. Las filas con nombres cortos miden 56–64 px y el nombre de wiki y el agente tienen jerarquías distintas. | CA-03 |
| SC-004 | A 390 × 844 y a 320 px de ancho, el inicio de sesión, **Manage wikis** y **My wikis** no presentan desplazamiento horizontal de página ni controles superpuestos. En **Manage wikis** se verifica cada formulario abierto en su propio flujo. Donde se muestra el nombre largo de una wiki, este sigue siendo legible; en todas las vistas verificadas, las acciones siguen accesibles. | CA-04 |
| SC-005 | Los formularios se distinguen por título y controles asociados; los apilados no exceden 560 px en escritorio. **Save wiki** se distingue como deshabilitado antes de completar los requisitos y no guarda en ese estado. | CA-05 |
| SC-006 | El catálogo vacío se reconoce junto a la configuración y cada uno de los cuatro resultados de conexión se distingue sin color ni sugerir una autorización. | CA-06 |
| SC-007 | Las pruebas de demora, fallo, guardado confirmado y guardado confirmado con fallo de refresco muestran cuatro estados distinguibles, sin confirmación prematura ni duplicación durante la espera. | CA-07 |
| SC-008 | Se verifican los umbrales de contraste y los objetivos interactivos de al menos 44 × 44 px en las superficies intervenidas; con teclado se alcanza y activa cada control habilitado en orden lógico y con foco visible. Los avisos se anuncian sin desplazar el foco. | CA-08 |
| SC-009 | Una cuenta no administradora solo navega por sus wikis asignadas y no ve acciones administrativas. Registrar, crear o verificar no modifica las asignaciones ni habilita acceso. | CA-09 |
| SC-010 | Ante las capturas sintéticas del inventario y de un estado de tarea, una persona ajena al desarrollo identifica correctamente y sin ayuda la vista, su acción principal y si la operación terminó o está bloqueada. Se registran sus tres respuestas como evidencia. | CA-10 |

## Supuestos y dependencias

- [001 — Memoria colectiva](../001-sipibrain-collective-memory/spec.md) aporta asignaciones, aislamiento y separación entre identidad y autoridad.
- [002 — Creación y supervisión de wikis](../002-wiki-admin-monitoring/spec.md) aporta inventario y acciones administrativas; [003 — Alta de agentes y conexión](../003-admin-agent-onboarding/spec.md) aporta formularios y resultados existentes.
- Las comprobaciones de la 004 son visuales y de preservación de comportamiento; las pruebas de conexión se simulan. **SC-004 y T025 de la 003** siguen pendientes y no se confunden con los criterios de esta especificación.

## Fuera de alcance

- Cotizaciones, facturación, pagos, precios, exportaciones y flujos de aprobación comercial. El presupuesto es contexto de evaluación, no una funcionalidad.
- Nuevos roles, permisos, contratos, datos, métricas, filtros, registros de auditoría o resultados de conexión; cambios de reglas de autorización, persistencia o intercambio.
- Aprobar destinos desde la interfaz, certificar un SIPI real o cerrar los pendientes de entrega de la 003.
- Cambios de arquitectura, selección de librerías, modo oscuro, temas, traducciones, reidentidad de marca o rediseño de las vistas fuera del alcance inicial.
