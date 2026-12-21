# Ejecución y depuración de Karel

En una Mac con Apple M4 Pro y Rust 1.100.1 comparé la [versión de referencia](https://github.com/eder-bravo/karelrust/commit/0d1adf314523d0d16184240c89831a584dbe6b0b) con esta revisión en modo `release`. Ambas usan los mismos programas de medición.

## Problemas de competencia

Probé una solución por problema en 27 problemas del [archivo de la OMI](https://github.com/ComiteMexicanoDeInformatica/OMI-Archive/tree/7459f0de8a5c2795b56eddfde58e6c276a92007f). Los 741 informes completos coincidieron entre versiones y con el recorrido paso a paso, incluidos los contadores, los errores y las capturas. En *Atravesando la pared* se conserva el caso que agota la memoria de pila. La coincidencia mide estabilidad del motor. Para acreditar una solución hay que comprobar también las reglas del problema.

En cada una de [siete rondas](archivo-transferencias.csv) alterné el orden de las versiones. Para cada mapa tomé la mediana de 11 ejecuciones y después sumé las 741 medianas. La mediana de esas sumas bajó de **124,63 a 107,47 ms** (13,77 %). Excluí lectura, compilación, copia inicial del mundo y comparación. La mejora agregada puede variar con la mezcla de programas.

## Dónde cambió el costo

| Caso | Antes | Ahora | Variación |
| --- | ---: | ---: | ---: |
| Pasillo recursivo | 194 ns | 183 ns | −5,67 % |
| 1 000 llamadas con retorno | 12 676 ns | 9 600,5 ns | −24,26 % |
| Historial de 1 000 giros | 13 022 ns | 12 085,5 ns | −7,19 % |
| Ejecución y retroceso de 100 pasos | 14 156 ns | 12 751,5 ns | −9,92 % |
| 1 000 pares de dejar y recoger | 5 578 ns | 34 ns | −99,39 % |
| 1 000 lecturas de sensores | 8 543,5 ns | 8 600,5 ns | +0,67 % |
| Recoger y dejar en mapa denso | 8 ns | 9 ns | +12,50 % |

Los [35 casos](rendimiento-transferencias.csv) tienen [50 pares por caso](pares-transferencias.csv) con orden aleatorio. Usé la prueba bilateral de signos sobre pares sin empate y la corrección de Holm. Ningún aumento superó simultáneamente el 3 % y el umbral ajustado de p < 0,05. En el mapa denso hubo 18 pares a favor, 18 en contra y 14 empates. La diferencia de 1 ns entre medianas merece seguimiento.

El compilador reconoce repeticiones puras de recoger, dejar y pares inversos, además de ciclos que vacían la mochila o una casilla. El modo rápido agrupa solo las vueltas seguras. Si puede fallar una acción, vuelve a ejecutarla individualmente para conservar el error, la línea y los contadores. El depurador mantiene los pasos individuales. El ahorro del 99,39 % corresponde al ciclo de pares inversos.

Para mundos de más de 10 000 casillas, el índice de muros requiere al menos una arista por cada 128 casillas y ocupa como máximo 2 MiB. En el ensayo sintético de 100 × 101 con 5 050 aristas, la mediana bajó de 127 450 a 61 087 ns. Este ensayo y los de 100 000 transferencias incluyen la copia y la comprobación del resultado, con 21 muestras de diez ejecuciones por ronda. Las entradas muy dispersas conservan la representación por aristas.

## Qué recibe el editor

En la Travesía de 100 × 100 comparé dos interfaces del mismo motor. Una pide el informe y la pila en JSON en cada paso. La otra aplica los cambios de las casillas, Karel y la pila en Swift. Al terminar los 825 pasos de cada recorrido, ambos informes coincidieron. En [nueve rondas alternadas](puente-transferencias.csv), las medianas por recorrido fueron 11,58 y 2,67 ms respectivamente. La primera ruta incluye producir y entregar los textos, sin analizarlos en Swift. La segunda incluye aplicar los cambios. La medición en macOS excluye la compilación del programa, el dibujo y la velocidad de reproducción. Falta medir esta versión en dispositivos físicos.

## Pruebas de robustez

- [Cobertura de producción](cobertura-transferencias.csv) de 97,20 % de líneas y 91,24 % de ramas del núcleo. En el juez se cubrieron 117 líneas y 16 ramas.
- De [30 mutaciones del juez](mutaciones-juez.csv), 25 compilaron y las pruebas detectaron las 25. Otras 11 alteraciones dirigidas comprueban cada regla y los contadores. La campaña de todo el motor corresponde a la [auditoría anterior](aceptacion-motor.md).
- Cuatro objetivos de fuzzing con 50 000 ejecuciones cada uno, semilla 182321 y corpus local acumulado. El corpus cambia con cada campaña.
- Cuatro [teoremas de Lean](../verification/Transfers.lean) para la cantidad transferida y los presupuestos. Las pruebas de [estabilidad](../crates/karel-core/tests/stability.rs) contrastan la ejecución rápida con el depurador en los límites. La demostración formal cubre el modelo descrito en [verificación](verificacion-motor.md).
- Las dos arquitecturas de macOS produjeron 4 096 informes idénticos. Swift y Kotlin completaron 1 000 ciclos por lenguaje en la Mac. La prueba de Swift recorrió ambos retos con avances de 1, 4 y 100 pasos y comprobó el retroceso.

## Cómo repetir las mediciones

En un clon con historial, usá dos directorios de compilación. Para la segunda comparación necesitás una copia del archivo OMI en la revisión indicada arriba. Los problemas y las soluciones se leen desde esa copia.

```bash
mkdir -p target
git worktree add --detach target/base-omi 0d1adf314523d0d16184240c89831a584dbe6b0b
(cd target/base-omi && cargo build --locked --release -p karel-core --examples)
cargo build --locked --release -p karel-core --examples
base=target/base-omi/target/release/examples
actual=target/release/examples
python3 scripts/compare-engine.py "$base" "$actual" --classroom --rounds 50 --seed 164309 --pairs target/pares.csv
python3 scripts/compare-archive.py /ruta/al/OMI-Archive "$base" "$actual"
git worktree remove target/base-omi
```

Corré cada campaña por separado. La medición del puente requiere una Mac con Apple Silicon y el compilador de Swift. Las herramientas de cobertura, mutación y fuzzing se describen en la auditoría.

```bash
scripts/measure-bridge.sh
scripts/verify-lean.sh
python3 scripts/test-judge-mutants.py
CAMPAIGN=roi-judge FAST_TESTS=1 scripts/mutate-engine.sh --file crates/karel-core/src/language/judge.rs
scripts/coverage-engine.sh
scripts/fuzz-engine.sh 50000 182321
python3 scripts/verify-audit.py
```
