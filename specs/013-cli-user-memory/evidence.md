# Evidencia de la especificación 013 (2026-12-11)

## Pruebas automatizadas

| Comprobación | Resultado |
|---|---|
| Backend, suite completa | 170 pasan, 0 fallan (antes de la última corrección) |
| Backend, `cli_people` y `nexus_contributions` tras la última corrección | 3 y 4 pasan |
| Frontend: tipos, pruebas y build | sin errores; 56 pasan |
| SIPI Nexus: `pytest apps/agents/sipi-nexus/tests` y `ruff` | 265 pasan; sin avisos |
| SC-001: 10 personas con 4 herramientas | 10 bloques en 29 ms |
| SC-003: usuario sin permiso | no ve empresas ni registros ajenos (`cli_people.rs`) |

## En vivo (entorno local)

- Migración `0011` aplicada con `init-db`.
- El mapa muestra «Agentes» (SIPI Insight) y «CLIs de usuarios» con un bloque «kevin»: 2 empresas y 5 registros, con herramienta y fecha. La herramienta de esos aportes antiguos aparece como ausente porque no está en el registro.

## Pendiente

- Recorrer en vivo los escenarios 2 a 7 de `quickstart.md` (aporte real desde un CLI y asignación del correo); están cubiertos solo por pruebas automatizadas.
- SC-002 y SC-004 (tiempos medidos con personas).
- Los cambios de SIPI Nexus están sin confirmar en su repositorio.
