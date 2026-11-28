---
name: speckit-git-commit
description: Auto-commit changes after a Spec Kit command completes
compatibility: Requires spec-kit project structure with .specify/ directory
metadata:
  author: spec-kit-core
  source: git:commands/speckit.git.commit.md
---

# Autocommit de la spec activa

Este hook opcional requiere Git y Python 3.9 o posterior. Los puntos de entrada de PowerShell y Bash usan la misma implementación.

## Alcance

1. El evento debe estar habilitado en el archivo de configuración de Git de Spec Kit. Habilitarlo no convierte el hook opcional en obligatorio.
2. El directorio activo se toma de `SPECIFY_FEATURE_DIRECTORY` o, si no está definido, de `.specify/feature.json`. Debe ser un directorio directo `specs/<feature>` del repositorio que contenga `spec.md`. No se infiere el alcance de la rama ni se prepara el resto del proyecto.
3. Solo se incluyen archivos nuevos no ignorados, modificados o eliminados dentro de esa carpeta. Se conserva lo que ya está preparado fuera de ella. Si hay archivos preparados dentro de la spec, el hook se detiene para no reemplazar la selección del usuario.
4. Si el repositorio tiene hooks de Git que podrían intervenir al preparar o confirmar cambios, el autocommit se detiene. Usa el flujo manual del repositorio; el hook de Spec Kit no se salta esos controles.
5. Si no hay una spec activa o no hay cambios en ella, el hook no crea un commit. Un directorio inválido produce error. Los eventos de la constitución se omiten: su archivo no pertenece a una spec.

## Ejecución

- PowerShell: `.specify/extensions/git/scripts/powershell/auto-commit.ps1 <evento> [-MessageFile <archivo>]`
- Bash: `.specify/extensions/git/scripts/bash/auto-commit.sh <evento> [--message-file <archivo>]`

La configuración del proyecto usa `commit_style: conventional`. Sin mensaje explícito se genera uno convencional, por ejemplo, `docs(spec): save 005-wiki-rfd-insight after tasks`. Para personalizarlo, inspecciona solo la spec activa y guarda un asunto convencional de una línea en un archivo temporal **fuera del repositorio**. Pasa la ruta al hook; el consumidor del archivo es responsable de eliminarlo. No interpoles el mensaje en un comando de shell.

El modo heredado `fixed` ignora los mensajes generados y usa el mensaje configurado. Ejecutar este hook puede crear un commit: no lo invoques cuando el usuario haya pedido trabajar sin commits.
