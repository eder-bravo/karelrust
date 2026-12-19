<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/karelrust-header-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="design/brand/karelrust-header.svg">
    <img alt="KarelRust — Motor de Karel en Rust" src="design/brand/karelrust-header.svg" width="520">
  </picture>
</p>

<p align="center">
  <a href="#cómo-correrlo">Cómo correrlo</a> |
  <a href="docs/motor-competencia.md">Motor de competencia</a> |
  <a href="apps/README.md">Apps nativas</a> |
  <a href="docs/ffi-contract.md">Contrato FFI</a> |
  <a href="docs/motor-optimizacion.csv">Benchmarks</a>
</p>

Un motor de Karel escrito en Rust, sin `unsafe`, pensado para cerrar la brecha entre **aprender a razonar en el aula** y **competir en serio**.

Este proyecto nació de una frustración real dando clase: demasiados estudiantes abandonan programación antes de entender un ciclo o una condición porque pasan las primeras semanas peleando con puntos y coma, llaves y mensajes de error crípticos. Y del otro lado pasa lo mismo con signo contrario: cuando un programa «pasa el ejemplo bonito», cuesta convencer a alguien de buscar el caso incómodo donde se rompe.

La respuesta aquí no fue otro simulador web atado a un navegador ni un juguete separado de la realidad de competencia. Fue construir **un solo núcleo determinista en Rust** que sirva tanto para una sesión interactiva en el teléfono (donde puedes pausar, editar el mapa y caminar hacia atrás paso a paso) como para ejecutar soluciones recursivas en Karel Pascal y Java con archivos XML de competencia, sin Node, sin red y sin sorpresas entre lo que corres rápido y lo que depuras.

---

## Dos perfiles, un mismo mundo

Todo el motor comparte la misma representación del mundo (`World`: tablero 1-indexado con origen `(1,1)` abajo a la izquierda, muros bilaterales, bordes implícitos y primitivas atómicas que nunca dejan un estado a medias) y dos formas de entrarle:

- **Perfil de aula (`karel-core` + `karel-lessons`):** programas estructurados sin barrera sintáctica, límites pedagógicos acotados y misiones desacopladas del motor. Pensado para actividades como *Explora*, *Construye*, *Predice*, *Refuta*, *Repara* y *Audita*.
- **Perfil de competencia (`karel_core::language`):** compilador nativo de **Karel Pascal** y **Karel Java** (y módulo JSON versionado), procedimientos, recursión directa y mutua, parámetros enteros, funciones con retorno `int`/`bool`, bibliotecas `rekarel.globals` y `rekarel.debug`, traducción entre dialectos, depurador paso a paso con breakpoints y lectura/escritura XML 1.0 y 1.1.

En ambos perfiles, la ejecución rápida y la ejecución paso a paso siguen exactamente las mismas reglas, contadores y motivos de parada.

---

## Por qué empezar probando casos incómodos (*Ruta del faro*)

La primera misión del proyecto demuestra en segundos por qué un ejemplo bonito engaña. En *Ruta del faro* (tablero 4×3, inicio en `(1,1)` hacia el este, mochila vacía y fichas `[0, 1, 0, 2, 0, 1, 0, 0, 1]` sobre las 9 casillas del recorrido), comparamos tres reglas de recolección contra los **3⁹ = 19 683** mapas posibles con 0, 1 o 2 fichas por casilla:

| Regla | Mochila (mapa base) | Primer fallo en mapa base | Mapas que pasan (de 19 683) |
|---|---:|---|---:|
| Si hay ficha, recoger una | 4 | Deja una ficha en `(4,1)` (visita 4) | 512 |
| Mientras haya fichas, recoger una | 5 | Ninguno | 19 683 |
| Vaciar cada casilla salvo la última | 4 | Deja una ficha en `(1,3)` (visita 9) | 6 561 |

La primera y la tercera regla entregan exactamente la misma mochila en el mapa base (4 fichas), pero fallan por razones completamente distintas. Rust recorre los 59 049 casos (3 reglas × 19 683 mapas) en milisegundos y señala el primer defecto real de cada ejecución.

---

## Rendimiento, memoria y reversa instantánea

El motor está diseñado para que retroceder en el tiempo o probar miles de mapas no se sienta pesado. En lugar de clonar mundos completos en cada paso, el historial registra únicamente los cambios reales (un diario de deltas): las paredes se comparten sin copia mientras no se editen, las casillas modificadas se restauran directo y los marcos de llamada recursiva ocupan solo **16 bytes**.

Mediciones en Apple M4 Pro (macOS arm64, Rust `release`, siete rondas alternadas; detalle completo en [docs/motor-competencia.md](docs/motor-competencia.md) y datos crudos en [docs/motor-optimizacion.csv](docs/motor-optimizacion.csv)):

| Escenario | Antes | Ahora | Resultado |
|---|---:|---:|---:|
| Lectura de código Pascal | 3 059 ns | 1 444 ns | **-52,8 %** |
| Validación y enlace | 457 ns | 289 ns | **-36,8 %** |
| Escritura de XML de salida | 834 ns | 358 ns | **-57,1 %** |
| 99 movimientos seguidos | 1 065 ns | 838 ns | **-21,3 %** |
| 1 000 pares de dejar y recoger | 18 434 ns | 6 459 ns | **-65,0 %** |
| 1 000 llamadas con retorno | 26 452 ns | 20 658 ns | **-21,9 %** |
| 1 000 niveles de recursión | 17 366 ns | 15 816 ns | **-8,9 %** |
| *Ruta del faro* con `while` | 608 ns | 501 ns | **-17,6 %** |
| Sesión con 990 paredes + 100 pasos atrás | 469,6 µs | 10,0 µs | **47× más rápido** |
| Sesión con 10 000 casillas + 100 pasos atrás | 4,59 ms | 93,2 µs | **49× más rápido** |

En una ronda posterior de pulido sobre esa base (`c7952f5`, siete rondas A/B alternadas), la lectura XML bajó otro **-71,1 %** (**3,5×**), la escritura XML **-76,8 %** (**4,3×**), los pares de zumbadores **-14,6 %**, el par directo en mapa denso **-8,3 %** (**-14,3 %** pareado), los 99 movimientos **-6,9 %** y los sensores **-4,7 %** (detalle en [docs/motor-competencia.md](docs/motor-competencia.md)).

La máquina virtual es completamente iterativa (nunca toca la pila nativa de Rust para la recursión del alumno): admite **64 999 llamadas anidadas** con **1,08 MiB** de memoria residente adicional y detiene el intento 65 000 con un error tipado de desbordamiento de pila.

---

## Verificación de compatibilidad

No basta con que sea rápido; tiene que coincidir donde importa:

- **67 / 67** pruebas del workspace en `debug` y `release` (incluyendo pruebas de borde, límites, XML, traducción y reversa).
- **551 / 551** casos de `ReKarel-TestSuite` (134 soluciones Pascal, 134 Java, 15 errores en tiempo de ejecución y 268 traducciones cruzadas entre ambos dialectos).
- **196 / 196** comparaciones de salida XML y contador de instrucciones contra `@rekarel/core 3.1.0-beta.7`.
- **59 049 / 59 049** ejecuciones exhaustivas de *Ruta del faro*.
- Integración nativa verificada con Swift vía UniFFI, más `cargo fmt` y `cargo clippy -D warnings`.

*(Honestidad por delante: estas pruebas dan mucha confianza en el comportamiento cotidiano y de entrenamiento, pero no sustituyen una acreditación oficial de la OMI ni reemplazan medir en teléfonos físicos).*

---

## Cómo correrlo

Requiere la versión de Rust fijada en [rust-toolchain.toml](rust-toolchain.toml) (`rustfmt` y `clippy` incluidos).

```bash
# Pruebas, formato y análisis estático
cargo test --locked --workspace --all-features
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# Perfil de aula: demos y verificación exhaustiva
cargo run --locked -p karel-cli -- demo faro
cargo run --locked -p karel-cli -- verify faro
cargo run --locked -p karel-cli -- demo corredor

# Perfil de competencia: compilar, evaluar XML y traducir dialectos
cargo build --locked --release -p karel-cli
target/release/karel-cli run fixtures/competition/recursion.pas fixtures/competition/recursion.in --expected fixtures/competition/recursion.out
target/release/karel-cli format fixtures/competition/recursion.pas java
target/release/karel-cli format fixtures/competition/recursion.pas json

# Benchmarks locales del motor
scripts/bench-engine.sh
```

Para compilar las vistas nativas en macOS, simulador de iOS y emulador de Android (todas alimentadas por `karel-ffi` con UniFFI 0.33), consulta [apps/README.md](apps/README.md) y el contrato FFI en [docs/ffi-contract.md](docs/ffi-contract.md).

---

## Mapa del repositorio

```text
Cargo.toml
rust-toolchain.toml
crates/
  karel-core/       núcleo determinista (aula + lenguaje Pascal/Java, VM, depurador, XML)
  karel-lessons/    misiones, criterios de éxito y modalidades pedagógicas
  karel-cli/        runner de consola (run, format, demo, verify)
  karel-ffi/        puente UniFFI (KarelSession, KarelCode, KarelDebugger) para Swift y Kotlin
apps/
  apple/            recorrido guiado y modo libre en SwiftUI (macOS e iOS)
  android/          vista de prueba en Kotlin para Android
fixtures/
  motor/            casos JSON de comportamiento del motor de aula
  rubrics/          rúbricas separadas por modalidad
  competition/      ejemplo completo Pascal + XML de entrada y salida esperada
docs/
  motor-competencia.md     contrato técnico, verificación y benchmarks del motor
  motor-optimizacion.csv   mediciones de la última ronda de optimización
  motor-mediciones.csv     mediciones históricas de referencia
  perfil-aula-v0.1.md      perfil pedagógico v0.1 del piloto
  ffi-contract.md          contrato de enlaces Kotlin/Swift con UniFFI
  identidad-diseno.md      lineamientos visuales
design/             tokens y marca SVG (claro y oscuro)
scripts/            compilación local de apps, benchmarks y verificación contra ReKarel
```

---

## Qué sigue abierto

El motor está sólido, pero el proyecto no se da por terminado:

- **Medición en dispositivos reales:** todas las cifras actuales son de Mac Apple Silicon; falta caracterizar latencia y memoria en teléfonos iOS y Android físicos.
- **Conectar el perfil de competencia a las vistas:** `karel-ffi` ya expone `KarelCode` y `KarelDebugger`, pero las apps de prueba todavía consumen solo el perfil de aula.
- **Empaquetado y escritorio cruzado:** faltan empaquetados para Windows, Linux y distribución en tiendas.
- **Evaluación masiva y contraejemplos:** la reversa O(1) abre la puerta a llevar *Predice*, *Refuta* y *Audita* a mundos grandes y búsqueda interactiva de contraejemplos.
