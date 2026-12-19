# Perfil de aula · Karel en Rust v0.1

**Identificador del perfil:** `aula-v0.1`  
**Estado:** Especificación inicial congelable para el piloto (sin certificación de equivalencia OMI ni ReKarel).  
**Fuentes de diseño:** [Plan-Karel-Rust.md](../Plan-Karel-Rust.md), [03-reto.md](03-reto.md), [04-motor.md](04-motor.md) y el prototipo [demo/movil.html](../demo/movil.html).

Este documento define las reglas exactas del dominio, instrucciones permitidas, límites deterministas, semántica de errores, definición de paso pedagógico y política de privacidad para la versión `v0.1` del motor y las primeras misiones (*Ruta del faro* y *El corredor*).

---

## 1. Modelo del mundo y límites estructurales

| Propiedad | Especificación `aula-v0.1` |
|---|---|
| Sistema de coordenadas | Enteros positivos base 1: `(x, y)`. Origen inferior izquierdo en `(1, 1)`. `x` crece al este (`East`), `y` crece al norte (`North`). |
| Dimensiones admitidas | `1 <= width <= 100`, `1 <= height <= 100` (validadas antes de reservar memoria). Las misiones del piloto usan `4 × 3` (*Ruta del faro*) y corredores `1 × 1` a `6 × 1`. |
| Orientaciones | `North`, `East`, `South`, `West`. |
| Paredes | El perímetro exterior bloquea el paso de forma implícita. Las paredes internas son **bilaterales**: una pared entre `(x, y)` y su vecina adyacente bloquea el movimiento en ambos sentidos. |
| Zumbadores / fichas | Conteo finito sin signo (`u32`, `0..=u32::MAX`) tanto en cada casilla como en la mochila de Karel. Las operaciones usan aritmética comprobada (sin desbordamiento). El soporte para `infinito` se reserva para perfiles posteriores. |
| Restricción didáctica *Ruta del faro* | En la modalidad `Refuta` y en la verificación exhaustiva del ejercicio base, cada casilla del recorrido admite `0`, `1` o `2` fichas (`3⁹ = 19 683` mapas). Las casillas fuera del recorrido tienen `0` fichas. |
| Determinismo | Estructuras ordenadas (`BTreeMap`) y ausencia de reloj, aleatoriedad o estado de interfaz en el núcleo. Misma versión, entrada, límites y perfil producen siempre el mismo resultado, error y contadores. |

> **Nota sobre compatibilidad con `demo/movil.html`:** El prototipo web usa coordenadas SVG base 0 con origen **superior izquierdo** (`y` hacia abajo). La correspondencia con el perfil `aula-v0.1` (`4 × 3`) es: `x_karel = x_svg + 1`, `y_karel = 3 - y_svg`. Así, `[0, 2]` en el prototipo corresponde a `(1, 1)` y `[0, 0]` (el faro) corresponde a `(1, 3)`.

---

## 2. Lenguaje permitido en `aula-v0.1`

La interfaz construye el programa estructurado directamente (sin requerir parser textual en `v0.1`).

### 2.1 Instrucciones primitivas

| Instrucción | Efecto | Error recuperable posible |
|---|---|---|
| `move` | Avanza 1 casilla en la dirección actual. | `WallOrBorderBlocked` si el frente está bloqueado por borde o pared bilateral. |
| `turn_left` | Gira 90° en sentido antihorario (`E → N → W → S → E`). | Ninguno. |
| `pick_beeper` | Retira 1 ficha de la casilla actual y la suma a la mochila. | `EmptyCell` si la casilla tiene `0`; `BeeperOverflow` si la mochila excede el límite finito. |
| `put_beeper` | Retira 1 ficha de la mochila y la deposita en la casilla actual. | `EmptyBag` si la mochila tiene `0`; `BeeperOverflow` si la casilla excede el límite finito. |
| `turn_off` | Detiene la ejecución con estado normal `HaltedNormally`. | Ninguno. |

### 2.2 Control estructurado

- `sequence`: lista ordenada de sentencias.
- `if`: ejecución condicional si la condición es verdadera.
- `if_else`: bifurcación condicional con rama `then` y rama `else`.
- `repeat`: repetición fija de `n` iteraciones (`0 <= n <= max_repeat_count`).
- `while`: ciclo condicional que evalúa la condición antes de cada iteración.

### 2.3 Sensores y conectores lógicos

**Subconjunto mínimo activo en las misiones v0.1:**
- `front_is_clear`
- `next_to_beeper`
- `not`

**Sensores estándar permitidos por el perfil en `karel-core`:**
- Dirección / paredes: `front_is_clear`, `front_is_blocked`, `left_is_clear`, `left_is_blocked`, `right_is_clear`, `right_is_blocked`.
- Zumbadores: `next_to_beeper`, `not_next_to_beeper`, `any_beeper_in_bag`, `no_beeper_in_bag`.
- Orientación: `facing_north`, `facing_east`, `facing_south`, `facing_west`, `not_facing_north`, `not_facing_east`, `not_facing_south`, `not_facing_west`.
- Conectores booleanos: `not`, `and`, `or`.

**Fuera de alcance en `aula-v0.1` (post-piloto, ver sección 5 del plan):** procedimientos, recursión, parámetros con signo (`precede`/`sucede`), `infinito`, `continúa`/`rompe`, importación/exportación XML, Java y Pascal de ReKarel.

---

## 3. Presupuesto determinista por defecto

Todos los límites son contadores lógicos independientes del hardware y del tiempo de reloj. Un ciclo sin movimientos ni cambios observables **debe** agotar el presupuesto de operaciones internas o evaluaciones de instrucciones sin bloquear la interfaz.

| Límite | Valor por defecto (`aula-v0.1`) | Propósito |
|---|---:|---|
| `max_internal_ops` | `10 000` | Cota dura de transiciones internas de la máquina virtual (protege contra ciclos vacíos o sin progreso). |
| `max_instructions` | `2 000` | Cota de instrucciones del lenguaje ejecutadas (primitivas y decisiones de control). |
| `max_pedagogical_steps` | `500` | Cota de pasos visibles para el alumno en la traza interactiva. |
| `max_moves` | `500` | Máximo de avances (`move`). |
| `max_turns` | `500` | Máximo de giros (`turn_left`). |
| `max_picks` | `1 000` | Máximo de recolecciones (`pick_beeper`). |
| `max_puts` | `1 000` | Máximo de depósitos (`put_beeper`). |
| `max_nesting_depth` | `16` | Profundidad máxima de anidamiento de `if`, `if_else`, `repeat`, `while` y `sequence`. |
| `max_repeat_count` | `1 000` | Valor máximo del contador literal de un `repeat`. |
| `max_history_entries` | `1 000` | Tamaño máximo del historial acotado para retroceder (`step_backward`). |

Las pruebas específicas de agotamiento de presupuesto (p. ej. ciclo sin progreso en `corredor_cases.json`) pueden fijar presupuestos más pequeños de forma explícita y reproducible en el propio caso de prueba.

---

## 4. Separación entre error de ejecución y objetivo incumplido

El motor (`karel-core`) **no conoce** la meta pedagógica de una misión; únicamente informa cómo terminó la máquina virtual (`StopReason`). La capa de misiones (`karel-lessons`) evalúa por separado si el estado final satisface los criterios del reto.

| Capa | Estado | Significado | Ejemplo |
|---|---|---|---|
| Motor (`karel-core`) | `HaltedNormally` | El programa alcanzó `turn_off` o el final sin error ni exceso de presupuesto. | Pasillo de 6 con 3 avances; *Ruta del faro* con `if` sobre el mapa base. |
| Motor (`karel-core`) | `RuntimeError(err)` | Acción ilegal o coordenada inválida. Incluye posición `(x, y)`, orientación y ubicación en el programa (`NodeId`). **No altera el mundo ni la mochila.** | Pasillo de 2 con 3 avances (falla en el 2.º `move` en `(2, 1)`); `pick_beeper` en casilla vacía; `put_beeper` con mochila vacía. |
| Motor (`karel-core`) | `BudgetExceeded(limit)` | Se agotó un contador determinista antes de terminar. | Ciclo `while front_is_clear {}` sin avance. |
| Misión (`karel-lessons`) | `GoalMet` | Terminó normalmente **y** cumple todos los criterios de aceptación del reto. | *Ruta del faro* con `while`: termina en `(1, 3)` mirando al oeste, mochila `5`, suelo `0`. |
| Misión (`karel-lessons`) | `GoalUnmet(reason)` | Terminó normalmente (o con error/límite), pero no cumple la meta esperada. | Pasillo de 6 con 3 avances: sin error de ejecución, pero objetivo incumplido (posición `(4, 1)` en vez de `(6, 1)`). *Ruta del faro* con `if`: sin error de ejecución, pero deja `1` ficha en `(4, 1)`. |

### Garantías de sesión y reversibilidad
1. **Semántica única:** ejecución en lote (`run_fast`) y ejecución interactiva (`step_forward`) usan la misma función de transición y producen exactamente el mismo estado final, `StopReason` y contadores.
2. **Atomicidad ante error:** un `move` bloqueado, `pick_beeper` en vacío o `put_beeper` con mochila vacía deja posición, orientación, casillas y mochila intactos.
3. **Retroceso y repetición fiel:** tras fallar por pared, `step_backward` restaura el estado y los contadores exactos del paso previo; re-ejecutar reproduce el mismo error en el mismo punto sin duplicar contadores.
4. **Edición invalida el historial:** modificar el mundo (p. ej. fichas o paredes) invalida la traza futura y previa de ejecución. Deshacer una edición del mapa es distinto de retroceder la ejecución.

---

## 5. Definición de paso pedagógico

`karel-core` distingue tres niveles de granularidad:

1. **Operación interna de la VM:** un paso del bucle iterativo con pila explícita (p. ej. empujar/desempujar marcos de control, preparar la siguiente iteración).
2. **Instrucción del lenguaje:** ejecución de una primitiva (`move`, `turn_left`, `pick_beeper`, `put_beeper`, `turn_off`) o evaluación de una condición de control (`if`, `if_else`, `while`).
3. **Paso pedagógico:** la unidad comprensible que la interfaz muestra al estudiante al avanzar o retroceder.

En `aula-v0.1`:
- Produce un **paso pedagógico** cada:
  - primitiva ejecutada con éxito (`move`, `turn_left`, `pick_beeper`, `put_beeper`, `turn_off`);
  - evaluación de condición observable relevante (`if`/`if_else`/`while`) cuando la UI necesita explicar por qué entró o salió de una rama o por qué se detuvo;
  - error en tiempo de ejecución (`RuntimeError`) o agotamiento de presupuesto (`BudgetExceeded`).
- Un paso pedagógico conserva: estado del mundo resultante (o sin cambios ante error), contador de pasos/instrucciones/operaciones internas consumidos, `NodeId` activo, valor del sensor consultado (si aplica) y una explicación breve de por qué avanzó, recogió, giró o se detuvo.
- **Diferencia con `demo/movil.html`:** en el prototipo web, un «paso» agrupa la revisión completa de una casilla (p. ej. `10` cuadros: estado inicial + `9` casillas revisadas) y oculta los giros (`turn_left`) tras flechas dibujadas en el mapa. En Rust, la trayectoria de *Ruta del faro* surge explícitamente de instrucciones `move` y `turn_left`. La interfaz puede agrupar o resaltar los pasos por casilla como vista resumida sin alterar los contadores del motor.

---

## 6. Diferencias conocidas respecto al prototipo web y ReKarel

- **`demo/movil.html` (prototipo JS):**
  - Visita 9 posiciones de un arreglo en lugar de ejecutar `move`/`turn_left`.
  - La opción `r=2` («Recoge una aunque no haya fichas.») existe en el prototipo para ilustrar un fallo inmediato en casilla vacía; no forma parte de los 3 programas de aceptación de la sección 2 de [Plan-Karel-Rust.md](../Plan-Karel-Rust.md), pero se documenta como caso de referencia adicional en `fixtures/motor/faro_base.json`.
  - El prototipo incluye 7 modalidades (`Predice`, `Construye`, `Audita`, `Refuta`, `Repara`, `Dirige`, `Programa`). En `v0.1` las rúbricas cubren las 4 modalidades núcleo del plan (`Predice`, `Construye`, `Audita`, `Refuta`).
- **ReKarel (referencia externa):**
  - La instancia consultada en [04-motor.md](04-motor.md) reporta lenguaje `2.3` y núcleo `3.1.0-beta.7`.
  - `aula-v0.1` no implementa parámetros con signo (`precede(0) = -1`), infinito ni el dialecto completo Pascal/Java. No debe declararse paridad con ReKarel ni aval de la OMI.

---

## 7. Organización de fixtures

Siguiendo la sección 3 de [Plan-Karel-Rust.md](../Plan-Karel-Rust.md), las pruebas de comportamiento del motor y las rúbricas para evaluar al estudiante se mantienen estrictamente separadas:

- `fixtures/motor/faro_base.json` — Mundo base `4 × 3`, recorrido de 9 casillas, 3 programas de aceptación (con totales exhaustivos `512`, `19 683` y `6 561` de `19 683` y localización exacta de defectos), además de los 4 mapas nombrados del prototipo y el caso adicional `r=2` del prototipo.
- `fixtures/motor/corredor_cases.json` — Los 8 oráculos de aceptación de [04-motor.md](04-motor.md) más casos negativos de error (mochila vacía, casilla vacía, coordenada inválida, pared bilateral).
- `fixtures/rubrics/modalidades_v0.1.json` — Plantillas de rúbrica para `Predice`, `Construye`, `Audita` y `Refuta` (y criterios comunes de salida).

---

## 8. Privacidad por defecto

- La aplicación y las sesiones del piloto operan **sin conexión a red, sin cuenta de usuario y sin envío de datos**.
- **No se guardan respuestas personales por defecto.** Las predicciones, justificaciones, niveles de confianza y mapas creados por el alumno viven en memoria local durante la sesión y se descartan al reiniciar o cerrar la actividad, salvo que una capa opcional de investigación explícitamente autorizada esté habilitada.
- Cualquier registro externo de investigación pertenece a una capa separada, **apagada por defecto**, y nunca forma parte del estado reversible de la máquina virtual ni afecta las pruebas del motor.
