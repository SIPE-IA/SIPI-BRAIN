# Quickstart de validación

Contratos: [contracts/cli-people.md](contracts/cli-people.md). Datos: [data-model.md](data-model.md).

## Pruebas automatizadas

```bash
cargo test --locked --manifest-path backend/Cargo.toml --features spec001-exchange-contract
npm --prefix frontend test
```

En `sipe-sipi-nexus`: `pytest apps/agents/sipi-nexus/tests`.

## Preparar antes de aportar

1. En SIPI Brain: la empresa tiene un destino de aportes, el proyecto pertenece al cliente y la persona tiene permiso de escritura sobre la empresa.
2. En SIPI Nexus: la herramienta está registrada como `cli` y el rol de la empresa le aprobó escritura.
3. En el equipo: `~/.nexus/user.json` con el correo.

## Escenarios

| # | Acción | Resultado esperado |
|---|---|---|
| 1 | Abrir el mapa de memoria | Zonas «Agentes» y «CLIs de usuarios»; ningún CLI suelto entre los agentes |
| 2 | Aportar desde un CLI con un correo nuevo | Rechazado; el correo aparece en «Sin persona asignada» |
| 3 | Como administrador, asociar el correo | El bloque de la persona aparece con esa herramienta |
| 4 | Repetir el aporte | Aceptado; aparece en su bloque, en la empresa correcta |
| 5 | Aportar con la misma persona desde otro CLI | Un solo bloque con dos herramientas |
| 6 | Otro usuario sin permiso sobre la empresa | Ve el bloque, pero no esa empresa ni sus registros |
| 7 | Quitar la asociación | El correo vuelve a pendientes; lo aportado sigue a nombre de la persona |
