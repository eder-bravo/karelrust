# Verificación y rendimiento del motor

## Dos caminos para ejecutar el mismo programa

El [intérprete de referencia](../crates/karel-core/tests/support/oracle.rs) recorre el árbol validado directamente. Resuelve las funciones por nombre, recorre los ciclos una vuelta a la vez y consulta el conjunto ordenado de muros. La máquina virtual ejecuta instrucciones compiladas, agrupa giros y puede consultar un índice de bits. Ambos comparten el analizador, el modelo de mundo y parte de las primitivas. Un error común a esas piezas podría pasar inadvertido.

El [adaptador diferencial](../crates/karel-core/examples/differential.rs) compara posición, orientación, mochila, tablero, terminación, acciones, instrucciones, máximos de pila y memoria y capturas. La numeración de líneas, los pasos pedagógicos y las operaciones internas dependen de la compilación. Para esos datos contrasto la ejecución rápida con el depurador. El intérprete de prueba admite hasta 10 000 instrucciones y 24 llamadas anidadas en los programas pequeños del generador. Exceder esas cotas hace fallar la comparación. Las aplicaciones siguen usando la máquina iterativa.

Las [pruebas de contrato](../crates/karel-core/tests/contracts.rs) incluyen 100 mapas de navegación generados, muros vistos desde ambas celdas, edición de copias, lectura y escritura JSON, transferencias con infinito, errores atómicos y límites alrededor de una repetición de giros.

```bash
cargo test --locked -p karel-core --test contracts
```

## Qué demuestra Lean

Lean 4.19 comprueba 24 teoremas en [Rotation.lean](../verification/Rotation.lean), [Engine.lean](../verification/Engine.lean), [Compiler.lean](../verification/Compiler.lean) y [Transfers.lean](../verification/Transfers.lean).

| Parte del modelo | Propiedad demostrada |
| --- | --- |
| Giros | Periodicidad de cuatro, equivalencia del resto módulo cuatro y respeto de los tres presupuestos para lotes con al menos un giro por vuelta. |
| Movimiento | Un paso válido permanece dentro del mundo y permite volver por la misma arista. Cualquier secuencia finita de intentos conserva una posición válida si cada rechazo deja al robot en su celda. |
| Índice de muros | Dos aristas canónicas distintas tienen ubicaciones distintas. Cada índice cabe en el arreglo de palabras de 64 bits. |
| Zumbadores | Un error conserva ambos depósitos. Se preserva el infinito y cualquier secuencia finita de recogidas y entregas en una celda conserva el total finito. |
| Transferencias por lotes | Si hay suficientes zumbadores y espacio, moverlos de uno en uno equivale a restar y sumar el total. Tres cotas justifican el consumo de acciones, instrucciones y operaciones en ciclos contados, ciclos con sensor y pares de acciones inversas. |
| Pila de llamadas | Cada llamada admitida respeta profundidad, memoria y argumentos. Su retorno inmediato recupera la pila anterior. La memoria del modelo coincide con la suma de los costos de los marcos para cualquier secuencia finita de llamadas y retornos. |
| Lectura y salto | Para toda pila, valor leído y destino, la ejecución combinada da el mismo resultado que los dos pasos separados, incluidos los límites de valores y operaciones. El desplazamiento corto, si se usa, conserva el destino absoluto del salto. |
| Condiciones | Para árboles arbitrarios de sensores puros con negación, conjunción y disyunción, la traducción a saltos conserva el destino y la secuencia exacta de lecturas. Se modelan continuaciones, sin desplazamientos físicos, costos ni llamadas con efectos. |
| Parámetros | Para un operador unario que devuelve un entero o falla, combinar la lectura y la operación conserva el resultado observable y la posición del error del modelo. |

La prueba de lectura y salto comienza después de los controles comunes de entrada y supone una lectura exitosa seguida inmediatamente por un salto condicional sin marca de sentencia. El depurador mantiene el recorrido original. En Rust se comparan los informes completos de ambas rutas en 36 400 combinaciones de programa, orientación y presupuestos.

Además, [stability.rs](../crates/karel-core/tests/stability.rs) compara los informes de Rust con y sin agrupación de operaciones para 24 000 combinaciones de expresiones, movimientos, instrucciones, operaciones y valores. Incluye saltos por cortocircuito, lectura de parámetros y movimientos con un límite de cero.

Con Elan instalado, ejecutá desde la raíz lo siguiente.

```bash
scripts/verify-lean.sh
```

El script compila las demostraciones con advertencias tratadas como errores y compara las salidas de [Lean](../verification/Vectors.lean) y [Rust](../crates/karel-core/examples/formal_vectors.rs). Se verificaron 36 844 casos, distribuidos en 35 840 intentos de movimiento sobre 256 mapas de 7 × 5, 36 pares de cantidades probados en ambos sentidos y 968 configuraciones de límites para un programa recursivo. En este último grupo se comparan la terminación satisfactoria y los máximos de pila y memoria.

Las demostraciones cubren un modelo matemático. El contraste con Rust es finito. Quedan fuera de la demostración la traducción completa de programas, los desbordamientos de tipos de máquina, el historial del depurador y la equivalencia general entre código Rust y Lean. Las aplicaciones siguen sin depender de Lean.

## Pasillo recursivo y llamadas

El [pasillo](../fixtures/competition/recursion.pas) recoge los zumbadores de cada casilla, comprueba si debe detenerse y llama de nuevo a `barre` con un parámetro menor. La medición incluye clonar el mundo y ejecutar la solución ya compilada. Para evitar trabajo repetido, el compilador registra dos datos en el espacio que ya tenía cada instrucción.

- Cuando un sensor alimenta un salto, guarda la distancia al destino. Si supera 65 535, se conserva el salto completo sin adelantarlo.
- Cuando un parámetro alimenta directamente a `si-es-cero`, `precede` o `sucede`, indica qué operación viene después. La máquina rápida puede resolver ambas juntas y sigue cobrando las dos operaciones.

El motor mantiene el contador de programa en una variable local y lo guarda al terminar, al detenerse o al fallar. Cada acción actualiza su propio contador. El depurador conserva las instrucciones originales para avanzar y retroceder. Las [pruebas de contrato](../crates/karel-core/tests/contracts.rs) comprueban los límites en la pila de valores y el presupuesto de operaciones, el infinito, los errores aritméticos, la reanudación y tres saltos alrededor del límite de 16 bits.

Medí las tres versiones en la misma Mac arm64. La referencia ya incorpora el índice de muros. La versión anterior agrega la primera optimización de sensores. La actual incorpora los cambios en las llamadas y los saltos. Comparé las medianas de cada binario alternando el orden de las tres versiones en cada ronda. Los valores de mediciones históricas pueden variar entre sesiones.

En la primera prueba de 11 rondas el pasillo pasó de 224 a 182 ns. La tabla muestra la segunda campaña independiente de 15 rondas, con semilla 314159. Todos los tiempos están en nanosegundos. El porcentaje y las rondas favorables comparan la versión actual con la inmediatamente anterior.

| Prueba | Referencia | Anterior | Actual | Cambio de tiempo | Rondas favorables |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pasillo recursivo | 203 | 228 | 190 | −16,67 % | 15/15 |
| 1 000 llamadas recursivas | 15 604 | 15 380 | 11 787 | −23,36 % | 15/15 |
| 1 000 retornos | 20 577 | 22 551 | 17 055 | −24,37 % | 15/15 |
| 1 000 pruebas de sensores | 11 175 | 11 359 | 8 719 | −23,24 % | 15/15 |
| 1 000 pares de transferencias en la máquina virtual | 5 983 | 6 061 | 5 493 | −9,37 % | 15/15 |
| 99 avances | 804 | 705 | 687 | −2,55 % | 13/15 |
| Navegación 7 × 7 sin muros | 116 543 | 116 256 | 102 415 | −11,91 % | 15/15 |
| Navegación 100 × 100 con 4 950 muros | 107 205 | 99 671 | 96 863 | −2,82 % | 14/15 |
| Navegación 50 × 50 con 817 muros | 107 256 | 99 018 | 101 323 | +2,33 % | 4/15 |

En el [CSV completo](medicion-recursion.csv) también se observan costos adicionales en el retroceso del laberinto (+2,45 %) y en la transferencia directa sobre un mapa denso (de 8 a 9 ns, con resolución de 1 ns en el informe). El recorrido de 50 × 50 había bajado un 0,99 % en las primeras 11 rondas.

Para comprobar esa variación repetí solo los seis mapas durante [31 rondas adicionales](medicion-navegacion.csv), con orden aleatorio y semilla 2718. En 50 × 50 la mediana pasó de 100 208 a 100 133 ns (−0,07 %, con 13 de 31 rondas favorables). Lo considero un empate práctico. Las otras cinco medianas bajaron entre 1,22 % y 12,61 %. Estas mediciones corresponden a la Mac de desarrollo y a los programas de prueba indicados.

Con las tres parejas de binarios `wall_cost` y `perf_language` disponibles, podés repetir la comparación con el [script](../scripts/compare-engine.py). En este equipo las copias de referencia se encuentran en `target` y se pierden al limpiar las compilaciones.

```bash
cargo build --locked --release -p karel-core --example wall_cost --example perf_language
python3 scripts/compare-engine.py --reference target/verify-before target/tune/start target/release/examples --rounds 15 --seed 314159
```

## Medición anterior del mapa vacío y los sensores

La diferencia inicial de +1,6 % cambió de signo al repetir la comparación antes de tocar la máquina virtual. En nueve rondas, la mediana del mapa vacío fue 120,25 µs en `efbee2e` y 118,33 µs con el índice. La primera medición por sí sola no identifica una regresión estable.

La nueva optimización consume directamente la lectura de un sensor cuando el siguiente paso es un salto condicional. Ahorra una escritura y una lectura de la pila, además de una vuelta por el intérprete. Se mantienen el límite virtual de valores y el cobro de las dos operaciones. Si se agota el presupuesto entre ambas, se ejecuta el camino original.

Medí por separado esta modificación frente al motor que ya tenía índice. Elegí la variante tras comparar tres implementaciones y repetí la evaluación final con 11 rondas en orden aleatorio, semilla 271828. Cada fila indica la mediana del tiempo por ejecución. Los porcentajes se calculan antes de redondear.

| Caso | Antes, µs | Después, µs | Cambio | Rondas más rápidas |
| --- | ---: | ---: | ---: | ---: |
| 7 × 7 vacío | 121,566 | 118,508 | −2,52 % | 9/11 |
| 7 × 7 con 5 muros | 140,091 | 127,200 | −9,20 % | 11/11 |
| 7 × 7 con 9 muros | 111,898 | 101,946 | −8,89 % | 11/11 |
| 100 × 100 con 20 muros | 109,806 | 102,428 | −6,72 % | 11/11 |
| 100 × 100 con 4 950 muros | 110,381 | 101,321 | −8,21 % | 11/11 |
| 50 × 50 con 817 muros | 109,656 | 101,176 | −7,73 % | 10/11 |
| 99 avances | 0,817 | 0,714 | −12,61 % | 11/11 |
| Pasillo corto de la prueba recursiva | 0,211 | 0,232 | +9,95 % | 0/11 |
| 1 000 llamadas recursivas | 15,930 | 16,434 | +3,16 % | 5/11 |
| 1 000 retornos | 22,236 | 22,308 | +0,32 % | 4/11 |

El pasillo corto costó 21 ns adicionales de forma consistente. La recursión cambió de signo entre campañas. Conservé la variante por las mejoras repetidas en navegación. El [CSV completo](medicion-sensores.csv) incluye también las pruebas de edición, sensores, giros y serialización.

Para repetir la comparación compilá `wall_cost` y `perf_language` en ambos árboles con el mismo compilador. Usá el mismo `world.rs` en ambos y el `machine.rs` de `efbee2e` para el primero. Guardá los ejecutables de cada compilación en directorios separados.

```bash
cargo build --locked --release -p karel-core --example wall_cost --example perf_language
python3 scripts/compare-engine.py target/verify-before target/release/examples
```

## Medición inicial del índice de muros

El [experimento](../crates/karel-core/examples/wall_cost.rs) compara el mismo programa ya compilado sobre el commit `efbee2e` y el motor con índice en macOS arm64. Karel hace 10 000 iteraciones. Si tiene el frente libre avanza y, en caso contrario, gira. Los mapas sintéticos tienen muros interiores hacia el este. El resultado depende de las celdas recorridas y del equipo.

| Mapa | Muros | Antes, µs por ejecución | Con índice adaptativo, µs | Cambio de tiempo |
| --- | ---: | ---: | ---: | ---: |
| 7 × 7 | 0 | 121,97 | 123,96 | +1,6 % |
| 7 × 7 | 5 | 137,79 | 138,68 | +0,6 % |
| 7 × 7 | 9 | 140,58 | 112,73 | −19,8 % |
| 100 × 100 | 20 | 152,51 | 111,45 | −26,9 % |
| 100 × 100 | 4 950 | 238,85 | 109,70 | −54,1 % |
| 50 × 50 | 817 | 238,21 | 111,43 | −53,2 % |

Se alternaron cinco ejecuciones de cada binario y se tomó la mediana. Cada binario informa la mediana de nueve tandas de 25 recorridos por mapa. Las diferencias pequeñas pueden reflejar ruido. Para comparar versiones, copiá el mismo archivo del experimento a ambas revisiones y ejecutá en cada una lo siguiente.

```bash
cargo run --locked --release -p karel-core --example wall_cost
```

La construcción y las consultas aisladas se miden aparte. Con 4 950 muros la construcción pasó de 373 a 208 µs y una consulta de arista de 36,82 a 1,66 ns. Con nueve muros el costo de construcción pasó de 150 a 170 ns.

Desde ocho muros y hasta 10 000 casillas, el motor guarda dos bits por celda redondeados a palabras de 64 bits, hasta 2 504 bytes de datos por índice. Las copias comparten el índice hasta la primera edición. Se conserva hasta borrar el último muro para evitar reconstruirlo cuando se edita cerca del umbral. El conjunto ordenado define la igualdad y la serialización.

## Encontrar un mapa que refuta una solución

```bash
cargo run --locked -p karel-core --example counterexample
# Para probar otra solución en el dialecto Java de Karel
cargo run --locked -p karel-core --example counterexample -- solucion.kj
```

El [buscador](../crates/karel-core/examples/counterexample.rs) considera las 4 096 configuraciones de 12 muros interiores en un tablero de 3 × 3, empezando por las de menos muros. Una búsqueda en anchura descarta los mapas sin camino y produce una ruta testigo. Karel parte de (1, 1) hacia el este y debe terminar en (3, 3), donde hay un zumbador, con un presupuesto de 256 instrucciones. El primer fallo devuelve el mapa, la ruta y el resultado en JSON.

La solución incluida avanza cuando puede y gira a la izquierda si encuentra un obstáculo. Funciona en el tablero vacío. Con un muro al este de la salida recorre el borde izquierdo de ida y vuelta hasta agotar las instrucciones. Desde la salida se puede llegar avanzando dos casillas al norte y dos al este. El contraejemplo es mínimo en cantidad de muros para estas condiciones. Superar todos los casos solo cubre este dominio.

## Estabilidad del motor e historial por bytes

La [comparación de 25 rondas](medicion-estabilidad.csv) incluye 35 mediciones. La referencia son los binarios locales previos a esta revisión y ya contenían las optimizaciones anteriores. El árbol de trabajo tenía cambios sin confirmar, así que compilar solo el último commit no reconstruye esa referencia. Las rondas alternaron el orden de los binarios de forma pseudoaleatoria en la misma Mac ARM64. Cada tiempo es la mediana de las medianas por ronda. Un porcentaje negativo indica menor duración. Las diferencias de pocos nanosegundos requieren cautela y los resultados de esta máquina no predicen la latencia móvil.

| Caso | Antes en ns | Después en ns | Cambio | Rondas más rápidas |
| --- | ---: | ---: | ---: | ---: |
| Pasillo recursivo | 188 | 184 | −2,13 % | 19/25 |
| 1 000 llamadas recursivas | 11 750 | 10 269 | −12,60 % | 25/25 |
| 1 000 retornos con valor | 17 444 | 15 332 | −12,11 % | 24/25 |
| 99 movimientos | 695 | 603 | −13,24 % | 25/25 |
| Navegación 7 × 7 sin muros internos | 105 811 | 77 545 | −26,71 % | 25/25 |
| Navegación 100 × 100 con 4 950 muros | 97 650 | 72 248 | −26,01 % | 25/25 |
| Historial de 1 000 pasos | 13 386 | 13 108 | −2,08 % | 21/25 |
| Laberinto con 100 retrocesos | 11 354 | 11 125 | −2,02 % | 20/25 |
| 100 retrocesos después de giros | 13 987 | 14 150 | +1,17 % | 4/25 |
| Giros en aula | 99 | 104 | +5,05 % | 6/25 |
| Recoger y dejar en mapa denso | 8 | 9 | +12,50 % | 7/25 |

Los seis recorridos mejoraron entre 22,55 % y 28,79 %. Cuando se comprueba el frente y enseguida se avanza, la máquina puede consultar el muro una sola vez. El compilador conserva la ruta de pasos individuales para el depurador y para presupuestos que se agotan antes de terminar la secuencia. Se verifican también líneas de error, cortocircuitos y contadores. En los casos de retroceso se incluye el avance inicial y la construcción de la sesión.

La lectura XML aumentó 6 ns, la escritura 2 ns y la reanudación sin historial 2 ns. Con un mapa denso el retroceso aumentó 208 ns sobre 95 104 ns y fue más rápido en 11 rondas. Los giros con historial limitado subieron 21 ns. Los resultados completos incluyen también los tiempos de aula con y sin clonación del mundo. No se estableció una causa para cada diferencia pequeña.

Para comparar dos versiones con el mismo protocolo, guardá los tres ejecutables de cada compilación en directorios separados y ejecutá lo siguiente.

```bash
cargo build --locked --release -p karel-core --example perf_language --example wall_cost --example perf_classroom
python3 scripts/compare-engine.py target/debt/base target/debt/v18 --classroom --rounds 25 --seed 5301
```
