# ¿Qué tan listo está el motor para una aplicación clásica?

Para implementar un editor con código fuente usá `karel_core::language` o `KarelCode` en Swift y Kotlin. El perfil de aula tiene otro conjunto de instrucciones y otro sistema de conteo. Las pantallas actuales siguen usando ese perfil.

## Recorrido comprobado

1. Abrí el XML de un ejercicio con `open_world_xml`. El documento editable contiene el mundo, los nombres, la versión, los límites, los campos que se evalúan y las celdas seleccionadas. También podés construir el registro directamente.
2. Editá la posición, la orientación, los zumbadores, la mochila y los muros. Las coordenadas empiezan en 1. Los muros internos se representan por la arista norte o este de una celda. El perímetro es implícito.
3. Guardá con `save_world_xml`. Se vuelve a leer el resultado antes de entregarlo para detectar pérdida de ajustes. Los límites locales de operaciones, valores y capturas no se guardan en XML. Si los cambiás, guardalos en la configuración de la app y usá los valores predeterminados para exportar.
4. Compilá con `KarelCode::new` en Pascal o Java de Karel. Conservá el texto original por separado. La traducción de dialectos genera código canónico y pierde comentarios y formato.
5. Creá una sesión con `debug_world` o `debug_xml`. Para una interfaz interactiva usá tandas pequeñas de `run_steps` y consultá `paused_at_breakpoint` y el estado del informe entre tandas. Para pausar, dejá de solicitar tandas. `resume` sigue siendo síncrono. La cota de pasos no garantiza una latencia de reloj.
6. Usá `can_step_backward` antes de retroceder. `reset` restaura el mundo inicial. `replace_world` valida el cambio antes de reiniciar y descarta el historial cuando lo acepta. Conserva el programa, los límites y los puntos de interrupción. Si cambiás los límites, creá otra sesión.
7. `run_xml` produce la salida y `matches_xml` compara el resultado con un archivo esperado. La comparación utiliza los campos que pide la entrada. No implica corrección en otros mapas.

El perfil de código fuente acepta hasta 1 000 × 1 000 tanto en XML como desde los registros nativos. Aula y la lectura genérica de `World` por JSON conservan el límite predeterminado de 100 × 100. El JSON del informe representa el resultado de ejecución. Usá el documento XML para persistir mundos grandes.

## Historial

Al crear la sesión elegís un máximo de pasos. El segundo límite es de 8 MiB por sesión y se ajusta con `set_history_byte_limit`. Podés consultar `history_byte_limit` y `history_bytes` en aula y en el depurador de código fuente, también desde UniFFI. El valor cero desactiva el retroceso. Al bajar el tope se descartan primero los pasos más antiguos. Si un paso entero supera el límite se pierde la posibilidad de retroceder a través de él. Al reiniciar se libera la memoria del historial y se conserva el tope configurado.

El cálculo incluye las capacidades de ambas colas, las partes guardadas de la pila y las condiciones compuestas que pertenecen a los eventos de aula. Quedan fuera la sobrecarga del asignador, las asignaciones transitorias, el mapa, el código, las capturas y la pila activa. El límite se aplica por sesión. Si retenés varias sesiones, sus consumos se suman.

## Archivos anteriores

- Para conservar las metas al editar, usá `open_legacy` y `save_legacy`. El documento contiene el mundo y un JSON con reglas. Desde Rust también podés usar [legacy](../crates/karel-core/src/language/legacy.rs) directamente. La escritura normaliza los muros y conserva el significado de los datos admitidos. El archivo puede cambiar de tamaño.
- Para evaluar, llamá a `KarelCode::matches_legacy`. Se comprueban ejecución correcta, límites de acciones e instrucciones, posición, orientación y cantidades en las casillas elegidas. Si faltan metas finales, terminar dentro de los límites puede bastar. Elegí metas explícitas para calificar. El evaluador interpreta los máximos de mochila y casilla desde el estado inicial y después de cada paso. Un máximo de 65 535 se interpreta como ilimitado. La ruta con estos controles puede ser más lenta.
- Para abrir en un editor XML, usá `import_world_mdo`. Esta proyección conserva los selectores de salida y descarta los valores objetivo. Rechaza los máximos de zumbadores que el XML de entrada no representa. Conservá el KEC si querés calificar. El par [apagón](https://github.com/omegaup/karel.js/tree/main/test/mdokec) se contrastó con su XML de referencia.
- Los conteos finitos de zumbadores llegan a 65 534, ya que 65 535 representa infinito. Se rechazan orientaciones inválidas, metas fuera del mundo, pilas duplicadas y cantidades sin representación. Hay un máximo de 65 535 registros por lista. No se ha comprobado cada variante histórica.

Referencias del formato binario en [KarelWorldManager](https://github.com/duenez/KarelArena/blob/3ce4869d13051ec6a21ac6e2f04f970d7dde6c6a/src/application/karel/KarelWorldManager.java), [KarelKECManager](https://github.com/duenez/KarelArena/blob/3ce4869d13051ec6a21ac6e2f04f970d7dde6c6a/src/application/karel/KarelKECManager.java) y el [conversor de omegaUp](https://github.com/omegaup/karel/blob/bab7453ef060d229a4bdbee9f7de4f0776881107/karel_mdo_convert.py).

## Pruebas y alcance

- [Las pruebas nativas](../crates/karel-core/tests/stability.rs) recorren 128 presupuestos de memoria en ambos perfiles, comparan los 18 sensores y prueban límites de zumbadores que se exceden temporalmente. [Las pruebas del puente](../crates/karel-ffi/tests/source.rs) cubren edición, reapertura, traducción, puntos de interrupción, evaluación y archivos truncados.
- [test-bridge.sh](../scripts/test-bridge.sh) genera los enlaces de Swift y Kotlin en macOS. Usa Swift, JDK 17 y las bibliotecas de Gradle 9.2.0 de la caché de Android. Ambos clientes procesaron el archivo binario, completaron 1 000 ciclos por lenguaje y produjeron un primer informe JSON idéntico.
- [classic_stress](../crates/karel-ffi/examples/classic_stress.rs) completó 50 000 ciclos en cada entorno ARM64, macOS, simulador iOS 18.6 y emulador Android 36.1. Usa un pasillo pequeño, historial de 16 pasos y 512 bytes. El proceso en macOS alcanzó 2 949 120 bytes de memoria residente. En una corrida aparte de 10 000 ciclos, `leaks` indicó cero bytes perdidos y advirtió sobre el acceso restringido al proceso. El [ensayo por Swift y UniFFI en iPhone físico](aceptacion-motor.md#memoria-en-iphone-físico) completó 3 000 000 de ciclos. Queda medir en un Android físico.
- La [medición anterior](medicion-clasico.csv) se conserva como referencia histórica. Consultá la [comparación actual](medicion-estabilidad.csv) para esta revisión.
