lib-section-all = Tout
lib-section-symbols = Symboles
lib-section-media =
    { $n ->
        [0] Médias
       *[other] Médias ({ $n })
    }
media-videos = Vidéos
media-images = Images
media-none-selected = Aucune image ni vidéo sélectionnée
media-about-image = Image, { $width } × { $height }
media-about-video =
    { $n ->
        [one] Vidéo, { $width } × { $height }, { $n } image
       *[other] Vidéo, { $width } × { $height }, { $n } images
    }
media-empty = Pas encore d’images, de vidéos ni de sons
media-empty-hint = Importez-les ou déposez-les sur la fenêtre, puis faites-les glisser sur le scénario.
media-drag-hint = Faites glisser sur un calque du scénario, ou sur la ligne vide sous les calques pour en créer un.
media-import = Importer des images, des vidéos et des sons dans la bibliothèque
media-place-here = Placer à la tête de lecture
media-place-new-layer = Placer sur un nouveau calque
media-delete = Supprimer de la bibliothèque
media-delete-step = Supprimer de la bibliothèque
media-cannot-delete = Suppression impossible : { $error }
media-import-step = Importer dans la bibliothèque
media-place-step = Placer sur le scénario
media-cannot-place = Placement impossible : { $error }
media-cannot-trim = Le clip ne peut pas commencer là : une image-clé gêne, ou la vidéo n’a pas d’image plus tôt
media-reading = Lecture de { $name }...
media-in-library = { $name } est dans la bibliothèque : faites-le glisser sur le scénario
media-error = Impossible d’importer { $name } : { $error }
media-too-large = le fichier est trop volumineux pour une image
media-leave-symbol = Quittez le symbole pour importer des images et des vidéos
video-in-library =
    { $n ->
        [one] { $name } est dans la bibliothèque en { $n } image : faites-le glisser sur le scénario
       *[other] { $name } est dans la bibliothèque en { $n } images : faites-le glisser sur le scénario
    }
video-to-library = Ajouter à la bibliothèque seulement
video-to-library-tip = Garder la vidéo dans la bibliothèque et la faire glisser vous-même sur le scénario, au lieu de la mettre sur un nouveau calque à la tête de lecture.
video-note-library = La vidéo va dans la bibliothèque. Faites-la glisser sur un calque du scénario, ou sous les calques pour un nouveau, et dessinez par-dessus. Elle joue avec son son et s’exporte avec l’animation.
media-about-sound = avec { $seconds } s de son
video-sound-left-out = Son son a été laissé de côté : { $why }
media-audio = Audio
media-about-audio = Son, { $seconds } s
media-cannot-move-sound = Impossible de déplacer le son : { $error }
media-replace = Remplacer l’image par…
