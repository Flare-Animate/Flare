lib-section-all = Все
lib-section-symbols = Символы
lib-section-media =
    { $n ->
        [0] Медиа
       *[other] Медиа ({ $n })
    }
media-videos = Видео
media-images = Изображения
media-none-selected = Не выбрано ни изображение, ни видео
media-about-image = Изображение, { $width } × { $height }
media-about-video =
    { $n ->
        [one] Видео, { $width } × { $height }, { $n } кадр
        [few] Видео, { $width } × { $height }, { $n } кадра
       *[other] Видео, { $width } × { $height }, { $n } кадров
    }
media-empty = Пока нет изображений, видео и звуков
media-empty-hint = Импортируйте их или перетащите в окно, а затем перетащите на временную шкалу.
media-drag-hint = Перетащите на слой временной шкалы или на пустую строку под слоями, чтобы создать новый.
media-import = Импортировать изображения, видео и звуки в библиотеку
media-place-here = Поместить у указателя воспроизведения
media-place-new-layer = Поместить на новый слой
media-delete = Удалить из библиотеки
media-delete-step = Удалить из библиотеки
media-cannot-delete = Не удаётся удалить: { $error }
media-import-step = Импорт в библиотеку
media-place-step = Поместить на временную шкалу
media-cannot-place = Не удаётся поместить: { $error }
media-cannot-trim = Клип не может начинаться там: мешает ключевой кадр, или у видео нет более раннего кадра
media-reading = Чтение { $name }...
media-in-library = { $name } в библиотеке: перетащите на временную шкалу
media-error = Не удаётся импортировать { $name }: { $error }
media-too-large = файл слишком велик для изображения
media-leave-symbol = Выйдите из символа, чтобы добавить изображения и видео
video-in-library =
    { $n ->
        [one] { $name } в библиотеке, { $n } кадр: перетащите на временную шкалу
        [few] { $name } в библиотеке, { $n } кадра: перетащите на временную шкалу
       *[other] { $name } в библиотеке, { $n } кадров: перетащите на временную шкалу
    }
video-to-library = Только добавить в библиотеку
video-to-library-tip = Оставить видео в библиотеке и самому перетащить на временную шкалу, а не класть на новый слой у указателя воспроизведения.
video-note-library = Видео попадёт в библиотеку. Перетащите его на слой временной шкалы или под слои для нового и рисуйте поверх. Оно играет со звуком и экспортируется вместе с анимацией.
media-about-sound = со звуком ({ $seconds } с)
video-sound-left-out = Звук не добавлен: { $why }
media-audio = Аудио
media-about-audio = Звук, { $seconds } с
media-cannot-move-sound = Не удалось переместить звук: { $error }
media-replace = Заменить изображение на…
