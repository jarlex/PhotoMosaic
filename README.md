# Photo Mosaic

Aplicación para generar mosaicos fotográficos optimizados para impresión,
distribuyendo automáticamente un conjunto de imágenes en el menor número
posible de páginas y maximizando el aprovechamiento del papel.

## Objetivo

Permitir al usuario seleccionar un número indeterminado de fotografías,
establecer las dimensiones de las páginas y de las fotografías, y generar
un documento listo para imprimir, minimizando el desperdicio de papel.

## Características

### Gestión de imágenes

- Carga múltiple de fotografías.
- Soporte para JPG, JPEG, PNG, WebP y TIFF.
- Importación mediante Drag & Drop.
- Posibilidad de eliminar y reordenar fotografías.
- Configuración del número de copias de cada fotografía.
- Vista previa de las imágenes cargadas.

### Configuración de página

- Formatos predefinidos: A3, A4, A5, Carta, etc.
- Dimensiones personalizadas.
- Unidades de medida: milímetros y centímetros.
- Orientación vertical, horizontal o automática.
- Márgenes de impresión configurables.
- Color de fondo configurable (blanco por defecto).

### Configuración de fotografías

- Ancho y alto personalizados.
- Separación configurable entre fotografías.
- Rotación automática de 90 grados.
- Resolución configurable (300 DPI por defecto).
- Modos de ajuste:
  - Contain: mantener las proporciones sin recortar.
  - Cover: rellenar el espacio recortando la imagen.
  - Stretch: adaptar la imagen a las dimensiones establecidas.
- Marcas de corte opcionales.

### Motor de optimización

El sistema utilizará algoritmos de empaquetado bidimensional
(2D Bin Packing) para distribuir las fotografías sobre las páginas.

Algoritmos candidatos:

- MaxRects.
- Guillotine.
- Skyline.
- Grid Packing.

El motor deberá evaluar diferentes configuraciones para:

- Minimizar el número de páginas.
- Maximizar la superficie utilizada.
- Minimizar los espacios vacíos.
- Evaluar diferentes orientaciones de página.
- Combinar fotografías horizontales y verticales.
- Evitar solapamientos.
- Respetar los márgenes y separaciones establecidos.
- Mantener las dimensiones físicas de las fotografías.

En caso de utilizar algoritmos heurísticos, se seleccionará la mejor
distribución encontrada, sin garantizar necesariamente el óptimo global.

### Vista previa

- Visualización de todas las páginas generadas.
- Navegación entre páginas.
- Zoom.
- Visualización de márgenes.
- Visualización de marcas de corte.
- Regeneración automática al modificar la configuración.

### Exportación

- PDF multipágina.
- PNG por página.
- JPEG por página.
- Impresión directa.
- Exportación de todas las páginas en un archivo ZIP.
- Conservación de las dimensiones físicas originales.

## Flujo de trabajo

1. Cargar las fotografías.
2. Seleccionar el tamaño de página.
3. Establecer el tamaño de las fotografías.
4. Configurar márgenes y separaciones.
5. Ejecutar el algoritmo de optimización.
6. Visualizar el resultado.
7. Exportar o imprimir las páginas generadas.

## Estadísticas

La aplicación mostrará las siguientes estadísticas:

- Número total de fotografías.
- Número total de páginas.
- Número de fotografías por página.
- Porcentaje de superficie aprovechada.
- Porcentaje de superficie desperdiciada.
- Superficie total de papel utilizada.
- Páginas ahorradas respecto a una distribución convencional.

## Requisitos no funcionales

- Procesamiento local de las imágenes.
- Funcionamiento sin conexión a Internet.
- Interfaz intuitiva y responsive.
- Soporte para grandes cantidades de imágenes.
- Optimización del consumo de memoria.
- Procesamiento concurrente cuando sea posible.
- Conservación de la calidad de las imágenes originales.
- Compatibilidad multiplataforma.

## Criterios de aceptación

- Todas las fotografías deben aparecer en el documento generado.
- Ninguna fotografía puede solaparse con otra.
- Ninguna fotografía puede exceder el área de impresión.
- Las dimensiones físicas deben respetarse durante la exportación.
- Los márgenes y separaciones deben respetarse.
- El resultado debe minimizar el número de páginas.
- El PDF debe poder imprimirse a escala 1:1, sin ajustes automáticos.

## Roadmap

- [ ] Carga y gestión de imágenes.
- [ ] Configuración de páginas.
- [ ] Configuración de fotografías.
- [ ] Motor de optimización.
- [ ] Rotación automática.
- [ ] Vista previa multipágina.
- [ ] Exportación a PDF.
- [ ] Exportación a PNG y JPEG.
- [ ] Marcas de corte.
- [ ] Estadísticas de optimización.
- [ ] Impresión directa.
- [ ] Guardado de perfiles de configuración.
- [ ] Soporte para fotografías de diferentes tamaños.
- [ ] Tests unitarios y de integración.
- [ ] Distribución multiplataforma.
