lib-section-all = Alle
lib-section-symbols = Symbole
lib-section-media =
    { $n ->
        [0] Medien
       *[other] Medien ({ $n })
    }
media-videos = Videos
media-images = Bilder
media-none-selected = Kein Bild oder Video ausgewählt
media-about-image = Bild, { $width } × { $height }
media-about-video =
    { $n ->
        [one] Video, { $width } × { $height }, { $n } Bild
       *[other] Video, { $width } × { $height }, { $n } Bilder
    }
media-empty = Noch keine Bilder, Videos oder Töne
media-empty-hint = Importieren Sie sie oder ziehen Sie sie auf das Fenster, und ziehen Sie sie dann auf die Zeitleiste.
media-drag-hint = Auf eine Ebene der Zeitleiste ziehen, oder auf die leere Zeile unter den Ebenen für eine neue.
media-import = Bilder, Videos und Töne in die Bibliothek importieren
media-place-here = Am Abspielkopf platzieren
media-place-new-layer = Auf einer neuen Ebene platzieren
media-delete = Aus der Bibliothek löschen
media-delete-step = Aus der Bibliothek löschen
media-cannot-delete = Löschen nicht möglich: { $error }
media-import-step = In die Bibliothek importieren
media-place-step = Auf der Zeitleiste platzieren
media-cannot-place = Platzieren nicht möglich: { $error }
media-cannot-trim = Der Clip kann dort nicht beginnen: Ein Schlüsselbild ist im Weg, oder das Video hat kein früheres Bild
media-reading = { $name } wird gelesen...
media-in-library = { $name } ist in der Bibliothek: Ziehen Sie es auf die Zeitleiste
media-error = { $name } kann nicht importiert werden: { $error }
media-too-large = die Datei ist zu groß für ein Bild
media-leave-symbol = Verlassen Sie das Symbol, um Bilder und Videos einzufügen
video-in-library =
    { $n ->
        [one] { $name } ist in der Bibliothek als { $n } Bild: Ziehen Sie es auf die Zeitleiste
       *[other] { $name } ist in der Bibliothek als { $n } Bilder: Ziehen Sie es auf die Zeitleiste
    }
video-to-library = Nur zur Bibliothek hinzufügen
video-to-library-tip = Das Video in der Bibliothek behalten und selbst auf die Zeitleiste ziehen, statt es auf eine neue Ebene am Abspielkopf zu legen.
video-note-library = Das Video kommt in die Bibliothek. Ziehen Sie es auf eine Ebene der Zeitleiste oder unter die Ebenen für eine neue, und zeichnen Sie darüber. Es spielt mit seinem Ton und wird mit der Animation exportiert.
media-about-sound = mit { $seconds } s Ton
video-sound-left-out = Der Ton wurde weggelassen: { $why }
media-audio = Audio
media-about-audio = Ton, { $seconds } s
media-cannot-move-sound = Der Ton kann nicht verschoben werden: { $error }
media-replace = Bild ersetzen durch…
