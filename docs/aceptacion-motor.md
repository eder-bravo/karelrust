# Criterios de cierre del motor

Se fijan antes de la campaña. El alcance incluye todo el código de producción de karel-core y sus contratos públicos desde CLI y UniFFI. Una medición faltante deja el criterio abierto.

- Conformidad del 100 % con el perfil documentado en motor-competencia.md y el perfil de aula. Cada regla requiere una prueba trazable.
- Cobertura del núcleo de al menos 95 % de líneas y 90 % de ramas. Se documentan las exclusiones y los límites de instrumentación.
- Mutación del núcleo con al menos 90 % de detección entre mutantes relevantes. Cada superviviente requiere revisión. Los errores de compilación y tiempos agotados se separan.
- Diez millones de entradas adicionales entre los cuatro objetivos de fuzzing sin fallos reproducibles.
- Cien mil programas diferenciales sin divergencias nuevas sin explicar. Las capturas históricas se verifican por separado.
- Informes idénticos entre arquitecturas. Dos sistemas ARM64 no cuentan como dos arquitecturas.
- Memoria sin fugas detectadas ni crecimiento sostenido injustificado, incluidos equipos físicos.
- Rendimiento frente a la copia local inicial, con 25 rondas pareadas aleatorias. Se investiga toda subida de mediana superior al 3 % con prueba de signo bilateral significativa al 5 % corregida por Holm entre los 35 casos. El umbral del 3 % es provisional y se informan también los cambios menores.
- Sin deuda crítica o alta pendiente. Se consideran altas la corrupción de estado, un fallo de ejecución reproducible en entradas admitidas o un veredicto incorrecto.
- Cliente externo capaz de ejercer todas las capacidades clásicas, desde entrada hasta veredicto.
- Revisión independiente de implementación y evidencias sin asumir las conclusiones del autor.

## Dictamen de la revisión

Quedan la medición en un Android físico y el cotejo exhaustivo de las reglas. Un segundo agente revisó el núcleo y las primeras mediciones de forma independiente. La revisión automatizada no incluye un dictamen humano externo. Los números corresponden al árbol local durante la auditoría. Incluía cambios previos sobre `efbee2e`. El archivo local `target/audit/before.tgz` guarda la entrada a la revisión y `target/audit/base` conserva los ejecutables de referencia.

### Fallo reproducido y corregido

Con una pila de 512 KiB y un árbol de 20 000 niveles, la validación podía devolver un error y el destructor recursivo abortar el proceso antes de entregar ese error al cliente. Se reprodujo en modo optimizado para sentencias, condiciones y expresiones de módulos. Los tres reproductores terminaron con éxito tras la corrección. El núcleo ahora libera iterativamente los programas de aula y los módulos rechazados que recibe en propiedad. La prueba `rejection_of_deep_owned_trees_on_small_thread_stack` incluye también condiciones binarias y el límite de profundidad.

La configuración de aula admite hasta 256 niveles de condiciones incluso si el cliente solicita más. El valor predeterminado sigue en 16. La razón es que los eventos de depuración contienen condiciones que se clonan y destruyen recursivamente. Los clientes Rust siguen siendo responsables de sus árboles sin validar, incluidos los que conservan al llamar métodos por referencia. Este límite es distinto de la recursión de procedimientos de Karel.

### Revisión independiente automatizada

El segundo agente reprodujo tres fallos y una variante de exportación. Volvió a ejecutar los tres casos originales con los cambios y verificó los controles de XML, Pascal y Java. La variante adicional quedó cubierta por una prueba de regresión de la batería final.

| Hallazgo | Corrección y prueba en acceptance.rs |
| --- | --- |
| Un atributo XML con prefijo podía ocultar un resultado incorrecto con el mismo nombre local. | La lectura de resultados rechaza elementos y atributos con espacio de nombres. La entrada rechaza atributos calificados y conserva los espacios de nombres por defecto de los mundos anteriores. Ver `qualified_names_cannot_shadow_a_verdict_or_a_world_attribute`. |
| Al pasar de Java a Pascal, la minúscula de İ podía convertirse en un identificador inválido. | Se valida el identificador normalizado y se reserva un alias válido. Ver `printable_sources_with_unicode_and_heavy_indentation`. |
| La sangría de 16 000 acciones en 35 niveles podía producir un archivo superior a 2 MB. | Se compacta la sangría preservando las líneas. Se verifican el límite exacto de 2 000 000 bytes y el error al excederlo incluso tras compactar. |
| 75 000 acciones Pascal producían demasiado código léxico en Java aunque cupiera en bytes. | `format_source` y el nuevo `CheckedModule::try_render` comprueban que el resultado compile en destino. Ver `java_token_limit_applies_when_exporting_large_pascal_programs`. |

La exportación comprobada añade una compilación al guardar el archivo. UniFFI usa esa modalidad. Para previsualizar texto se conserva `CheckedModule::render`, que puede producir texto no importable si se exceden los límites. El tiempo de esa nueva comprobación de exportación no forma parte de los 35 casos de velocidad de ejecución.

### Evidencia de corrección

| Comprobación | Resultado y alcance |
| --- | --- |
| Pruebas del workspace | 155 en desarrollo y 155 en release, sin fallos. Formato y Clippy con advertencias como errores pasaron. |
| Cobertura de producción | [4 777 de 4 901 líneas (97,47 %) y 1 288 de 1 396 ramas (92,26 %)](cobertura-auditoria.csv). El objetivo es global. En ramas quedan por debajo de 90 % el validador, la VM de aula y la máquina de competencia. |
| Mutación | [2 279 mutantes](mutaciones-auditoria.csv). Se detectaron 1 911, sobrevivieron 140, 204 no compilaron y 24 agotaron el tiempo. Detección conservadora del 92,10 % sobre 2 075 compilables. |
| Referencias externas | 551 casos y traducciones, 202 comparaciones fijas y 100 000 generadas sin capturas, todos coincidentes. Semillas de 12 501 a 112 500. |
| Capturas | 9 686 de 10 000 coincidieron. Las [314 discrepancias](diferencias-capturas.csv) conservaron las siete columnas históricas. El contador de iteración se mantiene al capturar. |
| Modelo formal | Lean y Rust coincidieron en 36 844 vectores. [Alcance de las demostraciones](verificacion-motor.md). La comparación de vectores cubre una muestra finita. |
| Cliente externo | [Cliente Rust](../scripts/consumer/main.rs) compilado fuera del workspace. 4 096 informes idénticos byte a byte en ARM64 y x86_64 mediante Rosetta sobre la misma Mac. Queda pendiente corroborar en otro procesador físico. |
| Integración | Swift y Kotlin completaron 1 000 ciclos cada uno en macOS. El recorrido de integración pasó. Se compilaron los destinos Android e iOS Simulator ARM64. |
| Memoria | [85 muestras de 500 000 ciclos](memoria-auditoria.csv) en macOS. Medianas de 2 832 KiB en las ventanas de 20 muestras iniciales y finales, omitiendo cinco de arranque. En otros 10 000 ciclos, leaks indicó cero fugas y advirtió que el proceso tenía restricciones de inspección. |
| Móvil | 50 000 ciclos de `classic_stress` por plataforma en emulador Android y simulador iOS. En un iPhone físico se completaron otros 3 000 000 de ciclos desde Swift por UniFFI. |

### Memoria en iPhone físico

Se ejecutó [PhoneStress.swift](../apps/apple/tests/PhoneStress.swift) en un iPhone ARM64 `iPhone14,4` con iOS 27.2.1. El ejecutable de prueba usa Swift y Rust optimizados y las mismas funciones UniFFI que consume la app. En cada ciclo carga y guarda un mundo XML, compila el pasillo recursivo en Pascal, verifica el resultado esperado, pausa en un punto de interrupción, reanuda, retrocede y vuelve a ejecutar desde el inicio. También comprueba el tope de 512 bytes de historial y la igualdad del resultado tras reiniciar. Ambas ejecuciones finalizaron con código 0.

| Corrida | Tiempo | Muestras | Memoria residente máxima | Huella física máxima |
| --- | ---: | ---: | ---: | ---: |
| 500 000 ciclos | 19,64 s | 51 | 31,05 MiB | 7,16 MiB |
| 2 500 000 ciclos | 112,70 s | 251 | 30,67 MiB | 7,06 MiB |

Se registraron ambas medidas desde el propio proceso con `TASK_VM_INFO` al inicio y cada 10 000 ciclos. En la corrida larga, la mediana de memoria residente fue de 30,44 MiB entre los ciclos 100 000 y 290 000, y de 30,33 MiB en las últimas 20 muestras. La huella física pasó de 6,83 a 6,69 MiB entre esas ventanas. Las mediciones corresponden al proceso que ejecuta el motor por UniFFI con ese pasillo y ese límite de historial. [Muestras originales del iPhone](memoria-iphone-auditoria.csv)

La app instalada también completó una reproducción de Predice en el tablero de 4 × 3. La pantalla de resultado mostró cuatro zumbadores en la mochila y señaló el que quedó en (4, 1).

### Trazabilidad de la batería

| Regla o interfaz | Evidencia directa |
| --- | --- |
| Coordenadas, muros, zumbadores, límites de aula y parada | [core_tests.rs](../crates/karel-core/tests/core_tests.rs), [contratos](../crates/karel-core/tests/contracts.rs), [sensores](../crates/karel-core/tests/internal/world.rs) |
| Tipos, parámetros, recursión, retornos, bucles, cortocircuito y contadores | [language.rs](../crates/karel-core/tests/language.rs), [oráculo independiente](../crates/karel-core/tests/support/oracle.rs) |
| Reversibilidad, equivalencia observada, capturas, ramas vacías y límites | [generated.rs](../crates/karel-core/tests/generated.rs), [estabilidad](../crates/karel-core/tests/stability.rs), [historial](../crates/karel-core/src/history.rs) |
| XML, MDO, KEC, veredictos, profundidad, cortes de operaciones, puntos de interrupción | [aceptación](../crates/karel-core/tests/acceptance.rs), [lector XML](../crates/karel-core/tests/internal/xml.rs), [máquina](../crates/karel-core/tests/internal/machine.rs) |
| Interfaz exterior, conversiones y evaluación | [UniFFI](../crates/karel-ffi/tests/source.rs), [cliente externo](../scripts/test-consumer.sh), [puentes](../scripts/test-bridge.sh) |

La [matriz de 63 comprobaciones](reglas-auditoria.csv) identifica la función, el archivo y la línea para cada caso. Sigue pendiente cotejar su exhaustividad con cada cláusula de los dos perfiles. Los ensayos no detectaron otra corrupción de estado o veredicto incorrecto en el alcance medido.

### Interpretación de cobertura y mutaciones

LLVM nightly instrumentó las pruebas de biblioteca e integración del workspace. Se cuentan los archivos de producción de karel-core y se descuentan los módulos finales de pruebas. El cálculo usa los totales de LLVM y atribuye conservadoramente todos los faltantes a producción. Los ejemplos, los otros paquetes y las pruebas externas quedan fuera del denominador.

Se utilizó cargo-mutants 27.1.0 con una copia temporal y un binario de pruebas que incluye los módulos de integración. Se dividió por archivos y se repitieron candidatos supervivientes y nuevos después de añadir pruebas. Se mantuvo una entrada por ubicación y sustitución del inventario final. Los resultados previos se trasladaron al cambiar la numeración de líneas intactas. Los sitios nuevos se volvieron a mutar. Una detección exige la falla de una prueba con el cambio introducido. La campaña fue incremental. Los tiempos de espera se ampliaron de 8 a 30 segundos en las repeticiones. Algunas repeticiones omitieron el caso voluminoso de 300 000 nodos XML. Se conservó la detección de la suite completa cuando esa prueba era decisiva.

El CSV registra la revisión por familia de cada superviviente. Los casos de máscaras disjuntas y aritmética modular tienen explicaciones directas. Quedan candidatos en selección de rutas rápidas, reservas de memoria, límites extremos y lectura alternativa de XML. Ninguno se descontó por considerarlo equivalente. Los tiempos agotados se incluyeron en el denominador sin crédito. Una repetición limpia con toda la batería puede producir otras cifras.

### Repaso de mutaciones pendientes

Se volvieron a ejecutar 136 mutaciones que habían sobrevivido o agotado el tiempo. El filtro también alcanzó tres mutaciones previamente detectadas. La revisión incluye los límites de la VM, la traducción, el veredicto XML y el historial. Se probó tanto el límite exacto de 16 MiB como el siguiente byte, una llamada Pascal antes de `fin` o `sino`, un retorno ilegal y la reversa tras reducir el historial. Se volvió a ejercitar la reserva de un registro y su pila con el límite exacto de bytes.

La batería detectó seis cambios adicionales. Cuatro pasaron de tiempo agotado a una prueba que falla explícitamente. Dos habían sobrevivido. Los 24 tiempos agotados restantes siguen en el denominador. Entre los supervivientes quedan cambios que alteran el costo o recurren a una ruta alternativa. Los resultados de esas mutaciones no se reclasificaron como equivalentes para aumentar el índice.

Una prueba adicional detectó cinco cambios que desvían XML de uso habitual hacia el lector alternativo o pierden su nombre de programa. Usa un nombre distinto al predeterminado y verifica el resultado directamente en la ruta rápida.

Este repaso cambió pruebas del motor. Los 35 resultados de rendimiento corresponden al mismo código de producción y se conservan.

### Campaña generativa sobre el motor corregido

Se completaron 10 millones de ejecuciones de libFuzzer sin fallos registrados. Cada objetivo recibió 2 500 000 ejecuciones. La VM se dividió en cinco procesos de 500 000. Se usaron semillas 91375 a 91379 para la VM y 91375 para código fuente, JSON y XML, con longitud máxima de 4 096 bytes, tiempo límite de 10 segundos por entrada y tope RSS de 2 048 MiB por proceso. El contador incluye entradas repetidas. Los corpus locales evolucionan, por lo que la misma semilla puede explorar otras rutas.

### Cómo repetir la revisión

Usá el toolchain fijado en el repositorio, Rust nightly con llvm-tools-preview y cargo-fuzz, cargo-mutants 27.1.0 y las dependencias de [las pruebas diferenciales](robustez-motor.md). El cliente de dos arquitecturas requiere ambos destinos de macOS instalados y Rosetta en Apple Silicon. El modo por defecto de mutación ejecuta toda la suite sin el filtro de volumen.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo test --locked --workspace --all-features --release
scripts/coverage-engine.sh
scripts/mutate-engine.sh
scripts/audit-campaign.sh
python3 scripts/check-snapshots.py
scripts/verify-lean.sh
cargo build --locked --release -p karel-cli
python3 scripts/test-rekarel.py
node scripts/check-rekarel.cjs
target/release/karel-cli verify faro
scripts/test-consumer.sh
scripts/test-bridge.sh
cargo run --release --locked -p karel-ffi --example classic_stress -- 500000
leaks --atExit -- target/release/examples/classic_stress 10000
```

### Rendimiento antes de los hallazgos del segundo agente

Se compararon binarios optimizados en la misma Mac. El orden de cada par se sorteó con la semilla 81073. Se usó el cambio porcentual entre medianas y una prueba bilateral exacta de signos por caso, excluyendo empates. Se corrigieron las 35 comparaciones con Holm. Una señal de regresión exige un aumento superior al 3 % y un valor ajustado inferior a 0,05. En esta revisión ningún caso cumplió ambas condiciones.

| Caso | Antes y después en ns, 25 rondas | Cambio | Cambio en otras 50 rondas |
| --- | ---: | ---: | ---: |
| Pasillo recursivo | 186 → 188 | +1,08 % | 0,00 % |
| Recursión de 1 000 niveles | 10 357 → 10 325 | −0,31 % | −0,31 % |
| 1 000 retornos | 15 403 → 15 791 | +2,52 % | +0,19 % |
| Enlazado de módulo | 310 → 330 | +6,45 % | +5,36 % |
| Recoger y dejar en mapa denso | 9 → 9 | 0,00 % | +12,50 % |
| 10 000 giros de competencia | 121 → 121 | 0,00 % | +1,75 % |

Los [resultados primarios](rendimiento-auditoria.csv) y sus [875 pares](pares-auditoria.csv) se conservaron íntegros. El aumento en enlazado motivó una [confirmación exploratoria](rendimiento-confirmacion.csv) con [1 750 pares](pares-confirmacion.csv) y semilla 81074. En ese segundo ensayo, el enlazado pasó de 308 a 324,5 ns con p ajustada de 0,2303. La diferencia en mapa denso fue de 8 a 9 ns, con p ajustada de 1 y resolución de enteros en ns. Una prueba sin significación no demuestra que los tiempos sean equivalentes. Las mejoras de historial y retroceso se pueden consultar junto con el resto de los cambios en ambos CSV.

En cada copia compilá los tres ejemplos con el mismo perfil. Guardá los ejecutables en las carpetas de referencia y candidata antes de comparar. Los ejemplos se llaman `perf_language`, `perf_classroom` y `wall_cost`.

```sh
cargo build --locked --release -p karel-core --example perf_language --example perf_classroom --example wall_cost
python3 scripts/compare-engine.py target/audit/base target/audit/final --classroom --rounds 25 --seed 81073 --pairs target/audit/pares.csv > target/audit/rendimiento.csv
```

Para investigar el costo de enlazado también se ejecutó [long_link](../crates/karel-core/examples/long_link.rs) en procesos aislados. En cada proceso se descartó una ronda de calentamiento y se tomó la mediana de 11 lotes de 25 000 compilaciones de un módulo ya analizado. La [primera comparación aislada](enlace-aislado.csv) dio 315 frente a 329 ns en 50 pares, p bilateral de 0,0021 sin ajuste. Es una comprobación exploratoria motivada por el resultado anterior. Se probaron tres variantes de compilación en copias temporales y se seleccionó sugerir a Rust la expansión en línea de las comprobaciones de profundidad y tipo del enlazador. Los límites y la evaluación de las instrucciones se conservaron.

### Correcciones tras medir el enlazado

Tras la revisión independiente, una [medición intermedia](rendimiento-intermedio.csv) con [875 pares](pares-intermedio.csv) y semilla 81076 detectó una regresión en 1 000 retornos. Pasaron de 14 923 a 16 707 ns, un 11,95 % más con p ajustada de 0,000054. El [enlazado aislado intermedio](enlace-intermedio.csv) pasó de 311 a 317 ns. Esta versión se descartó.

La versión candidata reconoce funciones cuyo cuerpo completo carga un parámetro, calcula un incremento o decremento y devuelve el valor. La ejecución rápida conserva los cargos de la llamada, el máximo de pila y la memoria. Si faltan recursos o falla la aritmética, la ruta habitual conserva la línea exacta. El depurador sigue entrando en la función. Después de un avance exitoso también se puede ejecutar el salto incondicional siguiente si está dentro del presupuesto y carece de marcador de sentencia propio. Las pruebas de regresión ejercitan cada punto de interrupción por presupuesto. El segundo agente contrastó 27 864 ejecuciones de esas rutas sin encontrar discrepancias.

El analizador también acepta ahora comentarios y espacios después del token número 300 000. El siguiente token real sí provoca el error. La campaña adicional de código fuente posterior a este cambio completó cinco lotes de 500 000 ejecuciones con semillas 91502 a 91506.

### Resultado de rendimiento tras las correcciones

La [comparación final](rendimiento-final.csv) incluye [1 750 pares](pares-final.csv) en 50 rondas independientes del proceso de selección, semilla 81078. Se usaron los binarios iniciales de la auditoría como referencia, con Rust 1.100.1 en la misma Mac. Ninguno de los 35 casos superó simultáneamente el umbral de deterioro del 3 % y el criterio de significación. La [medición aislada del enlazado](enlace-final.csv), semilla 81079, pasó de 327 a 316 ns, p bilateral de 0,0854.

| Caso | Referencia en ns | Final en ns | Cambio |
| --- | ---: | ---: | ---: |
| 1 000 retornos | 15 057 | 12 478 | −17,13 % |
| Pasillo recursivo | 187 | 187 | 0,00 % |
| Recursión de 1 000 niveles | 10 308 | 10 427 | +1,15 % |
| 99 avances | 611 | 578 | −5,40 % |
| Navegación en mapa vacío de lado 7 | 78 345,5 | 59 920 | −23,52 % |
| Enlazado | 307,5 | 290 | −5,69 % |
| 10 000 giros en una secuencia | 33 | 35 | +6,06 % |

La recursión profunda aumentó 119 ns con p ajustada de 0,0073, una variación medible dentro de la tolerancia. El aumento de 2 ns en giros tuvo p ajustada de 1. Los otros aumentos fueron de 0,21 % en zumbadores y 0,12 % en historial. Las seis mediciones de navegación bajaron entre 16,11 y 23,52 %. Son observaciones locales. El compilador, el equipo y la disposición del binario pueden cambiar los resultados.

Para repetir esta comparación usá el comando anterior de compare-engine.py con la carpeta de los ejecutables finales, 50 rondas y la semilla 81078. La carpeta local de esta ejecución es `target/audit/frozen`.

### Integridad de la evidencia

Ejecutá `python3 scripts/verify-audit.py` en la copia auditada. El script compara los archivos con el [inventario de huellas](auditoria.sha256), comprueba los totales de cobertura y mutación y recalcula las medianas, conteos, pruebas de signos y ajustes de Holm de las tablas principales. Las huellas identifican el contenido local y ayudan a detectar mediciones desactualizadas. El verificador no sustituye volver a ejecutar las pruebas ni certifica quién generó la evidencia.

La exportación validada se comprobó mediante la batería Rust, la CLI y el puente. Los generadores de fuzzing y comparación diferencial usan los puntos de entrada internos, incluida la previsualización, y no ejercitan directamente la nueva validación de exportación. Se conservaron las campañas sobre esas rutas sin cambios.
