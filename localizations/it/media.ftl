lib-section-all = Tutto
lib-section-symbols = Simboli
lib-section-media =
    { $n ->
        [0] Media
       *[other] Media ({ $n })
    }
media-videos = Video
media-images = Immagini
media-none-selected = Nessuna immagine o video selezionato
media-about-image = Immagine, { $width } × { $height }
media-about-video =
    { $n ->
        [one] Video, { $width } × { $height }, { $n } fotogramma
       *[other] Video, { $width } × { $height }, { $n } fotogrammi
    }
media-empty = Ancora nessuna immagine, video o audio
media-empty-hint = Importali o trascinali sulla finestra, poi trascinali sulla linea temporale.
media-drag-hint = Trascina su un livello della linea temporale, o sulla riga vuota sotto i livelli per uno nuovo.
media-import = Importa immagini, video e audio nella libreria
media-place-here = Posiziona all’indicatore di riproduzione
media-place-new-layer = Posiziona su un nuovo livello
media-delete = Elimina dalla libreria
media-delete-step = Elimina dalla libreria
media-cannot-delete = Impossibile eliminare: { $error }
media-import-step = Importa nella libreria
media-place-step = Posiziona sulla linea temporale
media-cannot-place = Impossibile posizionarlo: { $error }
media-cannot-trim = La clip non può iniziare lì: c’è un fotogramma chiave in mezzo, o il video non ha un fotogramma precedente
media-reading = Lettura di { $name }...
media-in-library = { $name } è nella libreria: trascinalo sulla linea temporale
media-error = Impossibile importare { $name }: { $error }
media-too-large = il file è troppo grande per un’immagine
media-leave-symbol = Esci dal simbolo per importare immagini e video
video-in-library =
    { $n ->
        [one] { $name } è nella libreria come { $n } fotogramma: trascinalo sulla linea temporale
       *[other] { $name } è nella libreria come { $n } fotogrammi: trascinalo sulla linea temporale
    }
video-to-library = Aggiungi solo alla libreria
video-to-library-tip = Tieni il video nella libreria e trascinalo tu sulla linea temporale, invece di metterlo su un nuovo livello all’indicatore di riproduzione.
video-note-library = Il video va nella libreria. Trascinalo su un livello della linea temporale, o sotto i livelli per uno nuovo, e disegnaci sopra. Suona con il suo audio e si esporta con l'animazione.
media-about-sound = con { $seconds } s di audio
video-sound-left-out = L'audio è stato escluso: { $why }
media-audio = Audio
media-about-audio = Audio, { $seconds } s
media-cannot-move-sound = Impossibile spostare l'audio: { $error }
media-replace = Sostituisci immagine con…
