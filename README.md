# karelrust

Motor de Karel escrito en Rust para trabajar pensamiento algorítmico sin que la sintaxis sea el primer filtro.

Este repositorio nació de un problema concreto en clase: muchos estudiantes de primer semestre abandonan antes de entender un ciclo o una condición porque pasan las primeras semanas peleando con puntos y coma, llaves y mensajes de error poco útiles. La otra cara del problema es igual de frecuente: incluso cuando alguien tiene una regla que «parece funcionar» en el ejemplo bonito, cuesta trabajo que la cuestione, pruebe un caso incómodo y señale exactamente dónde falla.

Las primeras vistas nativas de la Ruta del faro funcionan en macOS, el simulador de iOS y el emulador de Android. Las tres reproducen las posiciones, fichas y decisiones que calcula Rust. Consulta la [guía de ejecución](apps/README.md) y la [galería de capturas](output/capturas/index.html).

## Qué hay funcionando hoy

El workspace tiene cuatro crates bajo `crates/`:

- `karel-core`: el motor puro (`#![forbid(unsafe_code)]`). Modela el mundo 1-indexado con origen `(1,1)` abajo a la izquierda, muros bilaterales, bordes implícitos, cinco primitivas, sensores clásicos, validación previa del programa y una máquina virtual iterativa con pila explícita. Tanto la ejecución rápida (`run_fast`) como la sesión interactiva (`Session`) pasan por la misma función de transición (`vm::transition_one`). Tiene historial acotado para retroceder paso a paso, y si se edita el mapa el historial previo se invalida para no mezclar estados.
- `karel-lessons`: misiones reutilizables separadas del motor. Hoy incluye *Ruta del faro* (trayectoria real generada con instrucciones de Karel, no saltos sobre un arreglo), *El corredor* (casos de borde, paredes, ciclos sin progreso y equivalencia entre lote y paso a paso) y las estructuras base para las modalidades *Predice*, *Construye*, *Audita* y *Refuta*, sin guardar respuestas personales por defecto.
- `karel-cli`: corredor de consola para ejecutar demos y verificaciones reproducibles.
- `karel-ffi`: adaptador delgado con UniFFI (`0.33`, también sin `unsafe` escrito a mano) que expone `KarelSession` y `route_replay` y genera enlaces para Kotlin y Swift. El contrato está documentado en `docs/ffi-contract.md`.

Además, en `fixtures/` viven los casos JSON compartidos del motor (separados de las rúbricas del alumno) y en `docs/perfil-aula-v0.1.md` está el perfil v0.1 usado para el piloto.

## Primera prueba que valida el núcleo

En *Ruta del faro* (mundo 4×3, inicio en `(1,1)` hacia el este, mochila vacía y fichas `[0,1,0,2,0,1,0,0,1]` a lo largo de las 9 casillas del recorrido), se comparan tres reglas:

| Regla | Mochila (mapa base) | Defecto en mapa base | Mapas que pasan (de 3^9 = 19 683) |
|---|---:|---|---:|
| Si hay ficha, recoger una | 4 | Queda una en `(4,1)` (visita 4) | 512 |
| Mientras haya fichas, recoger una | 5 | Ninguno | 19 683 |
| Vaciar cada casilla salvo la última | 4 | Queda una en `(1,3)` (visita 9) | 6 561 |

La verificación exhaustiva recorre los 19 683 mapas posibles con 0, 1 o 2 fichas por casilla y comprueba mapa por mapa tanto la mochila final como la coordenada exacta del primer fallo.

## Cómo correrlo

Requisitos: Rust estable fijado en `rust-toolchain.toml` (`rustfmt` y `clippy` incluidos).

```bash
cargo test --workspace --all-features
cargo run -p karel-cli -- demo faro
cargo run -p karel-cli -- verify faro
cargo run -p karel-cli -- demo corredor
```

Comprobaciones de estilo y análisis estático:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Para generar los enlaces de Kotlin y Swift con UniFFI (se escriben fuera de Git, en `target/ffi-bindings/`), consulta las órdenes exactas en `docs/ffi-contract.md`.

## Estructura

```text
Cargo.toml
rust-toolchain.toml
crates/
  karel-core/       motor determinista y sesión reversible
  karel-lessons/    misiones, criterios de éxito y modalidades
  karel-cli/        demos y verificación exhaustiva en consola
  karel-ffi/        puente UniFFI para las vistas nativas
apps/
  apple/            vista de prueba en SwiftUI para macOS e iOS
  android/          vista de prueba en Kotlin para Android
scripts/            compilación de los prototipos locales
docs/
  perfil-aula-v0.1.md
  ffi-contract.md
  identidad-diseno.md
design/
  tokens.json
  brand/            marca SVG de Karel (claro y oscuro)
fixtures/
  motor/            casos de comportamiento del motor
  rubrics/          rúbricas separadas por modalidad
```

## Alcance de la versión de prueba

- Predice y Refuta están disponibles en las vistas nativas. Construye y Audita tienen lógica en Rust y siguen pendientes en la interfaz.
- El tablero de 7 × 7 tiene 25 casillas de recorrido. El menú permite volver al clásico de 4 × 3. Las 59 049 ejecuciones exhaustivas corresponden al clásico.
- Los límites de ejecución e historial usan `Limits::classroom_v1()`. Las cotas de anidamiento y repetición se aplican durante la validación.
- Queda pendiente probar en teléfonos físicos y preparar paquetes para Windows, Linux y las tiendas. La aplicación de prueba de macOS comparte SwiftUI con iOS.
- La compatibilidad completa con OMI y ReKarel requiere trabajo adicional en procedimientos, recursión, parámetros y formatos de intercambio.
