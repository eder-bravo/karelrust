# Robustez del motor de Karel

## Qué define el comportamiento del motor

KarelRust ejecuta los programas con su propio motor. ReKarel se usa como referencia externa opcional para contrastar resultados. Las aplicaciones y las pruebas nativas de Rust funcionan sin instalar ReKarel ni Node.

La regla de KarelRust es que registrar una captura conserva el flujo del programa y el contador de repeticiones. La captura consume recursos internos y está sujeta a sus límites. La [prueba nativa](../crates/karel-core/tests/generated.rs) comprueba esta regla sin consultar la referencia externa.

Las 314 discrepancias registradas se clasifican como una diferencia de compatibilidad conocida con la versión comparada. La prueba externa estricta sigue informándolas. Una discrepancia nueva requiere revisar el caso concreto, incluso si contiene capturas.

## Resultado de la campaña

Se probaron los dos perfiles del motor en macOS arm64. El generador usó las semillas 1 a 10 000 en tres variantes emparejadas. Cada semilla genera el programa y su mundo de forma independiente de las semillas anteriores. Los tres grupos comparten estructura y mapas, por lo que sus resultados se informan por separado.

| Variante | Coincidencias con ReKarel | Diferencias |
| --- | ---: | ---: |
| `standard`, con giros en los puntos de observación | 10 000 | 0 |
| `control`, con bloques vacíos en esos puntos | 10 000 | 0 |
| `snapshots`, con llamadas a `snapshot()` | 9 686 | 314 |

Después de corregir el motor se reservaron las semillas 10 001 a 12 500 para una comprobación adicional. Las 2 500 comparaciones de cada variante, `standard` y `control`, coincidieron con la referencia. El total sin capturas fue de 25 000 comparaciones distribuidas en 12 500 pares.

La comparación usa `@rekarel/core 3.1.0-beta.7`. Incluye mundos de 2 × 2 a 7 × 7, orientación y posición iniciales, muros, zumbadores finitos e infinitos, sensores, cortocircuitos con efectos, bucles anidados, recursión directa y mutua, enteros, límites de instrucciones y de acciones. Una coincidencia también puede ser un error de ejecución esperado, por ejemplo chocar contra una pared.

El [generador](../scripts/differential.cjs) prepara la entrada y el resultado de referencia con ReKarel. El [adaptador Rust](../crates/karel-core/examples/differential.rs) lee el XML, compila Java y lo traduce a Pascal. Compara ambos informes sin la numeración física de líneas, comprueba la ejecución paso a paso, deshace hasta 16 pasos y reanuda. También compara la salida XML normalizada y el contador de instrucciones con ReKarel. El generador vuelve a ejecutar el Pascal en ReKarel y verifica la entrada, la salida y el contador frente al Java original.

## Diferencia de compatibilidad que permanece

El [ejemplo mínimo](../fuzz/seeds/source/snapshots.java) repite tres veces un giro seguido de una captura. Partiendo hacia el este se observó lo siguiente.

| Motor | Giros | Capturas | Instrucciones | Orientación final |
| --- | ---: | ---: | ---: | --- |
| Rust | 3 | 3 | 10 | Sur |
| ReKarel 3.1.0-beta.7 | 1 | 1 | 4 | Norte |

En la traza de referencia de este ejemplo, `LOAD 0` deja un valor sobre el contador. Después de `SNAPSHOT`, `DEC` decrementa ese cero y el ciclo termina. En Rust la captura registra el estado sin alterar la pila de valores. Se mantuvo esta propiedad y se añadió una prueba de regresión.

En las 314 diferencias estaban presentes tanto `iterate` como `snapshot()`. En 90 cambió el resultado de terminación, en 277 cambió el contador de instrucciones y en 267 cambió el número de capturas. Estas categorías se superponen. El [CSV de semillas](diferencias-capturas.csv) permite revisar cada caso. La prueba de control elimina las capturas y conserva su posición sintáctica mediante bloques vacíos. El adaptador también comprueba en Rust que retirar las capturas conserve el mundo, el estado final, la profundidad máxima, la memoria y los contadores de acciones e instrucciones. Los pasos pedagógicos y las operaciones internas sí incluyen el costo de observar.

**Para ejercicios que deban dar exactamente el mismo veredicto en ambos motores**, conviene observar desde el depurador y evitar las capturas dentro de repeticiones. El generador importa `rekarel.globals` y `rekarel.debug` explícitamente. En la referencia probada, `import rekarel.*` por sí solo no habilitó `snapshot()`. Rust sigue aceptando esa abreviatura.

## Errores corregidos

- Un `else {}` explícito emite un salto cuando se toma la rama verdadera. Al perder la distinción entre rama vacía y rama ausente, el motor cobraba una instrucción menos. La primera prueba de control encontró 403 diferencias. Tras la corrección quedaron cero. El nuevo caso `IfEmptyElse` conserva la distinción en JSON y en los dos dialectos. Los lectores antiguos de módulos deben reconocer esta variante para poder leerla.
- Una cadena válida de 48 operadores booleanos podía exceder el límite al traducirla y volverla a leer. El impresor evita envolver toda la expresión en paréntesis redundantes y conserva la agrupación de los operandos. La prueba incluye el rechazo de una cadena que excede el límite.

## Fuzzing

Los cuatro objetivos de [libFuzzer](../fuzz/Cargo.toml) reutilizan las [comprobaciones de Rust](../crates/karel-core/tests/support/mod.rs). Se fijaron entradas de hasta 4 096 bytes, diez segundos por entrada, 2 048 MiB de memoria residente por proceso y presupuestos acotados de ejecución. Las campañas completas sumaron 3 400 000 ejecuciones sin fallos de las propiedades comprobadas ni cierres inesperados. Las dos primeras precedieron a las correcciones. Se repitieron los cuatro objetivos sobre la versión corregida.

| Semilla de libFuzzer | Ejecuciones por objetivo | Total |
| --- | ---: | ---: |
| 271828 | 100 000 | 400 000 |
| 314159 | 500 000 | 2 000 000 |
| 161803 | 250 000 | 1 000 000 |

- `vm` transforma bytes en programas estructurados, mundos y presupuestos. Compara ejecución rápida, observada y sesión de aula. En competencia compara el historial con copias completas de estados y prueba la reanudación.
- `source` procesa Pascal y Java. Cuando se obtiene un programa válido, lo ejecuta, traduce y recompila.
- `xml` comprueba entradas y salidas, el modo estricto y la relectura. Para entradas que empiezan por `<ejecucion` fuerza el lector general con una declaración XML y contrasta su resultado con el lector optimizado.
- `json` procesa mundos, módulos y programas de aula. Comprueba la serialización de los mundos válidos y ejecuta los programas que superan la validación.

El número de ejecuciones incluye repeticiones y entradas rechazadas. La búsqueda se guía por cobertura y reutiliza el corpus local. Una misma semilla puede explorar rutas distintas si cambia el corpus, el compilador o el equipo. Estos recuentos no acreditan equivalencia universal ni miden el rendimiento en teléfonos.

## Cómo repetir las pruebas

La batería rápida funciona con la versión estable del proyecto. Incluye el corpus guardado y 1 024 casos deterministas que ejercitan ambos perfiles.

```bash
cargo test --locked -p karel-core --test generated
```

El comparador necesita Node, la versión indicada de ReKarel y el adaptador compilado. Los argumentos son el número de casos, la primera semilla y la variante.

```bash
npm install --ignore-scripts --no-audit --no-fund --prefix target/rendimiento --save-exact @rekarel/core@3.1.0-beta.7
cargo build --locked --release -p karel-core --example differential
node scripts/differential.cjs 10000 1 standard
node scripts/differential.cjs 10000 1 control
node scripts/differential.cjs 2500 10001 standard
node scripts/differential.cjs 2500 10001 control
node scripts/differential.cjs 10000 1 snapshots
```

La última orden **devuelve un estado de error si encuentra diferencias**, incluidas las conocidas. Los casos se guardan en `target/differential/<variante>/<semilla>.json` con fuente, mundo, salida esperada y diagnóstico. Para repetir una diferencia y su control se puede usar `node scripts/differential.cjs 1 32 snapshots` y `node scripts/differential.cjs 1 32 control`.

Para la búsqueda guiada se utilizó `cargo-fuzz 0.13.2` y Rust nightly de 2026-12-19. El script detecta las herramientas locales instaladas en `target/fuzz-tools` en la Mac del proyecto. Si ya se dispone de nightly y cargo-fuzz basta con ejecutar el script. En otra instalación se pueden preparar así.

```bash
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --version 0.13.2 --locked
scripts/fuzz-engine.sh 250000 161803
```

El corpus que evoluciona se guarda en `fuzz/corpus` y los fallos de libFuzzer en `fuzz/artifacts`. Para que un caso reducido se ejecute siempre con Cargo estable, se guarda en `fuzz/seeds/<objetivo>` junto con una prueba específica si hace falta.

## Comprobación del historial y los archivos binarios

La campaña de esta revisión se reproduce con `scripts/fuzz-engine.sh 25000 73714`. Son cuatro objetivos y 100 000 ejecuciones en total. El objetivo XML también procesa pares MDO/KEC y compara los mundos y las reglas después de escribirlos y leerlos de nuevo. El corpus mutable influye en las entradas que se generan.

Para auditar las divergencias históricas compilá el adaptador y ejecutá el [comparador de capturas](../scripts/check-snapshots.py).

```bash
cargo build --release --locked -p karel-core --example differential
python3 scripts/check-snapshots.py
```

El comparador ejecuta la campaña estricta y contrasta las siete columnas de [la tabla histórica](diferencias-capturas.csv). Compara semillas, instrucciones, número de capturas y resultados de terminación de ambos motores. Una variación exige revisión, incluso cuando el total sigue siendo 314. La prueba estricta de Node conserva su estado de salida fallido cuando existen diferencias. El comparador comprueba estabilidad de esos campos, sin certificar igualdad de todas las casillas ni de cada captura.
