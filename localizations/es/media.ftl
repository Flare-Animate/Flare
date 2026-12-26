lib-section-all = Todo
lib-section-symbols = Símbolos
lib-section-media =
    { $n ->
        [0] Medios
       *[other] Medios ({ $n })
    }
media-videos = Vídeos
media-images = Imágenes
media-none-selected = Ninguna imagen ni vídeo seleccionado
media-about-image = Imagen, { $width } × { $height }
media-about-video =
    { $n ->
        [one] Vídeo, { $width } × { $height }, { $n } fotograma
       *[other] Vídeo, { $width } × { $height }, { $n } fotogramas
    }
media-empty = Aún no hay imágenes, vídeos ni sonidos
media-empty-hint = Impórtalos o suéltalos en la ventana y luego arrástralos a la línea de tiempo.
media-drag-hint = Arrastra a una capa de la línea de tiempo, o a la fila vacía bajo las capas para crear una nueva.
media-import = Importar imágenes, vídeos y sonidos a la biblioteca
media-place-here = Colocar en la cabeza lectora
media-place-new-layer = Colocar en una capa nueva
media-delete = Eliminar de la biblioteca
media-delete-step = Eliminar de la biblioteca
media-cannot-delete = No se puede eliminar: { $error }
media-import-step = Importar a la biblioteca
media-place-step = Colocar en la línea de tiempo
media-cannot-place = No se puede colocar: { $error }
media-cannot-trim = El clip no puede empezar ahí: hay un fotograma clave en medio o el vídeo no tiene un fotograma anterior
media-reading = Leyendo { $name }...
media-in-library = { $name } está en la biblioteca: arrástralo a la línea de tiempo
media-error = No se puede importar { $name }: { $error }
media-too-large = el archivo es demasiado grande para una imagen
media-leave-symbol = Sal del símbolo para traer imágenes y vídeos
video-in-library =
    { $n ->
        [one] { $name } está en la biblioteca como { $n } fotograma: arrástralo a la línea de tiempo
       *[other] { $name } está en la biblioteca como { $n } fotogramas: arrástralo a la línea de tiempo
    }
video-to-library = Añadir solo a la biblioteca
video-to-library-tip = Guarda el vídeo en la biblioteca y arrástralo tú a la línea de tiempo, en lugar de ponerlo en una capa nueva en la cabeza lectora.
video-note-library = El vídeo va a la biblioteca. Arrástralo a una capa de la línea de tiempo, o bajo las capas para una nueva, y dibuja encima. Suena con su audio y se exporta con la animación.
media-about-sound = con { $seconds } s de sonido
video-sound-left-out = Se omitió su sonido: { $why }
media-audio = Audio
media-about-audio = Sonido, { $seconds } s
media-cannot-move-sound = No se puede mover el sonido: { $error }
media-replace = Reemplazar imagen por…
