# Ruta del faro en dispositivos locales

## Recorrido de macOS

Al abrir Karel en Mac, **Explora** permite avanzar, girar a la izquierda, recoger y dejar un zumbador. La sugerencia cambia según la posición, la orientación y la mochila. Puedes pasar a **Construye** cuando quieras. Allí preparas una secuencia de hasta 16 instrucciones antes de ejecutarla.

En **Construye**, selecciona un paso y toca una acción para sustituirlo. También puedes quitar el paso seleccionado. Usa los controles junto a **Ejecutar** para avanzar, retroceder o volver al inicio del programa. El paso que ves en el tablero queda resaltado. Cuando corriges una acción, el tablero vuelve al inicio para que puedas probar el plan actualizado.

En **Predice** estimas el resultado de una regla. En **Refuta** seleccionas un zumbador y después otra casilla de la ruta. En **Repara** pruebas una regla en tu mapa y en otro con un zumbador en la meta. **Audita** presenta dos soluciones en orden aleatorio. Basta un fallo reproducible para rechazar una solución. Para aceptarla en los tres mapas hay que superar las tres pruebas.

El menú **Recorrido** permite cambiar de actividad o abrir **Ruta del faro · libre**. El progreso se conserva durante la sesión. Tras compilar para macOS, ejecuta `scripts/test-journey.sh` para comprobar el flujo con Rust y los enlaces Swift.

## Ruta del faro en modo libre

En iOS y Android esta es la vista inicial. Incluye Predice y Refuta. Empieza en 7 × 7. En el menú de tres puntos puedes cambiar al tablero clásico de 4 × 3 o restaurar la distribución inicial. Toca el nombre del modo para cambiarlo y la regla bajo el tablero para elegir entre tres programas.

En Predice, fija una cantidad y pulsa **Comprobar**. En Refuta, toca cada casilla de la ruta para alternar entre cero, una y dos fichas. Prueba el mapa, pausa y revisa pasos hacia atrás o hacia adelante. Los mapas y las respuestas permanecen en memoria.

## Compilación de prueba en un Mac con Apple Silicon

Los scripts se ejecutan desde la raíz y generan los archivos en `target/preview/`. Son compilaciones locales con firma de desarrollo. Los scripts convierten los SVG de [design/brand](../design/brand) a PNG e iconos de aplicación con `rsvg-convert`. Si falta, instala `librsvg` con `brew install librsvg`.

```bash
rustup target add aarch64-apple-ios-sim aarch64-linux-android
scripts/apple-preview.sh mac
open target/preview/mac/Karel.app
scripts/apple-preview.sh ios
scripts/android-preview.sh
```

La vista de escritorio comparte SwiftUI con la de iOS. Se necesita Xcode con los SDK de macOS e iOS. Para Android, el script utiliza JDK 17, plataforma 36, Build Tools 36.1.0, NDK 29.0.14206865 y el compilador Kotlin 2.2.20 incluido en Gradle 9.2.0. Se puede indicar el directorio de bibliotecas del compilador con `KOTLIN_COMPILER_LIB`. La primera compilación descarga JNA 5.17.0 de Maven Central y comprueba su huella. La aplicación funciona sin conexión.

## Abrir en los simuladores

Con un único iPhone arrancado, instala la app de prueba. La copia temporal permite que el simulador acceda al paquete desde un disco local.

```bash
preview_dir=$(mktemp -d)
ditto target/preview/ios/Karel.app "$preview_dir/Karel.app"
xcrun simctl install booted "$preview_dir/Karel.app"
xcrun simctl launch booted com.ederbravo.karel.preview
```

El binario del simulador funciona en Apple Silicon. Para compilar en un iPhone físico se necesita otro destino y una firma de dispositivo. En el Mac de prueba se usó el ejecutable instalado de CoreSimulator en `/Library/Developer/PrivateFrameworks/CoreSimulator.framework/Resources/bin/simctl` porque el lanzador de Xcode esperaba completar la configuración inicial.

Con un emulador de Android ARM64 abierto, instala la APK y abre la actividad.

```bash
adb="$HOME/Library/Android/sdk/platform-tools/adb"
"$adb" -e install -r target/preview/Karel.apk
"$adb" -e shell am start -n com.ederbravo.karel.preview/.KarelActivity
```

## Comprobación manual

En el tablero de 7 × 7, la primera regla recoge siete fichas y deja una en (3,3). La segunda recoge las ocho. La tercera puede pasar en el mapa inicial porque la meta está vacía. Coloca una ficha en la meta para comprobar si la visita. En el clásico, la primera regla deja una ficha en (4,1).
