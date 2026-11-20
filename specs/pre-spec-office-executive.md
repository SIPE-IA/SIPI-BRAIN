# Preespecificación: SIPI-brain — Oficina ejecutiva

**Estado:** propuesta de alcance y criterios para `/speckit.specify`. La dirección visual está decidida; esta preespecificación no inicia implementación ni acredita resultados.

## Objetivo

Convertir SIPI-brain en una herramienta administrativa que un cliente pueda entender en una demostración: reconocer dónde está, distinguir qué acción puede tomar y ver si esa acción terminó, falló o está bloqueada. La presentación debe transmitir que el presupuesto corresponde a un producto operativo, no a una colección de formularios.

La validación visual anterior, realizada en **Manage wikis** a 1440 × 900 con datos sintéticos, mostró tres fricciones concretas: la marca domina sobre el trabajo, las acciones de distinto propósito tienen el mismo peso y los formularios abiertos desplazan el inventario fuera de la primera pantalla.

## Usuarios

| Usuario | Qué necesita entender o hacer |
| --- | --- |
| Persona administradora | Encontrar wikis existentes, registrar agentes, crear wikis, configurar destinos aprobados y distinguir el resultado de cada operación. |
| Persona usuaria no administradora | Encontrar y abrir sus wikis asignadas sin ver controles administrativos ni confundir disponibilidad con permiso de lectura. |
| Cliente o patrocinador que evalúa el presupuesto | Distinguir inventario, acciones y estados en una demostración con datos sintéticos. Es una audiencia de la demostración, no un rol nuevo. |

## Dirección visual elegida (decisión de producto: dirección A)

**Oficina ejecutiva**, opción 3 de la comparación original. Referencias: [Stripe](https://stripe.com/payments), por la separación visual entre acciones y datos, y [Mercury](https://mercury.com/), por la sobriedad de sus superficies financieras. Son referencias de lenguaje visual, no de funcionalidades, marcas ni composición literal.

- **Qué se tiene que sentir:** seriedad, calma y control. Al recibir el presupuesto, el cliente debe poder imaginar el producto en una operación real, no solo en una demo.
- **Qué lidera la pantalla:** la tarea y su estado. El título de la vista es más prominente que la marca; el cobalto identifica acciones primarias y selección, no decora todos los controles.
- **Qué no se comunica:** un alta exitosa no concede permisos. Una identidad verificada no significa que hubo intercambio de conocimiento. La interfaz no promete trazabilidad nueva ni inventa quién hizo qué cuando ese dato no existe.

## Alcance inicial y comportamiento visible

El primer corte aplica la base visual compartida a la cabecera, navegación, inicio de sesión, componentes comunes y **My wikis**. La intervención de composición se concentra en **Manage wikis**. **Manage assignments** y **Wiki activity** heredan la base compartida, sin cambio de estructura ni de comportamiento. La interfaz conserva su idioma actual: inglés.

| Superficie | Resultado esperado |
| --- | --- |
| Cabecera y navegación | Marca discreta, cuenta y **Sign out** secundarios; vista actual identificable sin depender del color; controles adaptables al ancho disponible. |
| Inventario de wikis | Nombre de wiki como dato principal y agente asociado como dato secundario. Lista compacta y escaneable; el estado vacío explica que aún no hay wikis. No se inventan métricas, estados ni filtros. |
| Acciones administrativas | **Create wiki** es la acción primaria del inventario. **Register agent** y **Configure connections** son secundarias y están separadas visualmente. En un formulario abierto, el botón de mayor énfasis corresponde a la tarea en curso. |
| Formularios de wiki y conexión | Cada tarea tiene título propio. **Connection agent** y **Agent** se entienden en su contexto aunque compartan opciones. En escritorio, el formulario de creación no desplaza las primeras wikis fuera de la pantalla. En ancho estrecho, el contenido se reorganiza sin recorte. |
| Estado de conexión | Sin destinos aprobados, se muestra un aviso junto al área de configuración: no es un fallo técnico ni un éxito. Se distinguen los cuatro resultados existentes: **Connection verified**, **Destination did not respond**, **Agent identity could not be verified** y **Connection cannot be tested**. |
| Carga, error, guardado y deshabilitado | En carga se identifica la operación en curso. Un error aparece junto a la tarea afectada. El éxito solo se muestra cuando la operación ya está confirmada; si falla el refresco después de guardar, se distingue del fallo de guardado. Un control deshabilitado no conserva la prominencia de su estado activo. |

## Reglas de diseño (tokens)

Los cuatro colores base y la familia tipográfica forman parte de la dirección elegida. Los valores auxiliares y medidas siguientes son la propuesta para que Spec Kit traduzca la dirección a requisitos verificables.

| Token | Valor | Uso |
| --- | --- | --- |
| Fondo general | `#F5F7FC` | Lienzo de la aplicación. |
| Superficie | `#FFFFFF` | Área de trabajo, inventario y formularios. |
| Texto principal | `#142344` | Títulos, datos y etiquetas principales. |
| Texto secundario | `#51617C` | Metadatos y ayuda, manteniendo contraste legible. |
| Acción / selección | `#264DDB` | Acción primaria, enlace y estado activo. Blanco sobre cobalto para acciones rellenas. |
| Interacción primaria | `#1D3CB4` | Acción primaria al pasar el puntero. |
| Selección suave | `#E8EEFF` | Fondo de selección, acompañado de indicador y peso tipográfico. |
| Separador / borde de control | `#D9E1EF` / `#7D8AA5` | El primero separa superficies; el segundo delimita entradas interactivas. |
| Foco | `#264DDB` | Contorno visible de 2 px, separado 2 px del control. |
| Éxito | `#E6F6EE` / `#145A39` | Fondo y texto de confirmación. |
| Atención | `#FFF3D8` / `#754000` | Fondo y texto de restricción o estado que requiere atención. |
| Error | `#FDECEF` / `#9A2540` | Fondo y texto de fallo. |
| Deshabilitado | `#E8EDF6` / `#51617C` | Estado inactivo diferenciado del primario. |

| Regla | Valor y aplicación |
| --- | --- |
| Familia y pesos | **IBM Plex Sans** en toda la interfaz: 400 para lectura, 500 para botones, 600 para títulos y etiquetas prioritarias. Cifras tabulares para cantidades, fechas y horas comparables. |
| Escala tipográfica | Título de vista 28/36 px; título de sección 20/28 px; datos y controles 16/24 px; metadatos 14/20 px. La marca no supera el título de vista. |
| Ritmo y densidad | Escala 4, 8, 12, 16, 24, 32 y 48 px. Separación mínima de 8 px entre acciones adyacentes; filas habituales de 56–64 px con nombres cortos, con crecimiento si el texto ocupa más líneas. |
| Controles y superficies | Objetivos interactivos de al menos 44 × 44 px dentro de las superficies intervenidas; radios de 8 px para controles y 12 px para paneles. Borde sobrio, sin degradados ni sombras decorativas. |
| Ancho de lectura | Formularios apilados con ancho máximo de 560 px en escritorio; en ancho estrecho usan el espacio disponible. El inventario puede utilizar una superficie más amplia. |
| Accesibilidad | Texto normal con contraste mínimo de 4,5:1; texto grande y señales no textuales necesarias para identificar controles o estados, al menos 3:1. Selección, foco, error y resultado no dependen exclusivamente del color. Referencia: [WCAG 2.2](https://www.w3.org/TR/WCAG22/). |

## Criterios de aceptación verificables (sí/no)

Ejecutar con una cuenta administradora y una no administradora, cinco wikis sintéticas de nombres cortos, un nombre largo y un catálogo alternable entre vacío y poblado. Usar capturas a 1440 × 900 y 390 × 844, más una comprobación de reflujo a 320 px. Las pruebas de conexión usan respuestas controladas; no requieren contactar a un SIPI real.

| ID | Sí únicamente si… |
| --- | --- |
| CA-01 · Identidad visual | Se verifican los cuatro colores base en sus roles y la familia efectiva es IBM Plex Sans en títulos, datos y controles. Cantidades y horas de una columna usan cifras tabulares cuando esa información existe. |
| CA-02 · Ubicación y acciones | La vista activa se identifica por un indicador además del color; en **Manage wikis** el título de vista domina sobre la marca, y **Create wiki** se distingue de **Register agent** y **Configure connections** con al menos 8 px entre controles adyacentes. |
| CA-03 · Inventario de escritorio | A 1440 × 900 se ven completas las primeras tres filas sin desplazamiento con el panel en reposo, y al abrir **Create wiki** todavía se ve completa al menos la primera fila. Nombre de wiki y agente se distinguen visualmente. |
| CA-04 · Ancho estrecho | A 390 y 320 px no hay desplazamiento horizontal de página ni superposición de controles. El nombre largo se puede leer sin perder información y las acciones siguen accesibles. |
| CA-05 · Formularios | Conexión y creación se identifican por su título y controles asociados; los formularios apilados respetan el ancho indicado. **Save wiki** se percibe deshabilitado antes de completar los requisitos existentes y no guarda al activarlo en ese estado. |
| CA-06 · Estados de conexión | Con catálogo vacío, el aviso de falta de destinos es visible en el área de conexión. Cada uno de los cuatro resultados tiene un mensaje distinguible sin color y no se presenta como autorización de acceso. |
| CA-07 · Estados de operación | Al simular demora, fallo, guardado confirmado y guardado confirmado con fallo de refresco, los cuatro escenarios se distinguen. No aparece confirmación antes de tiempo ni se repite una operación por una segunda activación mientras está en curso. |
| CA-08 · Accesibilidad visual y operativa | Se constatan los umbrales de contraste en texto y controles aplicables. Con teclado, se alcanza y activa cada control habilitado en orden lógico, con foco visible. Los cambios de estado relevantes se anuncian sin desplazar el foco solo para leer el aviso. |
| CA-09 · Roles y permisos | La persona no administradora sigue sin ver acciones administrativas y solo navega por sus wikis asignadas. Registrar, crear una wiki o verificar conexión no asigna permisos ni altera los controles de acceso existentes. |
| CA-10 · Evidencia de demostración | Se presentan capturas del inventario y de un estado de tarea representativo con datos sintéticos. Una persona ajena al desarrollo puede señalar en esas capturas dónde está, cuál es la acción principal y si la operación mostrada terminó o está bloqueada. |

## Fuera de alcance

- Nuevas funcionalidades de presupuesto: cotizaciones, facturación, pagos, precios, exportaciones o flujos de aprobación comercial. El presupuesto es el contexto del cliente, no una pantalla nueva.
- Cambios en roles, permisos, datos, contratos, persistencia, reglas de conexión, valores de resultado y auditoría. No se añaden indicadores ni registros que el producto no tenga.
- Cambios de arquitectura, selección de librerías, modo oscuro, personalización de temas, traducciones, rediseño de todas las vistas ni reidentidad de marca.
- Aprobar destinos desde la interfaz, certificar la conexión real de la 003 o cerrar **SC-004** y **T025**. El trabajo visual no sustituye la aceptación del producto.

## Relación con las especificaciones existentes

- [001 — Memoria colectiva](001-sipibrain-collective-memory/spec.md): conserva las asignaciones y la separación entre memoria, identidad y autoridad.
- [002 — Creación y supervisión de LLMwikis](002-wiki-admin-monitoring/spec.md): aporta el inventario y las acciones administrativas existentes.
- [003 — Alta de agentes y prueba de conexión](003-admin-agent-onboarding/spec.md): aporta los flujos y resultados de conexión. Sus pendientes de entrega siguen registrados en el [índice de especificaciones](README.md).

Al pasar a `/speckit.specify`, utilizar este documento como entrada de producto. Conservar los resultados observables y los límites de alcance; no convertir los tokens en decisiones de arquitectura.
