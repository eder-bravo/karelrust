# Motor de Karel en Rust

[Resultados recientes de ejecución, depuración y evaluación](transferencias.md)

## Cómo elegir la entrada

El perfil de aula conserva `Program`, `ValidatedProgram`, `run_fast` y `Session`. Las misiones existentes mantienen la semántica de sus límites, su JSON y los eventos pedagógicos. Para procedimientos, parámetros y código fuente, la entrada es `karel_core::language`. Los dos perfiles comparten el mundo y sus primitivas. Cada perfil tiene un despachador propio porque cobra las instrucciones de forma diferente. Dentro de cada perfil, la ejecución rápida y la depuración comparten las reglas.

El ejemplo incluido recoge tres zumbadores, llega a la cuarta columna y termina ante una pared. El archivo de salida pide revisar el mundo, la posición, la orientación, la mochila y dos contadores.

```bash
cargo build --locked --release -p karel-cli
target/release/karel-cli run fixtures/competition/recursion.pas fixtures/competition/recursion.in --expected fixtures/competition/recursion.out
target/release/karel-cli format fixtures/competition/recursion.pas java
target/release/karel-cli format fixtures/competition/recursion.pas json
```

El comando `run` acepta archivos Pascal, Java de Karel y módulos JSON v1. Sin `--expected` imprime el resultado que produciría el programa, incluidos sus errores de ejecución. Con `--expected` falla si la salida seleccionada difiere. Con `--json` imprime el informe completo. Las fuentes `.kj` y `.java` seleccionan Java. Conviene usar esas extensiones si la fuente comienza con comentarios antes de la declaración.

## Contrato del perfil de competencia

- `parse` construye un `Module` editable. `Module::compile` comprueba firmas, nombres, aridad, tipos y retornos y resuelve las llamadas antes de generar instrucciones. `compile` combina ambos pasos. `format_source` genera código canónico y adapta identificadores incompatibles con Pascal. Los comentarios y la distribución original del texto se pierden.
- El lenguaje incluye las cinco primitivas, los 18 sensores, lógica con cortocircuito, comparaciones, condiciones, repetición dinámica, ciclos, interrupción y continuación, procedimientos, recursión directa y mutua, parámetros numéricos y retornos enteros o booleanos. Admite las bibliotecas de globales y captura de estado. Los parámetros no se reasignan. El ciclo contado es `repetir` o `iterate`.
- Compilar una vez permite usar `Code::run` con distintos mundos. El código enlazado se comparte por referencia. Las llamadas usan vectores explícitos. Los enteros finitos tienen el intervalo de −999 999 999 a 999 999 999. El predecesor de cero es −1. El infinito se mantiene en incrementos y decrementos. En la vista de parámetros del depurador se representa como 2147483647.
- El contador de competencia carga acciones, saltos condicionales, saltos directos y llamadas. El límite general se revisa antes de la siguiente operación. El perfil comprueba el límite por acción después de ejecutarla. Una llamada que alcanza el límite de profundidad o memoria falla. Cada llamada ocupa como mínimo una unidad de memoria y los argumentos se cuentan por separado. Los límites de seguridad locales distinguen agotamiento de operaciones internas, valores y capturas.
- `Code::session` crea un `Debugger` con puntos de interrupción por línea, `resume`, `step_forward`, `step_backward`, `step_over`, `step_out`, consulta de pila y reinicio. La línea siguiente y la última ejecutada se consultan por separado. Cada paso reversible guarda el estado previo de los contadores, los cambios de pila y, cuando corresponde, la casilla alterada. Tanto `Debugger` como `Session` restauran estos datos directamente. El costo depende del tramo de pila afectado y del acceso a la casilla. El historial tiene dos topes simultáneos, pasos y [bytes retenidos](karel-clasico.md#historial). Con historial cero y sin puntos de interrupción, `resume` usa la ejecución rápida.
- `xml::input` lee un mundo y un programa de XML 1.0 o 1.1. Admite muros, cantidades infinitas, límites por comando, celdas seleccionadas, universo, mochila, orientación y posición. Por compatibilidad ignora montones y selectores fuera del tablero. `xml::input_strict` los rechaza. Ambos rechazan posiciones de Karel inválidas. `Case::to_xml` regenera la entrada ejecutable y agrupa las paredes contiguas por tramos. `Case::output` genera la salida y `Case::matches` compara sus campos con otra salida ignorando orden de atributos y espacios de formato. Los límites internos propios de Rust quedan fuera del XML.
- El lector limita el XML a 16 MiB y 300 000 nodos, sin DTD. Los mundos XML admiten hasta 100 000 casillas por eje. Se almacenan solo las paredes internas y las casillas con zumbadores. Se permiten hasta 1 000 000 de aristas de pared expandidas por entrada, contando también los tramos repetidos. `xml::input_from_reader` aplica el límite de bytes antes de leer el archivo completo. El formato binario MDO conserva el límite de 1 000 × 1 000.
- El programa textual admite hasta 2 000 000 de bytes, 300 000 tokens, 256 bytes por token, 48 niveles de anidamiento sintáctico y 255 parámetros por declaración. La profundidad de recursión en ejecución se controla por separado. Java admite `return();` para retornos sin valor. Pascal admite prototipos sin definición cuando el programa no los invoca.
- El puente UniFFI añade `KarelCode` y `KarelDebugger` en paralelo con `KarelSession`. Admite Pascal, Java y JSON estructurado, salida XML y ejecución con un mundo nativo. El motor funciona sin Node, red ni dependencias gráficas. El editor de retos de iOS usa el perfil de competencia con actualizaciones incrementales. Las misiones de aula mantienen su interfaz anterior.

Para leer módulos editables usá `Module::from_json`. La profundidad del JSON se comprueba antes de deserializarlo y el compilador aplica el límite del lenguaje. Para abrir un mundo JSON grande, pasá los límites de competencia a `World::from_json_with_bounds`. La lectura habitual de mundos de aula conserva el tope de 100 × 100.

### Evaluación por reglas

`karel-cli judge <mundo.in> --rules <reglas.json> <programa>...` recibe un archivo de reglas con `version: 1` y una lista `stages` que contiene las reglas de cada programa. Hay un [ejemplo para el pasillo recursivo](../fixtures/competition/recursion.rules.json). En Rust, `language::judge::judge` recibe los programas compilados y permite elegir el presupuesto de cada etapa. La CLI aplica el presupuesto del XML a cada etapa y usa el lector estricto. Descarta la entrada completa si un montón o selector queda fuera del mundo. Con `judge_owned` podés entregar el mundo inicial al juez para evitar una copia cuando las reglas de la primera fase permiten consumirlo.

Las reglas verifican posición, orientación, regreso a la pose inicial de la etapa, mochila, cantidad de zumbadores en una casilla, conservación de los montones y máximos de instrucciones, avances, giros, recogidas y depósitos. Un máximo de cero permite detectar una recogida seguida de un depósito aunque el mundo final sea idéntico.

Cada programa empieza con una pila y contadores nuevos. La siguiente etapa recibe el mundo final de la anterior, incluida la mochila. El juez devuelve el reporte y las infracciones de cada etapa ejecutada. Al encontrar un fallo de ejecución o una infracción, se detiene y la CLI termina con código 1. Los contadores quedan disponibles para criterios de puntuación específicos de cada reto.

## Verificación

Los [resultados de fuzzing y pruebas generativas](robustez-motor.md) complementan la batería fija. El generador detectó diferencias con ReKarel en el uso de `snapshot()` dentro de `iterate`. El motor conserva la semántica de observación sin alterar el contador del ciclo.

El módulo JSON conserva la interpretación histórica de `If` con la tercera lista vacía. Para representar un `else` explícito sin sentencias se añadió `IfEmptyElse`. Los lectores anteriores que solo conozcan las variantes originales necesitan actualizarse para leer esa construcción.

Se contrastó la salida de los programas de [ReKarel-TestSuite](https://github.com/kishtarn555/ReKarel-TestSuite) en la revisión `a028ee71e5b3c9c158104a8fcfa88afe6f660ed0`. Los archivos de terceros se descargan en `target`. El repositorio del proyecto solo incluye el ejemplo propio.

En la revisión de compatibilidad se comparó una solución por problema en 27 problemas del [archivo de la OMI](https://github.com/ComiteMexicanoDeInformatica/OMI-Archive/tree/7459f0de8a5c2795b56eddfde58e6c276a92007f). Los 741 casos coincidieron con ReKarel 3.1.0-beta.7 en la salida seleccionada y el número de instrucciones. En el mapa de 66 015 × 100 de *Atravesando la pared*, ambos motores agotaron la memoria de pila en la instrucción 259 998.

| Comprobación | Resultado |
| --- | ---: |
| Pruebas de Rust en desarrollo y en release | 80 por configuración |
| Soluciones Pascal originales | 134 de 134 |
| Soluciones Java originales | 134 de 134 |
| Errores de ejecución esperados en XML | 15 de 15 |
| Traducciones entre los dos dialectos, contra las mismas salidas | 268 de 268 |
| Comparaciones adicionales de salida XML y contador con @rekarel/core 3.1.0-beta.7 | 202 de 202 |
| Ruta del faro, tres reglas en 19 683 mapas del perfil de aula | 59 049 de 59 049 |

Los 283 casos originales también produjeron informes JSON idénticos entre el motor previo y el optimizado, incluidos el mundo, los contadores, la línea final, los máximos de pila y el estado de salida.

El verificador externo contrasta los archivos de salida. Los códigos de salida del ejecutable histórico y sus mensajes de consola no forman parte de esta comprobación. Las traducciones reutilizan los mismos mundos. Las pruebas de la Ruta del faro verifican el perfil de aula. Los resultados no certifican equivalencia universal ni acreditación oficial de la OMI.

```bash
cargo test --locked --workspace --all-features
cargo test --locked --release --workspace --all-features
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
cargo build --locked --release -p karel-cli
target/release/karel-cli verify faro
git clone https://github.com/kishtarn555/ReKarel-TestSuite.git target/engine/reference
git -C target/engine/reference checkout a028ee71e5b3c9c158104a8fcfa88afe6f660ed0
python3 scripts/test-rekarel.py
npm install --ignore-scripts --no-audit --no-fund --prefix target/rendimiento --save-exact @rekarel/core@3.1.0-beta.7
node scripts/check-rekarel.cjs
scripts/bench-engine.sh
```

## Revisión del depurador y los límites

Un punto de interrupción en la primera sentencia ahora detiene la ejecución antes de cobrar instrucciones. Al continuar, `resume` ejecuta la sentencia. Si un ciclo vuelve a visitarla, vuelve a detenerse. Las operaciones internas de retorno y la continuación de una expresión ya no producen pausas adicionales en esa línea.

La traducción conserva la diferencia entre invocar una función sin argumentos y leer un parámetro del mismo nombre. El impresor asigna al parámetro un nombre libre como `karel_arg_1` cuando hace falta. También se probaron 40 condiciones anidadas y 40 negaciones consecutivas en ambos dialectos. Los bloques que agrega el impresor ya no duplican la profundidad de anidamiento.

En el perfil de competencia, si una repetición de giros excede el presupuesto, el motor calcula cuántas vueltas completas caben y ejecuta paso a paso la parte donde se alcanza el límite. Si se guarda historial, conserva suficientes vueltas para restituir todos los pasos solicitados. Con puntos de interrupción activos se recorre el programa paso a paso.

### Mediciones frente a `f8aa9fd`

Comparamos dos ejecutables `release` en la misma Mac M4 Pro, alternando el orden durante 21 rondas. Usamos las mismas cargas en ambos ejecutables, incluidas las cuatro nuevas de `perf_language.rs`. La tabla presenta la mediana de 21 medianas por carga. Para Faro se agruparon las 441 muestras de ejecución. El [CSV de resultados](motor-revision.csv) recoge las 26 cargas en nanosegundos. `scripts/bench-engine.sh` ejecuta una ronda de la versión local.

| Caso | Antes | Después |
| --- | ---: | ---: |
| Repetición de giros interrumpida por el límite | 548 283 ns | 41 ns |
| Mismo programa con historial de 128 pasos | 2 785 520 ns | 2 458 ns |
| Lectura de un mundo JSON con 10 000 casillas ocupadas | 1 449 979 ns | 1 000 062 ns |
| Escritura del mismo mundo en JSON | 455 833 ns | 440 583 ns |
| 10 000 giros anidados dentro del límite | 163 ns | 163 ns |

En las dos primeras filas se pide a Karel girar 999 999 999 veces con un presupuesto de 300 001 instrucciones. Al agotarse ha realizado 100 000 giros lógicos. El cronómetro mide el cálculo del resultado con el programa ya compilado. La ventaja depende de que el cuerpo solo contenga giros. En las condiciones más comunes los cambios fueron pequeños y también hubo aumentos de tiempo, como un 2,1 % en el análisis de Pascal, un 2,0 % en la escritura XML y un 1,3 % en recursión. Los resultados son locales y no se evaluó significación estadística.

## Optimización de ejecución e historial

Comparamos el motor al inicio de esta revisión con el resultado final en una Mac con Apple M4 Pro, macOS arm64 y Rust 1.100.1. Las siete rondas alternaron el orden de los dos ejecutables en perfil `release`. Los tiempos son nanosegundos por operación. Un porcentaje negativo indica que bajó el tiempo.

El [CSV de esta revisión](motor-optimizacion.csv) contiene las 21 muestras de cada ronda de Faro y los cuartiles de cada ronda del resto de cargas. Para Faro se tomó la mediana de las 147 muestras de ejecución sin clonar el mundo. Para las demás se tomó la mediana de las siete medianas de 21 muestras. La lectura y escritura de XML operan en memoria. El script `scripts/bench-engine.sh` ejecuta una ronda del código actual.

| Carga | Antes (ns) | Después (ns) | Cambio |
| --- | ---: | ---: | ---: |
| Lectura de Pascal | 3 059 | 1 444 | -52,8 % |
| Enlace de módulo | 457 | 289 | -36,8 % |
| Lectura de XML | 2 623 | 2 588 | -1,3 % |
| Escritura de XML | 834 | 358 | -57,1 % |
| Pasillo con recursión | 299 | 198 | -33,8 % |
| 10 000 giros anidados | 159 | 149 | -6,3 % |
| 99 movimientos | 1 065 | 838 | -21,3 % |
| 1 000 iteraciones con sensores | 11 800 | 11 015 | -6,7 % |
| 1 000 pares de dejar y recoger | 18 434 | 6 459 | -65,0 % |
| Recursión de 1 000 niveles | 17 366 | 15 816 | -8,9 % |
| 1 000 llamadas con retorno | 26 452 | 20 658 | -21,9 % |
| Reanudar 1 000 giros sin historial | 11 829 | 51 | -99,6 % |
| 1 000 giros con historial | 13 930 | 13 869 | -0,4 % |
| Giros con 100 pasos atrás | 20 495 | 14 366 | -29,9 % |
| Aula con 10 000 giros en bloques | 37 514 | 39 | -99,9 % |
| Sesión con 990 paredes y 100 pasos atrás | 469 562 | 10 000 | -97,9 % |
| Sesión con 10 000 casillas ocupadas y 100 pasos atrás | 4 590 083 | 93 167 | -98,0 % |
| Par directo de recoger y dejar en mapa denso | 9 | 10 | 11,1 % |
| Par directo de dejar y recoger en mapa disperso | 11 | 11 | 0,0 % |
| Faro con si | 509 | 434 | -14,7 % |
| Faro con mientras | 608 | 501 | -17,6 % |
| Faro con 10 000 giros | 119 | 98 | -17,6 % |

### Cómo interpretar los resultados

- Las dos sesiones con mapas grandes incluyen la creación de la sesión, 200 pares de recoger y dejar, un historial de 256 pasos y 100 retrocesos. Miden el flujo completo. El historial evita copiar el mundo en cada paso y reconstruirlo al retroceder. La creación de la sesión todavía copia los montones iniciales. Las paredes se comparten hasta que alguien las edita.
- Los giros puros se calculan módulo cuatro cuando los límites permiten ejecutar el tramo. El caso en bloques repite 1 000 veces una secuencia de diez giros. Las mejoras de este caso y de reanudar sin historial son específicas de esa estructura. Cuando hay historial, la ejecución puede adelantar solo iteraciones que saldrían de la ventana reversible antes de terminar o agotar el presupuesto.
- La caché de zumbadores se utiliza durante la ejecución. Las dos pruebas directas llaman a las primitivas públicas fuera del intérprete. El par en mapa denso subió de 9 a 10 ns. La resolución de estas muestras es de 1 ns. El historial simple y la lectura XML cambiaron poco.
- El tamaño de un marco de llamada bajó de 24 a 16 bytes. Con el mismo XML y `/usr/bin/time -l`, el proceso que solo se apaga alcanzó 2 523 136 bytes de memoria residente máxima. El proceso recursivo alcanzó 3 653 632 bytes, con 64 999 llamadas aceptadas y un error de pila en la siguiente. La diferencia fue de 1,08 MiB. Es una observación del proceso completo.
- Probamos ThinLTO y ThinLTO con una unidad de generación de código en una compilación intermedia. Algunas cargas mejoraron y otras empeoraron, entre ellas las de sensores y movimiento. Conservamos el perfil estándar. Las medidas corresponden a esta Mac y no predicen los tiempos en teléfonos.

### Cambios de comportamiento verificados

- Pascal reconoce `_Foo` y `_foo` como un mismo identificador.
- `step_over` completa la comparación y el salto de una condición con una llamada antes de detenerse en la rama elegida.
- Los extremos de las paredes en XML admiten `X2` y `Y2` con mayúsculas.
- Leer una fila o columna superior a 999 999 999 devuelve `Fault::Overflow` en mundos con límites personalizados.
- `World::all_walls` conserva la firma de retorno pero ya no es `const`. `Code::op_count` y los índices de instrucciones reflejan el nuevo código compacto. Los contadores de ejecución mantienen el costo lógico de los marcadores.

### Ronda de pulido posterior (XML, `World`, compilación y bordes)

En una segunda ronda sobre la revisión `c7952f5` se optimizaron los dos puntos que habían quedado planos (`read_xml` y las operaciones directas sobre `World`), se investigó a nivel de ensamblador ARM64 el comportamiento de ThinLTO/`codegen-units = 1`, y se cerraron cinco casos borde de compatibilidad:

- **XML sin DOM (`language/xml.rs`)**: `xml::input` incorpora un lector rápido en una sola pasada sobre `&[u8]` para el subconjunto ASCII sin entidades, con respaldo automático en `roxmltree` ante prolog, BOM, comentarios, CDATA, DTD, entidades, espacios de nombres o entradas no ASCII, conservando exactamente los límites de 16 MiB y 300 000 nodos. `Case::output` usa un búfer fijo en pila y una máscara de banderas sin asignaciones por fila.
- **Mundo (`world.rs`)**: `Coord` ordena por empaquetado de 64 bits; `walls` pasa a `Option<Arc<BTreeSet<WallEdge>>>` (evita asignar y tocar contadores atómicos en mundos sin paredes, manteniendo compartición O(1) en laberintos); `try_pick_beeper` y `try_put_beeper` usan ruta directa `get_mut` y eliminan las variantes internas redundantes `*_with_limit`.
- **Veredicto sobre ThinLTO y `codegen-units = 1`**: el desensamblado ARM64 mostró que `codegen-units = 1` reúne los cuatro llamadores de `World::flush_cell` y provoca que LLVM saque `flush_cell` de `try_move` (añadiendo una llamada incondicional en cada avance), induce a `RegAllocGreedy` a mantener `self`/`code`/`budget` en registros volátiles dentro de `State::drive` (16–19 copias y derrames extra en cada `Op::Move` y `Op::Read`), e infla `parse::pascal` 2,5× al incrustar `from_pascal` y la normalización no ASCII. Aislar esos bordes con `#[cold]`/`#[inline]` recuperó sensores y avance pero regresionó *Ruta del faro* (+15 %) o `returns_1000` (+16 %). Se mantiene el perfil `release` estándar de Cargo.
- **Correcciones de compatibilidad y bordes**:
  1. En Karel Java, `return fin;` se interpreta como retorno con valor en vez de confundirse con terminadores de Pascal (`parse.rs`).
  2. Al traducir Pascal a Java (`print.rs`), las llamadas sin argumentos a `define-calculo` y `define-condicion` emiten `()` (compatible con `@rekarel/core`), conservando sin paréntesis los parámetros (incluido sombreado) y las globales como `currentRow`.
  3. `xml::input` valida `mundoDeEjecucion` sin distinguir mayúsculas (`mundodeejecucion`).
  4. `Case::to_xml` y `Case::output` escapan `\t`, `\n` y `\r` (`&#9;`, `&#10;`, `&#13;`) en atributos para preservar espacios de control en ida y vuelta XML 1.0.
  5. `parse_output` concatena texto dividido por comentarios XML y ordena hermanos con atributos iguales de forma determinista.

Mediciones A/B de esta ronda contra `c7952f5` (siete rondas alternadas en la misma sesión, Apple M4 Pro arm64, perfil `release`, medianas en ns):

| Carga | `c7952f5` (ns) | Pulido (ns) | Cambio |
| --- | ---: | ---: | ---: |
| Lectura de XML (`read_xml`) | 3 503 | 1 014 | -71,1 % |
| Escritura de XML (`write_xml`) | 492 | 114 | -76,8 % |
| 1 000 pares de dejar y recoger (`beepers_1000`) | 8 852 | 7 559 | -14,6 % |
| Par directo en mapa denso (`dense_pick_put`) | 12 | 11 | -8,3 % |
| Par directo en mapa disperso (`sparse_put_pick`) | 14 | 13 | -7,1 % |
| 99 movimientos (`move_99`) | 1 124 | 1 047 | -6,9 % |
| 1 000 iteraciones con sensores (`sensors_1000`) | 14 649 | 13 962 | -4,7 % |
| Pasillo con recursión (`corridor`) | 280 | 270 | -3,6 % |
| Aula con 10 000 giros en bloques (`wrapped_turns_10000`) | 47 | 43 | -8,5 % |
| Faro con `si` (ejecución) | 507 | 494 | -2,6 % |

## Mediciones históricas de la revisión anterior

Apple M4 Pro, macOS arm64, Rust 1.100.1, perfil release. Las cifras son medianas en nanosegundos por operación. Se alternaron los binarios en siete rondas. Para aula se agruparon 21 muestras por ronda y para competencia se tomó la mediana de las 21 muestras de cada ronda. Los archivos con las mediciones están en [motor-mediciones.csv](motor-mediciones.csv). El script reproduce las cargas de la revisión actual. Las cifras históricas corresponden a los binarios locales de esta sesión.

### Perfil de aula antes y después de los cambios

| Operación | Antes | Después |
| --- | ---: | ---: |
| Ruta del faro con si | 561 | 522 |
| Ruta del faro con mientras | 647 | 609 |
| 10 000 giros en repeticiones puras | 54 583 | 114 |

En un cuerpo compuesto solo por giros, el modo rápido calcula la orientación final módulo cuatro. Cobra los pasos equivalentes y comprueba si caben en los presupuestos. Si algún límite puede interrumpir el bloque se usa la ruta escalar. La depuración ejecuta los pasos individualmente. El tiempo del caso puro no predice el costo de recorrer un laberinto.

### Perfil de competencia durante su desarrollo

La primera columna corresponde al primer prototipo funcional de este perfil, creado durante este trabajo. Es una comparación distinta de la anterior. La ejecución incluye la clonación del mundo de prueba y excluye la compilación salvo donde se indica.

| Operación | Prototipo | Final |
| --- | ---: | ---: |
| Análisis de fuente Pascal | 8 878 | 3 030 |
| Validación y enlace | 613 | 433 |
| Lectura XML | 2 744 | 2 597 |
| Escritura XML | 843 | 853 |
| Pasillo recursivo | 301 | 305 |
| 10 000 giros en repeticiones puras | 49 875 | 170 |
| 99 avances | 1 051 | 1 054 |
| 1 000 evaluaciones con sensores | 11 800 | 11 851 |
| 1 000 ciclos de dejar y recoger | 21 308 | 18 948 |
| Recursión de 1 000 pasos más el caso base | 16 960 | 17 347 |
| 1 000 llamadas con retorno | 26 523 | 27 614 |
| Ejecución de 1 000 giros con historial | 13 708 | 14 230 |
| Misma ejecución y retroceso de 100 pasos | 31 137 | 20 745 |
| Recoger y dejar en mapa denso | 18 | 10 |
| Dejar y recoger en mapa disperso | 12 | 11 |

Las mediciones incluyen aumentos de hasta 4,1 % en las llamadas con retorno. Son diferencias observadas en esta máquina. No se evaluó significación estadística ni tiempos en teléfonos físicos.

### Memoria de la recursión

En una ejecución de consola con el mismo XML, sin historial, un programa que solo se apaga registró 2 555 904 bytes de memoria residente máxima. El programa que se llama indefinidamente sin argumentos llegó a 4 210 688 bytes. La diferencia fue de 1,58 MiB. Son mediciones del proceso completo mediante `/usr/bin/time -l` en macOS. La VM aceptó 64 999 marcos y detuvo el intento 65 000 con el error de pila previsto, sin agotar la pila nativa. El costo de una sesión interactiva depende además del tamaño del mundo y del historial.
