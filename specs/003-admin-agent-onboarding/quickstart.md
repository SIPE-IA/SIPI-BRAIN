# Quickstart: validación de la especificación 003

**Estado:** la línea base local se implementó y verificó con datos sintéticos. El cambio de puerto (SC-005) se implementó y verificó con dos puertos sintéticos; la identidad se verificó en el [piloto local mTLS](#piloto-local-mtls-2026-11-23) con Insight real y datos sintéticos. SC-004/T022 quedó verificada para el piloto local sintético. El cierre constitucional T025 sigue pendiente. Usar la cadena Rust fijada en `backend/rust-toolchain.toml`, Node compatible con `frontend/package.json` y una base temporal. No sembrar agentes para el escenario de instalación vacía.

## Validación local tras implementar

Desde la raíz del repositorio, en PowerShell:

```powershell
$env:SIPIBRAIN_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ("sipibrain-003-" + [guid]::NewGuid())
npm --prefix frontend ci
npm --prefix frontend run build
cargo run --manifest-path backend/Cargo.toml --locked -- init-db
cargo run --manifest-path backend/Cargo.toml --locked -- bootstrap-admin
cargo run --manifest-path backend/Cargo.toml --locked -- serve --bind 127.0.0.1:8080 --static-dir frontend/dist
```

Antes del arranque normal, comprobar que `SIPIBRAIN_LOCAL_FIXTURE_CATALOG` no esté definida y no usar la opción de compilación del doble. Abrir `http://127.0.0.1:8080`, iniciar sesión y comprobar que el panel no ofrece destinos sintéticos ni permite introducir destinos libres. El alta de agente y la creación de wiki siguen disponibles. Para el recorrido desde una instalación vacía, no crear agentes en esta comprobación inicial. Detener el backend con Ctrl+C antes de arrancarlo con el doble.

```powershell
cargo test --manifest-path backend/Cargo.toml --locked
npm --prefix frontend run test -- --run
npm --prefix frontend run typecheck
```

| Criterio | Acción | Resultado esperado |
| --- | --- | --- |
| SC-001 | Desde el panel registrar el primer agente, crearle una wiki antes de verificar conexión, seleccionar un destino de prueba aprobado, guardar y probar; recargar y reiniciar. | Agente, wiki y configuración persisten; no se necesita editar el backend durante el flujo. El resultado efímero no reaparece al recargar. |
| SC-002 | Enviar dos altas simultáneas con el mismo ID y dos altas de wiki para el agente. Repetir las cuatro mutaciones/pruebas sin rol y comprobar CSRF ausente con sesión administradora. | Una fila por entidad y conflictos explícitos; solicitudes sin autorización no escriben ni contactan. El administrador sin asignación no puede leer el contenido. |
| SC-003 | Ejecutar los cuatro casos manuales del doble: identidad válida, plazo agotado, identidad inválida y aprobación retirada después de guardar. | Solo la identidad válida da éxito. El último caso no realiza contactos. Ningún caso usa contenido ni cambia asignaciones. |

### Doble local optativo para el panel

El doble y el backend de prueba solo escuchan en `127.0.0.1`. El doble usa identidades sintéticas, sin credenciales reales ni contenido de wikis. El backend solo acepta el doble con la opción de compilación `local-connection-fixture` **y** la ruta explícita al catálogo temporal; ninguno se habilita por defecto.

1. En la terminal donde preparaste el backend, conserva `SIPIBRAIN_DATA_DIR` y obtén la ruta del catálogo. Copia la ruta absoluta a una segunda terminal, abierta en la raíz del repositorio.

```powershell
$catalog = Join-Path $env:SIPIBRAIN_DATA_DIR 'local-connection-catalog.json'
$catalog
```

2. En la segunda terminal, asigna a `$catalog` la ruta copiada y arranca el doble. Reserva los puertos 18081–18083 para los tres destinos y el 18084 de loopback para serializar las revocaciones locales. Espera a que el doble indique que publicó el catálogo inicial.

```powershell
node scripts/local-connection-fixture.cjs serve --port 18081 --catalog "$catalog"
```

3. En la terminal del backend, activa el catálogo solo para esa sesión y arranca el backend. Abre el panel en `http://127.0.0.1:8080` con la cuenta de prueba.

```powershell
$env:SIPIBRAIN_LOCAL_FIXTURE_CATALOG = $catalog
cargo run --manifest-path backend/Cargo.toml --locked --features local-connection-fixture -- serve --bind 127.0.0.1:8080 --static-dir frontend/dist
```

4. Registra el agente desde el panel. En cada caso, selecciona el destino aprobado, guarda la identidad esperada `fixture-agent` y pulsa **Test connection**. Para SC-001, crea su wiki antes de probar y usa el destino `fixture-ok`; para comprobar persistencia, reinicia el backend del paso 3 conservando el mismo directorio temporal y el catálogo, con el doble aún en ejecución.

| Destino | Resultado esperado |
| --- | --- |
| `fixture-ok`: identidad correcta | `verified` |
| `fixture-slow`: respuesta posterior al plazo | `unreachable` |
| `fixture-wrong`: identidad distinta | `identity_unverified` |
| `fixture-ok` después de revocar su aprobación | `not_testable`, sin aumentar el contador de contactos del doble |

5. Para el último caso, guarda `fixture-ok` antes de revocarlo. Anota su contador de contactos en la salida del doble y ejecuta el siguiente comando desde otra terminal, con la misma ruta de catálogo. Espera la confirmación del backend de que activó la nueva versión, **sin reiniciarlo**. Comprueba que el destino ya no aparece entre los elegibles, que la configuración guardada sigue visible como no comprobable y que no hay un nuevo contacto al intentar la prueba. Si el panel deshabilita el botón, T012 verifica la respuesta `not_testable` en la API.

```powershell
node scripts/local-connection-fixture.cjs revoke --catalog "$catalog" --destination fixture-ok
```

Si una revocación informa que el puerto de bloqueo 18084 está ocupado, esa operación no se publicó. Reinténtala cuando quede libre. Una terminación forzada del proceso libera el puerto; no hay que eliminar ningún archivo de bloqueo para volver a revocar.

Al terminar, detén ambos procesos con Ctrl+C y quita `SIPIBRAIN_LOCAL_FIXTURE_CATALOG` de la terminal del backend. Este recorrido no acredita SC-004.

### Regresiones automatizadas (T012 y T013)

Estas comprobaciones se ejecutan en las suites indicadas arriba; no son pasos del recorrido manual del doble.

- **T012 (backend):** comprobar que no se siguen redirecciones; que los cambios de revisión o aprobación durante la prueba no permiten confirmar un éxito obsoleto; y que un fallo de identidad conserva el agente, su wiki y su asociación.
- **T013 (frontend):** comprobar que el panel no muestra como actual una respuesta fuera de orden, de otra revisión o de otro agente, ni restaura el resultado tras recargar.

### Evidencia local

- Línea base de la 002: 4 pruebas Rust de administración de wikis y 1 de Vue pasaron antes de editar. El alta y la conexión nuevas mostraron RED antes de conectar sus rutas y vistas.
- Rust: 35 pruebas de la suite normal y 8 pruebas focalizadas con `local-connection-fixture` (alta de agente, administración de wikis y conexión) pasaron. Vue: 20 pruebas, comprobación de tipos y build pasaron. Se usó Rust 1.98.0 y Node 24.22.1; en Windows el ejecutable habitual estaba en uso, por lo que Rust se ejecutó con `CARGO_TARGET_DIR=backend/target/spec003` sin detener procesos ajenos.
- Navegador Chromium con SQLite temporal: alta desde cero, creación de wiki, configuración persistida tras reinicio y resultado anterior no restaurado. Identidad correcta, distinta y plazo agotado mostraron resultados distintos. La revocación se activó sin reiniciar, conservó la configuración, devolvió `not_testable` en la API y produjo cero contactos adicionales.
- El doble permaneció deshabilitado en los cuatro arranques negativos de T024, con cero contactos. No se contactaron servicios SIPI reales.

## Cambio controlado de puerto (SC-005)

**Ejecutar después de implementar la ampliación.** Usar dos escuchas sintéticas en loopback, con contadores de contactos separados, y la misma clave de SIPI Insight en un catálogo temporal. El doble no autoriza destinos reales.

1. Activar el puerto A, guardar la identidad esperada y verificar desde el panel. Registrar los contadores y la referencia de configuración.
2. Comprobar por separado una edición de B sin aprobación y una versión aprobada publicada pero no activada. Pulsar **Refresh connections** en cada caso: B no debe aparecer ni recibir contactos. Activar después la versión aprobada de B, sin reiniciar el backend.
3. Refrescar **Configure connections**. **Approved destination** debe mostrar B para la misma clave, conservar la identidad guardada y ocultar la verificación de A. Refrescar no debe iniciar una prueba ni modificar la configuración.
4. Pulsar **Test connection**. El contador de A no aumenta y el de B aumenta una vez; solo se confirma éxito si B devuelve la identidad esperada. Repetir con identidad distinta y comprobar que no hay éxito.
5. Con el doble, retener una prueba vinculada a A antes de iniciar el contacto y retener otra después de que A responda pero antes de confirmar. Activar B en cada caso y comprobar, respectivamente, cero contactos nuevos a A y ningún éxito de la versión anterior. El panel no debe restaurar el resultado de una solicitud anterior al refresco.

Ejecutar la suite focalizada con las regresiones añadidas, no como sustituto de la comprobación visible del selector:

```powershell
cargo test --manifest-path backend/Cargo.toml --locked --features local-connection-fixture --test agent_onboarding_connection
npm --prefix frontend run test -- --run src/tests/agent-onboarding-connection.spec.ts
```

Registrar el puerto mostrado, las versiones aplicadas, los contadores y los resultados; no incluir secretos. Esta evidencia no sustituye SC-004.

### Evidencia local de T026–T030

- **RED → GREEN:** en Rust la lectura aprobada omitía el puerto; en Vue la opción mostraba solo la etiqueta. Tras el cambio, las suites focalizadas de conexión pasaron: Rust 3/3 y Vue 3/3. Suite Rust con el doble habilitado: 37/37; Vitest: 21/21; build de Vue (incluida la comprobación de tipos): correcto.
- **Chromium y SQLite temporal:** el selector mostró `SIPI Insight (59915)` en la versión 1. La versión 2 publicada pero no activada y la edición no aprobada no habilitaron B; su contador quedó en cero. Al activar la versión 3 sin reiniciar, **Refresh connections** mostró `SIPI Insight (59916)`, conservó selección, identidad y revisión guardadas, y limpió la verificación previa sin guardar ni contactar. Los contadores se mantuvieron en A=1 y B=0 hasta que se pulsó **Test connection**. La identidad correcta verificó B y una identidad distinta se rechazó; el recuento final fue A=1 y B=2.
- **Vigencia:** Rust comprobó que un intento en cola aún no vinculado solo contacta B si B se activa antes de adquirir la guarda; la resolución y el inicio del contacto comparten esa guarda. Una respuesta en curso del puerto sustituido no produjo éxito, tampoco al volver al mismo puerto con una nueva versión de aprobación. Vue descartó una respuesta de una prueba iniciada antes del refresco. Guardado y prueba rechazaron el puerto enviado por el cliente.
- **Límite:** solo listeners sintéticos en loopback. No hubo contacto con SIPI real; SC-004 y T025 siguen pendientes.

## Aceptación real (SC-004)

Antes de ejecutar, obtener del responsable el contrato compatible, destino actualmente aprobado, método autorizado de comprobación de identidad y autorización explícita para la operación y el canal de autenticación concreto. No descubrir destinos ni reutilizar credenciales ambientales. Con esa aprobación y el adaptador implementado, seleccionar el destino en el panel y ejecutar **Test connection**. Registrar fecha, entorno, referencia del contrato, resultado y evidencia no sensible de que no hubo consultas de contenido ni cambios de permisos.

### Piloto local mTLS (2026-11-23)

#### Registro de autorización y activación (T020)

| Dato | Evidencia no sensible |
| --- | --- |
| Autorización y alcance | El solicitante aprobó explícitamente mTLS en loopback para operar con una instancia real de SIPI Insight y datos exclusivamente sintéticos. El [contrato del perfil local](contracts/agent-onboarding.md#perfil-mtls-del-piloto-local) limita la prueba de identidad. No hay autorización para otros destinos. |
| Destino aprobado | Alias e identidad esperada `insight-local`. El piloto en ejecución usa `127.0.0.1:18482`. El identificador de la versión de aprobación de la entrada es `1`. |
| Publicación y activación | El procedimiento que se ejecutó escribió el catálogo en el directorio privado de ejecución, fuera del panel. El backend del piloto se configura con `SIPIBRAIN_LOCAL_MTLS_CONFIG` y activa la versión efectiva al cargar el catálogo. Escribir el archivo es publicar; no demuestra activación. Los cambios operativos deben publicarse de forma atómica y confirmarse desde el backend antes de iniciar otra prueba. |
| Evidencia observada de activación | La lectura pasiva del registro de LLMwiki mostró `Local test catalog activated: version 1` y el catálogo del piloto contiene la versión `1` con el destino y puerto anteriores. La comprobación no cambió el archivo, no reinició procesos ni contactó a Insight. |
| Responsable y permisos | El solicitante confirmó explícitamente que es el responsable autorizado para publicar el catálogo local del piloto y aprobar la activación de sus versiones. El backend activa la versión aprobada y deja constancia en el registro. La designación se limita al piloto local sintético; no se extiende a otros entornos. |

#### Verificación controlada del contrato (T021)

- **Doble del verificador:** `backend/tests/agent_onboarding_real_contract.rs` pasó 1/1 y las regresiones de conexión Rust pasaron 4/4. Fija los cuatro resultados de la API, el puerto derivado del catálogo, cero invocaciones adicionales por identidad incorrecta o revocación y la ausencia de cambios en registros, fuentes y asignaciones. El doble no abre conexiones.
- **Transporte TLS real aislado:** `tests/test_local_mtls_identity.py` pasó 1/1 con una instancia de prueba separada, certificados desechables, puertos efímeros y sin invocar el proceso del piloto. Comprobó certificado y huella válidos, huella incorrecta y rechazo al no presentar certificado de cliente.
- **Excepción de proceso autorizada para T021 (2026-11-23).** El responsable aceptó una comparación retrospectiva; el doble contractual se incorporó después del adaptador. Esta excepción no cambia la regla general de observar RED antes de implementar.

| Control | Base sin el adaptador: `257346f` | Árbol de trabajo actual |
| --- | --- | --- |
| Doble contractual Rust `agent_onboarding_real_contract.rs` | **RED:** la misma prueba no compila porque falta `Catalog::local_mtls`. | **GREEN:** 1/1 contractual y 4/4 regresiones de conexión. |
| Prueba HTTP/TLS, mismo recorrido | **RED de comportamiento:** la API de destinos aprobados devolvió una lista vacía aun con la configuración del piloto suministrada. No se llegó a verificar la conexión. | **GREEN:** la API expuso el destino mTLS; rechazó la identidad incorrecta y verificó la correcta. La prueba de navegador mostró `Connection verified.` |

Para la comparación, se archivó la base local en un directorio temporal y se usaron bases SQLite, certificados y puertos efímeros. El proceso del piloto no intervino ni se reinició. Con T020 cumplida y el RED retrospectivo autorizado, se cierra T021.

#### Resultado de identidad (T022)

- **Alcance autorizado:** SIPI Insight real en loopback, identidad y clave de destino `insight-local`, catálogo aprobado del piloto y canal mTLS con CA desechable y comprobación de huella. Solo datos sintéticos; sin tráfico externo.
- **Resultado observado:** desde el panel, **Test connection** mostró `Connection verified.` para la identidad aprobada. La prueba rechazó la identidad incorrecta, una huella distinta y la ausencia de certificado cliente. La prueba de conexión se limita a comprobar identidad: no otorga permisos de wiki ni realiza solicitudes de memoria. La [repetición en los repositorios originales](../005-wiki-rfd-insight/quickstart.md#repetición-en-los-repositorios-originales) conserva resultados y alcance.
- **Resultado de cierre:** T019–T021 están cumplidas y el panel confirmó la identidad de Insight real por mTLS. La prueba no intercambió contenido ni cambió permisos; la regresión contractual comprobó que los datos y asignaciones se conservaron. T022 y SC-004 quedan cerradas para el piloto local sintético. T025 conserva sus controles separados. Un doble o un puerto abierto no sustituyen esta evidencia.

## Evidencia de cierre constitucional

T025 se completa solo con evidencia aplicable al candidato para todos los controles y con SC-004 verificado en T022. Para la ampliación, registrar también SC-005 por separado. Si falta algún resultado, informar el avance parcial sin cerrar la entrega. Referenciar pruebas existentes cuando su evidencia sea aplicable al candidato; no implementar intercambio como parte de la 003.

| Control | Evidencia esperada | Resultado y referencia |
| --- | --- | --- |
| Persistencia y recuperación | Tras reiniciar, recuperar el agente, la wiki y su configuración; comprobar que una fuente o registro de prueba sigue accesible para el usuario asignado. | **Verificado en una instancia aislada.** Se conservaron agente, asociación de la wiki y configuración (destino, identidad y revisión). El usuario asignado abrió el mismo registro y sus referencias tras reiniciar. Véase [Reinicio aislado del candidato](#reinicio-aislado-del-candidato). |
| Separación | El usuario asignado puede leer la wiki; el usuario no asignado, incluso si es administrador, no puede leer su contenido. | **Evidencia local vinculada.** La suite Rust del candidato [ejecutada en la 005](../005-wiki-rfd-insight/quickstart.md#repetición-en-los-repositorios-originales) incluyó la [regresión de administrador sin asignación](../../backend/tests/authorization_regressions.rs), que verifica la denegación sin asignación y el estado de negocio inalterado. La [prueba de persistencia](../../backend/tests/persistence.rs) confirma la lectura del registro por un usuario asignado. La prueba real de memoria denegó además la lectura sin permiso. No demuestra separación durante un intercambio mediado. |
| Trazabilidad | Un registro de prueba conserva origen, agente responsable y contexto. La evidencia no expone secretos ni contenido ajeno. | **Evidencia local vinculada.** La [prueba navegador/API de la 001](../001-sipibrain-collective-memory/quickstart.md#6-evidencia) conservó autoría, fuente y revisión. En el [piloto de la 005](../005-wiki-rfd-insight/quickstart.md#repetición-en-los-repositorios-originales), Insight escribió y recuperó la misma decisión de su wiki, en el ámbito sintético autorizado, citando la fuente y con una sola revisión comprobada. Esto acredita trazabilidad del registro probado, no un recibo de intercambio. |
| Intercambio permitido y denegado | Vincular la evidencia de producto de la 001 cuando se haya ejecutado y sea aplicable al candidato. SC-004 y los dobles no sustituyen esta evidencia. | **Verificado para el piloto local sintético (`2026-12-09`).** Por decisión formal registrada en [001/tasks.md](../001-sipibrain-collective-memory/tasks.md), el piloto directo legado sin Nexus (`001/T036`–`T038`, `T052`) fue reemplazado por el intercambio mediado vía **SIPI Nexus** (`001/T084`–`T085` / `SC-008`, `backend/tests/live_nexus.rs` **1/1 PASS** con 3 procesos reales en `127.0.0.1`: `sipibrain` + PostgreSQL 18, `sipe-sipi-nexus` y `sipe-sipi-estimador`, integrado en `main` en `5d936e9`), que demuestra entrega permitida con recibo Ed25519, denegación por credencial ajena/revocación/revisión cambiada/conversación cerrada/respuesta mixta y cero contexto en segunda conversación. Producción y datos reales siguen fuera de alcance. |
| Cambio de puerto aprobado (SC-005) | Registrar evidencia aplicable al candidato ampliado por separado respecto a SC-004. | **Verificado localmente (T030).** [Evidencia local de T026–T030](#evidencia-local-de-t026t030) y regresión `agent_onboarding_connection` (4/4) + `agent_onboarding_real_contract` (1/1) revalidadas sobre PostgreSQL 18 + pgvector en `main` (`476fed4`). |

### Reinicio aislado del candidato

**2026-11-23 — PASS de persistencia y recuperación de T025.** Se compiló sin red el árbol local de la 003/005 y se levantaron dos procesos sucesivos de LLMwiki en puertos efímeros de loopback, con la misma base SQLite temporal, un catálogo mTLS separado y datos sintéticos.

1. Antes del reinicio, la API denegó con `404` la lectura de la wiki a un programador sin asignación. Un administrador de prueba lo asignó a `pilot-insight` y guardó la configuración de conexión. El programador creó la fuente y el registro `T025-RFD-001`.
2. Se detuvo **solo** el backend de prueba y se levantó otro con la misma base. La API devolvió el mismo agente, asociación de la wiki, destino, identidad esperada y revisión, y el mismo registro con su fuente. El programador inició una sesión nueva en Chromium y abrió `T025-RFD-001` desde **My wikis → SIPI Insight**; se mostraron el texto y las referencias de origen.
3. El destino sintético no recibió conexiones. El piloto que estaba corriendo no intervino ni se reinició; se eliminaron la base y las credenciales desechables al terminar. Este resultado no prueba intercambio mediado y no cierra T025.

Ver [contrato API](contracts/agent-onboarding.md) y [reglas de estado](data-model.md).
