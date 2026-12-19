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
  <a href="apps/README.md">Aplicaciones</a> ·
  <a href="docs/robustez-motor.md">Pruebas de robustez</a>
</p>

**KarelRust es un motor de Karel escrito en Rust para enseñar programación y evaluar soluciones sin conexión a internet.**

Empecé este proyecto con una pregunta para mis alumnos de primer semestre. Si una IA te entrega un programa y funciona a la primera, **¿qué tendrías que probar para confiar en él?**

Me interesa que desde el primer día puedas dar instrucciones, anticipar qué va a hacer Karel y poner a prueba tus ideas, incluso si todavía no sabés escribir código. Por eso elegí un mundo donde podés mover una pared, dejar un zumbador más o volver al paso exacto en que tu predicción dejó de coincidir con lo que pasó.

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

## El motor

Los dos perfiles comparten el tablero, los muros y las acciones de Karel. Cada perfil tiene sus propias reglas para contar instrucciones. Dentro de cada uno, podés ejecutar de corrido o avanzar paso a paso y comparar el resultado.

- **Aula.** [El motor](crates/karel-core) recibe programas estructurados que una interfaz puede construir con botones. [Las misiones](crates/karel-lessons) definen qué tiene que lograr el alumno y cómo se evalúa su solución.
- **Competencia.** [El compilador](crates/karel-core/src/language) acepta Karel Pascal, Karel Java y módulos JSON. Admite procedimientos, parámetros enteros, recursión directa y mutua, funciones con retorno y archivos XML de competencia. El depurador permite poner puntos de interrupción, consultar la pila de llamadas y retroceder.

El motor usa contadores de instrucciones y acciones para aplicar los límites. El historial guarda los cambios de cada paso. Así podés volver a una decisión anterior y revisar qué había en el tablero, qué llevaba Karel en la mochila y qué función estaba ejecutando.

### Ejecutá un programa de competencia

El [ejemplo de recursión](fixtures/competition/recursion.pas) recoge los zumbadores de un pasillo y se detiene frente a una pared. El primer comando compara el resultado con la salida esperada. El segundo muestra el mismo programa en Karel Java.

```bash
cargo run --locked --release -p karel-cli -- run fixtures/competition/recursion.pas fixtures/competition/recursion.in --expected fixtures/competition/recursion.out
cargo run --locked --release -p karel-cli -- format fixtures/competition/recursion.pas java
```

## Cómo compruebo que funciona

| Prueba | Resultado de la última revisión |
| --- | ---: |
| Pruebas de Rust en desarrollo y en `release` | 80 de 80 en cada configuración |
| Casos y traducciones de ReKarel-TestSuite | 551 de 551 |
| Comparaciones fijas de XML y contadores con ReKarel | 202 de 202 |
| Comparaciones generadas sin capturas | 25 000 de 25 000 |
| Comparaciones generadas con capturas | 9 686 de 10 000 |

**Hay una diferencia conocida con ReKarel 3.1.0-beta.7.** En [este ejemplo](fuzz/seeds/source/snapshots.java), Karel debe girar tres veces y registrar su estado después de cada giro. ReKarel termina tras el primero. En KarelRust mantuve los tres giros porque registrar lo que ocurre debe dejar intacto el contador del ciclo. Si necesitás que ambos motores den el mismo veredicto, evitá usar `snapshot()` dentro de `iterate`.

El [informe de robustez](docs/robustez-motor.md) explica cómo reproducir las 314 diferencias y cómo se hicieron las campañas de fuzzing. Para correr las pruebas locales, usá estos comandos.

```bash
cargo test --locked --workspace --all-features
cargo test --locked --release --workspace --all-features
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
```

## Para seguir explorando

| Si querés… | Empezá por… |
| --- | --- |
| Cambiar un reto o sus criterios de evaluación | [Misiones](crates/karel-lessons) y [rúbricas](fixtures/rubrics) |
| Probar mundos y programas desde la terminal | [Consola](crates/karel-cli) y [ejemplos](fixtures/competition) |
| Compilar las aplicaciones de macOS, iOS y Android | [Guía de aplicaciones](apps/README.md) |
| Usar el motor desde Swift o Kotlin | [Puente UniFFI](crates/karel-ffi) y [contrato de la interfaz](docs/ffi-contract.md) |
| Revisar los límites y medir el rendimiento | [Informe técnico](docs/motor-competencia.md), [mediciones](docs/motor-revision.csv) y [script de pruebas](scripts/bench-engine.sh) |

## Lo que sigue

Quiero que un profesor pueda definir las condiciones de un reto y que el motor busque un mapa donde falle una solución. En la Ruta del faro ya podemos recorrer todas las combinaciones de un problema pequeño. El siguiente desafío es encontrar contraejemplos útiles en mundos más grandes y estudiar qué aprende el alumno cuando tiene que explicar el fallo.

También quedan pendientes las mediciones en teléfonos físicos, la integración del perfil de competencia en las aplicaciones y la distribución para Windows y Linux.
