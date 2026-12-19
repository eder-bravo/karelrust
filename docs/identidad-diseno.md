# Identidad visual de Karel

La punta de la flecha indica hacia dónde va Karel. La flecha y la bandera comparten con la mochila el trazo violeta, las uniones redondeadas y el relleno lavanda. La misma silueta aparece en el tablero, en la cabecera y en el icono de inicio.

## Piezas del tablero

| Pieza | Forma y color | Comportamiento |
| --- | --- | --- |
| [Karel](../design/brand/karel-mark.svg) | Flecha de cuerpo recto con hombros y punta redondeados | La flecha gira alrededor del centro de la casilla. |
| [Zumbador](../design/brand/karel-beeper.svg) | Círculo amarillo claro con cifra oscura | Su tamaño y su posición se mantienen cuando Karel pasa por la casilla. La cifra siempre se lee en vertical. |
| [Meta](../design/brand/karel-goal.svg) | Bandera lavanda sobre fondo lila claro | El fondo permanece. Karel sustituye a la bandera mientras ocupa la casilla. La cifra sigue en primer plano. |
| [Mochila](../design/brand/karel-bag.svg) | Mochila lavanda con bolsillo dorado | La cifra a su lado indica cuántas fichas se han recogido. |

Los ejes empiezan en (1,1) abajo a la izquierda. La ruta discontinua pasa por el centro de cada casilla. La flecha original apunta al este. Para mirar al norte gira −90°, al oeste 180° y al sur 90°.

Todas las capas comparten centro. La medida base es el lado de celda con un máximo de 76 pt en Apple o 76 dp en Android. La flecha usa el 83 %, la bandera el 74 %, la ficha el 44 % y la tipografía de la cifra el 28 %. La celda conserva sus dimensiones al avanzar y retroceder.

## Recursos y verificación

[Los SVG y sus estilos](../design/brand) definen las formas. [El script de compilación](../scripts/brand-assets.sh) genera los iconos del tablero, la versión de error del zumbador y los iconos de inicio. SwiftUI y Android Canvas dibujan la cifra con texto nativo. El motor Rust es independiente de estos recursos.

[La paleta](../design/tokens.json) documenta el tema claro de las vistas nativas. La variante oscura queda como referencia de diseño. El tablero se presenta sobre blanco, con líneas finas y una sola acción principal por pantalla.

Para revisar una modificación, compara los pasos 19, 21, 22 y 23 en el [recorrido de 7 × 7](../output/capturas/alineacion/index.html) y los pasos 28, 29 y 31 en la [meta de 4 × 3](../output/capturas/meta/index.html). Comprueba que la cifra conserva su posición al cambiar el símbolo de fondo y que la bandera vuelve al retroceder.
