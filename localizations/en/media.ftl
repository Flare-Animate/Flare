lib-section-all = All
lib-section-symbols = Symbols
lib-section-media =
    { $n ->
        [0] Media
       *[other] Media ({ $n })
    }
media-videos = Videos
media-images = Images
media-none-selected = No picture or video selected
media-about-image = Image, { $width } × { $height }
media-about-video =
    { $n ->
        [one] Video, { $width } × { $height }, { $n } frame
       *[other] Video, { $width } × { $height }, { $n } frames
    }
media-empty = No pictures, videos or sounds yet
media-empty-hint = Import them, or drop them on the window, then drag them onto the timeline.
media-drag-hint = Drag onto a layer in the timeline, or onto the empty row under the layers for a new one.
media-import = Import pictures, videos and sounds to the Library
media-place-here = Place at the playhead
media-place-new-layer = Place on a new layer
media-delete = Delete from the Library
media-delete-step = Delete from the Library
media-cannot-delete = Cannot delete: { $error }
media-import-step = Import to the Library
media-place-step = Place on the timeline
media-cannot-place = Cannot place it: { $error }
media-cannot-trim = The clip cannot start there: a keyframe is in the way, or the video has no earlier frame
media-reading = Reading { $name }...
media-in-library = { $name } is in the Library: drag it onto the timeline
media-error = Cannot import { $name }: { $error }
media-too-large = the file is too large for a picture
media-leave-symbol = Leave the symbol to bring in pictures and videos
video-in-library =
    { $n ->
        [one] { $name } is in the Library as { $n } frame: drag it onto the timeline
       *[other] { $name } is in the Library as { $n } frames: drag it onto the timeline
    }
video-to-library = Add to the Library only
video-to-library-tip = Keep the video in the Library and drag it onto the timeline yourself, instead of putting it on a new layer at the playhead.
video-note-library = The video goes into the Library. Drag it onto a layer in the timeline, or under the layers for a new one, and draw over it. It plays with its sound and is exported with the animation.
media-about-sound = with { $seconds } s of sound
video-sound-left-out = Its sound was left out: { $why }
media-audio = Audio
media-about-audio = Sound, { $seconds } s
media-cannot-move-sound = Cannot move the sound: { $error }
media-replace = Replace image with…
