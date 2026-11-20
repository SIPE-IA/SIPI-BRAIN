# SIPI-BRAIN

## Desarrollo local en Windows

Estos comandos de desarrollo están soportados en Windows. El soporte para Unix queda pendiente.

Desde la raíz del worktree, ejecuta `make install` una vez y luego
`make dev`. Abre http://127.0.0.1:5173; Vite envía las solicitudes de API al
backend en el puerto 8080. Los cambios de Vue se recargan automáticamente; para
cambios en Rust, usa `make restart`.

`make dev` y `make restart` permanecen en primer plano. Para detenerlos,
usa Ctrl+C o ejecuta `make stop` en otra terminal desde el mismo worktree.
Si hay una compilación en curso, `make stop` deja que termine sin arrancar
los servicios.
Todos usan los mismos puertos, así que antes de cambiar de worktree detén
el entorno anterior. Si lo arrancaste manualmente, detenlo en su terminal:
`make stop` no detiene procesos ajenos a este Makefile ni a este worktree.
`make status` muestra si los puertos están disponibles.

Cada worktree usa su propia base de datos local en `.make-dev/data`, salvo que
definas explícitamente `SIPIBRAIN_DATA_DIR`. No se importa la base existente:
para entrar con el nuevo entorno, crea su admin una vez en PowerShell:

```powershell
$env:SIPIBRAIN_DATA_DIR = Join-Path $PWD '.make-dev/data'
cargo run --locked --manifest-path backend/Cargo.toml -- bootstrap-admin
```

`make stop`, `make restart` y `make clean` no borran la base de datos.

Con el puerto 5173 libre, ejecuta `node --test scripts/dev.test.mjs` para
comprobar el aislamiento de `make stop` sin usar el backend ni SQLite.
