<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/karelrust-header-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="design/brand/karelrust-header.svg">
    <img alt="KarelRust — Motor de Karel en Rust" src="design/brand/karelrust-header.svg" width="520">
  </picture>
</p>

<p align="center">
  <a href="#probá-la-ruta-del-faro">Primer reto</a> ·
  <a href="#el-motor">Motor</a> ·
  <a href="#aplicaciones">Aplicaciones</a> ·
  <a href="docs/transferencias.md">Pruebas y rendimiento</a>
</p>

**Con KarelRust podés aprender a programar, probar un programa en distintos mapas y volver al paso donde falló.** El motor está escrito en Rust y funciona sin conexión a internet.

Empecé este proyecto con una pregunta para mis alumnos de primer semestre. **Si un programa funciona a la primera, ¿qué tendrías que probar para confiar en él?** La pregunta importa también cuando una IA escribió el código.

Desde el primer día podés darle instrucciones a Karel con botones y anticipar qué va a hacer, aunque todavía no sepas escribir código. Después, cambiá el mapa y fijate si el mismo programa sigue funcionando. Si falla, buscá el paso exacto y explicá qué pasó.

## Probá la Ruta del faro

Karel tiene que recorrer nueve casillas, recoger todos los zumbadores y llegar al faro. En el mapa inicial hay cinco zumbadores repartidos así, en el orden en que Karel visita las casillas.

```text
Visita        1  2  3  4  5  6  7  8  9
Zumbadores    0  1  0  2  0  1  0  0  1
```

Dos programas llegan al faro con cuatro zumbadores en la mochila. Uno recoge un zumbador si encuentra alguno. El otro vacía cada casilla y se apaga en cuanto llega al faro.

**¿En qué casilla dejó cada uno el zumbador que falta?**

Con [Rust](rust-toolchain.toml) instalado, abrí una terminal en la raíz del repositorio y ejecutá la misión.

```bash
cargo run --locked -p karel-cli -- demo faro
```

<details>
<summary>Ver la respuesta y comparar las tres soluciones</summary>

El primer programa deja un zumbador en la cuarta casilla, donde había dos. El segundo deja el de la novena porque se apaga antes de recogerlo. Para distinguir los errores hace falta mirar el suelo además de la mochila.

Ahora permití que cada casilla tenga cero, uno o dos zumbadores. Eso da 3⁹ = 19 683 mapas posibles para el mismo recorrido.

| Regla | Mochila en el mapa inicial | Mapas resueltos |
| --- | ---: | ---: |
| Si hay un zumbador, recoger uno | 4 | 512 de 19 683 |
| Vaciar cada casilla salvo la última | 4 | 6 561 de 19 683 |
| Mientras haya zumbadores, seguir recogiendo | 5 | 19 683 de 19 683 |

Para verificar las tres reglas en todos los mapas, ejecutá este comando.

```bash
cargo run --locked -p karel-cli -- verify faro
```

</details>

Con un solo mapa podés demostrar que una solución falla. A ese mapa lo llamamos **contraejemplo**. Encontrarlo y explicar por qué falla el programa es una de las habilidades que quiero trabajar con KarelRust.

También podés [buscar un contraejemplo en laberintos de 3 × 3](docs/verificacion-motor.md#encontrar-un-mapa-que-refuta-una-solución). El buscador devuelve un mapa en el que falla el programa y una ruta que sí llega a la meta.

## Aplicaciones

En macOS, abrí **Explora** para conocer los controles. Después pasá a **Construye**, armá una secuencia con los botones y ejecutala. Podés reemplazar un paso, retroceder y volver a probar.

En iOS, abrí **Ruta de recolección** o **Travesía 100 × 100**. Tocá una instrucción, agregá otra y avanzá paso a paso. Si una función se llama a sí misma, abrí la pila para ver qué valor recibió en cada llamada. Podés volver al inicio sin borrar lo que escribiste.

En Android, probá **Predice** y **Refuta** en la Ruta del faro. En Predice, elegí cuántos zumbadores va a recoger Karel y comprobá tu respuesta. En Refuta, cambiá el mapa para encontrar un caso donde falle la regla. En iOS podés abrir esta misión con el argumento de inicio `--faro`. [Guía para compilar y probar las aplicaciones](apps/README.md)

## El motor

Para construir un [editor clásico de Karel](docs/karel-clasico.md), podés abrir y editar mundos, compilar Pascal o Java de Karel, depurar por pasos y evaluar la salida desde Rust, Swift o Kotlin. También podés abrir y guardar mundos MDO con sus reglas KEC.

Los dos perfiles comparten el tablero, los muros, los 18 sensores clásicos, las acciones de Karel y la gestión del historial. Cada perfil tiene sus propias reglas para contar instrucciones. Dentro de cada uno, podés ejecutar de corrido o avanzar paso a paso y comparar el resultado.

- **Aula.** [El motor](crates/karel-core) recibe programas estructurados que una interfaz puede construir con botones. [Las misiones](crates/karel-lessons) definen qué tiene que lograr el alumno y cómo se evalúa su solución.
- **Competencia.** [El compilador](crates/karel-core/src/language) acepta Karel Pascal, Karel Java y módulos JSON. Admite procedimientos, parámetros enteros, recursión directa y mutua, funciones con retorno y archivos XML de competencia. El depurador permite poner puntos de interrupción, consultar la pila de llamadas y retroceder.

El motor usa contadores de instrucciones y acciones para aplicar los límites. El historial guarda los cambios recientes hasta alcanzar el límite de pasos o de memoria. Por defecto, cada sesión reserva como máximo 8 MiB para el historial. Podés ajustar ese tope. Así podés volver a una decisión anterior y revisar qué había en el tablero, qué llevaba Karel en la mochila y qué función estaba ejecutando.

### Ejecutá un programa de competencia

El [ejemplo de recursión](fixtures/competition/recursion.pas) recoge los zumbadores de un pasillo y se detiene frente a una pared. El primer comando compara el resultado con la salida esperada. El segundo muestra el mismo programa en Karel Java.

```bash
cargo run --locked --release -p karel-cli -- run fixtures/competition/recursion.pas fixtures/competition/recursion.in --expected fixtures/competition/recursion.out
cargo run --locked --release -p karel-cli -- format fixtures/competition/recursion.pas java
```

También podés evaluar el programa [por reglas](fixtures/competition/recursion.rules.json). El juez comprueba la casilla final, la mochila y las casillas que había que limpiar. El reporte JSON incluye las reglas incumplidas y los contadores de cada fase.

```bash
cargo run --locked --release -p karel-cli -- judge fixtures/competition/recursion.in --rules fixtures/competition/recursion.rules.json fixtures/competition/recursion.pas
```

## Cómo compruebo que funciona

Si Karel tiene que recoger cien zumbadores y el límite le permite recoger solo ocho, me interesa saber dónde se detuvo, cuántos recogió y qué quedó en el suelo. Comparo esos datos al ejecutar de corrido, al avanzar paso a paso y al volver atrás.

En 741 mapas de 27 problemas de la OMI, los informes completos coincidieron con los de la versión anterior y con el depurador. El tiempo agregado de ejecución bajó de **124,63 a 107,47 ms** en una Mac con M4 Pro. Podés revisar [cómo hice la comparación](docs/transferencias.md) y ver [los 35 casos por separado](docs/rendimiento-transferencias.csv).

| Prueba de esta revisión | Resultado |
| --- | ---: |
| Pruebas de Rust en desarrollo y en `release` | 173 de 173 en cada configuración |
| Resultados de Lean contrastados con Rust | 36 844 de 36 844 |
| Casos y traducciones de ReKarel-TestSuite | 551 de 551 |
| Comparaciones fijas de XML y contadores con ReKarel | 202 de 202 |
| Comparaciones generadas sin capturas | 10 000 de 10 000 |
| Comparaciones generadas con capturas | 9 686 de 10 000 |
| Informes idénticos en ARM64 y x86_64 | 4 096 de 4 096 |
| Fuzzing de la máquina virtual, el código fuente, XML y JSON | 200 000 ejecuciones sin fallos |
| Mutaciones del juez detectadas | 25 de 25 compilables y 11 de 11 dirigidas |
| Cobertura del núcleo | 97,20 % de líneas y 91,24 % de ramas |

La [auditoría anterior](docs/aceptacion-motor.md) conserva los resultados de la campaña completa de mutaciones, los 10 millones de ejecuciones de fuzzing y las mediciones en iPhone físico y emulador Android. En esta revisión probé el puente de Swift y Kotlin en la Mac. Falta repetir las mediciones en teléfonos físicos.

**Hay una diferencia conocida con ReKarel 3.1.0-beta.7.** En [este ejemplo](fuzz/seeds/source/snapshots.java), Karel debe girar tres veces y registrar su estado después de cada giro. ReKarel termina tras el primero. En KarelRust mantuve los tres giros porque registrar lo que ocurre debe dejar intacto el contador del ciclo. Si necesitás que ambos motores den el mismo veredicto, evitá usar `snapshot()` dentro de `iterate`.

En [verificación y rendimiento](docs/verificacion-motor.md) explico cómo comparo la máquina virtual con un intérprete independiente, qué propiedades probé en Lean y cuánto cambia el tiempo de navegación al indexar los muros.

El [informe de robustez](docs/robustez-motor.md) explica cómo reproducir las 314 diferencias y cómo se hicieron las campañas de fuzzing. Para correr las pruebas locales, usá estos comandos.

```bash
cargo test --locked --workspace --all-features
cargo test --locked --release --workspace --all-features
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
python3 scripts/verify-audit.py
```

## Para seguir explorando

| Si querés… | Empezá por… |
| --- | --- |
| Cambiar un reto o sus criterios de evaluación | [Misiones](crates/karel-lessons) y [rúbricas](fixtures/rubrics) |
| Probar mundos y programas desde la terminal | [Consola](crates/karel-cli) y [ejemplos](fixtures/competition) |
| Compilar las aplicaciones de macOS, iOS y Android | [Guía de aplicaciones](apps/README.md) |
| Usar el motor desde Swift o Kotlin | [Puente UniFFI](crates/karel-ffi) y [contrato de la interfaz](docs/ffi-contract.md) |
| Revisar los límites y medir el rendimiento | [Informe técnico](docs/motor-competencia.md), [mediciones actuales](docs/rendimiento-transferencias.csv) y [script de comparación](scripts/compare-engine.py) |

## Lo que sigue

El próximo paso es probar la secuencia **Construye, Predice y Refuta** con alumnos de primer semestre. Primero armás un programa. Después probás un segundo mapa, señalás dónde falla y explicás qué cambió.

Quiero que un profe pueda definir las condiciones de un reto y que el motor le ayude a encontrar un mapa donde falle una solución. En la Ruta del faro ya podemos recorrer todas las combinaciones de un problema pequeño. Queda estudiar qué cambios en el mapa ayudan a los alumnos a explicar sus errores.
